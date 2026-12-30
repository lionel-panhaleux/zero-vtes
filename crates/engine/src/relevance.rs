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
    /// Legal no-op option (`Engine::gains_nothing`, 0-bleed reduction, or
    /// non-ready Red List mark; rules-qa 17.4).
    NoOp,
    /// Wake or reaction unlock outside its relevant moment (rules-qa 96.4).
    OutOfMomentWake,
    /// `Window::AnyImpulse` option outside its natural moment; kept when another pauses.
    OutOfMomentAnyTime,
    /// Pure block denial or stealth reduction when not needed.
    UnneededDenial,
    /// Pure positive intercept ability outside a short matching block attempt.
    UnneededIntercept,
    /// Acting-seat option during a short block attempt (rules-qa 82.1).
    UnmatchedAttempt,
    /// Pure non-cycling bleed-reduction ability offered before blocks are
    /// declined.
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
                    | Effect::BurnTargetConviction(_)
                    | Effect::RemoveCountersX
            )
        })
}

fn is_pure_intercept_ability(mode: &ModeDef) -> bool {
    mode.effects.contains(&Effect::TargetBurnsBloodForIntercept)
        && mode.effects.iter().all(|f| {
            matches!(
                f,
                Effect::TargetBurnsBloodForIntercept | Effect::LockSelf | Effect::LockHost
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
    fn option_mode<'a>(
        &'a self,
        seat: crate::ids::SeatId,
        c: &Choice,
    ) -> Option<(&'a ModeDef, bool, Option<AbilitySource>)> {
        match *c {
            Choice::Play { card, mode, .. } => {
                let played = self.virtual_hand(seat)[card as usize].0;
                cards::lookup(played)
                    .and_then(|d| d.modes.get(mode as usize))
                    .map(|m| (m, true, None))
            }
            Choice::UseAbility {
                source, ability, ..
            } => Some((source.mode(&self.state, ability), false, Some(source))),
            _ => None,
        }
    }

    fn unlocks_minion(&self, mode: &ModeDef, source: Option<AbilitySource>) -> bool {
        // An ally card locks through its body (`docs/hazards.md`).
        let ally_unlock_self = mode.effects.contains(&Effect::UnlockSelf)
            && matches!(
                source,
                Some(AbilitySource::Card(id)) if self.state.cards[id.index()].body.is_some()
            );
        ally_unlock_self
            || mode.effects.iter().any(|f| {
                matches!(
                    f,
                    Effect::UnlockHost | Effect::UnlockActor | Effect::UnlockTarget
                )
            })
    }

    /// True when `req.options[index]` is a wake or action minion unlock.
    pub fn is_wake_option(&self, req: &DecisionRequest, index: usize) -> bool {
        let Some(c) = req.options.get(index) else {
            return false;
        };
        let Some((mode, _, source)) = self.option_mode(req.seat, c) else {
            return false;
        };
        wakes(mode)
            || mode.windows.contains(&Window::ReactionUnlock)
            || mode.windows.contains(&Window::ReactionUnlockAttempt)
            || (mode.windows.contains(&Window::AnyImpulse) && self.unlocks_minion(mode, source))
    }

    /// Classifies `req.options[index]` for smart-pass prompting.
    pub fn classify_option(&self, req: &DecisionRequest, index: usize) -> OptionRelevance {
        let Some(c) = req.options.get(index) else {
            return OptionRelevance::Relevant;
        };
        let st = &self.state;
        // Probe mandatory phase triggers for zero effect (`ANK 20250121`;
        // `spec §1.1.2`; rules-qa 17.4).
        if self.is_zero_effect_trigger(req, index) {
            return OptionRelevance::AutoResolve(AutoResolveReason::ZeroEffectTrigger);
        }
        if self.gains_nothing(req.seat, c) {
            return OptionRelevance::Noise(NoiseReason::NoOp);
        }
        let mode_info = self.option_mode(req.seat, c);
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
        if matches!(*c, Choice::DeclareBlock { .. }) {
            return OptionRelevance::Relevant;
        }
        if req.window == WindowLabel::MasterPhase {
            if let Choice::ChooseMinion(m) = *c {
                if st.is_red_list(m) && !st.minions[m.index()].ready() {
                    return OptionRelevance::Noise(NoiseReason::NoOp);
                }
            }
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
                (is_play && self.wake_moment(req)) || self.wake_in_action(req, index, mode)
            };
            return if keep {
                OptionRelevance::Relevant
            } else {
                OptionRelevance::Noise(NoiseReason::OutOfMomentWake)
            };
        }
        if mode.windows.contains(&Window::ReactionUnlock) {
            let keep = if matches!(
                req.window,
                WindowLabel::ActionBlock | WindowLabel::ActionBlocksDeclined
            ) {
                (is_play && self.wake_moment(req)) || self.wake_in_action(req, index, mode)
            } else {
                self.wake_moment(req)
            };
            return if keep {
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
            && !self.any_time_moment(req, index, c, mode, ability_source)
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
        if let Some(reason) = self.pure_intercept_noise(c, mode, is_play) {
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

    fn has_cross_table_block(&self, seat: crate::ids::SeatId) -> bool {
        self.virtual_hand(seat).iter().any(|&(card, _)| {
            cards::lookup(card).is_some_and(|def| {
                def.modes
                    .iter()
                    .any(|m| m.requires.contains(&Requirement::CanAttemptBlockAnyone))
            })
        })
    }

    fn wake_action_eligible(&self, req: &DecisionRequest, probe: bool) -> bool {
        let st = &self.state;
        let Some(a) = self.action() else {
            return false;
        };
        if self.referendum().is_some() {
            return false;
        }
        match a.state {
            ActionState::Open => {
                self.block_moment(req.seat)
                    || (probe
                        && req.seat != a.seat
                        && !a.declined.contains(&req.seat)
                        && self.has_cross_table_block(req.seat))
            }
            ActionState::Attempt(x) => {
                self.block_moment(req.seat) && a.intercept_of(st, x) < a.stealth(st)
            }
            ActionState::Declined => {
                let relevant = match a.directed_seat(st) {
                    Some(target) => target == req.seat,
                    None => a.seat == st.prey(req.seat) || a.seat == st.predator(req.seat),
                };
                relevant
                    && (probe
                        || (a.kind == ActionKind::Bleed && a.directed_seat(st) == Some(req.seat)))
            }
            _ => false,
        }
    }

    fn wake_moment(&self, req: &DecisionRequest) -> bool {
        self.wake_action_eligible(req, false)
    }

    fn woken_minion(&self, mode: &ModeDef, c: &Choice) -> Option<MinionId> {
        let targets_woken = mode
            .effects
            .iter()
            .any(|f| matches!(f, Effect::WakeTarget | Effect::UnlockTarget));
        match *c {
            Choice::Play {
                target: Target::Minion(m),
                ..
            } if targets_woken => Some(m),
            Choice::Play { actor, .. } => actor,
            Choice::UseAbility {
                source,
                actor,
                target,
                ..
            } => {
                if targets_woken {
                    if let Target::Minion(m) = target {
                        return Some(m);
                    }
                }
                actor.or(match source {
                    AbilitySource::Vampire(v) => Some(v),
                    AbilitySource::Card(id) => {
                        let card = &self.state.cards[id.index()];
                        card.host.or(card.body)
                    }
                })
            }
            _ => None,
        }
    }

    fn is_new_option(
        &self,
        req: &DecisionRequest,
        probe: &Engine,
        next: &DecisionRequest,
        ni: usize,
    ) -> bool {
        let opt = &next.options[ni];
        match *opt {
            Choice::Pass => false,
            Choice::Play {
                card,
                mode,
                actor,
                target,
            } => {
                let played = probe.virtual_hand(next.seat)[card as usize].0;
                let before_hand = self.virtual_hand(req.seat);
                !req.options.iter().any(|p| {
                    matches!(
                        *p,
                        Choice::Play {
                            card: pc,
                            mode: pm,
                            actor: pa,
                            target: pt,
                        } if pa == actor && pm == mode && pt == target && before_hand[pc as usize].0 == played
                    )
                })
            }
            _ => !req.options.contains(opt),
        }
    }

    fn option_uses_minion(probe: &Engine, opt: &Choice, m: MinionId) -> bool {
        match *opt {
            Choice::Play { actor: Some(a), .. } => a == m,
            Choice::UseAbility { source, actor, .. } => {
                actor == Some(m)
                    || matches!(source, AbilitySource::Vampire(v) if v == m)
                    || matches!(
                        source,
                        AbilitySource::Card(id) if probe.state.cards[id.index()].host == Some(m)
                    )
            }
            _ => false,
        }
    }

    fn is_non_wake_relevant(probe: &Engine, next: &DecisionRequest, ni: usize) -> bool {
        let opt = &next.options[ni];
        if let Some((m, _, _)) = probe.option_mode(next.seat, opt) {
            // Skip wakes/unlocks to prevent recursive probing.
            if wakes(m)
                || m.windows.contains(&Window::ReactionUnlock)
                || m.windows.contains(&Window::ReactionUnlockAttempt)
                || m.windows.contains(&Window::AnyImpulse)
            {
                return false;
            }
        }
        probe.classify_option(next, ni) == OptionRelevance::Relevant
    }

    /// True when a wake or reaction unlock in `ActionBlock` or
    /// `ActionBlocksDeclined` enables a block or newly relevant
    /// non-wake option for the waking seat.
    fn wake_in_action(&self, req: &DecisionRequest, index: usize, mode: &ModeDef) -> bool {
        if !self.wake_action_eligible(req, true) {
            return false;
        }
        let Some((mut probe, next)) = self.after_wake(req, index) else {
            return false;
        };
        let would_succeed_play = |probe: &Engine, asked: &DecisionRequest| {
            self.woken_minion(mode, &req.options[index])
                .is_some_and(|woken| {
                    asked.options.iter().enumerate().any(|(ni, opt)| {
                        Self::option_uses_minion(probe, opt, woken)
                            && Self::is_non_wake_relevant(probe, asked, ni)
                    })
                })
        };
        if req.window == WindowLabel::ActionBlocksDeclined
            && next.window == WindowLabel::ActionWouldBeSuccessful
        {
            return would_succeed_play(&probe, &next);
        }
        if next.window != req.window {
            return false;
        }
        if (0..next.options.len()).any(|ni| {
            self.is_new_option(req, &probe, &next, ni)
                && Self::is_non_wake_relevant(&probe, &next, ni)
        }) {
            return true;
        }
        // In `ActionBlocksDeclined`, waking may unlock an
        // `ActionWouldBeSuccessful` reaction.
        if req.window == WindowLabel::ActionBlocksDeclined {
            let mut cur = next;
            for _ in 0..=probe.state.seats.len() + 1 {
                let Some(pass) = cur.options.iter().position(|o| *o == Choice::Pass) else {
                    break;
                };
                probe.choose(pass);
                let Step::Decision(asked) = probe.run() else {
                    break;
                };
                if asked.window == WindowLabel::ActionWouldBeSuccessful {
                    if asked.seat == req.seat {
                        return would_succeed_play(&probe, &asked);
                    }
                    cur = asked;
                    continue;
                }
                if asked.window != WindowLabel::ActionBlocksDeclined {
                    break;
                }
                cur = asked;
            }
        }
        false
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
        next.options.iter().enumerate().any(|(ni, opt)| {
            matches!(
                opt,
                Choice::Play { .. } | Choice::UseAbility { .. } | Choice::PayToCancel
            ) && self.is_new_option(req, &probe, &next, ni)
                && Self::is_non_wake_relevant(&probe, &next, ni)
        })
    }

    /// True when wake at `index` in a referendum lets the woken minion play a
    /// newly available non-wake option there.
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
            && next.options.iter().enumerate().any(|(ni, opt)| {
                matches!(opt, Choice::Play { .. })
                    && Self::option_uses_minion(&probe, opt, woken)
                    && self.is_new_option(req, &probe, &next, ni)
                    && Self::is_non_wake_relevant(&probe, &next, ni)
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
        next.options.iter().enumerate().any(|(ni, opt)| {
            matches!(opt, Choice::Play { .. } | Choice::UseAbility { .. })
                && Self::option_uses_minion(&probe, opt, woken)
                && self.is_new_option(req, &probe, &next, ni)
                && Self::is_non_wake_relevant(&probe, &next, ni)
        })
    }

    fn is_zero_effect_trigger(&self, req: &DecisionRequest, index: usize) -> bool {
        if !matches!(
            req.window,
            WindowLabel::UnlockAbilities
                | WindowLabel::DiscardPhase
                | WindowLabel::MasterPhase
                | WindowLabel::MinionPhase
                | WindowLabel::InfluenceTransfers
        ) {
            return false;
        }
        let choice = req.options[index];
        if !matches!(
            choice,
            Choice::ResolveRider { .. } | Choice::ResolvePrinted { .. }
        ) {
            return false;
        }
        let mut probe = self.clone();
        // Redact hidden piles preserving lengths so draws/mills still mutate
        // state while hidden identities never leak.
        for seat in &mut probe.state.seats {
            seat.library.redact();
            seat.crypt.redact();
        }
        let mut before = probe.state.clone();
        match (req.window, choice) {
            (WindowLabel::DiscardPhase, Choice::ResolveRider { card }) => {
                before.seats[req.seat.index()]
                    .discard_resolved
                    .push(CardId(card));
            }
            (WindowLabel::DiscardPhase, Choice::ResolvePrinted { minion }) => {
                before.seats[req.seat.index()]
                    .discard_resolved_minions
                    .0
                    .push(minion);
            }
            (WindowLabel::MasterPhase, Choice::ResolveRider { card }) => {
                before.seats[req.seat.index()]
                    .master_resolved
                    .push(CardId(card));
            }
            (WindowLabel::MasterPhase, Choice::ResolvePrinted { minion }) => {
                before.seats[req.seat.index()]
                    .master_resolved_minions
                    .0
                    .push(minion);
            }
            _ => {}
        }
        probe.notes = Some(Vec::new());
        probe.noted = Some(Box::new(probe.table()));
        let flow_before = std::mem::discriminant(&probe.flow);
        probe.choose(index);
        probe.settle_interrupts();
        probe.interrupts.is_empty()
            && probe.ousting.is_none()
            && probe.burn_order.is_none()
            && std::mem::discriminant(&probe.flow) == flow_before
            && probe.notes.as_ref().is_none_or(Vec::is_empty)
            && probe.state == before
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
        for _ in 0..24 {
            let Step::Decision(asked) = probe.run() else {
                return None;
            };
            let settled = if req.window == WindowLabel::CardAsPlayed {
                asked.window == WindowLabel::CardAsPlayed && probe.as_played_depth() == depth
            } else {
                !matches!(
                    asked.window,
                    WindowLabel::CardAsPlayed | WindowLabel::PlayTerms
                )
            };
            if asked.seat == req.seat && settled {
                return Some((probe, asked));
            }
            let pick = asked
                .options
                .iter()
                .position(|o| *o == Choice::Pass)
                .or_else(|| (asked.window == WindowLabel::PlayTerms).then_some(0))?;
            probe.choose(pick);
        }
        None
    }

    fn bleed_reduction_noise(&self, mode: &ModeDef, is_play: bool) -> Option<NoiseReason> {
        // Hand plays and discard-cycling abilities stay relevant for cycling.
        if is_play
            || matches!(
                mode.terms,
                Some(Terms::Discard { .. } | Terms::DiscardAny { .. } | Terms::DiscardSameName(_))
            )
        {
            return None;
        }
        let a = self.action()?;
        if !is_pure_bleed_reduction(mode) {
            return None;
        }
        match a.state {
            ActionState::Open | ActionState::Attempt(_) => Some(NoiseReason::EarlyBleedReduction),
            ActionState::Declined if a.bleed_amount(&self.state) == 0 => Some(NoiseReason::NoOp),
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
        let reduces = mode.effects.iter().any(|f| {
            matches!(
                f,
                Effect::ReduceStealth(_)
                    | Effect::ReduceStealthToZero
                    | Effect::ActionStealthMinus(_)
            )
        });
        if !reduces {
            return None;
        }
        let has_side_effect = mode.effects.iter().any(|f| {
            !matches!(
                f,
                Effect::ReduceStealth(_)
                    | Effect::ReduceStealthToZero
                    | Effect::ActionStealthMinus(_)
                    | Effect::IfBlocks(_)
                    | Effect::LockSelf
                    | Effect::LockActor
                    | Effect::LockHost
                    | Effect::BurnSelf
            )
        });
        if has_side_effect {
            return None;
        }
        let has_block_rider = mode
            .effects
            .iter()
            .any(|f| matches!(f, Effect::IfBlocks(_)));
        let st = &self.state;
        let needed = match a.state {
            ActionState::AsAnnounced => true,
            ActionState::Open => self.block_moment(req.seat),
            ActionState::Attempt(x) => has_block_rider || a.intercept_of(st, x) < a.stealth(st),
            _ => false,
        };
        (!needed).then_some(NoiseReason::UnneededDenial)
    }

    fn pure_intercept_noise(
        &self,
        c: &Choice,
        mode: &ModeDef,
        is_play: bool,
    ) -> Option<NoiseReason> {
        if is_play
            || !mode
                .windows
                .iter()
                .any(|w| matches!(w, Window::ActionDuring | Window::ReactionDuringAction))
            || !is_pure_intercept_ability(mode)
        {
            return None;
        }
        let a = self.action()?;
        let ActionState::Attempt(x) = a.state else {
            return Some(NoiseReason::UnneededIntercept);
        };
        let st = &self.state;
        if a.intercept_of(st, x) >= a.stealth(st) {
            return Some(NoiseReason::UnneededIntercept);
        }
        if let Choice::UseAbility {
            target: Target::Minion(t),
            ..
        } = *c
        {
            if t != x {
                return Some(NoiseReason::UnneededIntercept);
            }
            let granted = a.burn_for_intercept.iter().filter(|&&m| m == t).count()
                + usize::from(a.printed_burn_open(st, t));
            if st.minions[t.index()].blood as usize <= granted {
                return Some(NoiseReason::UnneededIntercept);
            }
        }
        None
    }

    fn any_time_moment(
        &self,
        req: &DecisionRequest,
        index: usize,
        c: &Choice,
        mode: &ModeDef,
        source: Option<AbilitySource>,
    ) -> bool {
        let st = &self.state;
        let unlocks_minion = self.unlocks_minion(mode, source);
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
            // Between minion-phase actions (ANK 20210608; spec §2.1.3):
            // active-minion locks or `NoActionUnderway` before next action.
            WindowLabel::PhaseImpulse
                if self.phase() == Phase::Minion
                    && st.active != req.seat
                    && !self.phase_rotation_closing() =>
            {
                let locks_active = locks_target
                    && target_minion.is_some_and(|m| {
                        let v = &st.minions[m.index()];
                        v.owner == st.active && v.ready() && !v.locked
                    });
                let between_only = mode.requires.contains(&Requirement::NoActionUnderway)
                    && st
                        .minions_of(st.active)
                        .any(|m| st.minions[m.index()].ready() && !st.minions[m.index()].locked);
                locks_active || between_only
            }
            WindowLabel::PhaseImpulse
                if self.phase() == Phase::Discard && st.active == st.predator(req.seat) =>
            {
                let out_of_turn_play = source.is_none()
                    && mode.requires.contains(&Requirement::NotOwnTurn)
                    && !unlocks_minion;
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
                out_of_turn_play || (locks_self && !limited && !skips_unlock && recurring_value)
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
                    || (unlocks_minion
                        && (self.wake_moment(req) || self.wake_in_action(req, index, mode)))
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
            WindowLabel::ActionBlocksDeclined => {
                mode.requires.contains(&Requirement::ActionUnderway)
                    || (unlocks_minion && self.wake_in_action(req, index, mode))
            }
            WindowLabel::ActionAsAnnounced
            | WindowLabel::ActionWouldBeSuccessful
            | WindowLabel::ActionBlocked
            | WindowLabel::ActionAfterResolution => {
                mode.requires.contains(&Requirement::ActionUnderway)
                    || (unlocks_minion && self.wake_moment(req))
            }
            WindowLabel::CombatBeforeStrikes
            | WindowLabel::CombatPress
            | WindowLabel::CombatEndOfRound => {
                let heals_target = mode.effects.iter().any(|f| {
                    matches!(
                        f,
                        Effect::BloodToTarget(_) | Effect::BloodToTargetToStart(_)
                    )
                });
                heals_target
                    && target_minion.is_some_and(|m| {
                        st.combatants.is_some_and(|pair| pair.contains(&m))
                            && st
                                .ally_body(m)
                                .map(|b| b.life)
                                .or_else(|| st.capacity_of(m))
                                .is_some_and(|max| st.minions[m.index()].blood < max)
                    })
            }
            WindowLabel::ResolutionChoice => true,
            _ => false,
        }
    }
}
