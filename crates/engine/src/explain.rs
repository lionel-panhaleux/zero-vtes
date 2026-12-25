//! Read-only public diagnostics for UI clarity: unplayable hand-card reasons,
//! source-attributed live stat breakdowns, and active table/seat/minion
//! effects (`docs/protocol.md` §8 Guidance vs. Advantage).

use crate::cards::{
    self, AbilitySource, Effect, Limit, Modifier, PlayCtx, Requirement, Stat, Target, Window,
};
use crate::combat::{Range, Step as CombatStep};
use crate::decision::{ActionKind, DecisionRequest, WindowLabel};
use crate::game::Engine;
use crate::ids::{MinionId, SeatId};
use crate::library::{CardType, Label, LIBRARY};
use crate::state::{ActionId, MinionKind, PrintedCtx, TimedStat};

/// Why a hand card cannot currently be played (strictly public/viewer facts).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum UnplayableKind {
    WrongWindow,
    NoMasterPhaseAction,
    MandatoryActionDue,
    OutOfTurnLimit,
    UniqueInPlay,
    AlreadyPlayedGame,
    AlreadyPlayedTurn,
    LimitedBleedUsed,
    Barred,
    NoActor,
    MissingDiscipline,
    MissingRequirement,
    InsufficientPool,
    InsufficientBlood,
    InsufficientConvictions,
    WrongCombatRange,
    NoPreventableDamage,
    NotNeeded,
    NoTarget,
    ConditionNotMet,
}

/// Natural timing hint for `UnplayableKind::WrongWindow`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ExpectedTiming {
    MasterPhase,
    MinionPhase,
    ActionAnnounced,
    BlockWindow,
    BlocksDeclined,
    AfterResolution,
    Combat,
    Referendum,
    UnlockPhase,
    DiscardPhase,
    AsPlayed,
    Reaction,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct UnplayableDiag {
    pub reason: UnplayableKind,
    pub expected: Option<ExpectedTiming>,
    pub source: Option<u16>,
    pub detail: Option<String>,
}

impl UnplayableDiag {
    fn plain(reason: UnplayableKind) -> Self {
        Self {
            reason,
            expected: None,
            source: None,
            detail: None,
        }
    }

