//! Option-relevance classification for smart-pass prompting (`docs/engine.md`
//! §6.24): separates relevant choices from out-of-moment noise and zero-effect
//! mandatory triggers while keeping every legal move offered (`rules-qa 17.4`).

use crate::actions::ActionState;
use crate::cards::{
    self, AbilitySource, Effect, ModeDef, Modifier, Requirement, Target, Terms, Window,
};
use crate::combat::Step as CombatStep;
use crate::decision::{ActionKind, Choice, DecisionRequest, WindowLabel};
use crate::game::{Engine, Phase, Step};
use crate::ids::MinionId;
use crate::state::CardId;

/// Relevance of one legal option for interactive smart-pass filtering.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum OptionRelevance {
    Relevant,
    Noise(NoiseReason),
    AutoResolve(AutoResolveReason),
}

/// Why an optional move is filtered in smart-pass mode.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum NoiseReason {
    /// Legal no-op ability (`Engine::gains_nothing`; rules-qa 17.4).
    NoOp,
    /// Block attempt that cannot reach stealth (`Engine::block_can_reach`; rules-qa 73.8).
    FutileBlock,
    /// Wake or reaction unlock outside its relevant moment (rules-qa 96.4).
    OutOfMomentWake,
    /// `Window::AnyImpulse` option outside its natural moment; kept when another pauses.
    OutOfMomentAnyTime,
    /// Pure block denial or stealth reduction when not needed.
    UnneededDenial,
    /// Acting-seat option during a short block attempt (rules-qa 82.1).
    UnmatchedAttempt,
    /// Pure bleed reduction offered before blocks are declined.
    EarlyBleedReduction,
    /// Untimed combat aggravation or anti-aggravated option outside its moment.
    EarlyCombatEffect,
}

/// Why a mandatory choice can be resolved automatically in smart-pass mode.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum AutoResolveReason {
    /// Mandatory rider with zero current effect (`ANK 20250121`; `spec §1.1.2`;
    /// rules-qa 17.4).
    ZeroEffectTrigger,
}

/// Outcome of smart-pass filtering on a pending decision.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum SmartDecision {
    /// Prompt with these engine option indices (non-empty).
    Ask(Vec<usize>),
    /// Auto-take this engine option index (lone `Pass` or zero-effect trigger).
    AutoTake(usize),
}

fn wakes(mode: &ModeDef) -> bool {
    mode.effects
        .iter()
        .any(|f| matches!(f, Effect::Wake | Effect::WakeTarget))
}

fn is_pure_bleed_reduction(mode: &ModeDef) -> bool {
    let reduces = mode.effects.iter().any(|f| {
        matches!(
            f,
            Effect::ReduceBleed(_)
                | Effect::ReduceBleedToZero
                | Effect::ReduceBleedX
                | Effect::ReduceBleedByActingStealth
                | Effect::ReduceBleedForPoolX { .. }
                | Effect::ReduceBleedPerActingHandCard(_)
        )
    });
    reduces
        && mode.effects.iter().all(|f| {
            matches!(
                f,
                Effect::ReduceBleed(_)
                    | Effect::ReduceBleedToZero
                    | Effect::ReduceBleedX
                    | Effect::ReduceBleedByActingStealth
                    | Effect::ReduceBleedForPoolX { .. }
                    | Effect::ReduceBleedPerActingHandCard(_)
                    | Effect::BurnSelf
                    | Effect::LockSelf
                    | Effect::LockActor
                    | Effect::BurnActorBlood(_)
                    | Effect::HostBurnBlood(_)
                    | Effect::RemoveCountersX
                    | Effect::AddVotesAgainst(_)
            )
        })
}

fn denies_attempt(mode: &ModeDef, attempting_vampire: bool) -> bool {
    mode.effects.iter().any(|f| {
        matches!(f, Effect::AttemptFails | Effect::AttemptFailsIf(_))
            || matches!(f, Effect::AttemptingIntercept(n) if *n < 0)
            || matches!(
                f,
                Effect::AttemptingVampireIntercept(n) if *n < 0 && attempting_vampire
            )
    })
}

