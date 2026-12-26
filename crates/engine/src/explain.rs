//! Read-only public diagnostics for UI clarity: unplayable hand-card reasons,
//! source-attributed live stat breakdowns, and active table/seat/minion
//! effects (`docs/protocol.md` §8 Guidance vs. Advantage).

use crate::cards::{self, Effect, PlayCtx, Requirement, Window};
use crate::combat::Step as CombatStep;
use crate::decision::{ActionKind, DecisionRequest, WindowLabel};
use crate::game::Engine;
use crate::ids::{MinionId, SeatId};
use crate::library::{CardType, Label, LIBRARY};
use crate::plays::GateReject;
use crate::state::{MinionKind, TimedStat};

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

impl StatTerm {
    pub(crate) fn base(n: i32) -> Self {
        Self {
            n,
            kind: StatTermKind::Base,
            card: None,
            crypt: false,
        }
    }

    pub(crate) fn card(card: u16, n: i32) -> Self {
        Self {
            n,
            kind: StatTermKind::Card,
            card: Some(card),
            crypt: false,
        }
    }

    pub(crate) fn minion(st: &crate::state::GameState, m: MinionId, n: i32) -> Self {
        match minion_card_face(st, m) {
            Some((card, crypt)) => Self {
                n,
                kind: StatTermKind::Card,
                card: Some(card),
                crypt,
            },
            None => Self::signed(n),
        }
    }

    pub(crate) fn reduction(n: i32) -> Self {
        Self {
            n,
            kind: StatTermKind::Reduction,
            card: None,
            crypt: false,
        }
    }

    pub(crate) fn cap(n: i32) -> Self {
        Self {
            n,
            kind: StatTermKind::Cap,
            card: None,
            crypt: false,
        }
    }

    pub(crate) fn signed(n: i32) -> Self {
        Self {
            n,
            kind: if n < 0 {
                StatTermKind::Reduction
            } else {
                StatTermKind::Modifier
            },
            card: None,
            crypt: false,
        }
    }
}

/// Zero-overhead sink for stat collectors: `()` compiles away on hot paths,
/// while `Vec<StatTerm>` records source-attributed terms.
pub(crate) trait StatSink {
    const COLLECTS: bool;
    fn push(&mut self, term: StatTerm);
}

impl StatSink for () {
    const COLLECTS: bool = false;
    #[inline(always)]
    fn push(&mut self, _: StatTerm) {}
}

impl StatSink for Vec<StatTerm> {
    const COLLECTS: bool = true;
    #[inline]
    fn push(&mut self, term: StatTerm) {
        push_term(self, term);
    }
}

fn finish_terms(mut terms: Vec<StatTerm>, expected: i32) -> Vec<StatTerm> {
    terms.retain(|t| t.n != 0 || t.kind == StatTermKind::Base);
    debug_assert_eq!(terms.iter().map(|t| t.n).sum::<i32>(), expected);
    terms
}

fn diag_from_reject(reject: GateReject, card: u16, mi: usize) -> UnplayableDiag {
    match reject {
        GateReject::OutOfTurnLimit => UnplayableDiag::plain(UnplayableKind::OutOfTurnLimit),
        GateReject::UniqueInPlay => UnplayableDiag::plain(UnplayableKind::UniqueInPlay),
        GateReject::AlreadyPlayedGame => UnplayableDiag::plain(UnplayableKind::AlreadyPlayedGame),
        GateReject::AlreadyPlayedTurn => UnplayableDiag::plain(UnplayableKind::AlreadyPlayedTurn),
        GateReject::LimitedBleedUsed => UnplayableDiag::plain(UnplayableKind::LimitedBleedUsed),
        GateReject::Barred(source) => UnplayableDiag {
            reason: UnplayableKind::Barred,
            expected: None,
            source,
            detail: None,
        },
        GateReject::MissingDiscipline => {
            let tags = LIBRARY[card as usize].modes[cards::library_mode(card, mi)].tags;
            let disc_tag = tags
                .iter()
                .copied()
                .filter(|t| cards::is_discipline(t))
                .collect::<Vec<_>>()
                .join("/");
            UnplayableDiag {
                reason: UnplayableKind::MissingDiscipline,
                expected: None,
                source: None,
                detail: (!disc_tag.is_empty()).then_some(disc_tag),
            }
        }
        GateReject::MissingRequirement => UnplayableDiag::plain(UnplayableKind::MissingRequirement),
        GateReject::InsufficientPool => UnplayableDiag::plain(UnplayableKind::InsufficientPool),
        GateReject::InsufficientBlood => UnplayableDiag::plain(UnplayableKind::InsufficientBlood),
        GateReject::InsufficientConvictions => {
            UnplayableDiag::plain(UnplayableKind::InsufficientConvictions)
        }
        GateReject::NoPreventableDamage => {
            UnplayableDiag::plain(UnplayableKind::NoPreventableDamage)
        }
        GateReject::ConditionNotMet => UnplayableDiag::plain(UnplayableKind::ConditionNotMet),
    }
}