    fn rank(&self) -> u8 {
        match self.reason {
            UnplayableKind::WrongWindow => 1,
            UnplayableKind::NoMasterPhaseAction | UnplayableKind::MandatoryActionDue => 2,
            UnplayableKind::OutOfTurnLimit => 3,
            UnplayableKind::NoActor => 4,
            UnplayableKind::UniqueInPlay
            | UnplayableKind::AlreadyPlayedGame
            | UnplayableKind::AlreadyPlayedTurn
            | UnplayableKind::LimitedBleedUsed => 5,
            UnplayableKind::Barred => 6,
            UnplayableKind::MissingDiscipline => 7,
            UnplayableKind::MissingRequirement => 8,
            UnplayableKind::InsufficientPool
            | UnplayableKind::InsufficientBlood
            | UnplayableKind::InsufficientConvictions => 9,
            UnplayableKind::WrongCombatRange | UnplayableKind::NoPreventableDamage => 10,
            UnplayableKind::NotNeeded => 11,
            UnplayableKind::NoTarget => 12,
            UnplayableKind::ConditionNotMet => 13,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum StatTermKind {
    Base,
    Card,
    Modifier,
    Reduction,
    Cap,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct StatTerm {
    pub n: i32,
    pub kind: StatTermKind,
    /// Index into `LIBRARY` (`crypt == false`) or `CRYPT` (`crypt == true`).
    pub card: Option<u16>,
    pub crypt: bool,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum ActiveScope {
    Table,
    Seat,
    Minion,
    Action,
    Combat,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum ActiveEffectTag {
    TurnsReversed,
    CardBarred,
    ClanBlockBan,
    BlockerClanBan,
    BlindSpot,
    NoModifiers,
    NoMoreModifiers,
    NoDisciplineCards,
    ModifierBar,
    Unblockable,
    BlockRestriction,
    EquipmentBarred,
    RetainersSilenced,
    NoStrikeCards,
    NoFortitudePrevention,
    ForcedBleed,
    LastingEffect,
    TimedModifier,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ActiveEffect {
    pub kind: ActiveEffectTag,
    pub scope: ActiveScope,
    pub card: Option<u16>,
    pub crypt: bool,
    pub seat: Option<SeatId>,
    pub minion: Option<MinionId>,
    pub n: Option<i32>,
    pub detail: Option<String>,
}

fn minion_card_face(st: &crate::state::GameState, m: MinionId) -> Option<(u16, bool)> {
    match st.minions[m.index()].kind {
        MinionKind::Vampire(card) | MinionKind::Imbued(card) | MinionKind::CryptAlly(card) => {
            Some((card, true))
        }
        MinionKind::Ally { card, .. }
        | MinionKind::Created { card, .. }
        | MinionKind::GreatBeast { card, .. }
        | MinionKind::Fury { card, .. } => Some((card, false)),
        MinionKind::Token { .. } | MinionKind::Represented { .. } => None,
    }
}

fn push_term(out: &mut Vec<StatTerm>, term: StatTerm) {
    if term.n == 0 && term.kind != StatTermKind::Base {
        return;
    }
    if term.kind == StatTermKind::Card {
        if let Some(existing) = out
            .iter_mut()
            .find(|t| t.kind == term.kind && t.card == term.card && t.crypt == term.crypt)
        {
            existing.n += term.n;
            return;
        }
    }
    out.push(term);
}

fn close_breakdown(mut terms: Vec<StatTerm>, target: i32) -> Vec<StatTerm> {
    terms.retain(|t| t.n != 0 || t.kind == StatTermKind::Base);
    let sum: i32 = terms.iter().map(|t| t.n).sum();
    let delta = target - sum;
    if delta > 0 {
        terms.push(StatTerm {
            n: delta,
            kind: StatTermKind::Modifier,
            card: None,
            crypt: false,
        });
    } else if delta < 0 {
        terms.push(StatTerm {
            n: delta,
            kind: StatTermKind::Reduction,
            card: None,
            crypt: false,
        });
    }
    terms
}

fn expected_timing(card: u16, def: &cards::CardDef) -> Option<ExpectedTiming> {
    let windows: Vec<Window> = def
        .modes
        .iter()
        .flat_map(|m| m.windows.iter().copied())
        .collect();
    if windows.is_empty() {
        return None;
    }
    let has = |w: Window| windows.contains(&w);
    if has(Window::MasterPhase) {
        return Some(ExpectedTiming::MasterPhase);
    }
    if has(Window::ActionDeclare)
        || has(Window::ActionDeclarePolitical)
        || has(Window::ActionDeclareEquip)
        || has(Window::ActionDeclareRecruit)
        || has(Window::ActionDeclareEmploy)
        || has(Window::ActionDeclarePower)
    {
        return Some(ExpectedTiming::MinionPhase);
    }
    if has(Window::ActionAfterResolution) || has(Window::ActionQueuedCombat) {
        return Some(ExpectedTiming::AfterResolution);
    }
    if has(Window::ActionAsAnnounced) || has(Window::ReactionAsAnnounced) {
        return Some(ExpectedTiming::ActionAnnounced);
    }
    if has(Window::ActionBlocksDeclined) || has(Window::ActionWouldBeSuccessful) {
        return Some(ExpectedTiming::BlocksDeclined);
    }
    if has(Window::ActionBlockAttempt)
        || has(Window::ActionStealthIntercept)
        || has(Window::ReactionUnlock)
        || has(Window::ReactionUnlockAttempt)
        || has(Window::Wake)
    {
        return Some(ExpectedTiming::BlockWindow);
    }
    if windows.iter().any(|w| w.is_combat()) {
        return Some(ExpectedTiming::Combat);
    }
    if has(Window::Referendum) {
        return Some(ExpectedTiming::Referendum);
    }
    if has(Window::CardAsPlayed) {
        return Some(ExpectedTiming::AsPlayed);
    }
    if has(Window::UnlockPhaseAny) || has(Window::UnlockPhaseOwn) || has(Window::UnlockConviction) {
        return Some(ExpectedTiming::UnlockPhase);
    }
    if has(Window::DiscardPhase) || has(Window::DiscardPhaseAction) {
        return Some(ExpectedTiming::DiscardPhase);
    }
    let types = LIBRARY[card as usize].types;
    if types.contains(&CardType::Reaction) {
        return Some(ExpectedTiming::Reaction);
    }
    if types.contains(&CardType::Combat) {
        return Some(ExpectedTiming::Combat);
    }
    None
}

impl Engine {
    /// Definition windows currently accepting hand plays for `req`.
    fn open_play_windows(&self, req: &DecisionRequest) -> Vec<Window> {
        let mut out = Vec::new();
        match req.window {
            WindowLabel::UnlockAbilities => {
                out.push(Window::UnlockPhaseAny);
                if req.seat == self.state.active {
                    out.extend([Window::UnlockPhaseOwn, Window::UnlockConviction]);
                }
                out.push(Window::AnyImpulse);
            }
            WindowLabel::MasterPhase => {
                if self.state.mpa_left(req.seat) > 0 {
                    out.push(Window::MasterPhase);
                }
                out.push(Window::AnyImpulse);
            }
            WindowLabel::MinionPhase => {
                out.extend([
                    Window::ActionDeclare,
                    Window::ActionDeclarePolitical,
                    Window::ActionDeclareEquip,
                    Window::ActionDeclareRecruit,
                    Window::ActionDeclareEmploy,
                    Window::ActionDeclarePower,
                    Window::AnyImpulse,
                ]);
            }
            WindowLabel::InfluenceTransfers => {
                out.push(Window::AnyImpulse);
            }
            WindowLabel::DiscardPhase => {
                out.extend([
                    Window::DiscardPhase,
                    Window::DiscardPhaseAction,
                    Window::AnyImpulse,
                ]);
            }
            WindowLabel::PhaseImpulse => {
                out.push(Window::AnyImpulse);
            }
            WindowLabel::CardAsPlayed => {
                out.extend([Window::CardAsPlayed, Window::Wake, Window::AnyImpulse]);
            }
            WindowLabel::ActionAsAnnounced => {
                out.extend([
                    Window::ActionAsAnnounced,
                    Window::ReactionAsAnnounced,
                    Window::ActionDuring,
                    Window::ReactionDuringAction,
                    Window::AnyImpulse,
                ]);
            }
            WindowLabel::ActionBlock => {
                out.extend([
                    Window::ActionStealthIntercept,
                    Window::ActionBlockAttempt,
                    Window::ActionDuring,
                    Window::ReactionDuringAction,
                    Window::ReactionUnlock,
                    Window::ReactionUnlockAttempt,
                    Window::Wake,
                    Window::AnyImpulse,
                ]);
            }
            WindowLabel::ActionBlocksDeclined => {
                out.extend([
                    Window::ActionBlocksDeclined,
                    Window::ActionDuring,
                    Window::ReactionDuringAction,
                    Window::ReactionUnlock,
                    Window::Wake,
                    Window::AnyImpulse,
                ]);
            }
            WindowLabel::ActionWouldBeSuccessful => {
                out.extend([
                    Window::ActionWouldBeSuccessful,
                    Window::ActionDuring,
                    Window::ReactionDuringAction,
                    Window::AnyImpulse,
                ]);
            }
            WindowLabel::ActionBlocked => {
                out.extend([
                    Window::ActionBlocked,
                    Window::ActionDuring,
                    Window::ReactionDuringAction,
                    Window::AnyImpulse,
                ]);
            }
            WindowLabel::ActionAfterCombat => {
                out.extend([
                    Window::ActionQueuedCombat,
                    Window::ActionDuring,
                    Window::ReactionDuringAction,
                    Window::AnyImpulse,
                ]);
            }
            WindowLabel::ActionAfterResolution => {
                out.extend([
                    Window::ActionAfterResolution,
                    Window::Wake,
                    Window::AnyImpulse,
                ]);
            }
            WindowLabel::BloodHuntPolling => {
                out.push(Window::Referendum);
            }
            WindowLabel::ReferendumPolling => {
                out.push(Window::Referendum);
                if self.referendum().is_some_and(|r| req.seat != r.caller) {
                    out.push(Window::Wake);
                }
                out.push(Window::AnyImpulse);
            }
            WindowLabel::CombatBeforeRange
            | WindowLabel::CombatDetermineRange
            | WindowLabel::CombatBeforeStrikes
            | WindowLabel::CombatStrike
            | WindowLabel::CombatBeforeResolution
            | WindowLabel::CombatPrevention
            | WindowLabel::CombatPreventionAllocation
            | WindowLabel::CombatAdditionalStrikes
            | WindowLabel::CombatPress
            | WindowLabel::CombatEndOfRound => {
                if let Some(c) = self.combat() {
                    out.extend(c.windows());
                }
                out.push(Window::AnyImpulse);
            }
            _ => {}
        }
        out
    }

    /// Public/viewer-known reason why `card` in `req.seat`'s hand is not
    /// currently playable in `req`.
    pub fn explain_unplayable_card(&self, req: &DecisionRequest, card: u16) -> UnplayableDiag {
        let seat = req.seat;
        let st = &self.state;
        let Some(def) = cards::lookup(card) else {
            return UnplayableDiag::plain(UnplayableKind::ConditionNotMet);
        };
        let open = self.open_play_windows(req);

        if req.window == WindowLabel::MasterPhase
            && st.mpa_left(seat) == 0
            && def
                .modes
                .iter()
                .any(|m| m.windows.contains(&Window::MasterPhase))
        {
            return UnplayableDiag::plain(UnplayableKind::NoMasterPhaseAction);
        }

        if req.window == WindowLabel::MinionPhase
            && !self.dues(req).is_empty()
            && def.modes.iter().any(|m| {
                m.windows.iter().any(|w| {
                    matches!(
                        w,
                        Window::ActionDeclare
                            | Window::ActionDeclarePolitical
                            | Window::ActionDeclareEquip
                            | Window::ActionDeclareRecruit
                            | Window::ActionDeclareEmploy
                            | Window::ActionDeclarePower
                    )
                })
            })
        {
            return UnplayableDiag::plain(UnplayableKind::MandatoryActionDue);
        }

        if req.window == WindowLabel::BloodHuntPolling
            && !LIBRARY[card as usize].types.contains(&CardType::Master)
        {
            return UnplayableDiag {
                reason: UnplayableKind::WrongWindow,
                expected: expected_timing(card, def),
                source: None,
                detail: None,
            };
        }

        let matching: Vec<(usize, &cards::ModeDef)> = def
            .modes
            .iter()
            .enumerate()
            .filter(|(_, m)| m.windows.iter().any(|w| open.contains(w)))
            .collect();

        if matching.is_empty() {
            return UnplayableDiag {
                reason: UnplayableKind::WrongWindow,
                expected: expected_timing(card, def),
                source: None,
                detail: None,
            };
        }

        if def.out_of_turn && st.seats[seat.index()].out_of_turn.is_some() {
            return UnplayableDiag::plain(UnplayableKind::OutOfTurnLimit);
        }

        let mut best: Option<UnplayableDiag> = None;
        for (mi, mode) in matching {
            let diag = self.diagnose_mode(seat, card, mi, mode);
            if best.as_ref().is_none_or(|b| diag.rank() > b.rank()) {
                best = Some(diag);
            }
        }
        best.unwrap_or_else(|| UnplayableDiag::plain(UnplayableKind::ConditionNotMet))
    }

    fn diagnose_mode(
        &self,
        seat: SeatId,
        card: u16,
        mi: usize,
        mode: &cards::ModeDef,
    ) -> UnplayableDiag {
        let st = &self.state;
        let lib = &LIBRARY[card as usize];
        let tags = lib.modes[cards::library_mode(card, mi)].tags;
        let action = self.action();
        let combat = self.combat();

        let enters_no_play = mode.windows.iter().all(|w| w.is_combat())
            || cards::lookup(card).is_some_and(|d| d.out_of_turn)
                && !mode.windows.contains(&Window::MasterPhase)
                && !mode.effects.iter().any(|e| {
                    matches!(
                        e,
                        Effect::PutInPlay | Effect::PutOnTarget | Effect::PutOnActor
                    )
                });
        if st.controls_unique_copy(seat, card) && !enters_no_play {
            return UnplayableDiag::plain(UnplayableKind::UniqueInPlay);
        }

        if (mode.requires.contains(&Requirement::NotPlayedThisGame)
            || mode
                .requires
                .contains(&Requirement::NoMoreOnceReferendumFails)
            || lib.types.contains(&CardType::Event))
            && st.once_played.contains(&card)
            || mode
                .requires
                .contains(&Requirement::NotPlayedThisGameBySeat)
                && st.once_played_by.contains(&(seat, card))
        {
            return UnplayableDiag::plain(UnplayableKind::AlreadyPlayedGame);
        }

        if mode.requires.contains(&Requirement::NotPlayedThisTurn) && st.turn_played.contains(&card)
        {
            return UnplayableDiag::plain(UnplayableKind::AlreadyPlayedTurn);
        }

        if action.is_some_and(|a| a.limited_used(st))
            && mode.effects.iter().any(|e| {
                matches!(
                    e,
                    Effect::BleedMod { limited: true, .. }
                        | Effect::BleedModX { limited: true }
                        | Effect::BleedPerPick
                        | Effect::BleedPerTargetAshTens
                        | Effect::BleedPerEnslavingReady
                )
            })
        {
            return UnplayableDiag::plain(UnplayableKind::LimitedBleedUsed);
        }

        if st.barred_this_turn.contains(&card)
            || lib.labels.contains(&Label::Gehenna) && st.gehenna_barred()
            || lib.labels.contains(&Label::Boon) && st.boons_barred()
        {
            return UnplayableDiag::plain(UnplayableKind::Barred);
        }

        if let Some(a) = action {
            let modifier = lib.types.contains(&CardType::ActionModifier)
                && mode.actor == cards::Actor::ActingMinion;
            if modifier && (a.no_modifiers || (a.no_more_modifiers && a.seat == seat)) {
                return UnplayableDiag::plain(UnplayableKind::Barred);
            }
            if a.no_discipline_cards
                && a.seat == seat
                && lib
                    .modes
                    .iter()
                    .any(|lm| lm.tags.iter().any(|t| cards::is_discipline(t)))
            {
                return UnplayableDiag::plain(UnplayableKind::Barred);
            }
        }

        let actors = self.actor_candidates(seat, mode);
        if actors.is_empty() {
            return UnplayableDiag::plain(UnplayableKind::NoActor);
        }

        let disc_actors: Vec<Option<MinionId>> = actors
            .iter()
            .copied()
            .filter(|a| a.is_none_or(|m| cards::has_disciplines(st, m, card, mi)))
            .collect();
        if disc_actors.is_empty() {
            let disc_tag = tags
                .iter()
                .copied()
                .filter(|t| cards::is_discipline(t))
                .collect::<Vec<_>>()
                .join("/");
            return UnplayableDiag {
                reason: UnplayableKind::MissingDiscipline,
                expected: None,
                source: None,
                detail: (!disc_tag.is_empty()).then_some(disc_tag),
            };
        }

        let trait_actors: Vec<Option<MinionId>> = disc_actors
            .iter()
            .copied()
            .filter(|&a| self.meets_clan_and_path(seat, card, a))
            .collect();
        if trait_actors.is_empty() {
            return UnplayableDiag::plain(UnplayableKind::MissingRequirement);
        }

        let mut any_not_limit = false;
        let mut any_not_barred = false;
        let mut any_enough_pool = false;
        let mut any_enough_blood = false;
        let mut any_enough_conv = false;
        let mut bar_source: Option<u16> = None;
        let mut eligible_actors: Vec<Option<MinionId>> = Vec::new();

        for &actor in &trait_actors {
            let mut actor_ok = true;
            if let Some(m) = actor {
                let nra = mode
                    .effects
                    .iter()
                    .any(|e| matches!(e, Effect::DeclareAction(_)))
                    && st.performed_this_turn(m, card) > st.repeats_of(m, card);
                let name = lib.name;
                let hit = |v: &[(MinionId, &str)]| v.iter().any(|&(a, n)| a == m && n == name);
                let lim = match mode.limit {
                    Some(Limit::PerTurn) => st.turn_plays.contains(&(m, card)),
                    Some(Limit::PerAction) => action.is_some_and(|a| hit(&a.played)),
                    Some(Limit::OnePerAction) => {
                        action.is_some_and(|a| a.played.iter().any(|&(_, n)| n == name))
                    }
                    Some(Limit::PerCombat) => combat.is_some_and(|c| hit(&c.played_combat)),
                    Some(Limit::OnePerCombat) => {
                        combat.is_some_and(|c| c.played_combat.iter().any(|&(_, n)| n == name))
                    }
                    Some(Limit::PerRound) => combat.is_some_and(|c| hit(&c.played_round)),
                    Some(Limit::PerExchange) => combat.is_some_and(|c| hit(&c.played_exchange)),
                    _ => false,
                };
                if !nra && !lim {
                    any_not_limit = true;
                } else {
                    actor_ok = false;
                }
                let bleed_bar = mode
                    .effects
                    .contains(&Effect::DeclareAction(ActionKind::Bleed))
                    && !st.may_bleed_now(m);
                let pol_bar = mode
                    .effects
                    .contains(&Effect::DeclareAction(ActionKind::Political))
                    && (st.minions[m.index()].political_this_turn
                        || st.seats[seat.index()]
                            .forbidden_political
                            .contains(&ActionId::Card(card)));
                let play_bar = st.bars_playing(m, card)
                    || st.bears(m, Modifier::BearerPlaysNoCards)
                    || (lib.types.contains(&CardType::Reaction)
                        && st.bears(m, Modifier::BearerNoReactions))
                    || st.barred_for_minion.contains(&(m, card))
                    || action.is_some_and(|a| a.barred_for_minion.contains(&(m, card)))
                    || action.is_none()
                        && combat.is_some_and(|c| c.barred_for_minion.contains(&(m, card)));
                if !bleed_bar && !pol_bar && !play_bar {
                    any_not_barred = true;
                } else {
                    actor_ok = false;
                    if bar_source.is_none() {
                        bar_source = st
                            .borne(m)
                            .find(|l| {
                                matches!(
                                    l.modifier,
                                    Modifier::BearerPlaysNoCards
                                        | Modifier::BearerNoReactions
                                        | Modifier::BearerCannotPlayDisciplines
                                )
                            })
                            .map(|l| st.cards[l.source.index()].card);
                    }
                }
            } else {
                any_not_limit = true;
                any_not_barred = true;
            }

            let ctx = PlayCtx::new(seat, card, mi as u8, actor, Target::None, 0);
            let (pool, blood) = self.play_cost(&ctx);
            let (pool, blood) = self.with_potential(&ctx, pool, blood, 0);
            if pool <= st.seats[seat.index()].pool.max(0) {
                any_enough_pool = true;
            } else {
                actor_ok = false;
            }
            if actor.is_none_or(|m| {
                let beyond = mode
                    .requires
                    .iter()
                    .find_map(|r| match r {
                        Requirement::ActorBloodAtLeast(n) => Some(*n),
                        _ => None,
                    })
                    .unwrap_or(0);
                blood + beyond <= st.minions[m.index()].blood
            }) {
                any_enough_blood = true;
            } else {
                actor_ok = false;
            }
            let conv = cards::conviction_cost(card, mi as u8, 0) as usize;
            if conv == 0
                || actor.is_some_and(|m| {
                    st.minions[m.index()].is_imbued() && st.convictions(m).len() >= conv
                })
            {
                any_enough_conv = true;
            } else {
                actor_ok = false;
            }
            if actor_ok {
                eligible_actors.push(actor);
            }
        }

        if !any_not_limit {
            return UnplayableDiag::plain(UnplayableKind::AlreadyPlayedTurn);
        }
        if !any_not_barred {
            return UnplayableDiag {
                reason: UnplayableKind::Barred,
                expected: None,
                source: bar_source,
                detail: None,
            };
        }
        if !any_enough_pool {
            return UnplayableDiag::plain(UnplayableKind::InsufficientPool);
        }
        if !any_enough_conv {
            return UnplayableDiag::plain(UnplayableKind::InsufficientConvictions);
        }
        if !any_enough_blood {
            return UnplayableDiag::plain(UnplayableKind::InsufficientBlood);
        }
        let check_actors = if eligible_actors.is_empty() {
            &trait_actors
        } else {
            &eligible_actors
        };

        if let Some(c) = combat {
            if mode.requires.contains(&Requirement::RangeClose) && c.combat_range() != Range::Close
                || mode.requires.contains(&Requirement::RangeLong)
                    && c.combat_range() != Range::Long
            {
                return UnplayableDiag::plain(UnplayableKind::WrongCombatRange);
            }
            if let CombatStep::Prevent(p) = c.step {
                if c.preventable(p) == 0 && mode.effects.iter().any(|e| e.prevents()) {
                    return UnplayableDiag::plain(UnplayableKind::NoPreventableDamage);
                }
            }
        }

        if (mode.requires.contains(&Requirement::StealthNeeded)
            || mode.requires.contains(&Requirement::InterceptNeeded))
            && !mode.waives_needed
        {
            let needed_ok = check_actors.iter().copied().any(|actor| {
                let req = if mode.requires.contains(&Requirement::StealthNeeded) {
                    Requirement::StealthNeeded
                } else {
                    Requirement::InterceptNeeded
                };
                cards::holds(
                    req,
                    st,
                    seat,
                    actor,
                    None,
                    action,
                    combat,
                    self.referendum(),
                    false,
                )
            });
            if !needed_ok {
                return UnplayableDiag::plain(UnplayableKind::NotNeeded);
            }
        }

        let has_trait_req = mode.requires.iter().any(|r| {
            matches!(
                r,
                Requirement::ActorSectIn(_)
                    | Requirement::ActorTitleIn(_)
                    | Requirement::ActorTitleNotIn(_)
                    | Requirement::ActorVampire
                    | Requirement::ActorClan(_)
                    | Requirement::ActorNotClan(_)
                    | Requirement::ActorBlackHand
                    | Requirement::ActorNotBlackHand
                    | Requirement::ActorInfernal
            )
        });
        if has_trait_req
            && !check_actors.iter().copied().any(|actor| {
                self.mode_requires_hold(
                    seat,
                    card,
                    None,
                    mi,
                    mode,
                    actor,
                    None,
                    action,
                    combat,
                    self.referendum(),
                    None,
                    mode.waives_needed,
                )
            })
        {
            return UnplayableDiag::plain(UnplayableKind::MissingRequirement);
        }

        if mode.target.is_some()
            && check_actors.iter().copied().any(|actor| {
                self.mode_requires_hold(
                    seat,
                    card,
                    None,
                    mi,
                    mode,
                    actor,
                    None,
                    action,
                    combat,
                    self.referendum(),
                    None,
                    mode.waives_needed,
                )
            })
        {
            return UnplayableDiag::plain(UnplayableKind::NoTarget);
        }

        UnplayableDiag::plain(UnplayableKind::ConditionNotMet)
    }

    /// Source-attributed breakdown of live bleed amount; sums exactly to
    /// `ActionCtx::bleed_amount`.
    pub fn bleed_breakdown(&self) -> Vec<StatTerm> {
        let Some(a) = self.action() else {
            return Vec::new();
        };
        if a.kind != ActionKind::Bleed {
            return Vec::new();
        }
        let st = &self.state;
        let total = i32::from(a.bleed_amount(st));
        let mut terms = Vec::new();

        push_term(
            &mut terms,
            StatTerm {
                n: i32::from(st.base_bleed(a.acting)),
                kind: StatTermKind::Base,
                card: None,
                crypt: false,
            },
        );

        let printed = st.printed_mod(a.acting, Stat::Bleed, a.printed_ctx(st, None));
        if printed != 0 {
            let face = minion_card_face(st, a.acting);
            push_term(
                &mut terms,
                StatTerm {
                    n: printed,
                    kind: if face.is_some() {
                        StatTermKind::Card
                    } else {
                        StatTermKind::Modifier
                    },
                    card: face.map(|(c, _)| c),
                    crypt: face.is_some_and(|(_, cr)| cr),
                },
            );
        }

        let active_card = if a.lobby.is_some() && !a.named_played {
            a.lobby
        } else {
            a.card
        };
        if let Some(p) = active_card {
            let card_bleed: i32 = cards::lookup(p.card).map_or(0, |d| {
                d.modes[p.mode as usize]
                    .effects
                    .iter()
                    .map(|e| match e {
                        Effect::BleedMod { n, .. } => i32::from(*n),
                        Effect::BleedModX { .. } => i32::from(p.x),
                        Effect::If {
                            requires,
                            then: Effect::BleedMod { n, .. },
                            ..
                        } if a.condition_holds(st, a.seat, a.acting, requires) => i32::from(*n),
                        _ => 0,
                    })
                    .sum()
            });
            if card_bleed != 0 {
                push_term(
                    &mut terms,
                    StatTerm {
                        n: card_bleed,
                        kind: StatTermKind::Card,
                        card: Some(p.card),
                        crypt: false,
                    },
                );
            }
        }

        if let (Some(src), Some(ab), Some(t)) = (a.source, a.ability, a.bleed_target) {
            let granted: i32 = src
                .mode(st, ab)
                .effects
                .iter()
                .map(|e| match e {
                    Effect::BleedIfTargetHasNoReadyUnlocked(n)
                        if st.ready_unlocked(t).is_empty() =>
                    {
                        i32::from(*n)
                    }
                    Effect::BleedMod { n, .. } => i32::from(*n),
                    _ => 0,
                })
                .sum();
            if granted != 0 {
                let (card, crypt) = match src {
                    AbilitySource::Card(c) => (Some(st.cards[c.index()].card), false),
                    AbilitySource::Vampire(m) => {
                        let face = minion_card_face(st, m);
                        (face.map(|(c, _)| c), face.is_some_and(|(_, cr)| cr))
                    }
                };
                push_term(
                    &mut terms,
                    StatTerm {
                        n: granted,
                        kind: if card.is_some() {
                            StatTermKind::Card
                        } else {
                            StatTermKind::Modifier
                        },
                        card,
                        crypt,
                    },
                );
            }
        }

        let alone = match (a.source, a.ability) {
            (Some(src), Some(ab)) => src
                .mode(st, ab)
                .effects
                .contains(&Effect::NoOtherEquipmentBleed),
            _ => false,
        };
        for (card, n) in st.bearer_mods(a.acting, Stat::Bleed, a.kind, false) {
            if alone && n > 0 && LIBRARY[card as usize].types.contains(&CardType::Equipment) {
                continue;
            }
            push_term(
                &mut terms,
                StatTerm {
                    n,
                    kind: StatTermKind::Card,
                    card: Some(card),
                    crypt: false,
                },
            );
        }

        for &(_, card, _, mi) in &a.resolved_modifiers {
            let mod_n: i32 = cards::lookup(card).map_or(0, |d| {
                d.modes[mi as usize]
                    .effects
                    .iter()
                    .map(|e| match e {
                        Effect::BleedMod { n, .. } => i32::from(*n),
                        _ => 0,
                    })
                    .sum()
            });
            if mod_n != 0 {
                push_term(
                    &mut terms,
                    StatTerm {
                        n: mod_n,
                        kind: StatTermKind::Card,
                        card: Some(card),
                        crypt: false,
                    },
                );
            }
        }

        close_breakdown(terms, total)
    }

    /// Source-attributed breakdown of live action stealth; sums exactly to
    /// `ActionCtx::stealth`.
    pub fn stealth_breakdown(&self) -> Vec<StatTerm> {
        let Some(a) = self.action() else {
            return Vec::new();
        };
        let st = &self.state;
        let total = a.stealth(st);
        let mut terms = Vec::new();

        if a.base_stealth > 0 {
            let active_card = if a.lobby.is_some() && !a.named_played {
                a.lobby
            } else {
                a.card
            };
            let (kind, card, crypt) = match (active_card, a.source) {
                (Some(p), _) => (StatTermKind::Card, Some(p.card), false),
                (None, Some(AbilitySource::Card(c))) => {
                    (StatTermKind::Card, Some(st.cards[c.index()].card), false)
                }
                (None, Some(AbilitySource::Vampire(m))) => match minion_card_face(st, m) {
                    Some((c, cr)) => (StatTermKind::Card, Some(c), cr),
                    None => (StatTermKind::Base, None, false),
                },
                _ => (StatTermKind::Base, None, false),
            };
            push_term(
                &mut terms,
                StatTerm {
                    n: i32::from(a.base_stealth),
                    kind,
                    card,
                    crypt,
                },
            );
        } else {
            push_term(
                &mut terms,
                StatTerm {
                    n: 0,
                    kind: StatTermKind::Base,
                    card: None,
                    crypt: false,
                },
            );
        }

        let printed = st.printed_mod(a.acting, Stat::Stealth, a.printed_ctx(st, None));
        if printed != 0 {
            let face = minion_card_face(st, a.acting);
            push_term(
                &mut terms,
                StatTerm {
                    n: printed,
                    kind: if face.is_some() {
                        StatTermKind::Card
                    } else {
                        StatTermKind::Modifier
                    },
                    card: face.map(|(c, _)| c),
                    crypt: face.is_some_and(|(_, cr)| cr),
                },
            );
        }

        for (card, n) in st.bearer_mods(a.acting, Stat::Stealth, a.bearer_kind(), a.card_hunt) {
            push_term(
                &mut terms,
                StatTerm {
                    n,
                    kind: StatTermKind::Card,
                    card: Some(card),
                    crypt: false,
                },
            );
        }

        for &(_, card, _, mi) in &a.resolved_modifiers {
            let mod_n: i32 = cards::lookup(card).map_or(0, |d| {
                d.modes[mi as usize]
                    .effects
                    .iter()
                    .map(|e| match e {
                        Effect::AddStealth(n) => i32::from(*n),
                        _ => 0,
                    })
                    .sum()
            });
            if mod_n != 0 {
                push_term(
                    &mut terms,
                    StatTerm {
                        n: mod_n,
                        kind: StatTermKind::Card,
                        card: Some(card),
                        crypt: false,
                    },
                );
            }
        }

        close_breakdown(terms, total)
    }

    /// Source-attributed breakdown of live intercept for `blocker`; sums
    /// exactly to `ActionCtx::intercept_of`.
    pub fn intercept_breakdown(&self, blocker: MinionId) -> Vec<StatTerm> {
        let Some(a) = self.action() else {
            return Vec::new();
        };
        let st = &self.state;
        let total = a.intercept_of(st, blocker);
        let mut terms = Vec::new();

        push_term(
            &mut terms,
            StatTerm {
                n: 0,
                kind: StatTermKind::Base,
                card: None,
                crypt: false,
            },
        );

        let printed = st.printed_mod(blocker, Stat::Intercept, a.printed_ctx(st, Some(blocker)));
        if printed != 0 {
            let face = minion_card_face(st, blocker);
            push_term(
                &mut terms,
                StatTerm {
                    n: printed,
                    kind: if face.is_some() {
                        StatTermKind::Card
                    } else {
                        StatTermKind::Modifier
                    },
                    card: face.map(|(c, _)| c),
                    crypt: face.is_some_and(|(_, cr)| cr),
                },
            );
        }

        for (card, n) in st.bearer_mods(blocker, Stat::Intercept, a.kind, false) {
            if a.no_gear_intercept && cards::equipment_or_conviction(card) {
                continue;
            }
            push_term(
                &mut terms,
                StatTerm {
                    n,
                    kind: StatTermKind::Card,
                    card: Some(card),
                    crypt: false,
                },
            );
        }

        let by = st.minions[a.acting.index()].owner;
        for l in st.layers.iter().filter(|l| st.layer_active(l)) {
            let delta = match l.modifier {
                Modifier::InterceptMod { younger_than, n }
                    if st.ally_or_younger(blocker, younger_than, by) =>
                {
                    i32::from(n)
                }
                Modifier::InterceptModYoungerThan { than, n }
                    if st.ally_or_younger(blocker, st.capacity_by(than, by).unwrap_or(0), by) =>
                {
                    i32::from(n)
                }
                Modifier::InterceptModWithout { without, n }
                    if !without.iter().any(|d| st.has_discipline(blocker, d)) =>
                {
                    i32::from(n)
                }
                Modifier::InterceptModFor {
                    disciplines,
                    subtypes,
                    n,
                } if (st.minions[blocker.index()].is_vampire()
                    && disciplines.iter().any(|d| st.has_discipline(blocker, d)))
                    || st.ally_of(blocker, subtypes) =>
                {
                    i32::from(n)
                }
                Modifier::CorruptedInterceptMod(n)
                    if !st.minions[blocker.index()].corruption.is_empty() =>
                {
                    i32::from(n)
                }
                Modifier::MonsterInterceptMod(n) if st.is_monster(blocker) => i32::from(n),
                Modifier::InterceptModVampiresBelow { capacity, n }
                    if st.minions[blocker.index()].is_vampire()
                        && st.capacity_by(blocker, by).is_some_and(|c| c < capacity) =>
                {
                    i32::from(n)
                }
                _ => 0,
            };
            if delta != 0 {
                let card = st.cards.get(l.source.index()).map(|c| c.card);
                push_term(
                    &mut terms,
                    StatTerm {
                        n: delta,
                        kind: if card.is_some() {
                            StatTermKind::Card
                        } else {
                            StatTermKind::Modifier
                        },
                        card,
                        crypt: false,
                    },
                );
            }
        }

        let uncapped_own = a.uncapped_own_intercept(st, blocker);
        let joint = total - a.own_intercept(st, blocker);
        let cap = st.printed_mod(
            blocker,
            Stat::InterceptCap,
            a.printed_ctx(st, Some(a.acting)),
        );
        if cap > 0 && uncapped_own > cap {
            let mut terms = close_breakdown(terms, uncapped_own + joint);
            terms.push(StatTerm {
                n: cap - uncapped_own,
                kind: StatTermKind::Cap,
                card: None,
                crypt: false,
            });
            return terms;
        }

        close_breakdown(terms, total)
    }

    /// Source-attributed breakdown of a combat damage strike; sums exactly to
    /// `CombatCtx::strike_told`.
    pub fn strike_breakdown(&self, side_idx: usize, k: cards::StrikeKind) -> Vec<StatTerm> {
        let Some(c) = self.combat() else {
            return Vec::new();
        };
        let st = &self.state;
        let Some(hit) = c.strike_told(st, self.action(), side_idx, k) else {
            return Vec::new();
        };
        let total = i32::from(hit.n);
        let s = c.combatant_side(side_idx);
        let mut terms = Vec::new();

        match k {
            cards::StrikeKind::Hand { .. }
            | cards::StrikeKind::Melee { .. }
            | cards::StrikeKind::RangedStrength { .. } => {
                let base_str = i32::from(s.strength(st.base_strength(s.minion)));
                push_term(
                    &mut terms,
                    StatTerm {
                        n: base_str,
                        kind: StatTermKind::Base,
                        card: None,
                        crypt: false,
                    },
                );
                let printed = st.printed_mod(
                    s.minion,
                    Stat::Strength,
                    PrintedCtx {
                        opponent: Some(c.combatant_side(1 - side_idx).minion),
                        round: c.round,
                        ..Default::default()
                    },
                );
                if printed != 0 {
                    let face = minion_card_face(st, s.minion);
                    push_term(
                        &mut terms,
                        StatTerm {
                            n: printed,
                            kind: if face.is_some() {
                                StatTermKind::Card
                            } else {
                                StatTermKind::Modifier
                            },
                            card: face.map(|(c, _)| c),
                            crypt: face.is_some_and(|(_, cr)| cr),
                        },
                    );
                }
                if let Some(a) = self.action() {
                    for (card, n) in st.bearer_mods(s.minion, Stat::Strength, a.kind, a.card_hunt) {
                        push_term(
                            &mut terms,
                            StatTerm {
                                n,
                                kind: StatTermKind::Card,
                                card: Some(card),
                                crypt: false,
                            },
                        );
                    }
                }
                let bonus = match k {
                    cards::StrikeKind::Hand { bonus }
                    | cards::StrikeKind::Melee { bonus, .. }
                    | cards::StrikeKind::RangedStrength { bonus } => i32::from(bonus),
                    _ => 0,
                };
                if bonus != 0 {
                    let src_card = s
                        .strike_source
                        .map(|w| st.cards[w.index()].card)
                        .or_else(|| s.strike_play.map(|(card, _)| card));
                    push_term(
                        &mut terms,
                        StatTerm {
                            n: bonus,
                            kind: if src_card.is_some() {
                                StatTermKind::Card
                            } else {
                                StatTermKind::Modifier
                            },
                            card: src_card,
                            crypt: false,
                        },
                    );
                }
            }
            cards::StrikeKind::Damage { n, .. } | cards::StrikeKind::Area { n, .. } => {
                let src_card = s
                    .strike_source
                    .map(|w| st.cards[w.index()].card)
                    .or_else(|| s.strike_play.map(|(card, _)| card));
                push_term(
                    &mut terms,
                    StatTerm {
                        n: i32::from(n),
                        kind: if src_card.is_some() {
                            StatTermKind::Card
                        } else {
                            StatTermKind::Base
                        },
                        card: src_card,
                        crypt: false,
                    },
                );
            }
            _ => return Vec::new(),
        }

        close_breakdown(terms, total)
    }

    /// Public active effects, lasting ash-heap effects, timed modifiers, and
    /// turn/action/combat restrictions currently affecting the table.
    pub fn active_effects(&self) -> Vec<ActiveEffect> {
        let st = &self.state;
        let mut out = Vec::new();

        if st.turn_reversed.0 > 0 {
            out.push(ActiveEffect {
                kind: ActiveEffectTag::TurnsReversed,
                scope: ActiveScope::Table,
                card: None,
                crypt: false,
                seat: None,
                minion: None,
                n: None,
                detail: None,
            });
        }

        for &card in &st.barred_this_turn {
            out.push(ActiveEffect {
                kind: ActiveEffectTag::CardBarred,
                scope: ActiveScope::Table,
                card: Some(card),
                crypt: false,
                seat: None,
                minion: None,
                n: None,
                detail: None,
            });
        }

        for &(m, clan) in &st.clan_block_bans.0 {
            if st.minions[m.index()].present() {
                out.push(ActiveEffect {
                    kind: ActiveEffectTag::ClanBlockBan,
                    scope: ActiveScope::Minion,
                    card: None,
                    crypt: false,
                    seat: None,
                    minion: Some(m),
                    n: None,
                    detail: Some(clan.to_string()),
                });
            }
        }

        for &(m, clan) in &st.blocker_clan_bans.0 {
            if st.minions[m.index()].present() {
                out.push(ActiveEffect {
                    kind: ActiveEffectTag::BlockerClanBan,
                    scope: ActiveScope::Minion,
                    card: None,
                    crypt: false,
                    seat: None,
                    minion: Some(m),
                    n: None,
                    detail: Some(clan.to_string()),
                });
            }
        }

        for &(acting, blind) in &st.blind_spots {
            if st.minions[acting.index()].present() && st.minions[blind.index()].present() {
                out.push(ActiveEffect {
                    kind: ActiveEffectTag::BlindSpot,
                    scope: ActiveScope::Minion,
                    card: None,
                    crypt: false,
                    seat: None,
                    minion: Some(blind),
                    n: None,
                    detail: None,
                });
            }
        }

        for &m in &st.equipment_barred {
            if st.minions[m.index()].present() {
                out.push(ActiveEffect {
                    kind: ActiveEffectTag::EquipmentBarred,
                    scope: ActiveScope::Combat,
                    card: None,
                    crypt: false,
                    seat: None,
                    minion: Some(m),
                    n: None,
                    detail: None,
                });
            }
        }

        for &m in &st.retainers_silenced.0 {
            if st.minions[m.index()].present() {
                out.push(ActiveEffect {
                    kind: ActiveEffectTag::RetainersSilenced,
                    scope: ActiveScope::Combat,
                    card: None,
                    crypt: false,
                    seat: None,
                    minion: Some(m),
                    n: None,
                    detail: None,
                });
            }
        }

        for &(m, _) in &st.forced_bleeds.0 {
            if st.minions[m.index()].present() {
                out.push(ActiveEffect {
                    kind: ActiveEffectTag::ForcedBleed,
                    scope: ActiveScope::Minion,
                    card: None,
                    crypt: false,
                    seat: None,
                    minion: Some(m),
                    n: None,
                    detail: None,
                });
            }
        }

        let mut seen_lasting: Vec<(u16, Option<MinionId>, Option<SeatId>)> = Vec::new();
        for c in st
            .cards
            .iter()
            .filter(|c| c.present() && c.host.is_none_or(|m| st.minions[m.index()].present()))
        {
            let lib = &LIBRARY[c.card as usize];
            let is_table_event =
                lib.types.contains(&CardType::Event) || lib.labels.contains(&Label::Gehenna);
            if c.effect_only || is_table_event {
                let seat = (!is_table_event && c.host.is_none()).then_some(c.controller);
                let key = (c.card, c.host, seat);
                if !seen_lasting.contains(&key) {
                    seen_lasting.push(key);
                    out.push(ActiveEffect {
                        kind: ActiveEffectTag::LastingEffect,
                        scope: if c.host.is_some() {
                            ActiveScope::Minion
                        } else if is_table_event {
                            ActiveScope::Table
                        } else {
                            ActiveScope::Seat
                        },
                        card: Some(c.card),
                        crypt: false,
                        seat,
                        minion: c.host,
                        n: (c.counters > 0).then_some(i32::from(c.counters)),
                        detail: None,
                    });
                }
            }
        }

        for (si, s) in st.seats.iter().enumerate() {
            if s.ousted {
                continue;
            }
            let seat = SeatId(si as u8);
            for (stat, tag) in [
                (TimedStat::HandSize, "hand_size"),
                (TimedStat::HuntStealth, "hunt_stealth"),
                (TimedStat::ExtraDraws, "extra_draws"),
                (TimedStat::MinionActionStealth, "minion_stealth"),
                (TimedStat::VampireActionStealth, "vampire_stealth"),
            ] {
                let n = s.timed.total(stat);
                if n != 0 {
                    out.push(ActiveEffect {
                        kind: ActiveEffectTag::TimedModifier,
                        scope: ActiveScope::Seat,
                        card: None,
                        crypt: false,
                        seat: Some(seat),
                        minion: None,
                        n: Some(n),
                        detail: Some(tag.into()),
                    });
                }
            }
            if s.no_transfers_next {
                out.push(ActiveEffect {
                    kind: ActiveEffectTag::TimedModifier,
                    scope: ActiveScope::Seat,
                    card: None,
                    crypt: false,
                    seat: Some(seat),
                    minion: None,
                    n: None,
                    detail: Some("no_transfers".into()),
                });
            }
        }

        for (mi, v) in st.minions.iter().enumerate() {
            if !v.present() {
                continue;
            }
            let m = MinionId(mi as u32);
            for &(lasting, _, _) in &v.timed {
                let (n, detail) = match lasting {
                    cards::Lasting::Stealth(n) if n != 0 => (Some(i32::from(n)), "stealth"),
                    cards::Lasting::Strength(n) if n != 0 => (Some(i32::from(n)), "strength"),
                    cards::Lasting::Bleed(n) if n != 0 => (Some(i32::from(n)), "bleed"),
                    cards::Lasting::Votes(n) if n != 0 => (Some(i32::from(n)), "votes"),
                    cards::Lasting::AggravatedHands => (None, "aggravated_hands"),
                    cards::Lasting::Superior(d) => (None, d),
                    _ => continue,
                };
                out.push(ActiveEffect {
                    kind: ActiveEffectTag::TimedModifier,
                    scope: ActiveScope::Minion,
                    card: None,
                    crypt: false,
                    seat: None,
                    minion: Some(m),
                    n,
                    detail: Some(detail.into()),
                });
            }
        }

        if let Some(a) = self.action() {
            if a.unblockable {
                out.push(ActiveEffect {
                    kind: ActiveEffectTag::Unblockable,
                    scope: ActiveScope::Action,
                    card: None,
                    crypt: false,
                    seat: None,
                    minion: None,
                    n: None,
                    detail: None,
                });
            }
            if a.no_modifiers {
                out.push(ActiveEffect {
                    kind: ActiveEffectTag::NoModifiers,
                    scope: ActiveScope::Action,
                    card: None,
                    crypt: false,
                    seat: None,
                    minion: None,
                    n: None,
                    detail: None,
                });
            } else if a.no_more_modifiers {
                out.push(ActiveEffect {
                    kind: ActiveEffectTag::NoMoreModifiers,
                    scope: ActiveScope::Action,
                    card: None,
                    crypt: false,
                    seat: None,
                    minion: None,
                    n: None,
                    detail: None,
                });
            }
            if a.no_discipline_cards {
                out.push(ActiveEffect {
                    kind: ActiveEffectTag::NoDisciplineCards,
                    scope: ActiveScope::Action,
                    card: None,
                    crypt: false,
                    seat: None,
                    minion: None,
                    n: None,
                    detail: None,
                });
            }
            for &bar in &a.modifier_bars {
                out.push(ActiveEffect {
                    kind: ActiveEffectTag::ModifierBar,
                    scope: ActiveScope::Action,
                    card: None,
                    crypt: false,
                    seat: None,
                    minion: None,
                    n: None,
                    detail: Some(bar.to_string()),
                });
            }
            for (cond, tag) in [
                (a.allies_cannot_block, "allies"),
                (a.vampires_cannot_block, "vampires"),
                (a.titled_cannot_block, "titled"),
            ] {
                if cond {
                    out.push(ActiveEffect {
                        kind: ActiveEffectTag::BlockRestriction,
                        scope: ActiveScope::Action,
                        card: None,
                        crypt: false,
                        seat: None,
                        minion: None,
                        n: None,
                        detail: Some(tag.into()),
                    });
                }
            }
        }

        if let Some(c) = self.combat() {
            for i in 0..2 {
                let s = c.combatant_side(i);
                if s.no_strike_cards_round == Some(c.round) || s.no_strike_cards_combat {
                    out.push(ActiveEffect {
                        kind: ActiveEffectTag::NoStrikeCards,
                        scope: ActiveScope::Combat,
                        card: None,
                        crypt: false,
                        seat: None,
                        minion: Some(s.minion),
                        n: None,
                        detail: None,
                    });
                }
                if s.no_fortitude_prevention {
                    out.push(ActiveEffect {
                        kind: ActiveEffectTag::NoFortitudePrevention,
                        scope: ActiveScope::Combat,
                        card: None,
                        crypt: false,
                        seat: None,
                        minion: Some(s.minion),
                        n: None,
                        detail: None,
                    });
                }
            }
        }

        out
    }
}