fn has_denial_side_effect(mode: &ModeDef) -> bool {
    if mode.effects.contains(&Effect::AttemptFailsBarSeat) {
        return true;
    }
    let is_denial = mode.effects.iter().any(|f| {
        matches!(f, Effect::AttemptFails | Effect::AttemptFailsIf(_))
            || matches!(f, Effect::AttemptingIntercept(n) if *n < 0)
            || matches!(f, Effect::AttemptingVampireIntercept(n) if *n < 0)
    });
    is_denial
        && mode.effects.iter().any(|f| {
            !matches!(
                f,
                Effect::AttemptFails
                    | Effect::AttemptFailsIf(_)
                    | Effect::AttemptingIntercept(_)
                    | Effect::AttemptingVampireIntercept(_)
                    | Effect::LockSelf
                    | Effect::LockActor
                    | Effect::BurnSelf
                    | Effect::LockHost
                    | Effect::BurnActorBlood(_)
                    | Effect::HostBurnBlood(_)
                    | Effect::PayPool(_)
                    | Effect::CancelableForPool(_)
                    | Effect::Frenzy
            )
        })
}

impl Engine {
    /// Classifies `req.options[index]` for smart-pass prompting.
    pub fn classify_option(&self, req: &DecisionRequest, index: usize) -> OptionRelevance {
        let Some(c) = req.options.get(index) else {
            return OptionRelevance::Relevant;
        };
        let st = &self.state;
        // Keep 0-pool torpor burn legal in engine (`ANK 20250121`;
        // `spec §1.1.2`; rules-qa 17.4).
        if req.window == WindowLabel::DiscardPhase {
            if let Choice::ResolveRider { card } = *c {
                let zero_torpor = !st.minions_of(req.seat).any(|m| {
                    let v = &st.minions[m.index()];
                    v.is_vampire() && v.in_torpor
                });
                if zero_torpor
                    && st
                        .layers
                        .iter()
                        .any(|l| l.source == CardId(card) && l.modifier == Modifier::TorporPoolBurn)
                {
                    return OptionRelevance::AutoResolve(AutoResolveReason::ZeroEffectTrigger);
                }
            }
        }
        if self.gains_nothing(req.seat, c) {
            return OptionRelevance::Noise(NoiseReason::NoOp);
        }
        let mode_info: Option<(&ModeDef, bool, Option<AbilitySource>)> = match *c {
            Choice::Play { card, mode, .. } => {
                let played = self.virtual_hand(req.seat)[card as usize].0;
                cards::lookup(played)
                    .and_then(|d| d.modes.get(mode as usize))
                    .map(|m| (m, true, None))
            }
            Choice::UseAbility {
                source, ability, ..
            } => Some((source.mode(st, ability), false, Some(source))),
            _ => None,
        };
        if let Some(a) = self.action() {
            if let ActionState::Attempt(x) = a.state {
                if req.seat == a.seat
                    && req.window == WindowLabel::ActionBlock
                    && *c != Choice::Pass
                    && a.intercept_of(st, x) < a.stealth(st)
                    && !mode_info.is_some_and(|(m, _, _)| has_denial_side_effect(m))
                {
                    return OptionRelevance::Noise(NoiseReason::UnmatchedAttempt);
                }
            }
        }
        if let Choice::DeclareBlock { minion } = *c {
            if !self.block_can_reach(req.seat, minion) {
                return OptionRelevance::Noise(NoiseReason::FutileBlock);
            }
            return OptionRelevance::Relevant;
        }
        let Some((mode, is_play, ability_source)) = mode_info else {
            return OptionRelevance::Relevant;
        };
        if wakes(mode) {
            let keep = if req.window == WindowLabel::CardAsPlayed {
                self.wake_cancels(req, index)
            } else if self.referendum().is_some() {
                self.wake_plays_in_referendum(req, index, mode)
            } else if matches!(
                req.window,
                WindowLabel::ActionAfterCombat | WindowLabel::ActionAfterResolution
            ) {
                self.wake_plays_after(req, index, mode)
            } else {
                self.wake_moment(req)
            };
            return if keep {
                OptionRelevance::Relevant
            } else {
                OptionRelevance::Noise(NoiseReason::OutOfMomentWake)
            };
        }
        if mode.windows.contains(&Window::ReactionUnlock) {
            return if self.wake_moment(req) {
                OptionRelevance::Relevant
            } else {
                OptionRelevance::Noise(NoiseReason::OutOfMomentWake)
            };
        }
        if mode.windows.contains(&Window::ReactionUnlockAttempt) {
            return if self.block_moment(req.seat) {
                OptionRelevance::Relevant
            } else {
                OptionRelevance::Noise(NoiseReason::OutOfMomentWake)
            };
        }
        if mode.windows.contains(&Window::AnyImpulse)
            && !self.any_time_moment(req, c, mode, ability_source)
        {
            return OptionRelevance::Noise(NoiseReason::OutOfMomentAnyTime);
        }
        if let Some(reason) = self.bleed_reduction_noise(mode, is_play) {
            return OptionRelevance::Noise(reason);
        }
        if let Some(reason) = self.combat_timing_noise(req, c, mode, is_play) {
            return OptionRelevance::Noise(reason);
        }
        if let Some(reason) = self.denial_noise(mode) {
            return OptionRelevance::Noise(reason);
        }
        if let Some(reason) = self.stealth_reduction_noise(req, mode) {
            return OptionRelevance::Noise(reason);
        }
        OptionRelevance::Relevant
    }