fn is_trait_requirement(r: Requirement) -> bool {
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
    if has(Window::ActionAfterResolution)
        || has(Window::ActionAfterDiablerie)
        || has(Window::ActionQueuedCombat)
    {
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
    /// Public/viewer-known reason why `card` in `req.seat`'s hand is not
    /// currently playable in `req`.
    pub fn explain_unplayable_card(&self, req: &DecisionRequest, card: u16) -> UnplayableDiag {
        let seat = req.seat;
        let st = &self.state;
        let Some(def) = cards::lookup(card) else {
            return UnplayableDiag::plain(UnplayableKind::ConditionNotMet);
        };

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

        let (mut open, any_impulse) = self.play_windows_for(req.window, seat);
        if any_impulse {
            open.push(Window::AnyImpulse);
        }
        if req.window == WindowLabel::ActionAfterResolution
            && self.action().is_some_and(|a| {
                matches!(a.state, crate::actions::ActionState::AfterDiablerie(..))
                    && a.hunt_in_combat.is_some()
            })
            && def
                .modes
                .iter()
                .any(|m| m.windows.contains(&Window::ActionAfterDiablerie))
        {
            open.push(Window::CombatUntimed);
        }

        let pre_vote = req.window == WindowLabel::ReferendumPolling
            && self.referendum().is_some_and(|r| r.pre_vote.is_some());
        let aim_only = req.window == WindowLabel::CombatStrike
            && self.combat().is_some_and(|c| {
                matches!(c.step, CombatStep::ChooseStrike(i) if c.second_swap.is_none() && c.sides[i].chosen)
            });
        let marking = self.combat().is_some_and(|c| c.marking);
        let lib = &LIBRARY[card as usize];

        let matching: Vec<(usize, &cards::ModeDef)> = def
            .modes
            .iter()
            .enumerate()
            .filter(|(_, m)| {
                if !m.windows.iter().any(|w| open.contains(w)) {
                    return false;
                }
                if pre_vote && !m.requires.contains(&Requirement::NoVotesCast) {
                    return false;
                }
                if aim_only
                    && !lib.labels.contains(&Label::Aim)
                    && !m.effects.iter().any(|e| {
                        matches!(
                            e,
                            Effect::PlayCombatFromAsh | Effect::PlayCombatFromOpposingAsh
                        )
                    })
                {
                    return false;
                }
                if marking
                    && !m.windows.contains(&Window::AnyImpulse)
                    && !m.requires.contains(&Requirement::OpponentJustLostToDamage)
                {
                    return false;
                }
                true
            })
            .collect();

        if matching.is_empty() {
            return UnplayableDiag {
                reason: UnplayableKind::WrongWindow,
                expected: expected_timing(card, def),
                source: None,
                detail: None,
            };
        }

        let played = (req.window == WindowLabel::CardAsPlayed)
            .then(|| self.as_played_top())
            .flatten();
        let canceled = req.window == WindowLabel::CardAsPlayed && self.as_played_canceled();

        let mut best: Option<UnplayableDiag> = None;
        for (mi, mode) in matching {
            let diag = self.diagnose_mode(seat, card, mi, mode, played, canceled);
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
        played: Option<&PlayCtx>,
        as_played_canceled: bool,
    ) -> UnplayableDiag {
        let action = self.action();
        let combat = self.combat();
        let referendum = self.referendum();

        if as_played_canceled
            && mode
                .effects
                .iter()
                .any(|e| matches!(e, Effect::CancelPlayed { .. }))
        {
            return UnplayableDiag::plain(UnplayableKind::ConditionNotMet);
        }

        if let Err(reject) = self.play_mode_card_gates(action, seat, card, mi, mode) {
            return diag_from_reject(reject, card, mi);
        }

        let actors = self.actor_candidates(seat, mode);
        if actors.is_empty() {
            return UnplayableDiag::plain(UnplayableKind::NoActor);
        }

        let mut best: Option<UnplayableDiag> = None;
        for actor in actors {
            let diag = self.diagnose_actor(
                seat, card, mi, mode, actor, played, action, combat, referendum,
            );
            if best.as_ref().is_none_or(|b| diag.rank() > b.rank()) {
                best = Some(diag);
            }
        }
        best.unwrap_or_else(|| UnplayableDiag::plain(UnplayableKind::ConditionNotMet))
    }

    #[allow(clippy::too_many_arguments)]
    fn diagnose_actor(
        &self,
        seat: SeatId,
        card: u16,
        mi: usize,
        mode: &cards::ModeDef,
        actor: Option<MinionId>,
        played: Option<&PlayCtx>,
        action: Option<&crate::actions::ActionCtx>,
        combat: Option<&crate::combat::CombatCtx>,
        referendum: Option<&crate::referendum::ReferendumCtx>,
    ) -> UnplayableDiag {
        let st = &self.state;
        let as_vampire = actor.and_then(|m| cards::plays_card_as_vampire(st, m, card, mi));

        let mut shallow: Option<UnplayableDiag> = None;
        let mut record = |res: Result<(), GateReject>| {
            if let Err(r) = res {
                let d = diag_from_reject(r, card, mi);
                if shallow.as_ref().is_none_or(|s| d.rank() < s.rank()) {
                    shallow = Some(d);
                }
            }
        };

        record(self.mode_common_gates(action, combat, referendum, seat, card, mi, mode, actor));
        if !self.meets_clan_and_path(seat, card, actor) {
            record(Err(GateReject::MissingRequirement));
        }
        if let Some(m) = actor {
            record(
                self.mode_actor_gates(action, combat, seat, card, None, mi, mode, m, as_vampire),
            );
        }
        record(
            self.play_extra_actor_gates(action, combat, seat, card, None, mi, mode, actor, played),
        );
        if let Some(d) = shallow {
            return d;
        }

        let action_view = action.map(crate::actions::ActionView::live);
        if !self.mode_requires_hold(
            seat,
            card,
            None,
            mi,
            mode,
            actor,
            played,
            action_view,
            combat,
            referendum,
            as_vampire,
            mode.waives_needed,
        ) {
            let failing = |r: Requirement| {
                !self.mode_req_holds(
                    seat,
                    card,
                    None,
                    mi,
                    mode,
                    actor,
                    played,
                    action_view,
                    combat,
                    referendum,
                    as_vampire,
                    mode.waives_needed,
                    r,
                )
            };
            if mode
                .requires
                .iter()
                .copied()
                .any(|r| is_trait_requirement(r) && failing(r))
            {
                return UnplayableDiag::plain(UnplayableKind::MissingRequirement);
            }
            if mode.requires.iter().copied().any(|r| {
                matches!(r, Requirement::RangeClose | Requirement::RangeLong) && failing(r)
            }) {
                return UnplayableDiag::plain(UnplayableKind::WrongCombatRange);
            }
            if combat
                .is_some_and(|c| matches!(c.step, CombatStep::Prevent(p) if c.preventable(p) == 0))
                && mode.effects.iter().any(|e| e.prevents())
            {
                return UnplayableDiag::plain(UnplayableKind::NoPreventableDamage);
            }
            if !mode.waives_needed
                && mode.requires.iter().copied().any(|r| {
                    matches!(r, Requirement::StealthNeeded | Requirement::InterceptNeeded)
                        && failing(r)
                })
            {
                return UnplayableDiag::plain(UnplayableKind::NotNeeded);
            }
            return UnplayableDiag::plain(UnplayableKind::ConditionNotMet);
        }

        let targets = self.play_targets(seat, card, mi, mode, actor, action, combat, referendum);
        let valid_targets: Vec<cards::Target> = targets
            .iter()
            .copied()
            .filter(|&t| self.play_target_terms_ok(seat, actor, mode, t, &targets))
            .collect();
        if valid_targets.is_empty() {
            return UnplayableDiag::plain(if mode.target.is_some() {
                UnplayableKind::NoTarget
            } else {
                UnplayableKind::ConditionNotMet
            });
        }
        let discount = self.play_recruit_discount(card, mi, mode, actor);
        if !valid_targets
            .iter()
            .any(|&t| self.play_target_affordable(seat, card, mi, actor, t, discount))
        {
            return UnplayableDiag::plain(UnplayableKind::InsufficientPool);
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
        let mut terms = Vec::new();
        let total = i32::from(a.collect_bleed(&self.state, &mut terms));
        finish_terms(terms, total)
    }

    /// Source-attributed breakdown of live action stealth; sums exactly to
    /// `ActionCtx::stealth`.
    pub fn stealth_breakdown(&self) -> Vec<StatTerm> {
        let Some(a) = self.action() else {
            return Vec::new();
        };
        let mut terms = Vec::new();
        let total = a.collect_stealth(&self.state, &mut terms);
        finish_terms(terms, total)
    }

    /// Source-attributed breakdown of live intercept for `blocker`; sums
    /// exactly to `ActionCtx::intercept_of`.
    pub fn intercept_breakdown(&self, blocker: MinionId) -> Vec<StatTerm> {
        let Some(a) = self.action() else {
            return Vec::new();
        };
        let mut terms = Vec::new();
        let total = a.collect_intercept(&self.state, blocker, &mut terms);
        finish_terms(terms, total)
    }

    /// Source-attributed breakdown of a combat damage strike; sums exactly to
    /// `CombatCtx::strike_told`.
    pub fn strike_breakdown(&self, side_idx: usize, k: cards::StrikeKind) -> Vec<StatTerm> {
        let Some(c) = self.combat() else {
            return Vec::new();
        };
        let mut terms = Vec::new();
        let Some(hit) = c.collect_strike_told(&self.state, self.action(), side_idx, k, &mut terms)
        else {
            return Vec::new();
        };
        finish_terms(terms, i32::from(hit.n))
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
