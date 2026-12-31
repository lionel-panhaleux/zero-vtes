//! Play offer enumeration, target checks, surcharges, and master/discard
//! phases.

use super::*;
use crate::state::GameState;

/// Structured rejection reason shared by `play_options_in`,
/// `reaction_mode_playable`, and `explain::diagnose_mode`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum GateReject {
    OutOfTurnLimit,
    UniqueInPlay,
    AlreadyPlayedGame,
    AlreadyPlayedTurn,
    AlreadyPoliticalThisTurn,
    AlreadyUsedAction,
    AlreadyUsedCombat,
    LimitedBleedUsed,
    Barred(Option<u16>),
    MissingDiscipline,
    RequiresVampire,
    AllyCannotPayBlood,
    InsufficientPool,
    InsufficientBlood,
    InsufficientConvictions,
    NoPreventableDamage,
    Referendum(cards::ReferendumInfeasible),
    Term(TermReject),
    CanAttemptBlock,
    ConditionNotMet,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum TermReject {
    NoEquippableInHand,
    NoEmployableInHand(Option<cards::CardFilter>),
    NoNamedReferendum,
    NoYoungerClanVampire,
    NeedTwoTargets,
    NeedPairedClanTargets,
    NoEligibleUncontrolled,
    NeedTwoUncontrolled,
    NoEligibleAshReferendum,
    NotEnoughEligibleMinions(u8),
    NoEligibleVampireOfClan(&'static str),
    NoValidDestination,
}

fn bearer_bar_source(st: &GameState, m: MinionId, modifier: cards::Modifier) -> Option<u16> {
    st.borne(m)
        .find(|l| l.modifier == modifier)
        .map(|l| st.cards[l.source.index()].card)
}

impl Engine {
    /// Primary play windows and whether `Window::AnyImpulse` is also open for
    /// `(window, seat)`. Shared by request builders and
    /// `explain_unplayable_card`.
    pub(crate) fn play_windows_for(
        &self,
        window: WindowLabel,
        seat: SeatId,
    ) -> (Vec<Window>, bool) {
        let st = &self.state;
        match window {
            WindowLabel::UnlockAbilities => {
                let mut w = vec![Window::UnlockPhaseAny];
                if seat == st.active {
                    w.push(Window::UnlockConviction);
                }
                (w, true)
            }
            WindowLabel::MasterPhase => {
                let w = if st.mpa_left(seat) > 0 {
                    vec![Window::MasterPhase]
                } else {
                    Vec::new()
                };
                (w, true)
            }
            WindowLabel::MinionPhase => (
                vec![
                    Window::ActionDeclare,
                    Window::ActionDeclarePolitical,
                    Window::ActionDeclareEquip,
                    Window::ActionDeclarePower,
                    Window::ActionDeclareRecruit,
                    Window::ActionDeclareEmploy,
                ],
                true,
            ),
            WindowLabel::InfluenceTransfers => {
                (vec![Window::InfluencedOut, Window::InfluencePhaseOwn], true)
            }
            WindowLabel::DiscardPhase => {
                let s = &st.seats[seat.index()];
                let w = if s.dpa > 0 && !s.event_played {
                    vec![Window::DiscardPhase]
                } else {
                    Vec::new()
                };
                (w, true)
            }
            WindowLabel::PhaseImpulse => {
                let any = match &self.flow {
                    Flow::PhaseRotation {
                        resume: box_resume,
                        closing: true,
                        ..
                    } if matches!(**box_resume, Flow::Discard) => {
                        self.discard_pending(seat).is_empty()
                    }
                    _ => true,
                };
                (Vec::new(), any)
            }
            WindowLabel::CardAsPlayed => {
                let open = self
                    .as_played_top()
                    .is_some_and(|p| !self.used_store(p.from));
                (
                    if open {
                        vec![Window::CardAsPlayed]
                    } else {
                        Vec::new()
                    },
                    false,
                )
            }
            WindowLabel::ActionAsAnnounced
            | WindowLabel::ActionBlock
            | WindowLabel::ActionBlocksDeclined
            | WindowLabel::ActionWouldBeSuccessful
            | WindowLabel::ActionBlocked
            | WindowLabel::ActionAfterCombat
            | WindowLabel::ActionAfterResolution => {
                let Some(a) = self.action.as_ref() else {
                    return (Vec::new(), false);
                };
                (Self::action_windows(a, seat), true)
            }
            WindowLabel::BloodHuntPolling => (vec![Window::Referendum], false),
            WindowLabel::ReferendumPolling => {
                let Some(r) = self.referendum.as_ref() else {
                    return (Vec::new(), false);
                };
                let w = if seat == r.caller {
                    vec![Window::Referendum]
                } else {
                    vec![Window::Referendum, Window::Wake]
                };
                (
                    w,
                    r.step == crate::referendum::RefStep::Polling && r.pre_vote.is_none(),
                )
            }
            WindowLabel::CombatBeforeRange
            | WindowLabel::CombatDetermineRange
            | WindowLabel::CombatBeforeStrikes
            | WindowLabel::CombatStrike
            | WindowLabel::CombatBeforeResolution
            | WindowLabel::CombatPrevention
            | WindowLabel::CombatAdditionalStrikes
            | WindowLabel::CombatPress
            | WindowLabel::CombatEndOfRound => {
                let Some(c) = self.combat.as_ref() else {
                    return (Vec::new(), false);
                };
                if self.ash_play_due().is_some() || self.library_play_due().is_some() {
                    return (Vec::new(), false);
                }
                if c.marking {
                    return (vec![Window::CombatUntimed], true);
                }
                match c.step {
                    crate::combat::Step::ChooseStrike(i)
                        if c.second_swap.is_some() || c.sides[i].chosen =>
                    {
                        (c.windows(), false)
                    }
                    crate::combat::Step::BetweenStrikes
                    | crate::combat::Step::DamageLanding(_)
                    | crate::combat::Step::GoingToTorpor(_)
                    | crate::combat::Step::OthersPrevent => (c.windows(), false),
                    _ => (c.windows(), true),
                }
            }
            WindowLabel::ResolutionChoice => {
                if self
                    .ousting
                    .as_ref()
                    .is_some_and(|o| !o.playing && o.order.get(o.next) == Some(&seat))
                {
                    return (vec![Window::Ousting], false);
                }
                if !self.discards_first() && self.asking_queued() {
                    if let Some(i) = self.interrupts.first() {
                        return match i {
                            Interrupt::BlockWouldSucceed { .. } => {
                                (vec![Window::BlockWouldSucceed], false)
                            }
                            Interrupt::ReadyTitledLeft { .. } => {
                                (vec![Window::ReadyTitledLeft], false)
                            }
                            _ => (Vec::new(), false),
                        };
                    }
                    if st
                        .control_change
                        .is_some_and(|c| !c.playing && c.from == seat)
                    {
                        return (vec![Window::ControlAboutToChange], false);
                    }
                    if let Some(w) = self.active_wait_windows(seat) {
                        return (w.to_vec(), false);
                    }
                }
                (Vec::new(), false)
            }
            _ => (Vec::new(), false),
        }
    }

    /// Open `ability_options` windows for `(window, seat)`, matching every
    /// `ability_options` call site across phases, actions, combat, and waits.
    pub(crate) fn ability_windows_for(&self, window: WindowLabel, seat: SeatId) -> Vec<Window> {
        let st = &self.state;
        let (mut open, any_impulse) = self.play_windows_for(window, seat);
        if any_impulse {
            open.push(Window::AnyImpulse);
        }
        let mut push_unique = |w: Window| {
            if !open.contains(&w) {
                open.push(w);
            }
        };
        match window {
            WindowLabel::UnlockAbilities => {
                if seat == st.active {
                    push_unique(Window::UnlockPhaseOwn);
                }
            }
            WindowLabel::MasterPhase => {
                push_unique(Window::MasterPhase);
            }
            WindowLabel::InfluenceTransfers => {
                push_unique(Window::Transfers);
            }
            WindowLabel::DiscardPhase => {
                push_unique(Window::DiscardPhase);
                push_unique(Window::DiscardPhaseAction);
            }
            WindowLabel::PhaseImpulse => {
                if let Flow::PhaseRotation {
                    resume,
                    closing: true,
                    ..
                } = &self.flow
                {
                    match **resume {
                        Flow::Discard => push_unique(Window::OthersDiscardPhase),
                        Flow::Influence { .. } => push_unique(Window::OthersInfluencePhase),
                        Flow::MinionPhase => push_unique(Window::OthersMinionPhaseEnd),
                        _ => {}
                    }
                }
            }
            WindowLabel::ActionBlock => {
                if self.action.as_ref().is_some_and(|a| a.seat != seat) {
                    push_unique(Window::ReactionDuringAction);
                }
            }
            WindowLabel::CombatStrike => {
                push_unique(Window::CombatStrikeDeclaration);
            }
            _ => {}
        }
        open
    }

    /// Master phase actions for the active seat's master phase (rulebook
    /// "Master Phase"; out-of-turn accounting per spec §6.7.1).
    pub(crate) fn start_master_phase(&mut self) {
        self.state.unlock_phase = false;
        let s = self.state.active;
        self.state.in_minion_phase = false;
        self.state.in_master_phase = crate::state::Sparse(1);
        self.state.master_pool_gain = crate::state::Unhashed(0);
        if self.state.seats[s.index()].held[Release::MasterPhase] > 0 {
            self.replace_held(s, Release::MasterPhase, 0, None);
        }
        let seat = &mut self.state.seats[s.index()];
        seat.mpa = 1;
        // Reset per-phase second-action flag (read live in mpa_left).
        seat.second_mpa_spent = false;
        seat.trifle_used = false;
        seat.master_played = false;
        seat.mpa += std::mem::take(&mut seat.mpa_next);
        let at_start: i32 = self
            .state
            .minions_of(s)
            .map(|m| {
                self.state.printed_mod(
                    m,
                    cards::Stat::MasterPhaseActionAtStart,
                    crate::state::PrintedCtx::default(),
                )
            })
            .sum();
        let from_cards: i32 = self
            .state
            .in_play_layers()
            .filter_map(|l| match l.modifier {
                cards::Modifier::ControllerMasterPhaseActions(n)
                    if self.state.card_controller(l.source) == s =>
                {
                    Some(n as i32)
                }
                _ => None,
            })
            .sum();
        let seat = &mut self.state.seats[s.index()];
        seat.mpa = (seat.mpa as i32 + at_start.max(0) + from_cards).max(0) as u8;
        if let Some(OutOfTurn { trifle }) = seat.out_of_turn.take() {
            if trifle {
                seat.trifle_used = true;
            } else {
                self.state.spend_mpa(s);
            }
        }
        self.state.phase_uses.clear();
        self.state.phase_uses_on.0.clear();
        self.state.seats[s.index()]
            .timed
            .expire(Expiry::MasterPhase);
        for m in &mut self.state.minions {
            m.timed
                .retain(|&(_, until, seat)| (until, seat) != (Expiry::MasterPhase, s));
        }
        self.state.seats[s.index()].master_resolved.clear();
        self.state.seats[s.index()]
            .master_resolved_minions
            .0
            .clear();
        self.flow = Flow::MasterPhase;
    }

    /// Unresolved master-phase riders due now, evaluated live
    /// (spec §1.1.2).
    pub(crate) fn master_dues(&self) -> Vec<CardId> {
        let st = &self.state;
        let s = st.active;
        self.fired_riders(Hook::MasterPhaseStart, &HookAt::of(s))
            .into_iter()
            .filter(|&(id, r)| {
                !st.seats[s.index()].master_resolved.contains(&id)
                    && r.effects.iter().any(|e| match *e {
                        Effect::LockOldestOfClan(clan) => st
                            .minions_of(s)
                            .any(|m| st.minions[m.index()].clan() == Some(clan)),
                        _ => true,
                    })
            })
            .map(|(id, _)| id)
            .collect()
    }

    /// Active minions with unresolved printed master-phase riders
    /// (spec §1.1.2).
    pub(crate) fn master_printed_dues(&self) -> Vec<MinionId> {
        let st = &self.state;
        let s = st.active;
        st.minions_of(s)
            .filter(|&m| {
                st.minions[m.index()].present()
                    && !st.seats[s.index()].master_resolved_minions.0.contains(&m)
                    && !self
                        .printed_riders(m, Hook::MasterPhaseStart, Some(s))
                        .is_empty()
            })
            .collect()
    }

    pub(crate) fn actor_candidates(
        &self,
        seat: SeatId,
        mode: &cards::ModeDef,
    ) -> Vec<Option<MinionId>> {
        let st = &self.state;
        match mode.actor {
            Actor::Methuselah => vec![None],
            // No modifiers or reactions during combat (rulebook "Combat";
            // spec §4.1.3), or if acting minion left play.
            Actor::ActingMinion => match &self.action {
                Some(a)
                    if a.seat == seat
                        && self.combat.is_none()
                        && st.minions[a.acting.index()].in_play =>
                {
                    vec![Some(a.acting)]
                }
                _ => vec![],
            },
            Actor::ReactingMinion => self.reacting_candidates(seat, mode),
            Actor::ActingOrReactingMinion => match &self.action {
                Some(a) if a.seat == seat && self.combat.is_none() => {
                    if st.minions[a.acting.index()].in_play {
                        vec![Some(a.acting)]
                    } else {
                        vec![]
                    }
                }
                Some(_) => self.reacting_candidates(seat, mode),
                None => vec![],
            },
            Actor::BurningVampire => self
                .burning_vampire(seat, mode.requires.contains(&Requirement::MayBeLocked))
                .map(Some)
                .into_iter()
                .collect(),
            Actor::HuntedVampire => self.hunted_vampire(seat).map(Some).into_iter().collect(),
            // Includes vampires in torpor (no "ready" check, D25).
            Actor::OtherMethuselahsVampire | Actor::AnyMethuselahsVampire => st
                .minions_of(seat)
                .filter(|&m| st.minions[m.index()].is_vampire())
                .map(Some)
                .collect(),
            Actor::ActingCandidate
            | Actor::OtherMethuselahsMinion
            | Actor::AnyMethuselahsMinion => {
                // Referendum grants allow locked ready minions too.
                if mode.actor == Actor::AnyMethuselahsMinion
                    && self.referendum.is_some()
                    && mode.windows.contains(&Window::Referendum)
                {
                    st.minions_of(seat)
                        .filter(|&m| st.minions[m.index()].ready())
                        .map(Some)
                        .collect()
                } else if self.action.is_some() {
                    vec![]
                } else if let Some(m) = self.cog_minion(seat) {
                    vec![Some(m)]
                } else if st.active != seat {
                    vec![]
                } else if mode.requires.contains(&Requirement::ActorInTorpor) {
                    // Torpor actions require unlocked unless specified
                    // (rulebook: "Only unlocked minions can perform actions").
                    let locked = mode.requires.contains(&Requirement::LockedActor);
                    let either = mode.requires.contains(&Requirement::MayBeLocked);
                    st.minions_of(seat)
                        .filter(|&m| {
                            let v = &st.minions[m.index()];
                            v.in_torpor && v.is_vampire() && (either || v.locked == locked)
                        })
                        .map(Some)
                        .collect()
                } else if mode.requires.contains(&Requirement::MayBeLocked) {
                    st.minions_of(seat)
                        .filter(|&m| st.minions[m.index()].ready())
                        .map(Some)
                        .collect()
                } else if mode.requires.contains(&Requirement::LockedActor) {
                    st.minions_of(seat)
                        .filter(|&m| {
                            let v = &st.minions[m.index()];
                            v.locked && !v.in_torpor && !v.incapacitated
                        })
                        .map(Some)
                        .collect()
                } else {
                    st.ready_unlocked(seat).into_iter().map(Some).collect()
                }
            }
            Actor::AnyReadyVampire => st
                .minions_of(seat)
                .filter(|&m| st.minions[m.index()].ready() && st.minions[m.index()].is_vampire())
                .map(Some)
                .collect(),
            Actor::Host
            | Actor::HostOutOfCombat
            | Actor::HostAnyCombat
            | Actor::HostControllersPrey
            | Actor::HostControllersPredator
            | Actor::BledMethuselah
            | Actor::OtherMethuselahOfHost
            | Actor::Controller
            | Actor::ControllersPrey
            | Actor::ForOwnCombatant
            | Actor::OpposingCombatant
            | Actor::ChosenController => {
                vec![]
            }
            Actor::MasterForMinion => {
                if st.active != seat || !matches!(self.flow, Flow::MasterPhase) {
                    vec![]
                } else {
                    st.ready_unlocked(seat).into_iter().map(Some).collect()
                }
            }
            Actor::OtherOwnMinion => match &self.action {
                Some(a) if a.seat == seat && self.combat.is_none() => st
                    .minions_of(seat)
                    .filter(|&m| m != a.acting && st.minions[m.index()].ready())
                    .map(Some)
                    .collect(),
                _ => vec![],
            },
            // Any ready minion out of combat; vampire-only filters check
            // clan or circle.
            Actor::OwnOutOfCombat => match &self.combat {
                Some(c) if c.side_of(seat).is_some() => st
                    .minions_of(seat)
                    .filter(|&m| {
                        let v = &st.minions[m.index()];
                        v.ready() && c.side_of_minion(m).is_none()
                    })
                    .map(Some)
                    .collect(),
                _ => vec![],
            },
            Actor::UnlockedOutOfCombat => match &self.combat {
                Some(c) => st
                    .minions_of(seat)
                    .filter(|&m| {
                        let v = &st.minions[m.index()];
                        v.present() && v.is_vampire() && !v.locked && c.side_of_minion(m).is_none()
                    })
                    .map(Some)
                    .collect(),
                None => vec![],
            },
            // Out-of-combat minions include locked and torpor (ANK
            // 20181101, LSJ 20020416).
            Actor::OutOfCombatVampire | Actor::OutOfCombatMinion => match &self.combat {
                Some(c) => st
                    .minions_of(seat)
                    .filter(|&m| {
                        let v = &st.minions[m.index()];
                        v.present()
                            && (v.is_vampire() || mode.actor == Actor::OutOfCombatMinion)
                            && c.side_of_minion(m).is_none()
                    })
                    .map(Some)
                    .collect(),
                None => vec![],
            },
            // EndOfRound allows non-ready in-play combatants unless forbidden
            // by card requirements (spec §5.4.4).
            Actor::Combatant => match &self.combat {
                Some(c) => c
                    .side_of(seat)
                    .map(|i| c.sides[i].minion)
                    .filter(|m| {
                        let v = &st.minions[m.index()];
                        v.ready() || (c.step == crate::combat::Step::EndOfRound && v.present())
                    })
                    .map(|m| vec![Some(m)])
                    .unwrap_or_default(),
                None => vec![],
            },
        }
    }

    pub(crate) fn reacting_candidates(
        &self,
        seat: SeatId,
        mode: &cards::ModeDef,
    ) -> Vec<Option<MinionId>> {
        let st = &self.state;
        match &self.action {
            Some(a) if a.seat != seat && self.combat.is_none() => {
                let needs_locked = mode.requires.contains(&Requirement::LockedActor);
                let either = mode.requires.contains(&Requirement::MayBeLocked);
                st.minions_of(seat)
                    .filter(|m| {
                        let v = &st.minions[m.index()];
                        if v.in_torpor
                            || v.incapacitated
                            || v.is_expelled()
                            || a.no_reactions.contains(m)
                            || self.state.blind_spots.contains(&(a.acting, *m))
                        {
                            return false;
                        }
                        // `aus_unlocked` allows Auspex reactions later.
                        let woken = a.woken.contains(m) || a.aus_unlocked.contains(m);
                        if either {
                            true
                        } else if needs_locked {
                            // A woken minion is still a locked one.
                            v.locked
                        } else {
                            !v.locked || woken
                        }
                    })
                    .map(Some)
                    .collect()
            }
            // As-played action cards allow cancels and cancel-enabling wakes
            // (ANK 20200813-2; LSJ 20021011; rules-qa 96.4).
            None if self.combat.is_none()
                && matches!(&self.flow, Flow::AsPlayed { stack, .. }
                    if stack.last().is_some_and(|p| p.ctx.seat != seat)) =>
            {
                let cancel = mode
                    .effects
                    .iter()
                    .any(|e| matches!(e, Effect::CancelPlayed { .. }));
                // Only pure wakes without later action effects.
                let wake = mode.effects.contains(&Effect::Wake)
                    && mode
                        .effects
                        .iter()
                        .all(|e| matches!(e, Effect::Wake | Effect::AllySkipsNextUnlock))
                    && self.as_played_action_card();
                let wake_other =
                    mode.effects == [Effect::WakeTarget] && self.as_played_action_card();
                let locked_ok = mode.requires.contains(&Requirement::MayBeLocked);
                st.minions_of(seat)
                    .filter(|m| {
                        let v = &st.minions[m.index()];
                        let unlocked = !v.locked || self.state.pre_woken.contains(m);
                        v.ready()
                            && !v.is_expelled()
                            && (cancel && unlocked
                                || wake && v.locked
                                || wake_other && (unlocked || locked_ok))
                    })
                    .map(Some)
                    .collect()
            }
            _ => vec![],
        }
    }

    /// True if bottom of as-played stack is an undeclared action card
    /// (spec §6.7.1; rules-qa 2.4).
    fn as_played_action_card(&self) -> bool {
        matches!(&self.flow, Flow::AsPlayed { stack, .. }
        if stack.first().is_some_and(|p| {
            LIBRARY[p.ctx.card as usize].types.contains(&CardType::Action)
        }))
    }

    /// True if `m` may wake now (ANK 20210817; rules-qa 96.4).
    pub(crate) fn may_wake(&self, m: MinionId, seat: SeatId) -> bool {
        let v = &self.state.minions[m.index()];
        if !v.ready() || !v.locked || self.combat.is_some() || self.state.pre_woken.contains(&m) {
            return false;
        }
        match &self.action {
            Some(a) => a.seat != seat && !a.woken.contains(&m),
            None => {
                self.as_played_action_card()
                    && matches!(&self.flow, Flow::AsPlayed { stack, .. }
                        if stack.first().is_some_and(|p| p.ctx.seat != seat))
            }
        }
    }

    /// Options usable at any impulse (LSJ 20060410).
    pub(crate) fn any_impulse_options(&self, seat: SeatId) -> Vec<Choice> {
        let mut out = self.ability_options(seat, Window::AnyImpulse);
        out.extend(self.play_options(seat, &[Window::AnyImpulse], None));
        out
    }

    pub(crate) fn impulse_options(&self, seat: SeatId, windows: &[Window]) -> Vec<Choice> {
        let mut out = self.play_options(seat, windows, None);
        for &w in windows {
            out.extend(self.ability_options(seat, w));
        }
        out.extend(self.any_impulse_options(seat));
        out
    }

    /// Vampire shielded from opposing Dominate or Presence reaction.
    pub(crate) fn clarity_shielded(
        &self,
        card: u16,
        mode: usize,
        actor: Option<MinionId>,
    ) -> Option<MinionId> {
        let (v, _) = self.action.as_ref()?.clarity?;
        let lib = LIBRARY.get(card as usize)?;
        if actor == Some(v) || !lib.types.contains(&CardType::Reaction) {
            return None;
        }
        lib.modes
            .get(cards::library_mode(card, mode))?
            .tags
            .iter()
            .any(|t| t.eq_ignore_ascii_case("dom") || t.eq_ignore_ascii_case("pre"))
            .then_some(v)
    }

    pub(crate) fn play_options(
        &self,
        seat: SeatId,
        windows: &[Window],
        played: Option<&PlayCtx>,
    ) -> Vec<Choice> {
        self.play_options_by(seat, windows, played, None)
    }

    /// Enumerates plays with optional ally-as-vampire `lobby` grant
    /// (RTR 20020501), filtering empty ash/ranged-strike wrappers.
    fn play_options_by(
        &self,
        seat: SeatId,
        windows: &[Window],
        played: Option<&PlayCtx>,
        lobby: Option<cards::AsVampire>,
    ) -> Vec<Choice> {
        let virtual_hand = self.virtual_hand(seat);
        let mut out = self.play_options_in(seat, windows, played, lobby, &virtual_hand);
        // Immediate ash-play cards require a playable target
        // (rules-qa 122.215, exception to 17.4).
        out.retain(|o| match *o {
            Choice::Play { card, mode, .. } => {
                let c = virtual_hand[card as usize].0;
                cards::lookup(c).is_none_or(|d| {
                    self.ash_play_offered(seat, windows, played, c, &d.modes[mode as usize])
                })
            }
            _ => true,
        });
        // Require an eligible strike in hand (advanced rules §1.6.5;
        // rules-digest D14).
        let all = out.clone();
        out.retain(|o| match *o {
            Choice::Play {
                card,
                mode,
                actor: Some(m),
                ..
            } => cards::lookup(virtual_hand[card as usize].0).is_none_or(|d| {
                d.modes[mode as usize].effects.iter().all(|e| match e {
                    Effect::PlayStrikeFromHandAsRanged(disc) => all
                        .iter()
                        .any(|x| strike_as_ranged(&virtual_hand, x, m, disc)),
                    _ => true,
                })
            }),
            _ => true,
        });
        out
    }

    /// Eligible non-ranged strikes in hand requiring `disc`
    /// (rules-qa 131.5).
    pub(crate) fn strike_from_hand_targets(
        &self,
        seat: SeatId,
        actor: MinionId,
        disc: &str,
    ) -> Vec<(u16, u8, Target)> {
        let Some(c) = self.combat.as_ref() else {
            return Vec::new();
        };
        let hand = self.virtual_hand(seat);
        self.play_options(seat, &c.windows(), None)
            .into_iter()
            .filter(|o| strike_as_ranged(&hand, o, actor, disc))
            .filter_map(|o| match o {
                Choice::Play {
                    card, mode, target, ..
                } => Some((hand[card as usize].0, mode, target)),
                _ => None,
            })
            .collect()
    }

    /// True if an immediate ash-play mode has at least one playable card
    /// other than itself; returns true for other modes.
    fn ash_play_offered(
        &self,
        seat: SeatId,
        windows: &[Window],
        played: Option<&PlayCtx>,
        card: u16,
        mode: &cards::ModeDef,
    ) -> bool {
        let probe = if mode.effects.contains(&Effect::PlayCombatFromAsh) {
            AshProbe::Own
        } else if mode.effects.contains(&Effect::PlayCombatFromOpposingAsh) {
            let Some(c) = self.combat.as_ref() else {
                return false;
            };
            let Some(i) = c.side_of(seat) else {
                return false;
            };
            AshProbe::Mirror(self.state.minions[c.sides[1 - i].minion.index()].owner)
        } else {
            return true;
        };
        let hand = self.virtual_hand_probing(seat, Some(probe));
        let options = self.play_options_in(seat, windows, played, None, &hand);
        self.ash_plays_fit(seat, &hand, options)
            .iter()
            .any(|o| matches!(*o, Choice::Play { card: k, .. } if hand[k as usize].0 != card))
    }

    /// Filters immediate ash plays to fit current step (aims only while
    /// aiming; rules-qa 122.215).
    pub(crate) fn ash_plays_fit(
        &self,
        seat: SeatId,
        hand: &[(u16, Option<CardId>)],
        options: Vec<Choice>,
    ) -> Vec<Choice> {
        let aiming = self.combat.as_ref().is_some_and(|c| match c.step {
            crate::combat::Step::ChooseStrike(i) => c.sides[i].seat == seat && c.sides[i].chosen,
            _ => false,
        });
        options
            .into_iter()
            .filter(|o| {
                matches!(*o, Choice::Play { card, .. }
                if hand.get(card as usize).is_some_and(|&(lib, f)| {
                    f.is_some_and(crate::state::ash_play_source)
                        && (!aiming || LIBRARY[lib as usize].labels.contains(&Label::Aim))
                }))
            })
            .collect()
    }

    fn play_options_in(
        &self,
        seat: SeatId,
        windows: &[Window],
        played: Option<&PlayCtx>,
        lobby: Option<cards::AsVampire>,
        virtual_hand: &[(u16, Option<CardId>)],
    ) -> Vec<Choice> {
        let st = &self.state;
        let action = self.action.as_ref();
        let combat = self.combat.as_ref();
        let referendum = self.referendum.as_ref();
        let mut out = Vec::new();
        let hand_len = st.seats[seat.index()].hand.len();
        for (hi, &(card, _)) in virtual_hand.iter().enumerate() {
            // Deduplicate identical cards in the same zone.
            if virtual_hand[..hi].contains(&virtual_hand[hi]) {
                continue;
            }
            let Some(def) = cards::lookup(card) else {
                continue;
            };
            if def.out_of_turn && st.seats[seat.index()].out_of_turn.is_some() {
                continue; // never two out-of-turn cards between your turns
            }
            for (mi, mode) in def.modes.iter().enumerate() {
                if !mode.windows.iter().any(|w| windows.contains(w)) {
                    continue;
                }
                if self
                    .play_mode_card_gates(action, seat, card, mi, mode)
                    .is_err()
                {
                    continue;
                }
                for actor in self.actor_candidates(seat, mode) {
                    if self
                        .mode_common_gates(action, combat, referendum, seat, card, mi, mode, actor)
                        .is_err()
                    {
                        continue;
                    }
                    if !self.meets_clan_and_path(seat, card, actor) {
                        continue;
                    }
                    // Ally playing as vampire tests card reqs as an
                    // Independent of granted capacity (LSJ 20020503; rulebook).
                    let as_vampire = actor
                        .and_then(|m| cards::plays_card_as_vampire(st, m, card, mi))
                        .or(lobby);
                    let from = virtual_hand[hi].1;
                    if let Some(m) = actor {
                        if self
                            .mode_actor_gates(
                                action, combat, seat, card, from, mi, mode, m, as_vampire,
                            )
                            .is_err()
                        {
                            continue;
                        }
                    }
                    if self
                        .play_extra_actor_gates(
                            action, combat, seat, card, from, mi, mode, actor, played,
                        )
                        .is_err()
                    {
                        continue;
                    }
                    if !self.mode_requires_hold(
                        seat,
                        card,
                        from,
                        mi,
                        mode,
                        actor,
                        played,
                        action.map(crate::actions::ActionView::live),
                        combat,
                        referendum,
                        as_vampire,
                        mode.waives_needed,
                    ) {
                        continue;
                    }
                    let targets =
                        self.play_targets(seat, card, mi, mode, actor, action, combat, referendum);
                    let discount = actor.map_or(0, |m| recruit_off(st, (card, mi as u8), mode, m));
                    for &target in &targets {
                        if !self.play_target_terms_ok(seat, actor, mode, target, &targets) {
                            continue;
                        }
                        if self.play_target_affordable(seat, card, mi, actor, target, discount) {
                            out.push(Choice::Play {
                                card: hi as u8,
                                mode: mi as u8,
                                actor,
                                target,
                            });
                        }
                    }
                }
            }
        }
        out.retain(|o| match *o {
            Choice::Play {
                card, mode, actor, ..
            } => {
                let (c, from) = virtual_hand[card as usize];
                let from = ((card as usize) >= hand_len).then_some(from).flatten();
                self.store_play_allowed(seat, c, from, mode as usize, actor)
            }
            _ => true,
        });
        out
    }

    /// Actor-independent per-mode play gates shared by `play_options_in` and
    /// `explain::diagnose_mode`.
    pub(crate) fn play_mode_card_gates(
        &self,
        action: Option<&crate::actions::ActionCtx>,
        seat: SeatId,
        card: u16,
        _mi: usize,
        mode: &cards::ModeDef,
    ) -> Result<(), GateReject> {
        let st = &self.state;
        let lib = &LIBRARY[card as usize];
        let def = cards::lookup(card);
        if def.is_some_and(|d| d.out_of_turn) && st.seats[seat.index()].out_of_turn.is_some() {
            return Err(GateReject::OutOfTurnLimit);
        }
        // No voluntary self-contest of held unique cards (rulebook
        // "Contested Cards"; spec §1.13.1; ANK 20180629),
        // except modes that never enter play.
        let enters_no_play = mode.windows.iter().all(|w| w.is_combat())
            || def.is_some_and(|d| d.out_of_turn)
                && !mode.windows.contains(&Window::MasterPhase)
                && !mode.effects.iter().any(|e| {
                    matches!(
                        e,
                        Effect::PutInPlay | Effect::PutOnTarget | Effect::PutOnActor
                    )
                });
        if st.controls_unique_copy(seat, card) && !enters_no_play {
            return Err(GateReject::UniqueInPlay);
        }
        if mode.requires.contains(&Requirement::OnePerMethuselah)
            && st.controls_card_copy(seat, card)
            || mode.requires.contains(&Requirement::NoCopyInPlay) && st.card_copy_in_play(card)
        {
            return Err(GateReject::UniqueInPlay);
        }
        // One limited bleed bonus per action; conditional bonuses
        // count only when condition holds (PIB 20110817).
        if let Some(a) = action.filter(|a| a.limited_used(st)) {
            let counts = mode.effects.iter().any(|e| match e {
                Effect::BleedMod { limited: true, .. }
                | Effect::BleedModX { limited: true }
                | Effect::BleedPerPick
                | Effect::BleedPerTargetAshTens
                | Effect::BleedPerEnslavingReady => true,
                Effect::If {
                    requires,
                    then: Effect::BleedMod { limited: true, .. },
                    ..
                } => a.condition_holds(st, seat, a.acting, requires),
                _ => false,
            });
            if counts {
                return Err(GateReject::LimitedBleedUsed);
            }
        }
        if lib.labels.contains(&Label::Gehenna) && st.gehenna_barred() {
            return Err(GateReject::Barred(None));
        }
        // Boons that enter play cannot be played (rules-qa 115.7).
        if lib.labels.contains(&Label::Boon)
            && mode.effects.iter().any(|e| {
                matches!(
                    e,
                    Effect::PutInPlay
                        | Effect::PutOnTarget
                        | Effect::PutOnActor
                        | Effect::PutOnActorRemembering
                        | Effect::PutOnActorNow
                        | Effect::PutOnActingNow
                )
            })
            && st.boons_barred()
        {
            return Err(GateReject::Barred(None));
        }
        // Acting minion shields apply to punishment masters
        // (LSJ 20010817, PIB 20131013).
        if mode.effects.contains(&Effect::BurnActingMinion)
            && action.is_some_and(|a| st.shielded_from_master(a.acting, seat, card))
        {
            return Err(GateReject::Barred(None));
        }
        if action.is_some_and(|a| a.no_more_modifiers && a.seat == seat)
            && lib.types.contains(&CardType::ActionModifier)
            && matches!(mode.actor, Actor::ActingMinion | Actor::OtherOwnMinion)
        {
            return Err(GateReject::Barred(None));
        }
        if action.is_some_and(|a| a.no_discipline_cards && a.seat == seat)
            && lib
                .modes
                .iter()
                .any(|lm| lm.tags.iter().any(|t| cards::is_discipline(t)))
        {
            return Err(GateReject::Barred(None));
        }
        // `no_modifiers` blocks modifiers (LSJ 20001109), dual cards only when
        // played as modifiers (D18).
        if action.is_some_and(|a| {
            a.no_modifiers
                && lib.types.contains(&CardType::ActionModifier)
                && mode.actor == Actor::ActingMinion
        }) {
            return Err(GateReject::Barred(None));
        }
        if mode.effects.contains(&Effect::RedirectBleedToActingPrey)
            && action.is_some_and(|a| st.bleed_barred(a.acting, st.prey(a.seat)))
        {
            return Err(GateReject::Barred(None));
        }
        if mode.requires.contains(&Requirement::ActionCardToAsh)
            && !action.is_some_and(|a| self.action_card_to_ash(a))
            || mode.requires.contains(&Requirement::PoliticalCardToAsh)
                && !action.is_some_and(|a| self.political_card_to_ash(a))
            || mode.requires.contains(&Requirement::ActionWeaponEquippable)
                && !action.is_some_and(|a| self.action_weapon_cost(a).is_some())
            || mode.requires.contains(&Requirement::OwnMinionPhase)
                && !self.in_own_minion_phase(seat)
        {
            return Err(GateReject::ConditionNotMet);
        }
        let recipient_barred = mode.requires.iter().any(|r| match r {
            Requirement::HoldRecipient(cards::Recipient::ActingController) => {
                !action.is_some_and(|a| st.may_take_hold(a.seat, card, mode))
            }
            Requirement::HoldRecipient(cards::Recipient::Active) => {
                !st.may_take_hold(st.active, card, mode)
            }
            _ => false,
        });
        if recipient_barred {
            return Err(GateReject::ConditionNotMet);
        }
        Ok(())
    }

    /// Per-actor play gates beyond `mode_common_gates` / `mode_actor_gates`,
    /// shared by `play_options_in` and `explain::diagnose_mode`.
    #[allow(clippy::too_many_arguments)]
    pub(crate) fn play_extra_actor_gates(
        &self,
        action: Option<&crate::actions::ActionCtx>,
        combat: Option<&crate::combat::CombatCtx>,
        seat: SeatId,
        card: u16,
        from: Option<CardId>,
        mi: usize,
        mode: &cards::ModeDef,
        actor: Option<MinionId>,
        played: Option<&PlayCtx>,
    ) -> Result<(), GateReject> {
        let st = &self.state;
        let lib = &LIBRARY[card as usize];
        let tags = lib.modes[cards::library_mode(card, mi)].tags;
        // Barred modifiers/combat read played mode (D29), dual as modifier
        // (D18); either-Discipline passes if other held (LSJ 20011204-3).
        if let Some(a) = action {
            if actor == Some(a.acting) {
                let hit = |bars: &[&str]| {
                    let barred = |t: &str| bars.iter().any(|b| t.eq_ignore_ascii_case(b));
                    tags.iter().any(|t| barred(t))
                        && (lib.combo
                            || lib.labels.contains(&Label::MultiDiscipline)
                            || !tags
                                .iter()
                                .any(|t| !barred(t) && st.has_discipline(a.acting, t)))
                };
                let modifier = lib.types.contains(&CardType::ActionModifier)
                    && mode.actor == Actor::ActingMinion;
                if modifier && hit(&a.modifier_bars)
                    || lib.types.contains(&CardType::Combat) && hit(&a.combat_bars)
                {
                    return Err(GateReject::Barred(None));
                }
            }
        }
        let immune = |m: MinionId| {
            st.frenzy_immune(m)
                || combat.is_some_and(|c| {
                    c.side_of_minion(m)
                        .is_some_and(|i| c.sides[i].frenzy_immune)
                })
        };
        let on = self
            .frenzy_on(card, mi as u8, actor, Target::None)
            .filter(|_| !frenzy_on_picks(card, mi as u8));
        if on.is_some_and(immune) {
            return Err(GateReject::Barred(None));
        }
        // Untargetable minion blocks untargeted plays aimed at it
        // (rules-qa 121.75).
        if st.printed_in_play(cards::Stat::UntargetableByCard)
            && self.aimed_at(card, actor).is_some_and(|m| {
                st.printed_mod(
                    m,
                    cards::Stat::UntargetableByCard,
                    crate::state::PrintedCtx {
                        card: Some((card, mi as u8)),
                        ..Default::default()
                    },
                ) > 0
            })
        {
            return Err(GateReject::Barred(None));
        }
        // Hostage/ban blocks leave-torpor cards (LSJ 19980126).
        if actor.is_some_and(|m| {
            st.hosts(m, cards::Modifier::HostNoLeaveTorporAction)
                || st.minions[m.index()].hostage > 0
        }) && mode.effects.contains(&Effect::ActorLeavesTorpor)
        {
            return Err(GateReject::Barred(None));
        }
        // Bearer cannot put shunned cards on self (LSJ 20080212).
        if actor.is_some_and(|m| st.shuns_held(m, card))
            && mode.effects.iter().any(|e| {
                matches!(
                    e,
                    Effect::PutOnActor
                        | Effect::PutOnActorNow
                        | Effect::PutOnActorNowStacking
                        | Effect::PutOnActingNow
                        | Effect::PutOnActorAfterCombat
                )
            })
        {
            return Err(GateReject::Barred(None));
        }
        if let Some(m) = actor {
            let hires = mode.effects.iter().any(|e| {
                matches!(
                    e,
                    Effect::DeclareAction(ActionKind::Recruit | ActionKind::Employ)
                        | Effect::SearchRecruit
                        | Effect::SearchEmploy { .. }
                )
            });
            if hires && st.cannot_recruit_or_employ(m) {
                return Err(GateReject::Barred(None));
            }
            if st.minions[m.index()].recruited_ally_this_turn
                && mode
                    .effects
                    .contains(&Effect::DeclareAction(ActionKind::Recruit))
                && st.printed_mod(
                    m,
                    cards::Stat::RecruitsUnlockedOncePerTurn,
                    crate::state::PrintedCtx::default(),
                ) > 0
            {
                return Err(GateReject::AlreadyPlayedTurn);
            }
            let inscribed = from.is_some_and(|f| store_used_free(st, f));
            // One political action per minion per turn (rulebook
            // "Political Action"); excludes canceled.
            if mode.effects.contains(&Effect::DeclareAction(
                crate::decision::ActionKind::Political,
            )) {
                if st.minions[m.index()].political_this_turn {
                    return Err(GateReject::AlreadyPoliticalThisTurn);
                }
                if st.seats[seat.index()]
                    .forbidden_political
                    .contains(&ActionId::Card(card))
                {
                    return Err(GateReject::Barred(None));
                }
            }
            // One bleed per minion per turn (rulebook "Bleed").
            if mode
                .effects
                .contains(&Effect::DeclareAction(crate::decision::ActionKind::Bleed))
                && (!st.may_bleed_now(m)
                    || mode.target.is_none_or(|t| t.kind != TargetKind::Seat)
                        && st.bleed_barred(m, st.prey(seat)))
            {
                return Err(GateReject::Barred(None));
            }
            // NRA (spec §3.5.2): one action card per name per minion per turn
            // unless extended; free stored use is not a normal play
            // (ANK 20180627-1).
            if !inscribed
                && mode
                    .effects
                    .iter()
                    .any(|e| matches!(e, Effect::DeclareAction(_)))
                && st.performed_this_turn(m, card) > st.repeats_of(m, card)
            {
                return Err(GateReject::AlreadyPlayedTurn);
            }
            if combat.is_some_and(|c| {
                c.side_of_minion(m).is_some_and(|i| {
                    lib.labels
                        .iter()
                        .any(|l| c.sides[i].barred_labels.contains(l))
                })
            }) {
                return Err(GateReject::Barred(None));
            }
            // Action-card ban covers all action card types (spec §1.4).
            if cards::CardFilter::ActionCard.matches(card) {
                if st.printed_mod(m, cards::Stat::NoActionCards, Default::default()) > 0 {
                    return Err(GateReject::Barred(None));
                }
                if st.bears(m, cards::Modifier::BearerNoActionCards) {
                    return Err(GateReject::Barred(bearer_bar_source(
                        st,
                        m,
                        cards::Modifier::BearerNoActionCards,
                    )));
                }
            }
            // Retainer/equipment bans bar play (LSJ 20050315).
            if (st.no_equipment_or_retainers(m) && lib.types.contains(&CardType::Equipment))
                || (st.no_retainers(m) && lib.types.contains(&CardType::Retainer))
            {
                return Err(GateReject::Barred(None));
            }
            // Equipment ban also bars steal-equipment strikes
            // (LSJ 20050315, LSJ 20010210).
            if st.no_equipment(m)
                && (lib.types.contains(&CardType::Equipment)
                    || mode
                        .effects
                        .iter()
                        .any(|e| e.strike_kind() == Some(cards::StrikeKind::StealEquipment)))
            {
                return Err(GateReject::Barred(None));
            }
            if st.ranged_barred(m, card) {
                return Err(GateReject::Barred(None));
            }
            let x = self.terms_x(seat, card, mode).unwrap_or(0);
            let convictions = cards::conviction_cost(card, mi as u8, x) as usize;
            if convictions > 0
                && !(st.minions[m.index()].is_imbued() && st.convictions(m).len() >= convictions)
            {
                return Err(GateReject::InsufficientConvictions);
            }
            if let Some(c) = combat {
                if let Some(i) = c.side_of_minion(m).or_else(|| {
                    (mode.actor == Actor::OwnOutOfCombat)
                        .then(|| c.side_of(seat))
                        .flatten()
                }) {
                    if !c.allows(st, mode, i) {
                        return Err(GateReject::ConditionNotMet);
                    }
                    // Hardened damage is unpreventable (LSJ 20001114).
                    if let crate::combat::Step::Prevent(p) = c.step {
                        let hard = c.sides[p].pending.hardened;
                        if hard > 0
                            && c.preventable(p) == 0
                            && mode.effects.iter().any(|e| e.prevents())
                        {
                            return Err(GateReject::NoPreventableDamage);
                        }
                    }
                    if let Some(only) = st.hobbled(m) {
                        let moves = mode.effects.iter().any(|e| match e {
                            Effect::Maneuver
                            | Effect::CommittedStrike(_)
                            | Effect::CommittedWeaponStrikePlus(_) => {
                                c.step == crate::combat::Step::DetermineRange
                            }
                            Effect::Press => c.step == crate::combat::Step::Press,
                            _ => false,
                        });
                        if moves && !crate::combat::requires_any(tags, only) {
                            return Err(GateReject::Barred(None));
                        }
                    }
                    // Strike-card ban covers modes with maneuver
                    // (ANK 20210928-2).
                    if (c.sides[i].no_strike_cards_round == Some(c.round)
                        || c.sides[i].no_strike_cards_combat)
                        && mode.effects.iter().any(|e| {
                            e.strike_kind().is_some()
                                || matches!(
                                    e,
                                    Effect::WeaponStrikePlus(_)
                                        | Effect::CommittedWeaponStrikePlus(_)
                                )
                        })
                    {
                        return Err(GateReject::Barred(None));
                    }
                    // Anti-Fortitude strike bars Fortitude prevent cards to
                    // cycle too (LSJ 20050628), not press.
                    let prevention = c.step != crate::combat::Step::Press
                        && mode.effects.iter().any(|e| e.prevents());
                    if c.sides[i].no_fortitude_prevention
                        && prevention
                        && tags.iter().any(|t| t.eq_ignore_ascii_case("for"))
                    {
                        return Err(GateReject::Barred(None));
                    }
                    // Prevention restricted to required Disciplines even to
                    // cycle (LSJ 20050628).
                    if prevention
                        && c.sides[i]
                            .prevention_only_by
                            .is_some_and(|only| !crate::combat::requires_any(tags, only))
                    {
                        return Err(GateReject::Barred(None));
                    }
                    // Anti-vampire strikes skip retainer retargets.
                    if mode.effects.contains(&Effect::AimAtTargetRetainer) {
                        let side = &c.sides[i];
                        let no_retainer = side.strike_source.is_some_and(|cid| {
                            cards::lookup(st.cards[cid.index()].card).is_some_and(|d| {
                                d.abilities.iter().any(|a| {
                                    a.windows.contains(&Window::CombatStrikeDeclaration)
                                        && a.requires.contains(&Requirement::OpponentVampire)
                                })
                            })
                        }) || side.strike_play.is_some_and(|(lib, m)| {
                            cards::lookup(lib).is_some_and(|d| {
                                d.modes[m as usize]
                                    .requires
                                    .contains(&Requirement::OpponentVampire)
                            })
                        });
                        if no_retainer {
                            return Err(GateReject::ConditionNotMet);
                        }
                    }
                }
            }
        }
        if mode
            .requires
            .contains(&Requirement::PlayedActionTargetsActor)
            && !played.zip(actor).is_some_and(|(p, m)| {
                LIBRARY[p.card as usize].types.contains(&CardType::Action)
                    && p.target == Target::Minion(m)
            })
            || mode.requires.contains(&Requirement::PlayedFrenzy)
                && (!played
                    .is_some_and(|p| self.frenzy_on(p.card, p.mode, p.actor, p.target).is_some())
                    || actor.is_some_and(|m| self.frenzy_cancel_barred(m)))
            || mode.requires.contains(&Requirement::PlayedFrenzyOnActor)
                && (!played
                    .zip(actor)
                    .is_some_and(|(p, m)| self.frenzy_on_all(p).contains(&m))
                    || actor.is_some_and(|m| self.frenzy_cancel_barred(m)))
            || mode.requires.contains(&Requirement::PlayedStrikeByOpponent)
                && !played
                    .zip(actor)
                    .is_some_and(|(p, m)| self.strike_card_against(m, p))
            || mode.requires.contains(&Requirement::PlayedByOpposingMinion)
                && !played.zip(actor).is_some_and(|(p, m)| {
                    combat.is_some_and(|c| c.opponent_of(m).is_some_and(|o| p.actor == Some(o)))
                })
            || mode
                .requires
                .contains(&Requirement::PlayedStrikeOrGrappleByOpponent)
                && !played.zip(actor).is_some_and(|(p, m)| {
                    self.strike_card_against(m, p) || self.grapple_card_against(m, p)
                })
            || mode
                .requires
                .contains(&Requirement::PlayedRestrictsStrikesByOpponent)
                && !played
                    .zip(actor)
                    .is_some_and(|(p, m)| self.restricts_strikes_of(m, p))
            || mode
                .requires
                .contains(&Requirement::PlayedAimFrenzyGrappleByOpponent)
                && !played
                    .zip(actor)
                    .is_some_and(|(p, m)| self.aim_frenzy_grapple_against(m, p))
        {
            return Err(GateReject::ConditionNotMet);
        }
        if let (
            Some(Terms::EquipFromHand {
                filter,
                blood_share,
            }),
            Some(m),
        ) = (mode.terms, actor)
        {
            if self
                .equippable_from_hand(seat, m, filter, blood_share)
                .is_empty()
            {
                return Err(GateReject::Term(TermReject::NoEquippableInHand));
            }
        }
        if let (Some(terms), Some(m)) = (mode.terms, actor) {
            let (label, ignore) = match terms {
                Terms::EmployFromHand(l) => (Some(Some(l)), false),
                Terms::EmployFromHandIgnoring(l) => (Some(Some(l)), true),
                Terms::RecruitOrEmployFromHand => (Some(None), false),
                _ => (None, false),
            };
            if let Some(label) = label {
                if self
                    .employable_from_hand_via(seat, m, label, ignore, card)
                    .is_empty()
                {
                    return Err(GateReject::Term(TermReject::NoEmployableInHand(label)));
                }
            }
        }
        if let (Some(Terms::NamedReferendum), Some(m)) = (mode.terms, actor) {
            if self.named_referendums(seat, m, (card, mi as u8)).is_empty() {
                return Err(GateReject::Term(TermReject::NoNamedReferendum));
            }
        }
        // Requires a clan with a younger vampire (RTR 20081119).
        if let (Some(Terms::ChooseYoungerClan), Some(m)) = (mode.terms, actor) {
            if crate::referendum::clans()
                .into_iter()
                .all(|k| st.younger_of_clan(k, m, seat).is_empty())
            {
                return Err(GateReject::Term(TermReject::NoYoungerClanVampire));
            }
        }
        if let (Some(Terms::XBloodIn { min, max }), Some(m)) = (mode.terms, actor) {
            let ctx = PlayCtx::new(seat, card, mi as u8, Some(m), Target::None, 0);
            if self.x_blood_in(&ctx, min, max).is_empty() {
                return Err(GateReject::InsufficientBlood);
            }
        }
        // A political action card cannot be played if its terms cannot be met
        // (LSJ 20100129).
        if let Some(reason) = mode.effects.iter().find_map(|e| match (e, actor) {
            (Effect::CallReferendum(r), Some(m)) => r.infeasible_reason(st, seat, m, mode),
            _ => None,
        }) {
            return Err(GateReject::Referendum(reason));
        }
        Ok(())
    }

    /// Legal targets for `(card, mi, actor)` before per-target terms and pool
    /// affordability checks.
    #[allow(clippy::too_many_arguments)]
    pub(crate) fn play_targets(
        &self,
        seat: SeatId,
        card: u16,
        mi: usize,
        mode: &cards::ModeDef,
        actor: Option<MinionId>,
        action: Option<&crate::actions::ActionCtx>,
        combat: Option<&crate::combat::CombatCtx>,
        referendum: Option<&crate::referendum::ReferendumCtx>,
    ) -> Vec<Target> {
        let st = &self.state;
        let tags = LIBRARY[card as usize].modes[cards::library_mode(card, mi)].tags;
        let shielded = self.clarity_shielded(card, mi, actor);
        let titled_card = cards::requires_non_laibon_title(mode);
        let declares_action = mode
            .effects
            .iter()
            .any(|e| matches!(e, Effect::DeclareAction(_)));
        // Bleed-barred seats also block redirects (PIB 20130711).
        let bleeder = if mode.effects.contains(&Effect::RedirectBleed) {
            action.map(|a| a.acting)
        } else if mode
            .effects
            .contains(&Effect::DeclareAction(crate::decision::ActionKind::Bleed))
        {
            actor
        } else {
            None
        };
        let bars_bleed_at = |t: SeatId| bleeder.is_some_and(|m| st.bleed_barred(m, t));
        let mut targets: Vec<Target> = match mode.target {
            None => vec![Target::None],
            Some(spec) => match spec.kind {
                TargetKind::Uncontrolled => (0..st.seats[seat.index()].uncontrolled.len())
                    .filter(|&i| self.uncontrolled_target_qualifies(seat, spec, actor, i))
                    .map(|i| Target::Uncontrolled(i as u8))
                    .collect(),
                TargetKind::Card => (0..st.cards.len())
                    .map(|i| CardId(i as u32))
                    .filter(|&id| {
                        self.card_target_qualifies(seat, spec, actor, id)
                            && !(mode.effects.iter().any(|e| e.takes_card())
                                && st.contests_itself(id, seat))
                    })
                    .map(Target::Card)
                    .collect(),
                TargetKind::Minion => (0..st.minions.len())
                    .map(|i| MinionId(i as u32))
                    .filter(|&id| {
                        st.minions[id.index()].present()
                            && shielded != Some(id)
                            && !st.shielded_from_master(id, seat, card)
                            && !(declares_action
                                && st.minions[id.index()].owner != seat
                                && st.immune_to_directed(id, tags))
                            // Shun checks printed card (rules-qa 17.4).
                            && !st.shuns_card(id, card)
                            && !(declares_action
                                && st.minions[id.index()].owner != seat
                                && actor.is_some_and(|a| !st.may_direct_at(a, id)))
                            && !(mode.effects.contains(&Effect::EnterCombatWithTarget)
                                && actor.is_some_and(|a| !st.may_rush(a, id)))
                            // Cannot self-contest via control take.
                            && !(mode.effects.iter().any(|e| e.takes_control())
                                && st.controls_vampire_copy(seat, id))
                            && !(titled_card
                                && st.bears(id, cards::Modifier::NoNonLaibonTitleCards))
                            && spec.filter.iter().all(|&r| match r {
                                // Target may meet card clan via play-as-clan
                                // (ANK 20220816-2).
                                Requirement::TargetClan(c)
                                    if LIBRARY[card as usize].clans.contains(&c) =>
                                {
                                    st.meets_clan(id, &[c], actor != Some(id))
                                }
                                Requirement::OtherThanPlayer => actor != Some(id),
                                Requirement::TargetFoughtPlayer => action.is_some_and(|a| {
                                    a.combats.iter().any(|p| {
                                        p.contains(&id)
                                            && actor.is_some_and(|x| x != id && p.contains(&x))
                                    })
                                }),
                                Requirement::YoungerThanPlayer => {
                                    actor.is_some_and(|a| st.younger_by(id, a, seat))
                                }
                                Requirement::SameSectAsPlayer => actor.is_some_and(|a| {
                                    st.sect_of(a).is_some() && st.sect_of(a) == st.sect_of(id)
                                }),
                                Requirement::SameClanAsPlayer => actor.is_some_and(|a| {
                                    let clan = st.minions[a.index()].clan();
                                    clan.is_some() && clan == st.minions[id.index()].clan()
                                }),
                                Requirement::TargetNotOfOpposingController => {
                                    cards::holds_for_minion(
                                        r, st, seat, referendum, actor, id, action,
                                    )
                                }
                                Requirement::TargetFacesAggravatedStrike => {
                                    combat.is_some_and(|c| {
                                        c.side_of_minion(id)
                                            .is_some_and(|i| c.aggravated_strike_on(st, action, i))
                                    })
                                }
                                _ => cards::holds_for_minion(
                                    r,
                                    st,
                                    seat,
                                    referendum,
                                    action.map(|a| a.acting).or(actor),
                                    id,
                                    action,
                                ),
                            })
                            && (!spec.filter.contains(&Requirement::CanAttemptBlock)
                                || self.can_attempt_block(seat, id))
                            && (!spec.filter.contains(&Requirement::TargetOpposingSecond)
                                || self.combat.as_ref().is_some_and(|c| {
                                    c.side_of(seat).is_some_and(|i| {
                                        c.sides[1 - i].second == Some(id)
                                            && st.minions[id.index()].ready()
                                    })
                                }))
                            && (!spec
                                .filter
                                .contains(&Requirement::TargetInCombatWithDamage)
                                || self.combat.as_ref().is_some_and(|c| {
                                    c.side_of_minion(id).is_some_and(|t| {
                                        c.sides[t].pending.total() > 0
                                            && !(c.sides[t].no_fortitude_prevention
                                                && tags
                                                    .iter()
                                                    .any(|g| g.eq_ignore_ascii_case("for")))
                                            && c.sides[t].prevention_only_by.is_none_or(|only| {
                                                crate::combat::requires_any(tags, only)
                                            })
                                    })
                                }))
                    })
                    .map(Target::Minion)
                    .collect(),
                TargetKind::Seat => (0..st.seats.len())
                    .map(|i| SeatId(i as u8))
                    .filter(|&t| {
                        !st.seats[t.index()].ousted
                            && !bars_bleed_at(t)
                            && spec
                                .filter
                                .iter()
                                .all(|&r| cards::holds_for_seat(r, st, seat, action, t))
                            && !(mode
                                .requires
                                .contains(&Requirement::HoldRecipient(cards::Recipient::Target))
                                && !st.may_take_hold(t, card, mode))
                    })
                    .map(Target::Seat)
                    .collect(),
            },
        };
        // Playable with X=0 without a ready matching vampire (LSJ 20050105-1).
        if targets.is_empty() && mode.effects.contains(&Effect::CountersFromTargetCapacity) {
            targets.push(Target::None);
        }
        targets
    }

    pub(crate) fn play_target_terms_ok(
        &self,
        seat: SeatId,
        actor: Option<MinionId>,
        mode: &cards::ModeDef,
        target: Target,
        targets: &[Target],
    ) -> bool {
        self.play_target_terms_reject(seat, actor, mode, target, targets)
            .is_none()
    }

    pub(crate) fn play_target_terms_reject(
        &self,
        seat: SeatId,
        actor: Option<MinionId>,
        mode: &cards::ModeDef,
        target: Target,
        targets: &[Target],
    ) -> Option<TermReject> {
        let st = &self.state;
        let second_needed = match mode.terms {
            Some(Terms::SecondTarget { paired }) => Some(paired),
            _ => None,
        };
        if second_needed.is_some() && targets.len() <= 1 {
            return Some(TermReject::NeedTwoTargets);
        }
        if let (Some(true), Target::Minion(m)) = (second_needed, target) {
            if !targets.iter().any(|&u| match u {
                Target::Minion(q) => q != m && st.same_clan_and_controller(m, q),
                _ => false,
            }) {
                return Some(TermReject::NeedPairedClanTargets);
            }
        }
        if let (Some(Terms::OwnUncontrolled(f)), Target::Minion(m)) = (mode.terms, target) {
            if cards::uncontrolled_picks(st, seat, m, f).is_empty() {
                return Some(TermReject::NoEligibleUncontrolled);
            }
        }
        if let (Some(Terms::UncontrolledSourceAny), Target::Uncontrolled(_)) = (mode.terms, target)
        {
            let slots: usize = st
                .seats
                .iter()
                .filter(|x| !x.ousted)
                .map(|x| x.uncontrolled.len())
                .sum();
            if slots < 2 {
                return Some(TermReject::NeedTwoUncontrolled);
            }
        }
        if let (Some(Terms::OthersAshReferendum), Some(a)) = (mode.terms, actor) {
            let none = (0..st.seats.len() as u8)
                .all(|o| self.others_ash_referendums(seat, a, SeatId(o)).is_empty());
            if none {
                return Some(TermReject::NoEligibleAshReferendum);
            }
        }
        if let (Some(Terms::MinionPicks { filter, min, .. }), Some(a)) = (mode.terms, actor) {
            if self.minion_pick_candidates(seat, a, filter, &[]).len() < min as usize {
                return Some(TermReject::NotEnoughEligibleMinions(min));
            }
        }
        if let Some(Terms::AnyVampireOfClan(clan)) = mode.terms {
            if self.clan_vampires_to_choose(seat, clan).next().is_none() {
                return Some(TermReject::NoEligibleVampireOfClan(clan));
            }
        }
        if let (Some(Terms::CardDestination(h)), Target::Card(c)) = (mode.terms, target) {
            let to = (0..st.minions.len()).map(|i| MinionId(i as u32));
            if !to.into_iter().any(|m| {
                self.card_destination_ok(seat, c, h, m)
                    && actor.is_none_or(|a| st.may_direct_at(a, m))
            }) {
                return Some(TermReject::NoValidDestination);
            }
        }
        if let (
            None,
            Some(Terms::EquipFromHand {
                filter,
                blood_share,
            }),
            Target::Minion(m),
        ) = (actor, mode.terms, target)
        {
            if self
                .equippable_from_hand(seat, m, filter, blood_share)
                .is_empty()
            {
                return Some(TermReject::NoEquippableInHand);
            }
        }
        None
    }

    pub(crate) fn play_target_affordable(
        &self,
        seat: SeatId,
        card: u16,
        mi: usize,
        actor: Option<MinionId>,
        target: Target,
        discount: u8,
    ) -> bool {
        let st = &self.state;
        let pool = st.seats[seat.index()].pool;
        let mut cost = cards::pool_cost(st, seat, card, target);
        let mut blood = cards::blood_cost(st, card, 0);
        if let Some(m) = actor {
            st.printed_cost_off(m, card, mi as u8)
                .apply(&mut cost, &mut blood);
        }
        let on = st.played_on_cost_off(target, actor, card, mi as u8);
        crate::plays::reduce(&mut cost, &mut blood, on);
        let ctx = PlayCtx::new(seat, card, mi as u8, actor, target, 0);
        let (cost, _) = self.with_potential(&ctx, cost, blood, discount);
        // Cost 0 plays stay legal even at <=0 pool.
        cost <= pool.max(0)
    }

    pub(crate) fn play_recruit_discount(
        &self,
        card: u16,
        mi: usize,
        mode: &cards::ModeDef,
        actor: Option<MinionId>,
    ) -> u8 {
        actor.map_or(0, |m| recruit_off(&self.state, (card, mi as u8), mode, m))
    }

    pub(crate) fn meets_clan_and_path(
        &self,
        seat: SeatId,
        card: u16,
        actor: Option<MinionId>,
    ) -> bool {
        let st = &self.state;
        let clans = LIBRARY[card as usize].clans;
        // Clan check includes ready clanmates (for seat cards),
        // play-as-clan, recruit-as, and once-keys (LSJ 20091015).
        if !clans.is_empty() {
            let keys: Vec<cards::MetKey> = clans.iter().map(|&c| cards::MetKey::Clan(c)).collect();
            let ok = match actor {
                Some(m) => {
                    st.meets_clan(m, clans, false)
                        || st.recruits_as_if(m, card)
                        || st.once_key(m, &keys).is_some()
                }
                None => st.minions_of(seat).any(|m| {
                    st.minions[m.index()].ready()
                        && (st.meets_clan(m, clans, true) || st.once_key(m, &keys).is_some())
                }),
            };
            if !ok {
                return false;
            }
        }
        // Path check allows ready follower or once-key (rules-qa 49.7).
        if let Some(path) = LIBRARY[card as usize].path {
            let key = [cards::MetKey::Path(path)];
            let ok = match actor {
                Some(m) => st.follows(m, path) || st.once_key(m, &key).is_some(),
                None => st.minions_of(seat).any(|m| {
                    st.minions[m.index()].ready()
                        && (st.follows(m, path) || st.once_key(m, &key).is_some())
                }),
            };
            if !ok {
                return false;
            }
        }
        true
    }

    #[allow(clippy::too_many_arguments)]
    pub(crate) fn mode_req_holds(
        &self,
        seat: SeatId,
        card: u16,
        from: Option<CardId>,
        mi: usize,
        mode: &cards::ModeDef,
        actor: Option<MinionId>,
        played: Option<&PlayCtx>,
        action: Option<crate::actions::ActionView<'_>>,
        combat: Option<&crate::combat::CombatCtx>,
        referendum: Option<&crate::referendum::ReferendumCtx>,
        as_vampire: Option<cards::AsVampire>,
        waives_needed: bool,
        r: Requirement,
    ) -> bool {
        let st = &self.state;
        // Woken minion ignores unlocked req (rules-qa 96.4).
        let woken_reaction = mode.actor == cards::Actor::ReactingMinion
            && LIBRARY[card as usize].types.contains(&CardType::Reaction)
            && actor.is_some_and(|m| {
                st.pre_woken.contains(&m) || action.is_some_and(|a| a.woken.contains(&m))
            });
        let sorcery_first_round = actor.is_some_and(|m| st.sorcery_first_round(m))
            && is_strike_mode(card, mi as u8)
            && played_disciplines(card, mi as u8)
                .iter()
                .any(|d| d.eq_ignore_ascii_case("tha"));
        (woken_reaction && r == Requirement::ActorUnlocked)
            || (sorcery_first_round && r == Requirement::NotFirstRound)
            || actor
                .is_some_and(|m| cards::plays_as_sect_or_title(st, m, r, Some((card, mi as u8))))
            || actor.is_some_and(|m| cards::meets_once(st, m, mode, r))
            || actor.is_some_and(|m| match r {
                Requirement::AnyOf(alts) => alts.iter().any(|alt| {
                    alt.iter().all(|&q| {
                        cards::plays_as_sect_or_title(st, m, q, Some((card, mi as u8)))
                            || cards::holds_at(
                                q,
                                st,
                                seat,
                                actor,
                                played,
                                action,
                                combat,
                                referendum,
                                waives_needed,
                            )
                    })
                }),
                _ => false,
            })
            || actor.is_some_and(|m| {
                let natural = |q| {
                    cards::plays_as_sect_or_title(st, m, q, Some((card, mi as u8)))
                        || cards::holds_at(
                            q,
                            st,
                            seat,
                            actor,
                            played,
                            action,
                            combat,
                            referendum,
                            waives_needed,
                        )
                };
                st.once_key(m, &cards::any_of_once_keys(r, natural))
                    .is_some()
            })
            || actor.is_none()
                && matches!(
                    r,
                    Requirement::ControlsReadyClan(..)
                        | Requirement::ControlsReadySeraph
                        | Requirement::ControlsReadyBlackHand
                )
                && st
                    .minions_of(seat)
                    .any(|m| st.minions[m.index()].ready() && cards::meets_once(st, m, mode, r))
            || as_vampire.is_some_and(|g| match r {
                Requirement::ActorSectIn(ss) => ss.contains(&g.sect),
                Requirement::ActorCapacityAtLeast(n) => g.capacity >= n,
                Requirement::ActorVampire => true,
                Requirement::ActingAllyOrYounger => {
                    action.is_some_and(|a| st.ally_or_younger(a.acting, g.capacity, seat))
                }
                _ => false,
            })
            || matches!(
                r,
                Requirement::HandHas(f, n)
                    if from.is_some()
                        && f.matches(card)
                        && st.hand_picks(seat, f).len() >= n.saturating_sub(1) as usize
            )
            || !actor.is_some_and(|m| cards::title_dormant_as_camarilla(st, m, mode, r))
                && cards::holds_at(
                    r,
                    st,
                    seat,
                    actor,
                    played,
                    action,
                    combat,
                    referendum,
                    waives_needed,
                )
    }

    #[allow(clippy::too_many_arguments)]
    pub(crate) fn mode_requires_hold(
        &self,
        seat: SeatId,
        card: u16,
        from: Option<CardId>,
        mi: usize,
        mode: &cards::ModeDef,
        actor: Option<MinionId>,
        played: Option<&PlayCtx>,
        action: Option<crate::actions::ActionView<'_>>,
        combat: Option<&crate::combat::CombatCtx>,
        referendum: Option<&crate::referendum::ReferendumCtx>,
        as_vampire: Option<cards::AsVampire>,
        waives_needed: bool,
    ) -> bool {
        mode.requires.iter().all(|&r| {
            self.mode_req_holds(
                seat,
                card,
                from,
                mi,
                mode,
                actor,
                played,
                action,
                combat,
                referendum,
                as_vampire,
                waives_needed,
                r,
            )
        })
    }

    /// Shared per-mode legality gates checked by `play_options_in`,
    /// `reaction_mode_playable`, and `explain::diagnose_mode`.
    #[allow(clippy::too_many_arguments)]
    pub(crate) fn mode_common_gates(
        &self,
        action: Option<&crate::actions::ActionCtx>,
        combat: Option<&crate::combat::CombatCtx>,
        referendum: Option<&crate::referendum::ReferendumCtx>,
        seat: SeatId,
        card: u16,
        mi: usize,
        mode: &cards::ModeDef,
        actor: Option<MinionId>,
    ) -> Result<(), GateReject> {
        let st = &self.state;
        let lib = &LIBRARY[card as usize];
        let tags = lib.modes[cards::library_mode(card, mi)].tags;
        let reaction = lib.types.contains(&CardType::Reaction);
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
            return Err(GateReject::AlreadyPlayedGame);
        }
        let last = st.seats[seat.index()].previous_turn;
        if mode.requires.contains(&Requirement::NotPlayedThisTurn) && st.turn_played.contains(&card)
            || mode.requires.contains(&Requirement::NotPlayedByYouLastTurn)
                && st.seats[seat.index()]
                    .played_at
                    .0
                    .iter()
                    .any(|&(c, t)| LIBRARY[c as usize].name == lib.name && t == last)
        {
            return Err(GateReject::AlreadyPlayedTurn);
        }
        if st.barred_this_turn.contains(&card) {
            return Err(GateReject::Barred(None));
        }
        if let Some(m) = actor {
            if st.bars_playing(m, card) || !st.tether_holds(m) {
                return Err(GateReject::Barred(None));
            }
            // Checks mode's played Disciplines against Discipline bans (D29).
            let any = st.bears(m, cards::Modifier::BearerCannotPlayDisciplines);
            let superior = st.bears(m, cards::Modifier::BearerCannotPlaySuperior);
            if (any || superior)
                && tags.iter().any(|t| {
                    cards::is_discipline(t) && (any || t.chars().all(|c| c.is_ascii_uppercase()))
                })
            {
                let modifier = if any {
                    cards::Modifier::BearerCannotPlayDisciplines
                } else {
                    cards::Modifier::BearerCannotPlaySuperior
                };
                return Err(GateReject::Barred(bearer_bar_source(st, m, modifier)));
            }
            if st.bears(m, cards::Modifier::BearerPlaysNoCards) {
                return Err(GateReject::Barred(bearer_bar_source(
                    st,
                    m,
                    cards::Modifier::BearerPlaysNoCards,
                )));
            }
            if reaction && st.bears(m, cards::Modifier::BearerNoReactions) {
                return Err(GateReject::Barred(bearer_bar_source(
                    st,
                    m,
                    cards::Modifier::BearerNoReactions,
                )));
            }
            if reaction
                && st.minions[m.index()].is_vampire()
                && st.bears(m, cards::Modifier::BearerBlocksAndReactsOnlyWhenTargeted)
                && !action.is_some_and(|a| {
                    a.directed_seat(st).is_some() && a.target_minions().any(|t| t == m)
                })
            {
                return Err(GateReject::Barred(bearer_bar_source(
                    st,
                    m,
                    cards::Modifier::BearerBlocksAndReactsOnlyWhenTargeted,
                )));
            }
        }
        // Clarity shield bars Dominate/Presence reactions (LSJ 20010621)
        // outside polling and superior combat foes.
        if let Some((v, superior)) = action.and_then(|a| a.clarity) {
            let dom_pre = tags
                .iter()
                .any(|t| t.eq_ignore_ascii_case("dom") || t.eq_ignore_ascii_case("pre"));
            let as_reaction =
                reaction && !matches!(mode.actor, Actor::ActingMinion | Actor::OtherOwnMinion);
            let polling = referendum.is_some_and(|r| r.step == crate::referendum::RefStep::Polling);
            let opposing = superior
                && combat.is_some_and(|c| {
                    c.side_of_minion(v)
                        .is_some_and(|i| actor == Some(c.sides[1 - i].minion))
                });
            if dom_pre && (as_reaction && !polling || opposing) {
                return Err(GateReject::Barred(None));
            }
        }
        if cards::requires_non_laibon_title(mode)
            && action.is_some_and(|a| st.bears(a.acting, cards::Modifier::NoNonLaibonTitleCards))
        {
            return Err(GateReject::Barred(None));
        }
        // `aus_unlocked` allows Auspex reactions only.
        if let (Some(m), Some(a)) = (actor, action) {
            if st.minions[m.index()].locked
                && !a.woken.contains(&m)
                && a.aus_unlocked.contains(&m)
                && a.seat != seat
                && !mode.requires.contains(&Requirement::LockedActor)
                && !mode.requires.contains(&Requirement::MayBeLocked)
                && !tags.iter().any(|t| t.eq_ignore_ascii_case("aus"))
            {
                return Err(GateReject::ConditionNotMet);
            }
        }
        if mode.requires.contains(&Requirement::CanAttemptBlock)
            && !actor.is_some_and(|m| self.can_attempt_block(seat, m))
            || mode.requires.contains(&Requirement::CanAttemptBlockLocked)
                && !actor.is_some_and(|m| self.can_attempt_block_with(seat, m, true))
            || mode.requires.contains(&Requirement::CanAttemptBlockAnyone)
                && !actor.is_some_and(|m| self.can_attempt_block_anyone(seat, m))
        {
            return Err(GateReject::CanAttemptBlock);
        }
        Ok(())
    }

    /// Shared minion-actor gates checked by `play_options_in`,
    /// `reaction_mode_playable`, and `explain::diagnose_mode`.
    #[allow(clippy::too_many_arguments)]
    pub(crate) fn mode_actor_gates(
        &self,
        action: Option<&crate::actions::ActionCtx>,
        combat: Option<&crate::combat::CombatCtx>,
        seat: SeatId,
        card: u16,
        from: Option<CardId>,
        mi: usize,
        mode: &cards::ModeDef,
        m: MinionId,
        as_vampire: Option<cards::AsVampire>,
    ) -> Result<(), GateReject> {
        let st = &self.state;
        // Virtual ash lend plays at basic (LSJ 20020426); store-lent
        // Discipline applies only via that store (LSJ 20051114).
        let lent = lent_by_source(st, from, m, card, mi);
        if !cards::has_disciplines(st, m, card, mi) && !lent {
            return Err(GateReject::MissingDiscipline);
        }
        let inscribed = from.is_some_and(|f| store_used_free(st, f));
        if inscribed && !lent {
            return Err(GateReject::MissingDiscipline);
        }
        let lib = &LIBRARY[card as usize];
        let name = lib.name;
        let hit = |v: &[(MinionId, &str)]| v.iter().any(|&(a, n)| a == m && n == name);
        let limited = match mode.limit {
            None => false,
            Some(Limit::PerRound) => combat.is_some_and(|c| hit(&c.played_round)),
            Some(Limit::NotAfterLastRound) => combat.is_some_and(|c| hit(&c.played_last_round)),
            Some(Limit::PerCombat) => combat.is_some_and(|c| hit(&c.played_combat)),
            Some(Limit::OnePerCombat) => {
                combat.is_some_and(|c| c.played_combat.iter().any(|&(_, n)| n == name))
            }
            Some(Limit::PerCombatThisMode) => {
                combat.is_some_and(|c| c.played_combat_modes.contains(&(m, card, mi as u8)))
            }
            Some(Limit::PerAction) => action.is_some_and(|a| hit(&a.played)),
            Some(Limit::PerExchange) => combat.is_some_and(|c| hit(&c.played_exchange)),
            Some(Limit::OnePerAction) => {
                action.is_some_and(|a| a.played.iter().any(|&(_, n)| n == name))
            }
            Some(Limit::OnePerActionThisMode) => {
                action.is_some_and(|a| a.played_modes.contains(&(card, mi as u8)))
            }
            Some(Limit::BetweenUnlockPhases) => {
                st.minions[m.index()].played_since_unlock.contains(&card)
            }
            Some(Limit::PerTurn) => st.turn_plays.contains(&(m, card)),
            Some(
                Limit::PerPhaseEach
                | Limit::PerPhaseEachTarget
                | Limit::PerReferendum
                | Limit::PerReferendumCard
                | Limit::PerReferendumEachUser
                | Limit::PerReferendumEachSeat
                | Limit::PerActionCard
                | Limit::PerCombatCard
                | Limit::PerRoundCard
                | Limit::PerTurnCard
                | Limit::PerGame
                | Limit::TwicePerCombat,
            ) => false,
        };
        // Modifiers/reactions once per name per action (spec §1.8.3;
        // ANK 20190104); free stored use is no normal play (ANK 20180627-1).
        let once = !inscribed
            && combat.is_none()
            && once_per_action(card)
            && action.is_some_and(|a| hit(&a.played));
        if limited || once {
            return Err(if once {
                GateReject::AlreadyUsedAction
            } else {
                match mode.limit {
                    Some(
                        Limit::PerRound
                        | Limit::PerRoundCard
                        | Limit::NotAfterLastRound
                        | Limit::PerCombat
                        | Limit::PerCombatCard
                        | Limit::OnePerCombat
                        | Limit::PerCombatThisMode
                        | Limit::TwicePerCombat
                        | Limit::PerExchange,
                    ) => GateReject::AlreadyUsedCombat,
                    Some(
                        Limit::PerAction
                        | Limit::PerActionCard
                        | Limit::OnePerAction
                        | Limit::OnePerActionThisMode,
                    ) => GateReject::AlreadyUsedAction,
                    Some(Limit::PerGame) => GateReject::AlreadyPlayedGame,
                    Some(
                        Limit::PerTurn
                        | Limit::PerTurnCard
                        | Limit::BetweenUnlockPhases
                        | Limit::PerPhaseEach
                        | Limit::PerPhaseEachTarget
                        | Limit::PerReferendum
                        | Limit::PerReferendumCard
                        | Limit::PerReferendumEachUser
                        | Limit::PerReferendumEachSeat,
                    )
                    | None => GateReject::AlreadyPlayedTurn,
                }
            });
        }
        let opponent = combat.and_then(|c| c.side_of_minion(m).map(|i| c.sides[1 - i].minion));
        let barred = st.printed_mod(
            m,
            cards::Stat::CannotPlay,
            crate::state::PrintedCtx {
                card: Some((card, mi as u8)),
                opponent,
                // Dual card barred only as reaction (rules-digest D18).
                reacting: action.is_none_or(|a| a.acting != m),
                ..Default::default()
            },
        );
        if barred > 0
            || self.discipline_barred(m, card, mi as u8)
            || st.barred_for_minion.contains(&(m, card))
            || action.is_some_and(|a| a.barred_for_minion.contains(&(m, card)))
            || action.is_none() && combat.is_some_and(|c| c.barred_for_minion.contains(&(m, card)))
        {
            return Err(GateReject::Barred(None));
        }
        let x = self.terms_x(seat, card, mode).unwrap_or(0);
        let ctx = PlayCtx::new(seat, card, mi as u8, Some(m), Target::None, x);
        let (pool, blood) = self.play_cost(&ctx);
        let (pool, blood) = self.with_potential(&ctx, pool, blood, 0);
        // Allies cannot pay blood (spec §5.5.1) or play political actions
        // unless acting as a vampire.
        if st.minions[m.index()].is_ally() && as_vampire.is_none() {
            let toll = self.strike_card_toll(m, card, mi as u8, cards::Target::None)
                + self.intercept_toll(card, mi as u8);
            if blood.saturating_sub(toll) > 0 {
                return Err(GateReject::AllyCannotPayBlood);
            }
            if lib
                .types
                .contains(&crate::library::CardType::PoliticalAction)
            {
                return Err(GateReject::RequiresVampire);
            }
        }
        // Unlock toll must be payable from pool (D3).
        if pool > st.seats[seat.index()].pool
            && self.unlock_toll(mode.effects, Some(m), Target::None, None, &[]) > 0
        {
            return Err(GateReject::InsufficientPool);
        }
        // Card-required blood burn beyond cost (ANK 20210226).
        let beyond = mode
            .requires
            .iter()
            .find_map(|r| match r {
                Requirement::ActorBloodAtLeast(n) => Some(*n),
                _ => None,
            })
            .unwrap_or(0)
            + if lent {
                0
            } else {
                cards::paid_discipline_blood(st, m, card, mi).unwrap_or(0)
            }
            + match self.title_grant(&ctx) {
                Some((b, false)) => b,
                _ => 0,
            };
        if blood + beyond > st.minions[m.index()].blood {
            return Err(GateReject::InsufficientBlood);
        }
        Ok(())
    }

    fn store_play_allowed(
        &self,
        seat: SeatId,
        card: u16,
        from: Option<CardId>,
        mi: usize,
        actor: Option<MinionId>,
    ) -> bool {
        let st = &self.state;
        match (from, actor) {
            (Some(loc), _) => store_allows_actor(st, seat, loc, card, mi as u8, actor),
            (None, Some(m)) if cards::stored_use_source(st, m).is_some() => {
                let needs_vampire = LIBRARY[card as usize].modes[cards::library_mode(card, mi)]
                    .tags
                    .iter()
                    .any(|t| cards::is_requirement_tag(t))
                    || cards::blood_cost(st, card, 0) > 0;
                !needs_vampire || cards::plays_hand_card_as_vampire(st, m, card, mi)
            }
            _ => true,
        }
    }

    /// Whether `card`'s reaction `mode` is playable by `actor` under `action`
    /// (for reachability checks; shares `play_options_in`'s legality gates).
    #[allow(clippy::too_many_arguments)]
    pub(crate) fn reaction_mode_playable(
        &self,
        action: crate::actions::ActionView<'_>,
        seat: SeatId,
        card: u16,
        from: Option<CardId>,
        mi: usize,
        mode: &cards::ModeDef,
        actor: Option<MinionId>,
        waives_needed: bool,
    ) -> bool {
        let st = &self.state;
        let Some(def) = cards::lookup(card) else {
            return false;
        };
        if def.out_of_turn && st.seats[seat.index()].out_of_turn.is_some()
            || !self.store_play_allowed(seat, card, from, mi, actor)
            || actor.is_some_and(|m| !store_allows_minion(st, seat, from, card, m))
            || self
                .mode_common_gates(Some(&*action), None, None, seat, card, mi, mode, actor)
                .is_err()
            || !self.meets_clan_and_path(seat, card, actor)
        {
            return false;
        }
        let as_vampire = actor.and_then(|m| cards::plays_card_as_vampire(st, m, card, mi));
        if let Some(m) = actor {
            if self
                .mode_actor_gates(
                    Some(&*action),
                    None,
                    seat,
                    card,
                    from,
                    mi,
                    mode,
                    m,
                    as_vampire,
                )
                .is_err()
            {
                return false;
            }
        }
        let ctx = PlayCtx::new(seat, card, mi as u8, actor, Target::None, 0);
        let (pool, blood) = self.play_cost(&ctx);
        let (pool, _) = self.with_potential(&ctx, pool, blood, 0);
        if pool > st.seats[seat.index()].pool.max(0) {
            return false;
        }
        self.mode_requires_hold(
            seat,
            card,
            from,
            mi,
            mode,
            actor,
            None,
            Some(action),
            None,
            None,
            as_vampire,
            waives_needed,
        )
    }

    pub(crate) fn master_request(&self) -> DecisionRequest {
        let s = self.state.active;
        let mut options = vec![Choice::Pass];
        let (windows, _) = self.play_windows_for(WindowLabel::MasterPhase, s);
        if !windows.is_empty() {
            options.extend(self.play_options(s, &windows, None));
            // Rulebook "Red List": mark another's Red List minion.
            options.extend(
                self.red_list_markable(s)
                    .into_iter()
                    .map(Choice::ChooseMinion),
            );
        }
        options.extend(self.ability_options(s, Window::MasterPhase));
        options.extend(self.any_impulse_options(s));
        // Mandatory master riders prevent passing (spec §1.1.2).
        let due = self.master_dues();
        let printed = self.master_printed_dues();
        if !due.is_empty() || !printed.is_empty() {
            options.retain(|o| *o != Choice::Pass);
            options.extend(due.into_iter().map(|c| Choice::ResolveRider { card: c.0 }));
            options.extend(
                printed
                    .into_iter()
                    .map(|minion| Choice::ResolvePrinted { minion }),
            );
        }
        DecisionRequest::new(s, WindowLabel::MasterPhase, options)
    }

    pub(crate) fn red_list_markable(&self, s: SeatId) -> Vec<MinionId> {
        let st = &self.state;
        (0..st.minions.len())
            .map(|i| MinionId(i as u32))
            .filter(|&m| {
                let v = &st.minions[m.index()];
                v.present()
                    && v.owner != s
                    && st.is_red_list(m)
                    && !st.red_list_marks.contains(&(s, m))
            })
            .collect()
    }

    pub(crate) fn master_apply(&mut self, choice: &Choice) {
        match choice {
            Choice::Pass => self.open_phase_rotation(Flow::MasterPhase),
            Choice::ChooseMinion(m) => {
                let s = self.state.active;
                self.state.spend_mpa(s);
                self.state.red_list_marks.push((s, *m));
                self.flow = Flow::MasterPhase;
            }
            Choice::Play {
                card,
                mode,
                actor,
                target,
            } => {
                let s = self.state.active;
                self.state.spend_mpa(s);
                // Played as announced, canceled or not.
                self.state.seats[s.index()].master_played = true;
                self.announce_play(s, *card, *mode, *actor, *target, Flow::MasterPhase);
            }
            Choice::UseAbility {
                source,
                ability,
                actor,
                target,
            } => {
                let s = self.state.active;
                if !self.use_ability(s, *source, *ability, *actor, *target, Flow::MasterPhase) {
                    self.flow = Flow::MasterPhase;
                }
            }
            Choice::ResolveRider { card } => {
                let (s, id) = (self.state.active, CardId(*card));
                self.state.seats[s.index()].master_resolved.push(id);
                self.flow = Flow::MasterPhase;
                let def = cards::lookup(self.state.cards[id.index()].card).expect("definition");
                let outer = self.begin_cause(Cause::Effect(Source::Card(id)));
                for r in def
                    .riders
                    .iter()
                    .filter(|r| r.hook == Hook::MasterPhaseStart)
                {
                    for e in r.effects {
                        match *e {
                            Effect::LockOldestOfClan(clan) => {
                                self.interrupts.push(Interrupt::MinionOf {
                                    seat: s,
                                    of: s,
                                    purpose: crate::draws::MinionPurpose::LockOldest(
                                        clan,
                                        self.state.cards[id.index()].owner,
                                    ),
                                });
                            }
                            Effect::AddHostBlood(n) => {
                                if let Some(h) = self.state.cards[id.index()].bearer() {
                                    self.state.gain_blood(h, n);
                                }
                            }
                            Effect::BurnSelf => self.burn_card_in_play(id),
                            // Controller chooses (ANK 20220503).
                            Effect::HostBurnsBloodOrIsBurned(n) => {
                                if let Some(h) = self.state.cards[id.index()].host {
                                    self.interrupts.push(Interrupt::BloodOrBurned {
                                        seat: self.state.minions[h.index()].owner,
                                        minion: h,
                                        n,
                                        card: None,
                                    });
                                }
                            }
                            other => unreachable!("not a master-phase rider effect: {other:?}"),
                        }
                    }
                }
                self.end_cause(outer);
            }
            Choice::ResolvePrinted { minion } => {
                let (s, m) = (self.state.active, *minion);
                self.state.seats[s.index()]
                    .master_resolved_minions
                    .0
                    .push(m);
                self.flow = Flow::MasterPhase;
                let outer = self.begin_cause(Cause::Effect(Source::Minion(m)));
                for r in self.printed_riders(m, Hook::MasterPhaseStart, Some(s)) {
                    for e in r.effects {
                        match *e {
                            // Controller chooses (LSJ 20010627).
                            Effect::NamedOntoHostElseDamage { name, damage } => {
                                self.interrupts.push(Interrupt::NamedOntoOrDamage {
                                    seat: s,
                                    minion: m,
                                    card: crate::state::find_library(name),
                                    damage,
                                });
                            }
                            // Controller chooses, torpor too (LSJ 20011022).
                            Effect::DiscardOfElseLockHost(of) => {
                                self.interrupts.push(Interrupt::LockOrDiscard {
                                    seat: s,
                                    minion: m,
                                    of: Some(of),
                                });
                            }
                            other => unreachable!("not a printed master-phase effect: {other:?}"),
                        }
                    }
                }
                self.end_cause(outer);
            }
            other => unreachable!("illegal master phase choice {other:?}"),
        }
    }

    /// Cards `seat` may play from hand, stores, ash heaps, or library.
    pub fn virtual_hand(&self, seat: SeatId) -> Vec<(u16, Option<CardId>)> {
        self.virtual_hand_probing(seat, None)
    }

    /// [`Engine::virtual_hand`], plus probed ash heap when checking
    /// immediate ash-play cards.
    fn virtual_hand_probing(
        &self,
        seat: SeatId,
        probe: Option<AshProbe>,
    ) -> Vec<(u16, Option<CardId>)> {
        let st = &self.state;
        let mut out: Vec<(u16, Option<CardId>)> = st.seats[seat.index()]
            .hand
            .iter()
            .map(|&c| (c, None))
            .collect();
        for (ci, c) in st.cards.iter().enumerate() {
            let id = CardId(ci as u32);
            if c.present()
                && st.card_controller(id) == seat
                && store_markers(st, id).iter().any(|e| {
                    matches!(
                        e,
                        Effect::PlayableFromStore(_)
                            | Effect::BearerAimStore
                            | Effect::BearerStore(_)
                            | Effect::VampiresPlayStoredAsIf { .. }
                            | Effect::BearerUsesStoredAsIf { .. }
                    )
                })
            {
                out.extend(c.stored.iter().map(|&s| (s, Some(id))));
            }
        }
        for m in st.minions_of(seat) {
            if let Some(id) = cards::stored_use_source(st, m) {
                out.extend(st.cards[id.index()].stored.iter().map(|&s| (s, Some(id))));
            }
        }
        for m in st.minions_of(seat) {
            let from = crate::state::minion_store(m);
            out.extend(
                st.minions[m.index()]
                    .stored
                    .0
                    .iter()
                    .map(|&c| (c, Some(from))),
            );
        }
        // Ash-heap convictions during own unlock phase (rulebook
        // "Appendix: Imbued Rules" 2).
        if seat == st.active && st.unlock_phase {
            out.extend(
                crate::state::distinct(&st.seats[seat.index()].ash, |c| {
                    LIBRARY[c as usize].types.contains(&CardType::Conviction)
                })
                .into_iter()
                .map(|c| (c, Some(crate::state::ASH_UNLOCK))),
            );
        }
        let vestgeir = st.minions_of(seat).any(|m| {
            st.printed_mod(
                m,
                cards::Stat::PlaysPoliticalFromOthersAsh,
                Default::default(),
            ) > 0
        });
        if vestgeir {
            for o in (0..st.seats.len())
                .map(|i| SeatId(i as u8))
                .filter(|&o| o != seat)
            {
                out.extend(
                    crate::state::distinct(&st.seats[o.index()].ash, |c| {
                        LIBRARY[c as usize]
                            .types
                            .contains(&CardType::PoliticalAction)
                    })
                    .into_iter()
                    .map(|c| (c, Some(crate::state::ash_of(o)))),
                );
            }
        }
        if let Some((m, card)) = st.seats[seat.index()].next_from_ash.0 {
            if st.seats[seat.index()].ash.contains(&card)
                && st.minions[m.index()].present()
                && st.minions[m.index()].owner == seat
            {
                out.push((card, Some(crate::state::ASH_NEXT_ACTION)));
            }
        }
        if st.printed_in_play(cards::Stat::PlaysFromOwnAsh) {
            out.extend(
                crate::state::distinct(&st.seats[seat.index()].ash, |c| {
                    st.minions_of(seat).any(|m| st.plays_from_own_ash(m, c))
                })
                .into_iter()
                .map(|c| (c, Some(crate::state::ASH_GRANTED))),
            );
        }
        if let Some(c) = self.combat.as_ref() {
            out.extend(
                c.sides
                    .iter()
                    .filter(|side| side.seat == seat)
                    .filter_map(|side| side.library_aim)
                    .map(|card| (card, Some(crate::state::LIBRARY_PLAY))),
            );
        }
        let mirror = match probe {
            Some(AshProbe::Mirror(o)) => Some(o),
            _ => st.seats[seat.index()].mirror_play.0,
        };
        if let Some(o) = mirror {
            out.extend(
                crate::state::distinct(&st.seats[o.index()].ash, |c| {
                    LIBRARY[c as usize].types.contains(&CardType::Combat)
                })
                .into_iter()
                .map(|c| (c, Some(crate::state::mirror_of(o)))),
            );
        }
        if st.seats[seat.index()].ash_combat_play || probe == Some(AshProbe::Own) {
            let ash = &st.seats[seat.index()].ash;
            out.extend(
                crate::state::distinct(ash, |c| {
                    LIBRARY[c as usize].types.contains(&CardType::Combat)
                })
                .into_iter()
                .map(|c| (c, Some(crate::state::ASH_PLAY))),
            );
        }
        out
    }

    pub(crate) fn may_direct(&self, seat: SeatId, actor: MinionId, target: Target) -> bool {
        match target {
            Target::Minion(t) => {
                self.state.minions[t.index()].owner == seat || self.state.may_direct_at(actor, t)
            }
            _ => true,
        }
    }

    /// Whether `actor` may direct `ability`'s action at `target`
    /// (rules-qa 131.8).
    pub(super) fn may_direct_ability(
        &self,
        seat: SeatId,
        actor: MinionId,
        target: Target,
        ability: &cards::ModeDef,
    ) -> bool {
        self.may_direct(seat, actor, target)
            && match target {
                Target::Minion(t) => {
                    let ds: Vec<&str> = cards::ability_disciplines(ability).collect();
                    self.state.minions[t.index()].owner == seat
                        || !self.state.immune_to_directed(t, &ds)
                }
                _ => true,
            }
    }

    pub(super) fn reaction_surcharge(&self, card: u16, mode: u8) -> u8 {
        match &self.action {
            Some(a) if LIBRARY[card as usize].types.contains(&CardType::Reaction) => {
                a.reaction_surcharge + self.intercept_toll(card, mode)
            }
            _ => 0,
        }
    }

    pub(super) fn intercept_toll(&self, card: u16, mode: u8) -> u8 {
        let Some(a) = self
            .action
            .as_ref()
            .filter(|a| a.intercept_reaction_toll > 0)
        else {
            return 0;
        };
        let Some(def) = cards::lookup(card) else {
            return 0;
        };
        let types = LIBRARY[card as usize].types;
        let effects = if types.contains(&CardType::Reaction) {
            def.modes.get(mode as usize).map(|m| m.effects)
        } else if types.contains(&CardType::Power) {
            def.abilities.get(mode as usize).map(|m| m.effects)
        } else {
            None
        };
        if effects.is_some_and(cards::grants_intercept) {
            a.intercept_reaction_toll
        } else {
            0
        }
    }

    /// Equippable hand cards for `m`, with optional pool-in-blood share.
    pub(crate) fn equippable_from_hand(
        &self,
        seat: SeatId,
        m: MinionId,
        filter: cards::CardFilter,
        blood_share: bool,
    ) -> Vec<(u16, u8)> {
        let st = &self.state;
        distinct(&st.seats[seat.index()].hand, |_| true)
            .into_iter()
            .filter(|&card| {
                let mut pool = cards::pool_cost(st, seat, card, Target::Minion(m));
                let mut blood = cards::blood_cost(st, card, 0);
                st.printed_cost_off(m, card, 0).apply(&mut pool, &mut blood);
                // Concealable weapon cap reads live cost (LSJ 20040701),
                // before announced reductions (LSJ 20080125).
                let cheap = filter != cards::CardFilter::ConcealableWeapon || pool < 3;
                let discount = st.equip_discount(m, card);
                crate::plays::reduce(&mut pool, &mut blood, discount);
                let have = st.minions[m.index()].blood;
                let share = if blood_share {
                    (pool as u8 / 2).min(have.saturating_sub(blood)) as i32
                } else {
                    0
                };
                filter.matches(card)
                    && cheap
                    && cards::lookup(card).is_some()
                    && self.equip_requirements_met(m, card)
                    && have >= blood
                    && st.seats[seat.index()].pool >= pool - share
            })
            .flat_map(|card| {
                version_modes(card, self.equip_versions(m, card))
                    .into_iter()
                    .map(move |mode| (card, mode))
            })
            .collect()
    }

    /// Non-location equipment in ash heaps `m` can equip with reductions
    /// (LSJ 20040518; TOM 19960130).
    pub(crate) fn ash_equipment_for(&self, m: MinionId) -> Vec<(SeatId, u16)> {
        let st = &self.state;
        (0..st.seats.len())
            .map(|i| SeatId(i as u8))
            .filter(|s| !st.seats[s.index()].ousted)
            .flat_map(|s| {
                distinct(&st.seats[s.index()].ash, |c| {
                    cards::CardFilter::EquipmentWithout(&[Label::Location]).matches(c)
                        && cards::lookup(c).is_some()
                        && self.equip_requirements_met(m, c)
                        && self.payable_from_ash(m, s, c)
                        && !self.once_played_out(c)
                })
                .into_iter()
                .map(move |c| (s, c))
            })
            .collect()
    }

    fn payable_from_ash(&self, m: MinionId, from: SeatId, card: u16) -> bool {
        let seat = self.state.minions[m.index()].owner;
        let ctx = crate::actions::found_play(seat, m, card, crate::copies::CopyId::NONE);
        let ash = if from == seat { 1 } else { -1 };
        self.payable_adjusted(&ctx, ash, false)
    }

    fn net_hand_equip_cost(&self, seat: SeatId, m: MinionId, card: u16) -> (i32, u8) {
        let st = &self.state;
        let mut pool = cards::pool_cost(st, seat, card, Target::Minion(m));
        let mut blood = cards::blood_cost(st, card, 0);
        st.printed_cost_off(m, card, 0).apply(&mut pool, &mut blood);
        crate::plays::reduce(&mut pool, &mut blood, st.equip_discount(m, card));
        (pool, blood)
    }

    /// Max blood share of `card`'s pool cost (half, rounded down).
    pub(super) fn blood_share_max(&self, seat: SeatId, m: MinionId, card: u16) -> u8 {
        let (pool, blood) = self.net_hand_equip_cost(seat, m, card);
        let have = self.state.minions[m.index()].blood.saturating_sub(blood);
        (pool.max(0) as u8 / 2).min(have)
    }

    pub(super) fn blood_share_min(&self, seat: SeatId, m: MinionId, card: u16) -> u8 {
        let (pool, _) = self.net_hand_equip_cost(seat, m, card);
        (pool - self.state.seats[seat.index()].pool).max(0) as u8
    }

    /// Hand retainers `m` can employ; `ignore` drops clan/Discipline
    /// checks on basic mode only (LSJ 20080803).
    pub(crate) fn employable_from_hand(
        &self,
        seat: SeatId,
        m: MinionId,
        filter: Option<cards::CardFilter>,
        ignore: bool,
    ) -> Vec<(u16, u8)> {
        self.employable_from(
            seat,
            m,
            filter,
            ignore,
            crate::decision::Zone::Hand,
            0,
            None,
        )
    }

    /// Like `employable_from_hand`, also honoring Disciplines `via`
    /// was played with (LSJ 20080205-2).
    pub(crate) fn employable_from_hand_via(
        &self,
        seat: SeatId,
        m: MinionId,
        filter: Option<cards::CardFilter>,
        ignore: bool,
        via: u16,
    ) -> Vec<(u16, u8)> {
        self.employable_from(
            seat,
            m,
            filter,
            ignore,
            crate::decision::Zone::Hand,
            0,
            Some(via),
        )
    }

    /// Employ/recruit (pool, blood) cost after printed reductions
    /// and surcharges (before `blood_if_any`).
    pub(crate) fn employ_cost(&self, seat: SeatId, m: MinionId, card: u16, mode: u8) -> (i32, u8) {
        let st = &self.state;
        let mut pool = cards::pool_cost(st, seat, card, Target::Minion(m));
        let mut blood = cards::blood_cost(st, card, 0);
        st.printed_cost_off(m, card, mode)
            .apply(&mut pool, &mut blood);
        (pool, blood + self.card_surcharge(m, card, mode, 0))
    }

    /// Like `employable_from_hand`, searching `zone` with `off` discount.
    #[allow(clippy::too_many_arguments)]
    pub(crate) fn employable_from(
        &self,
        seat: SeatId,
        m: MinionId,
        filter: Option<cards::CardFilter>,
        ignore: bool,
        zone: crate::decision::Zone,
        off: u8,
        via: Option<u16>,
    ) -> Vec<(u16, u8)> {
        let st = &self.state;
        let mut out = Vec::new();
        if st.cannot_recruit_or_employ(m) {
            return out;
        }
        let pile = match zone {
            crate::decision::Zone::Library => &st.seats[seat.index()].library,
            crate::decision::Zone::AshHeap => &st.seats[seat.index()].ash,
            crate::decision::Zone::Hand => &st.seats[seat.index()].hand,
        };
        for card in distinct(pile, |_| true) {
            let lib = &LIBRARY[card as usize];
            let fits = match filter {
                Some(f) => lib.types.contains(&CardType::Retainer) && f.matches(card),
                None => {
                    lib.types.contains(&CardType::Retainer) || lib.types.contains(&CardType::Ally)
                }
            };
            if !fits || (st.no_retainers(m) && lib.types.contains(&CardType::Retainer)) {
                continue;
            }
            let Some(def) = cards::lookup(card) else {
                continue;
            };
            if st.controls_unique_copy(seat, card)
                || !(ignore
                    || lib.clans.is_empty()
                    || st.clan_or_creed(m).is_some_and(|c| lib.clans.contains(&c))
                    || st.recruits_as_if(m, card))
                || !ignore && lib.path.is_some_and(|p| !st.follows(m, p))
            {
                continue;
            }
            for (mi, md) in def.modes.iter().enumerate() {
                let traits = md.requires.iter().all(|&r| {
                    !matches!(
                        r,
                        cards::Requirement::ActorSectIn(_) | cards::Requirement::ActorTitleIn(_)
                    ) || cards::holds(r, st, seat, Some(m), None, None, None, None, false)
                        || st.recruits_as_if(m, card)
                });
                if !traits {
                    continue;
                }
                let (pool, blood) = self.employ_cost(seat, m, card, mi as u8);
                let ctx = PlayCtx::new(seat, card, mi as u8, Some(m), Target::None, 0);
                let (pool, blood) = self.with_potential(&ctx, pool, blood, off);
                if st.seats[seat.index()].pool >= pool
                    && st.minions[m.index()].blood >= blood
                    && ((ignore && mi == 0)
                        || cards::has_disciplines(st, m, card, mi)
                        || via.is_some_and(|v| st.stored_name_brings(m, v, card, mi)))
                {
                    out.push((card, mi as u8));
                }
            }
        }
        out
    }

    /// Legality of an ash-heap retainer independent of cost (ANK 20210124).
    pub(crate) fn ash_retainer_legal(
        &self,
        seat: SeatId,
        m: MinionId,
        card: u16,
        mode: u8,
        of: cards::CardFilter,
    ) -> bool {
        let st = &self.state;
        let lib = &LIBRARY[card as usize];
        if st.cannot_recruit_or_employ(m)
            || st.no_retainers(m)
            || !st.seats[seat.index()].ash.contains(&card)
            || !lib.types.contains(&CardType::Retainer)
            || !of.matches(card)
            || st.controls_unique_copy(seat, card)
            || !(lib.clans.is_empty()
                || st.clan_or_creed(m).is_some_and(|c| lib.clans.contains(&c))
                || st.recruits_as_if(m, card))
            || lib.path.is_some_and(|p| !st.follows(m, p))
        {
            return false;
        }
        let Some(def) = cards::lookup(card) else {
            return false;
        };
        let Some(md) = def.modes.get(mode as usize) else {
            return false;
        };
        md.requires.iter().all(|&r| {
            !matches!(
                r,
                cards::Requirement::ActorSectIn(_) | cards::Requirement::ActorTitleIn(_)
            ) || cards::holds(r, st, seat, Some(m), None, None, None, None, false)
                || st.recruits_as_if(m, card)
        }) && cards::has_disciplines(st, m, card, mode as usize)
    }

    /// Ash retainers `m` can employ with `extra` blood, returning
    /// `(card, mode_bitmask)` (LSJ 20080803).
    pub(crate) fn ash_retainers(
        &self,
        seat: SeatId,
        m: MinionId,
        of: cards::CardFilter,
        extra: u8,
    ) -> Vec<(u16, u16)> {
        let mut out: Vec<(u16, u16)> = Vec::new();
        let zone = crate::decision::Zone::AshHeap;
        for (card, mode) in self.employable_from(seat, m, Some(of), false, zone, 0, None) {
            let (pool, blood) = self.employ_cost(seat, m, card, mode);
            let ctx = PlayCtx {
                grant_surcharge: extra,
                ..PlayCtx::new(seat, card, mode, Some(m), Target::None, 0)
            };
            let (pool, blood) = self.with_potential(&ctx, pool, blood.saturating_add(extra), 0);
            if pool > self.state.seats[seat.index()].pool
                || blood > self.state.minions[m.index()].blood
            {
                continue;
            }
            match out.iter_mut().find(|(c, _)| *c == card) {
                Some(found) => found.1 |= 1 << mode,
                None => out.push((card, 1 << mode)),
            }
        }
        out
    }

    /// Political modes `m` can call from hand (not as-if-from-hand,
    /// ANK 20201029) or via in-play grants.
    pub(crate) fn named_referendums(
        &self,
        seat: SeatId,
        m: MinionId,
        (lobby, mi): (u16, u8),
    ) -> Vec<Choice> {
        let hand = &self.state.seats[seat.index()].hand;
        let grant = cards::plays_card_as_vampire(&self.state, m, lobby, mi as usize);
        let calls = |effects: &[Effect]| {
            effects
                .iter()
                .any(|e| matches!(e, Effect::CallReferendum(_)))
        };
        let mut out: Vec<Choice> = self
            .play_options_by(seat, &[Window::ActionDeclarePolitical], None, grant)
            .into_iter()
            .filter_map(|o| match o {
                Choice::Play {
                    card,
                    mode,
                    actor: Some(a),
                    ..
                } if a == m && (card as usize) < hand.len() => {
                    let c = *hand.get(card as usize).expect("in hand");
                    let def = cards::lookup(c)?;
                    (LIBRARY[c as usize]
                        .types
                        .contains(&CardType::PoliticalAction)
                        && calls(def.modes[mode as usize].effects))
                    .then_some(Choice::EmployFromHand { card: c, mode })
                }
                _ => None,
            })
            .collect();
        out.extend(
            self.ability_options(seat, Window::ActionDeclarePolitical)
                .into_iter()
                .filter(|o| match *o {
                    Choice::UseAbility {
                        source,
                        ability,
                        actor: Some(a),
                        ..
                    } => a == m && calls(self.ability_mode(source, ability).effects),
                    _ => false,
                }),
        );
        out
    }

    fn prey_has_below_capacity_vampire(&self, s: SeatId) -> bool {
        let prey = self.state.prey(s);
        let st = &self.state;
        prey != s
            && st.minions_of(prey).any(|v| {
                let x = &st.minions[v.index()];
                x.ready() && x.is_vampire() && st.capacity_of(v).is_some_and(|c| x.blood < c)
            })
    }

    /// Active minions with unresolved orderable printed discard-phase riders
    /// (spec §1.1.2).
    pub(crate) fn discard_printed_dues(&self) -> Vec<MinionId> {
        let st = &self.state;
        let s = st.active;
        st.minions_of(s)
            .filter(|&m| {
                st.minions[m.index()].present()
                    && !st.seats[s.index()].discard_resolved_minions.0.contains(&m)
                    && self
                        .printed_riders(m, Hook::DiscardPhase, Some(s))
                        .into_iter()
                        .any(|r| {
                            r.effects.iter().any(|e| match *e {
                                Effect::PreyBelowCapacityVampireAndHostGainBlood(_) => {
                                    self.prey_has_below_capacity_vampire(s)
                                }
                                Effect::LockActor | Effect::OtherVampireBloodOrPool { .. } => false,
                                other => {
                                    unreachable!("not a discard-phase rider effect: {other:?}")
                                }
                            })
                        })
            })
            .collect()
    }

    pub(crate) fn discard_request(&self) -> DecisionRequest {
        let s = self.state.active;
        let seat = &self.state.seats[s.index()];
        // Mandatory discard-phase effects block passing (spec §1.1.2).
        let due: Vec<Choice> = self
            .discard_dues()
            .into_iter()
            .map(|u| Choice::ResolveRider { card: u.0 })
            .chain(
                self.discard_printed_dues()
                    .into_iter()
                    .map(|minion| Choice::ResolvePrinted { minion }),
            )
            .collect();
        let mut options = if due.is_empty() {
            vec![Choice::Pass]
        } else {
            due
        };
        if seat.dpa > 0 {
            options.extend(
                (0..seat.hand.len())
                    .filter(|&i| crate::state::first_copy(&seat.hand, i))
                    .map(|i| Choice::Discard(i as u8)),
            );
            // At most one event per discard phase (rulebook
            // "Discard Phase").
            let (windows, _) = self.play_windows_for(WindowLabel::DiscardPhase, s);
            if !windows.is_empty() {
                options.extend(self.play_options(s, &windows, None));
            }
        }
        // Clan re-checked live in discard phase (spec §1.1.4).
        for m in self.state.minions_of(s) {
            let v = &self.state.minions[m.index()];
            if v.discard_unlock.is_some_and(|(clan, n, _)| {
                v.clan() == Some(clan) && v.ready() && v.locked && v.blood >= n
            }) {
                options.push(Choice::UnlockForBlood { minion: m });
            }
        }
        options.extend(self.ability_options(s, Window::DiscardPhase));
        options.extend(self.ability_options(s, Window::DiscardPhaseAction));
        options.extend(self.any_impulse_options(s));
        DecisionRequest::new(s, WindowLabel::DiscardPhase, options)
    }

    /// Active-seat phase-end vampire discard-phase riders, fired on pass.
    fn discard_phase_vampire_riders(&mut self) {
        let s = self.state.active;
        let ms: Vec<MinionId> = self.state.minions_of(s).collect();
        for m in ms {
            if !self.state.minions[m.index()].present() {
                continue;
            }
            for r in self.printed_riders(m, Hook::DiscardPhase, Some(s)) {
                for e in r.effects {
                    match *e {
                        Effect::LockActor => self.state.minions[m.index()].locked = true,
                        Effect::OtherVampireBloodOrPool { blood, pool } => {
                            let afifa = Cause::Effect(Source::Minion(m));
                            self.caused(afifa, |e| {
                                e.interrupts.push(Interrupt::BloodOrPool {
                                    seat: s,
                                    except: m,
                                    blood,
                                    pool,
                                })
                            });
                        }
                        Effect::PreyBelowCapacityVampireAndHostGainBlood(_) => {}
                        other => unreachable!("not a discard-phase rider effect: {other:?}"),
                    }
                }
            }
        }
    }

    pub(crate) fn discard_apply(&mut self, choice: &Choice) {
        let s = self.state.active;
        match choice {
            Choice::Pass => {
                self.discard_phase_vampire_riders();
                self.open_phase_rotation(Flow::Discard)
            }
            Choice::UnlockForBlood { minion } => {
                let unlock = self.state.minions[minion.index()].discard_unlock.take();
                if let Some((_, paid, crate::copies::Untracked(Some((card, copy))))) = unlock {
                    let cost = Cause::Cost(Source::Played { card, copy });
                    self.caused(cost, |e| e.state.lose_blood(*minion, paid));
                }
                self.unlock_minion(*minion);
                self.flow = Flow::Discard;
            }
            Choice::Discard(i) => {
                let seat = &mut self.state.seats[s.index()];
                let (card, copy) = seat.hand.take(*i as usize);
                seat.to_ash(card, copy);
                if let Some(d) = seat.phase_discards.as_mut() {
                    d.push(card);
                }
                // Use Anarch-unlocking DPA on Anarch cards, save it
                // otherwise.
                let labels = LIBRARY[card as usize].labels;
                let anarch =
                    labels.contains(&Label::RequiresAnarch) || labels.contains(&Label::MakesAnarch);
                let unlock = anarch && seat.granted_dpa > 0;
                if unlock || seat.dpa == seat.granted_dpa {
                    seat.granted_dpa -= 1;
                }
                seat.dpa -= 1;
                self.state.discard_actions_used.push(s);
                // Replace delayed until next unlock phase (ANK 20200129).
                if self
                    .state
                    .global(cards::Modifier::DiscardActionReplacesAtUnlock)
                    .is_some()
                {
                    self.state.seats[s.index()].held[crate::state::Release::NextUnlockPhase] += 1;
                } else {
                    self.replace(s, 1, None);
                }
                for (threat, toll) in self.state.discard_tolls() {
                    let cost = Cause::Cost(Source::Card(threat));
                    self.caused(cost, |e| e.pay_pool_for_ability(s, toll as i32));
                    if self.state.seats[s.index()].ousted {
                        return;
                    }
                }
                if unlock {
                    self.interrupts.push(Interrupt::MinionOf {
                        seat: s,
                        of: s,
                        purpose: crate::draws::MinionPurpose::UnlockAnarch,
                    });
                }
                self.flow = Flow::Discard;
            }
            Choice::UseAbility {
                source,
                ability,
                actor,
                target,
            } => {
                if !self.use_ability(s, *source, *ability, *actor, *target, Flow::Discard) {
                    self.flow = Flow::Discard;
                }
            }
            Choice::ResolvePrinted { minion } => {
                let m = *minion;
                self.state.seats[s.index()]
                    .discard_resolved_minions
                    .0
                    .push(m);
                self.flow = Flow::Discard;
                for r in self.printed_riders(m, Hook::DiscardPhase, Some(s)) {
                    for e in r.effects {
                        match *e {
                            Effect::PreyBelowCapacityVampireAndHostGainBlood(n) => {
                                let prey = self.state.prey(s);
                                if self.prey_has_below_capacity_vampire(s) {
                                    let cause = Cause::Effect(Source::Minion(m));
                                    self.caused(cause, |e| {
                                        e.state.gain_blood(m, n);
                                        e.interrupts.push(Interrupt::MinionOf {
                                            seat: s,
                                            of: prey,
                                            purpose: crate::draws::MinionPurpose::GainBlood {
                                                n,
                                                below_capacity: true,
                                            },
                                        });
                                    });
                                }
                            }
                            Effect::LockActor | Effect::OtherVampireBloodOrPool { .. } => {}
                            other => unreachable!("not a discard-phase rider effect: {other:?}"),
                        }
                    }
                }
            }
            Choice::ResolveRider { card } => {
                let c = CardId(*card);
                self.state.seats[s.index()].discard_resolved.push(c);
                self.flow = Flow::Discard;
                let dragonbound = self
                    .state
                    .layers
                    .iter()
                    .any(|l| l.source == c && l.modifier == cards::Modifier::TorporPoolBurn);
                let own_rider = cards::lookup(self.state.cards[c.index()].card).is_some_and(|d| {
                    d.riders.iter().any(|r| {
                        r.hook == Hook::DiscardPhase
                            && !r.effects.contains(&Effect::PredatorTakesControl)
                            && !r.effects.is_empty()
                    })
                });
                if own_rider {
                    self.resolve_discard_rider(c);
                } else if dragonbound {
                    let n = self
                        .state
                        .minions_of(s)
                        .filter(|&m| {
                            let v = &self.state.minions[m.index()];
                            v.is_vampire() && v.in_torpor
                        })
                        .count() as i32;
                    let dragon = Cause::Effect(Source::Card(c));
                    self.caused(dragon, |e| e.state.seats[s.index()].lose_pool(n));
                    if self.state.seats[s.index()].pool <= 0 {
                        self.oust_and_pass(s);
                    }
                } else {
                    self.uncoiling(c);
                }
            }
            // Playing an event spends ordinary DPA before granted
            // Anarch-unlock DPA (spec §6.8).
            Choice::Play {
                card,
                mode,
                actor,
                target,
            } => {
                let seat = &mut self.state.seats[s.index()];
                if seat.dpa == seat.granted_dpa {
                    seat.granted_dpa -= 1;
                }
                seat.dpa -= 1;
                seat.event_played = true;
                self.state.discard_actions_used.push(s);
                self.announce_play(s, *card, *mode, *actor, *target, Flow::Discard);
            }
            other => unreachable!("illegal discard choice {other:?}"),
        }
    }

    pub(crate) fn combat_played_in_ash(&self, seat: SeatId, m: MinionId) -> Vec<u16> {
        self.played_in_ash(seat, m, false)
    }

    pub(crate) fn played_in_ash(&self, seat: SeatId, m: MinionId, action: bool) -> Vec<u16> {
        let Some(a) = self.action.as_ref() else {
            return Vec::new();
        };
        let played = if action {
            &a.action_combat_played
        } else {
            &a.combat_played
        };
        let ash = &self.state.seats[seat.index()].ash;
        let mut out: Vec<u16> = ash
            .pairs()
            .filter(|&(c, k)| played.contains(&(m, c, k)))
            .map(|(c, _)| c)
            .collect();
        out.sort_unstable();
        out.dedup();
        out
    }

    /// Uncontrolled slots of `s` other than the target slot.
    pub(super) fn uncontrolled_sources(&self, ctx: &PlayCtx, s: SeatId) -> Vec<u8> {
        if self.state.seats[s.index()].ousted {
            return Vec::new();
        }
        let target = match ctx.target {
            Target::Uncontrolled(i) if s == ctx.seat => Some(i),
            _ => None,
        };
        (0..self.state.seats[s.index()].uncontrolled.len() as u8)
            .filter(|&j| Some(j) != target)
            .collect()
    }

    /// Political action modes playable from `heap`'s ash using hand-play
    /// legality (LSJ 20050308).
    pub(crate) fn others_ash_referendums(
        &self,
        seat: SeatId,
        m: MinionId,
        heap: SeatId,
    ) -> Vec<(u16, u8)> {
        if heap == seat || self.state.seats[heap.index()].ousted {
            return Vec::new();
        }
        let mut hand: Vec<(u16, Option<CardId>)> = self.state.seats[seat.index()]
            .hand
            .iter()
            .map(|&c| (c, None))
            .collect();
        let hand_len = hand.len();
        hand.extend(
            crate::state::distinct(&self.state.seats[heap.index()].ash, |c| {
                LIBRARY[c as usize]
                    .types
                    .contains(&CardType::PoliticalAction)
            })
            .into_iter()
            .map(|c| (c, Some(crate::state::ASH_PLAY))),
        );
        let mut out: Vec<(u16, u8)> = Vec::new();
        for o in self.play_options_in(seat, &[Window::ActionDeclarePolitical], None, None, &hand) {
            if let Choice::Play {
                card,
                mode,
                actor: Some(a),
                ..
            } = o
            {
                let c = hand[card as usize].0;
                let calls = cards::lookup(c).is_some_and(|d| {
                    d.modes[mode as usize]
                        .effects
                        .iter()
                        .any(|e| matches!(e, Effect::CallReferendum(_)))
                });
                if a == m && card as usize >= hand_len && calls && !out.iter().any(|&(k, _)| k == c)
                {
                    out.push((c, mode));
                }
            }
        }
        out
    }

    /// Eligible `MinionPicks` targets directable by `m` (rules-digest
    /// D11).
    pub(crate) fn minion_pick_candidates(
        &self,
        seat: SeatId,
        m: MinionId,
        filter: &'static [Requirement],
        picked: &[Option<MinionId>],
    ) -> Vec<MinionId> {
        let spec = TargetSpec {
            kind: TargetKind::Minion,
            filter,
        };
        (0..self.state.minions.len())
            .map(|i| MinionId(i as u32))
            .filter(|&p| {
                self.state.minions[p.index()].present()
                    && !picked.contains(&Some(p))
                    && (p == m || self.state.may_direct_at(m, p))
                    && self.minion_target_qualifies(seat, spec, Some(m), p)
            })
            .collect()
    }

    pub(super) fn standing_picks(&self, ctx: &PlayCtx) -> Vec<MinionId> {
        let def = cards::lookup(ctx.card).expect("definition");
        let Some(Terms::MinionPicks { filter, .. }) = def.modes[ctx.mode as usize].terms else {
            unreachable!("a pick effect without its picks")
        };
        let spec = TargetSpec {
            kind: TargetKind::Minion,
            filter,
        };
        ctx.picks
            .iter()
            .flatten()
            .copied()
            .filter(|&p| {
                self.state.minions[p.index()].present()
                    && self.minion_target_qualifies(ctx.seat, spec, ctx.actor, p)
            })
            .collect()
    }

    /// Checks minion target qualification; re-read at resolution
    /// (spec §3.4.1).
    pub(crate) fn minion_target_qualifies(
        &self,
        seat: SeatId,
        spec: TargetSpec,
        host: Option<MinionId>,
        id: MinionId,
    ) -> bool {
        self.minion_target_qualifies_by(seat, seat, spec, host, None, id)
    }

    /// Like `minion_target_qualifies`, using `actor` outside actions
    /// and `reader` for capacity comparisons.
    pub(crate) fn minion_target_qualifies_by(
        &self,
        seat: SeatId,
        reader: SeatId,
        spec: TargetSpec,
        host: Option<MinionId>,
        actor: Option<MinionId>,
        id: MinionId,
    ) -> bool {
        self.minion_target_qualifies_at(
            seat,
            reader,
            spec,
            host,
            actor,
            id,
            self.action.as_ref().map(crate::actions::ActionView::live),
        )
    }

    #[allow(clippy::too_many_arguments)]
    pub(crate) fn minion_target_qualifies_at(
        &self,
        seat: SeatId,
        reader: SeatId,
        spec: TargetSpec,
        host: Option<MinionId>,
        actor: Option<MinionId>,
        id: MinionId,
        action: Option<crate::actions::ActionView<'_>>,
    ) -> bool {
        let st = &self.state;
        st.minions[id.index()].present()
            && !(spec.filter.contains(&cards::Requirement::NotHost) && Some(id) == host)
            && !(spec.filter.contains(&cards::Requirement::TargetIsHost) && Some(id) != host)
            && !(spec.filter.contains(&cards::Requirement::YoungerThanHost)
                && !host.is_some_and(|h| st.younger_by(id, h, reader)))
            && !(spec
                .filter
                .contains(&cards::Requirement::NotOlderThanPlayer)
                && !host.is_some_and(|h| !st.younger_by(h, id, reader)))
            && !(spec
                .filter
                .contains(&cards::Requirement::TargetChosenByHostThisTurn)
                && !host.is_some_and(|h| {
                    st.chosen_this_turn
                        .iter()
                        .any(|&(_, by, t)| (by, t) == (h, id))
                }))
            && !(spec
                .filter
                .contains(&cards::Requirement::TargetMarkedByHost)
                && !host.is_some_and(|h| st.hunt_marked(h, id)))
            && spec.filter.iter().all(|&r| {
                cards::holds_for_minion_at(
                    r,
                    st,
                    if r.reads_capacity() { reader } else { seat },
                    self.referendum.as_ref(),
                    action.map(|a| a.acting).or(actor).or(host),
                    id,
                    action,
                )
            })
    }

    pub(crate) fn target_still_qualifies(
        &self,
        seat: SeatId,
        spec: TargetSpec,
        a: &crate::actions::ActionCtx,
        target: Target,
    ) -> bool {
        match target {
            Target::Card(c) => self.card_target_qualifies(seat, spec, Some(a.acting), c),
            Target::Uncontrolled(i) => {
                self.uncontrolled_target_qualifies(seat, spec, Some(a.acting), i as usize)
            }
            // Edge check at declaration still allows steal later
            // (RTR 19980623).
            Target::Seat(t) => spec
                .filter
                .iter()
                .filter(|&&r| r != Requirement::TargetSeatHasEdgeAsDeclared)
                .all(|&r| cards::holds_for_seat(r, &self.state, seat, Some(a), t)),
            Target::Minion(_) | Target::None => true,
        }
    }

    pub(crate) fn uncontrolled_target_qualifies(
        &self,
        seat: SeatId,
        spec: TargetSpec,
        actor: Option<MinionId>,
        i: usize,
    ) -> bool {
        // Capacity comparison uses player/actor before acting minion.
        let acting = actor.or(self.action.as_ref().map(|a| a.acting));
        // Uncontrolled vampires exclude imbued unless explicitly named
        // (rulebook "Appendix: Imbued Rules").
        let imbued = |i: usize| {
            let card = self.state.seats[seat.index()].uncontrolled[i].card;
            card != crate::state::CREATED && crate::crypt::CRYPT[card as usize].imbued
        };
        i < self.state.seats[seat.index()].uncontrolled.len()
            && imbued(i) == spec.filter.contains(&Requirement::TargetImbued)
            && spec
                .filter
                .iter()
                .all(|&r| cards::holds_for_uncontrolled(r, &self.state, seat, acting, i))
    }

    pub(crate) fn card_target_qualifies(
        &self,
        seat: SeatId,
        spec: TargetSpec,
        host: Option<MinionId>,
        id: CardId,
    ) -> bool {
        let st = &self.state;
        let c = &st.cards[id.index()];
        let opposing = !spec
            .filter
            .contains(&Requirement::TargetOnOpposingCombatant)
            || self.combat.as_ref().is_some_and(|cb| {
                host.and_then(|h| cb.opponent_of(h))
                    .or_else(|| cb.side_of(seat).map(|i| cb.sides[1 - i].minion))
                    .is_some_and(|o| c.host == Some(o))
            });
        let damaged = !spec.filter.contains(&Requirement::TargetInCombatWithDamage)
            || self
                .combat
                .as_ref()
                .is_some_and(|cb| cb.retainer_pending.iter().any(|&(r, n)| r == id && n > 0));
        let free = !spec.filter.contains(&Requirement::WeaponFreeThisRound)
            || self.combat.as_ref().is_some_and(|cb| {
                !cb.retainer_uses
                    .iter()
                    .any(|&(_, w, r, _)| w == id && r == cb.round)
                    && !cb
                        .sides
                        .iter()
                        .any(|s| s.strike_source == Some(id) || s.committed == Some(id))
            });
        let strikes = !spec.filter.contains(&Requirement::TargetWeaponStrikeUsable)
            || cards::weapon_damage_strike(c.card).is_some_and(|(ai, _)| {
                self.ability_gate(
                    seat,
                    Window::CombatStrikeDeclaration,
                    AbilitySource::Card(id),
                    ai as u8,
                    host,
                )
                .is_some()
            });
        let on_acting = !spec.filter.contains(&Requirement::TargetOnActing)
            || self
                .action
                .as_ref()
                .is_some_and(|a| c.host == Some(a.acting));
        opposing
            && damaged
            && free
            && strikes
            && on_acting
            && c.present()
            && c.host.is_none_or(|h| st.minions[h.index()].present())
            && spec
                .filter
                .iter()
                .all(|&r| cards::holds_for_card_target(r, st, seat, host, id))
    }

    /// Per-card combat blood/life surcharge including strike-card tolls.
    pub(crate) fn combat_card_surcharge(
        &self,
        actor: MinionId,
        card: u16,
        mode: u8,
        target: cards::Target,
    ) -> u8 {
        if !LIBRARY[card as usize].types.contains(&CardType::Combat) {
            return 0;
        }
        // Applied at most once per card matching both (ANK 20241106).
        let wave = |strike_cards: bool| {
            let effects = cards::lookup(card).map_or(&[][..], |d| d.modes[mode as usize].effects);
            cards::gives_maneuver(effects)
                || cards::gives_press(effects)
                || strike_cards && is_strike_mode(card, mode)
        };
        self.combat
            .as_ref()
            .and_then(|c| {
                c.side_of_minion(actor).map(|i| {
                    c.sides[i].combat_card_surcharge
                        + c.sides[i].wave.map_or(0, |k| u8::from(wave(k)))
                })
            })
            .unwrap_or(0)
            + self.strike_card_toll(actor, card, mode, target)
    }

    /// Tolls on strikes committed at maneuver; strike reductions wait
    /// until strike choice (LSJ 20090529).
    pub(super) fn maneuver_strike_toll(&self, ctx: &PlayCtx) -> u8 {
        let Some(m) = ctx.actor else {
            return 0;
        };
        let at_range = self
            .combat
            .as_ref()
            .is_some_and(|c| c.step == crate::combat::Step::DetermineRange);
        let commits = cards::lookup(ctx.card).is_some_and(|d| {
            d.modes[ctx.mode as usize]
                .effects
                .iter()
                .any(|e| matches!(e, Effect::CommittedStrike(_)))
        });
        if at_range && commits {
            self.strike_card_toll(m, ctx.card, ctx.mode, ctx.target)
        } else {
            0
        }
    }

    /// Opponent's toll on strike cards (including dodges); allies pay
    /// in life (ANK 20180928-1).
    pub(crate) fn strike_card_toll(
        &self,
        actor: MinionId,
        card: u16,
        mode: u8,
        target: cards::Target,
    ) -> u8 {
        let Some(c) = self.combat.as_ref() else {
            return 0;
        };
        let Some(i) = c.side_of_minion(actor) else {
            return 0;
        };
        if !is_strike_mode(card, mode) {
            return 0;
        }
        let ctx = crate::state::PrintedCtx {
            opponent: Some(c.sides[1 - i].minion),
            ..Default::default()
        };
        // Opponent's printed toll skips card-targeted strikes
        // (LSJ 20090528-2).
        let against = if matches!(target, cards::Target::Card(_)) {
            0
        } else {
            self.printed_strike_toll(i)
        };
        self.state
            .printed_mod(actor, cards::Stat::StrikeCardToll, ctx)
            .max(0) as u8
            + against
            + c.sides[i].strike_card_toll
            + c.sides[i].imprisoned_toll(mode_strike(card, mode))
    }

    /// Surcharge on remaining blood cost after reductions (ANK
    /// 20200709).
    pub(crate) fn blood_if_any(&self, actor: MinionId, card: u16, mode: u8, blood: u8) -> u8 {
        if blood == 0 {
            return 0;
        }
        let ctx = crate::state::PrintedCtx {
            card: Some((card, mode)),
            ..Default::default()
        };
        blood
            + self
                .state
                .printed_mod(actor, cards::Stat::BloodCostMoreIfAny, ctx)
                .max(0) as u8
    }

    /// Total blood cost for action cards paid at resolution (after
    /// printed reductions; before `blood_if_any`).
    pub(crate) fn card_blood(&self, actor: MinionId, play: PlayCtx, x: u8) -> u8 {
        let mut blood = cards::blood_cost(&self.state, play.card, x)
            + play.grant_surcharge
            + self.card_surcharge(actor, play.card, play.mode, x);
        self.state
            .printed_cost_off_x(actor, play.card, play.mode, x)
            .apply(&mut 0, &mut blood);
        blood
    }

    /// Blood surcharges on playing `card` in `mode`, reading played
    /// Disciplines live (spec §1.12.2).
    pub(crate) fn card_surcharge(&self, actor: MinionId, card: u16, mode: u8, x: u8) -> u8 {
        let st = &self.state;
        let tags = played_disciplines(card, mode);
        let disc = tags.iter().any(|t| cards::is_discipline(t));
        let superior = tags
            .iter()
            .any(|t| cards::is_discipline(t) && t.chars().all(|c| c.is_ascii_uppercase()));
        let v = &st.minions[actor.index()];
        let def = cards::lookup(card);
        let effects = def.map_or(&[][..], |d| d.modes[mode as usize].effects);
        let bleed_change = effects.iter().any(|e| {
            matches!(
                e,
                Effect::RedirectBleed
                    | Effect::ReduceBleed(_)
                    | Effect::ReduceBleedX
                    | Effect::ReduceBleedToZero
                    | Effect::ReduceBleedByActingStealth
            )
        });
        let suspension: u8 = self
            .action
            .as_ref()
            .and_then(|a| a.card)
            .filter(|_| bleed_change)
            .and_then(|p| cards::lookup(p.card).map(|d| d.modes[p.mode as usize].effects))
            .map_or(0, |es| {
                es.iter()
                    .map(|e| match e {
                        Effect::BleedChangeCardsCost(n) => *n,
                        _ => 0,
                    })
                    .sum()
            });
        suspension
            + st.in_play_layers()
            .map(|l| match l.modifier {
                cards::Modifier::HostDisciplineCardsCost(n)
                    if disc && st.cards[l.source.index()].host == Some(actor) =>
                {
                    n
                }
                // Combat surcharge: blood for vampires, life for allies
                // (rules-qa 73.5).
                cards::Modifier::HostCombatCardsCost(n)
                    if st.cards[l.source.index()].host == Some(actor)
                        && LIBRARY[card as usize].types.contains(&CardType::Combat) =>
                {
                    n
                }
                cards::Modifier::HostPressCost(n)
                    if st.cards[l.source.index()].host == Some(actor) && cards::gives_press(effects) =>
                {
                    n
                }
                // Stored-card surcharge applies to vampires only (D16).
                cards::Modifier::StoredCardsCostBlood(n)
                    if v.is_vampire()
                        && st.card_controller(l.source) == v.owner
                        && st.cards[l.source.index()].stored.to_cards().first() == Some(&card) =>
                {
                    n
                }
                cards::Modifier::NamedCardsCost(name, n)
                    if crate::library::LIBRARY[card as usize].name == name
                        && !st.gehenna_immune(actor) =>
                {
                    n
                }
                cards::Modifier::RedirectCardsCost(n)
                    if effects.contains(&Effect::RedirectBleed) =>
                {
                    n
                }
                // Superior surcharge paid with normal cost (ANK
                // 20190625).
                cards::Modifier::SuperiorCardsCost(n)
                    if superior && !v.diablerie_shield && !st.gehenna_immune(actor) =>
                {
                    n
                }
                cards::Modifier::TorpidBlood
                    if v.in_torpor
                        && effects
                            .iter()
                            .any(|e| matches!(e, Effect::DeclareAction(_))) =>
                {
                    1
                }
                _ => 0,
            })
            .sum::<u8>()
            + if st.repeats_of(actor, card) > 0 {
                st.performed_this_turn(actor, card)
            } else {
                0
            }
            + self
                .combat
                .as_ref()
                .and_then(|c| c.side_of_minion(actor).map(|i| c.sides[1 - i].minion))
                .filter(|_| disc && v.is_vampire())
                .map_or(0, |o| {
                    st.borne(o)
                        .map(|l| match l.modifier {
                            cards::Modifier::OpposingVampireDisciplineCardsCost(n) => n,
                            _ => 0,
                        })
                        .sum::<u8>()
                })
            + st
                .printed_mod(
                    actor,
                    cards::Stat::BloodCostMore,
                    crate::state::PrintedCtx {
                        card: Some((card, mode)),
                        opponent: self
                            .combat
                            .as_ref()
                            .and_then(|c| c.side_of_minion(actor).map(|i| c.sides[1 - i].minion)),
                        // Non-acting plays count as reactions.
                        reacting: self.action.as_ref().is_none_or(|a| a.acting != actor),
                        ..Default::default()
                    },
                )
                .max(0) as u8
            // Doubles printed blood including X once chosen (PIB 20150917;
            // rules-qa 70.17).
            + match LIBRARY[card as usize].blood_cost {
                crate::library::Cost::Fixed(c) if st.bears(actor, cards::Modifier::DoublesBloodCosts) => c,
                crate::library::Cost::X if st.bears(actor, cards::Modifier::DoublesBloodCosts) => x,
                _ => 0,
            }
    }

    /// Discipline surcharges from nearby active/blocking/combatant
    /// bearers (failed attempts excluded: LSJ 20080818).
    pub(crate) fn discipline_surcharge(&self, actor: MinionId, card: u16, mode: u8, x: u8) -> u8 {
        let st = &self.state;
        // The Disciplines the card is played using (spec §1.12.2).
        let discs = played_disciplines(card, mode);
        let own = self.card_surcharge(actor, card, mode, x);
        st.in_play_layers()
            .filter_map(|l| match l.modifier {
                cards::Modifier::DisciplineSurchargeAround(ds, n) => {
                    Some((st.cards[l.source.index()].host?, ds, n, true))
                }
                cards::Modifier::DisciplineSurchargeActingOrFighting(ds, n) => {
                    Some((st.cards[l.source.index()].host?, ds, n, false))
                }
                _ => None,
            })
            .filter(|&(b, ds, _, blocking)| {
                let busy = self.action.as_ref().is_some_and(|a| {
                    a.acting == b || blocking && a.state == crate::actions::ActionState::Attempt(b)
                }) || self
                    .combat
                    .as_ref()
                    .is_some_and(|c| c.side_of_minion(b).is_some());
                // "Requiring" reads played mode tags (spec §1.12.2).
                let used = discs
                    .iter()
                    .any(|d| ds.contains(&d.to_ascii_lowercase().as_str()));
                b != actor && busy && used
            })
            .map(|(_, _, n, _)| n)
            .sum::<u8>()
            + own
            + self.acting_reaction_surcharge(actor, card, discs)
    }

    /// Reaction surcharge while bearer acts (dual cards only as
    /// reactions, PIB 20150924-2).
    fn acting_reaction_surcharge(&self, actor: MinionId, card: u16, discs: &[&str]) -> u8 {
        let st = &self.state;
        let Some(a) = self.action.as_ref() else {
            return 0;
        };
        if a.acting == actor || !LIBRARY[card as usize].types.contains(&CardType::Reaction) {
            return 0;
        }
        st.borne(a.acting)
            .filter_map(|l| match l.modifier {
                cards::Modifier::BearerActingReactionSurcharge {
                    disciplines,
                    n,
                    who,
                } if who.is(st, a.acting)
                    && discs
                        .iter()
                        .any(|d| disciplines.contains(&d.to_ascii_lowercase().as_str())) =>
                {
                    Some(n)
                }
                _ => None,
            })
            .sum()
    }

    /// True if `card` in `mode` uses a barred or shunned Discipline.
    pub(crate) fn discipline_barred(&self, actor: MinionId, card: u16, mode: u8) -> bool {
        let st = &self.state;
        let discs = played_disciplines(card, mode);
        if self.combat.as_ref().is_some_and(|c| {
            c.side_of_minion(actor).is_some_and(|i| {
                discs.iter().any(|d| {
                    c.sides[i]
                        .barred_disciplines
                        .contains(&d.to_ascii_lowercase().as_str())
                })
            })
        }) {
            return true;
        }
        st.in_play_layers().any(|l| {
            let cards::Modifier::DisciplineBarAround(ds) = l.modifier else {
                return false;
            };
            let Some(b) = st.cards[l.source.index()].host else {
                return false;
            };
            let busy = self.action.as_ref().is_some_and(|a| a.acting == b)
                || self
                    .combat
                    .as_ref()
                    .is_some_and(|c| c.side_of_minion(b).is_some());
            busy && st.minions[b.index()].owner != st.minions[actor.index()].owner
                && discs
                    .iter()
                    .any(|d| ds.contains(&d.to_ascii_lowercase().as_str()))
        }) || st.in_play_layers().any(|l| {
            let cards::Modifier::ShunsDiscipline(ds) = l.modifier else {
                return false;
            };
            let Some(b) = st.cards[l.source.index()].bearer() else {
                return false;
            };
            let busy = self.action.as_ref().is_some_and(|a| {
                a.acting == b
                    || a.state == crate::actions::ActionState::Attempt(b)
                    || a.blocked_by.contains(&b)
            }) || self
                .combat
                .as_ref()
                .is_some_and(|c| c.side_of_minion(b).is_some());
            busy && discs
                .iter()
                .any(|d| ds.contains(&d.to_ascii_lowercase().as_str()))
        }) || st.in_play_layers().any(|l| {
            // Bars opposing Disciplines in combat and actor modifiers
            // once bearer attempts to block (even failed, LSJ 20080818).
            let cards::Modifier::BarsOpposingDisciplines(ds) = l.modifier else {
                return false;
            };
            let Some(b) = st.cards[l.source.index()].bearer() else {
                return false;
            };
            let barred = discs
                .iter()
                .any(|d| ds.contains(&d.to_ascii_lowercase().as_str()));
            if !barred || !st.minions[actor.index()].is_vampire() {
                return false;
            }
            let in_combat = self.combat.as_ref().is_some_and(|c| {
                matches!((c.side_of_minion(b), c.side_of_minion(actor)), (Some(i), Some(j)) if i != j)
            });
            let modifier = LIBRARY[card as usize]
                .types
                .contains(&crate::library::CardType::ActionModifier)
                && self.action.as_ref().is_some_and(|a| {
                    a.acting == actor
                        && (a.attempting(b)
                            || a.failed_attempts.iter().any(|&(m, _)| m == b)
                            || a.blocked_by.contains(&b))
                });
            in_combat || modifier
        })
    }
}