    /// Applies smart-pass classification to `req`, returning either the shown
    /// option indices or an index to auto-take.
    pub fn smart_filter(&self, req: &DecisionRequest) -> SmartDecision {
        let kinds: Vec<OptionRelevance> = (0..req.options.len())
            .map(|i| self.classify_option(req, i))
            .collect();
        if let Some(index) = kinds
            .iter()
            .position(|k| matches!(k, OptionRelevance::AutoResolve(_)))
        {
            return SmartDecision::AutoTake(index);
        }
        let mut shown: Vec<usize> = (0..req.options.len())
            .filter(|&i| {
                matches!(
                    kinds[i],
                    OptionRelevance::Relevant
                        | OptionRelevance::Noise(NoiseReason::OutOfMomentAnyTime)
                )
            })
            .collect();
        let pause = shown.iter().any(|&i| {
            req.options[i] != Choice::Pass
                && kinds[i] != OptionRelevance::Noise(NoiseReason::OutOfMomentAnyTime)
        });
        if !pause {
            shown.retain(|&i| kinds[i] != OptionRelevance::Noise(NoiseReason::OutOfMomentAnyTime));
        }
        if shown.is_empty() {
            return SmartDecision::Ask((0..req.options.len()).collect());
        }
        if shown.len() < req.options.len()
            && shown.len() == 1
            && req.options[shown[0]] == Choice::Pass
        {
            return SmartDecision::AutoTake(shown[0]);
        }
        SmartDecision::Ask(shown)
    }

    fn wake_moment(&self, req: &DecisionRequest) -> bool {
        let st = &self.state;
        let Some(a) = self.action() else {
            return false;
        };
        if self.referendum().is_some() {
            return false;
        }
        let relevant = match a.directed_seat(st) {
            Some(target) => target == req.seat,
            None => a.seat == st.prey(req.seat) || a.seat == st.predator(req.seat),
        };
        if !relevant {
            return false;
        }
        match a.state {
            ActionState::Open => self.block_moment(req.seat),
            ActionState::Attempt(x) => {
                self.block_moment(req.seat) && a.intercept_of(st, x) < a.stealth(st)
            }
            ActionState::Declined => {
                a.kind == ActionKind::Bleed && a.directed_seat(st) == Some(req.seat)
            }
            _ => false,
        }
    }

    fn woken_minion(&self, mode: &ModeDef, c: &Choice) -> Option<MinionId> {
        match *c {
            Choice::Play {
                target: Target::Minion(m),
                ..
            } if mode.effects.contains(&Effect::WakeTarget) => Some(m),
            Choice::Play { actor, .. } => actor,
            Choice::UseAbility {
                source,
                actor,
                target,
                ..
            } => {
                if mode.effects.contains(&Effect::WakeTarget) {
                    if let Target::Minion(m) = target {
                        return Some(m);
                    }
                }
                actor.or(match source {
                    AbilitySource::Vampire(v) => Some(v),
                    AbilitySource::Card(id) => self.state.cards[id.index()].host,
                })
            }
            _ => None,
        }
    }

    /// True when wake at `index` in `CardAsPlayed` enables a newly available
    /// non-wake option there (rules-qa 96.4).
    fn wake_cancels(&self, req: &DecisionRequest, index: usize) -> bool {
        let Some((probe, next)) = self.after_wake(req, index) else {
            return false;
        };
        if next.window != WindowLabel::CardAsPlayed {
            return false;
        }
        let before_hand = self.virtual_hand(req.seat);
        next.options.iter().any(|o| match *o {
            Choice::Play {
                card,
                mode,
                actor,
                target,
            } => {
                let played = probe.virtual_hand(next.seat)[card as usize].0;
                let already = req.options.iter().any(|p| {
                    matches!(
                        *p,
                        Choice::Play {
                            card: pc,
                            mode: pm,
                            actor: pa,
                            target: pt,
                        } if pa == actor && pm == mode && pt == target && before_hand[pc as usize].0 == played
                    )
                });
                !already
                    && cards::lookup(played)
                        .and_then(|d| d.modes.get(mode as usize))
                        .is_some_and(|m| !wakes(m))
            }
            Choice::UseAbility {
                source, ability, ..
            } => !req.options.contains(o) && !wakes(source.mode(&probe.state, ability)),
            Choice::PayToCancel => !req.options.contains(o),
            _ => false,
        })
    }

    /// True when wake at `index` in a referendum lets the woken minion play a
    /// non-wake card there.
    fn wake_plays_in_referendum(
        &self,
        req: &DecisionRequest,
        index: usize,
        mode: &ModeDef,
    ) -> bool {
        let Some(woken) = self.woken_minion(mode, &req.options[index]) else {
            return false;
        };
        let Some((probe, next)) = self.after_wake(req, index) else {
            return false;
        };
        probe.referendum().is_some()
            && next.options.iter().any(|o| match *o {
                Choice::Play {
                    card,
                    mode,
                    actor: Some(a),
                    ..
                } if a == woken => {
                    let played = probe.virtual_hand(next.seat)[card as usize].0;
                    cards::lookup(played)
                        .and_then(|d| d.modes.get(mode as usize))
                        .is_some_and(|m| !wakes(m))
                }
                _ => false,
            })
    }

    /// True when wake at `index` after combat/resolution unlocks a new play or
    /// non-untimed ability for the woken minion.
    fn wake_plays_after(&self, req: &DecisionRequest, index: usize, mode: &ModeDef) -> bool {
        let Some(woken) = self.woken_minion(mode, &req.options[index]) else {
            return false;
        };
        let Some((probe, next)) = self.after_wake(req, index) else {
            return false;
        };
        if next.window != req.window {
            return false;
        }
        let before_hand = self.virtual_hand(req.seat);
        next.options.iter().any(|o| match *o {
            Choice::Play {
                card,
                mode,
                actor: Some(a),
                ..
            } if a == woken => {
                let played = probe.virtual_hand(next.seat)[card as usize].0;
                let already = req.options.iter().any(|p| {
                    matches!(
                        *p,
                        Choice::Play {
                            card: pc,
                            mode: pm,
                            actor: Some(pa),
                            ..
                        } if pa == woken && pm == mode && before_hand[pc as usize].0 == played
                    )
                });
                !already
                    && cards::lookup(played)
                        .and_then(|d| d.modes.get(mode as usize))
                        .is_some_and(|m| !wakes(m))
            }
            Choice::UseAbility {
                source,
                ability,
                actor,
                ..
            } if !req.options.contains(o) => {
                let m = source.mode(&probe.state, ability);
                !m.windows.contains(&Window::AnyImpulse)
                    && (actor == Some(woken)
                        || matches!(source, AbilitySource::Vampire(v) if v == woken)
                        || matches!(
                            source,
                            AbilitySource::Card(id) if probe.state.cards[id.index()].host == Some(woken)
                        ))
            }
            _ => false,
        })
    }

    fn as_played_depth(&self) -> usize {
        match &self.flow {
            crate::game::Flow::AsPlayed { stack, .. } => stack.len(),
            _ => 0,
        }
    }

    fn after_wake(&self, req: &DecisionRequest, index: usize) -> Option<(Engine, DecisionRequest)> {
        let depth = self.as_played_depth();
        // Empty the probing seat's library so replacement draws outside
        // `CardAsPlayed` (rules-qa 110.1) never leak hidden library cards.
        let mut probe = self.clone();
        probe.state.seats[req.seat.index()].library = crate::copies::Pile::new();
        probe.choose(index);
        for _ in 0..16 {
            let Step::Decision(asked) = probe.run() else {
                return None;
            };
            let settled = if req.window == WindowLabel::CardAsPlayed {
                asked.window == WindowLabel::CardAsPlayed && probe.as_played_depth() == depth
            } else {
                asked.window != WindowLabel::CardAsPlayed
            };
            if asked.seat == req.seat && settled {
                return Some((probe, asked));
            }
            let pass = asked.options.iter().position(|o| *o == Choice::Pass)?;
            probe.choose(pass);
        }
        None
    }

    fn bleed_reduction_noise(&self, mode: &ModeDef, is_play: bool) -> Option<NoiseReason> {
        let a = self.action()?;
        if !is_pure_bleed_reduction(mode) {
            return None;
        }
        match a.state {
            ActionState::Open | ActionState::Attempt(_) => Some(NoiseReason::EarlyBleedReduction),
            // Hand plays and discard-cycling abilities stay offered at 0 bleed.
            ActionState::Declined
                if !is_play
                    && !matches!(
                        mode.terms,
                        Some(
                            Terms::Discard { .. }
                                | Terms::DiscardAny { .. }
                                | Terms::DiscardSameName(_)
                        )
                    )
                    && a.bleed_amount(&self.state) == 0 =>
            {
                Some(NoiseReason::NoOp)
            }
            _ => None,
        }
    }

    fn combat_timing_noise(
        &self,
        req: &DecisionRequest,
        c: &Choice,
        mode: &ModeDef,
        is_play: bool,
    ) -> Option<NoiseReason> {
        let untimed = mode
            .windows
            .iter()
            .any(|w| matches!(w, Window::CombatUntimed | Window::CombatBeforeResolution));
        if !untimed {
            return None;
        }
        let combat = self.combat()?;
        // Never suppress prevention-step plays that also list `CombatUntimed`.
        if !combat
            .windows()
            .iter()
            .any(|w| matches!(w, Window::CombatUntimed | Window::CombatBeforeResolution))
        {
            return None;
        }
        let aggravates = mode.effects.iter().any(|f| {
            matches!(
                f,
                Effect::AggravatedHands
                    | Effect::AggravatedHandsThisCombat
                    | Effect::AggravatedNextHandOrMeleeStrike
            )
        });
        if aggravates {
            return (combat.step != CombatStep::BeforeResolution)
                .then_some(NoiseReason::EarlyCombatEffect);
        }
        let anti_agg = mode.effects.iter().any(|f| {
            matches!(
                f,
                Effect::AggravatedAsNormal { .. }
                    | Effect::AggravatedAsNormalThisCombat
                    | Effect::ImmuneAggravatedThisRound
            )
        });
        if anti_agg {
            if combat.step == CombatStep::BeforeRange {
                if self
                    .combat_side_for_choice(req, c)
                    .is_some_and(|side| combat.side_takes_pre_range_aggravated(&self.state, side))
                {
                    return None;
                }
                return Some(NoiseReason::EarlyCombatEffect);
            }
            if combat.step != CombatStep::BeforeResolution {
                return Some(NoiseReason::EarlyCombatEffect);
            }
            // Hand plays prompt once at `BeforeResolution` for cycling;
            // in-play abilities prompt only when aggravated damage is incoming.
            if !is_play {
                let side = self.combat_side_for_choice(req, c)?;
                if !combat.side_takes_aggravated(&self.state, self.action(), side) {
                    return Some(NoiseReason::EarlyCombatEffect);
                }
            }
        }
        None
    }

    fn combat_side_for_choice(&self, req: &DecisionRequest, c: &Choice) -> Option<usize> {
        let combat = self.combat()?;
        let st = &self.state;
        let minion = match *c {
            Choice::UseAbility {
                source,
                ability,
                actor,
                ..
            } => {
                let u = self.ability_user(source, ability, req.seat, actor);
                u.host.or(u.actor)
            }
            Choice::Play { actor, .. } => actor,
            _ => None,
        };
        if let Some(m) = minion {
            if let Some(i) = combat.sides.iter().position(|s| s.minion == m) {
                return Some(i);
            }
        }
        combat
            .sides
            .iter()
            .position(|s| st.minions[s.minion.index()].owner == req.seat)
    }

    fn denial_noise(&self, mode: &ModeDef) -> Option<NoiseReason> {
        let a = self.action()?;
        let ActionState::Attempt(x) = a.state else {
            return None;
        };
        let st = &self.state;
        let attempting_vampire = st.minions[x.index()].is_vampire();
        if !denies_attempt(mode, attempting_vampire) || has_denial_side_effect(mode) {
            return None;
        }
        (a.intercept_of(st, x) < a.stealth(st)).then_some(NoiseReason::UnneededDenial)
    }

    fn stealth_reduction_noise(
        &self,
        req: &DecisionRequest,
        mode: &ModeDef,
    ) -> Option<NoiseReason> {
        let a = self.action()?;
        let reduces = mode
            .effects
            .iter()
            .any(|f| matches!(f, Effect::ReduceStealth(_) | Effect::ReduceStealthToZero));
        if !reduces {
            return None;
        }
        let has_block_rider = mode
            .effects
            .iter()
            .any(|f| matches!(f, Effect::IfBlocks(_)));
        let st = &self.state;
        let needed = match a.state {
            ActionState::Open => self.block_moment(req.seat),
            ActionState::Attempt(x) => has_block_rider || a.intercept_of(st, x) < a.stealth(st),
            _ => false,
        };
        (!needed).then_some(NoiseReason::UnneededDenial)
    }

    fn any_time_moment(
        &self,
        req: &DecisionRequest,
        c: &Choice,
        mode: &ModeDef,
        source: Option<AbilitySource>,
    ) -> bool {
        let st = &self.state;
        // An ally card locks through its body (`docs/hazards.md`).
        let ally_unlock_self = mode.effects.contains(&Effect::UnlockSelf)
            && matches!(
                source,
                Some(AbilitySource::Card(id)) if st.cards[id.index()].body.is_some()
            );
        let unlocks_minion = ally_unlock_self
            || mode.effects.iter().any(|f| {
                matches!(
                    f,
                    Effect::UnlockHost | Effect::UnlockActor | Effect::UnlockTarget
                )
            });
        let target_minion = match *c {
            Choice::UseAbility {
                target: Target::Minion(m),
                ..
            }
            | Choice::Play {
                target: Target::Minion(m),
                ..
            } => Some(m),
            _ => None,
        };
        let locks_target = mode
            .effects
            .iter()
            .any(|f| matches!(f, Effect::LockTarget | Effect::ToggleLockTarget));
        match req.window {
            // Closing another Methuselah's master phase is the last impulse
            // before their minion phase (ANK 20210608).
            WindowLabel::PhaseImpulse if self.phase() == Phase::Master && st.active != req.seat => {
                locks_target
                    && target_minion.is_some_and(|m| {
                        let v = &st.minions[m.index()];
                        v.owner == st.active && v.ready() && !v.locked
                    })
            }
            WindowLabel::PhaseImpulse
                if self.phase() == Phase::Discard && st.active == st.predator(req.seat) =>
            {
                let locks_self = mode.effects.contains(&Effect::LockSelf);
                let limited = mode
                    .effects
                    .iter()
                    .any(|f| matches!(f, Effect::BurnSelfAtCounters(_)));
                let skips_unlock = matches!(source, Some(AbilitySource::Card(id))
                if st.layers.iter().any(|l| {
                    l.source == id && l.modifier == Modifier::CardDoesNotUnlock
                }));
                let recurring_value = matches!(mode.terms, Some(Terms::Discard { .. }))
                    || mode.effects.iter().any(|f| {
                        matches!(
                            f,
                            Effect::BloodToTarget(_)
                                | Effect::BloodToTargetToStart(_)
                                | Effect::BloodToUncontrolledTarget(_)
                                | Effect::AddCounterToTargetCard(_)
                                | Effect::BurnPreyLibraryTop(_)
                                | Effect::StoreFromPreyAsh
                                | Effect::StoreFromOwnAsh
                                | Effect::DrawThenDiscardDown(_)
                                | Effect::HandSizeBonusUntilEndOfTurn(_)
                                | Effect::ReorderTopOfLibrary { .. }
                        )
                    });
                locks_self && !limited && !skips_unlock && recurring_value
            }
            WindowLabel::UnlockAbilities if req.seat == st.active => {
                matches!(mode.terms, Some(Terms::Discard { .. }))
                    || mode.effects.iter().any(|f| {
                        matches!(
                            f,
                            Effect::HandSizeBonusUntilEndOfTurn(_)
                                | Effect::DrawThenDiscardDown(_)
                                | Effect::ShuffleHandDrawUp
                        )
                    })
            }
            WindowLabel::MinionPhase => {
                mode.requires.contains(&Requirement::OwnMinionPhase) || unlocks_minion
            }
            WindowLabel::MasterPhase => mode.requires.contains(&Requirement::InMasterPhase),
            WindowLabel::ActionBlock => {
                mode.requires.contains(&Requirement::ActionUnderway)
                    || (unlocks_minion && self.wake_moment(req))
                    // Locking an unwoken blocker fails the block
                    // (LSJ 20010702).
                    || (locks_target
                        && self.action().is_some_and(|a| match a.state {
                            ActionState::Attempt(blocker) => {
                                a.intercept_of(st, blocker) >= a.stealth(st)
                                    && target_minion.is_some_and(|m| {
                                        (m == blocker || a.joint == Some(m))
                                            && !st.minions[m.index()].locked
                                            && !a.woken.contains(&m)
                                            && a.locked_attempt != Some(m)
                                            && !a.blocks_locked(st, m)
                                    })
                            }
                            _ => false,
                        }))
            }
            WindowLabel::ActionAsAnnounced
            | WindowLabel::ActionBlocksDeclined
            | WindowLabel::ActionWouldBeSuccessful
            | WindowLabel::ActionBlocked
            | WindowLabel::ActionAfterResolution => {
                mode.requires.contains(&Requirement::ActionUnderway)
                    || (unlocks_minion && self.wake_moment(req))
            }
            _ => false,
        }
    }
}
