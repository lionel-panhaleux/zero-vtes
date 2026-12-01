//! Play offer enumeration, target checks, surcharges, and master/discard
//! phases.

use super::*;

impl Engine {
    /// Master phase actions for the active seat's master phase (rulebook
    /// "Master Phase"; out-of-turn accounting per rules-qa 3.3).
    pub(crate) fn start_master_phase(&mut self) {
        self.state.unlock_phase = false;
        let s = self.state.active;
        // No minion phase under way (a fixture started in one).
        self.state.in_minion_phase = false;
        self.state.in_master_phase = crate::state::Sparse(1);
        self.state.master_pool_gain = crate::state::Unhashed(0);
        // Nightmares upon Nightmares' discards: replaced now.
        if self.state.seats[s.index()].held[Release::MasterPhase] > 0 {
            self.replace_held(s, Release::MasterPhase, 0, None);
        }
        let seat = &mut self.state.seats[s.index()];
        seat.mpa = 1;
        // Anson's second action, read live (`GameState::mpa_left`).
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
        // Not to Be: its controller's, read as the phase begins.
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
        // Brujah Debate's lock: due again this phase.
        self.state.seats[s.index()].master_resolved.clear();
        self.state.seats[s.index()]
            .master_resolved_minions
            .0
            .clear();
        self.flow = Flow::MasterPhase;
    }

    /// The master-phase locks due now for the active Methuselah (Brujah
    /// Debate, per copy, read live; one played this phase applies in it,
    /// rules-qa 33.1), less those resolved this phase.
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

    /// The vampires of the active Methuselah whose printed master-phase
    /// effect is due now, read live (Rico Loco: ready), less those resolved
    /// this phase (rules-qa 33.1).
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

    /// Minions of `seat` that may play a mode as its actor.
    pub(super) fn actor_candidates(
        &self,
        seat: SeatId,
        mode: &cards::ModeDef,
    ) -> Vec<Option<MinionId>> {
        let st = &self.state;
        match mode.actor {
            Actor::Methuselah => vec![None],
            // Only combat cards during combat: no modifiers or reactions,
            // wakes included (rulebook "Combat"; spec §4.1.3).
            // A burned acting minion (a blood hunt's diablerist) plays nothing.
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
            // The acting minion for its controller, a reacting minion for
            // any other Methuselah (the card's type follows the player).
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
            // Mustafa: their vampires, in torpor too (no "ready", D25).
            Actor::OtherMethuselahsVampire | Actor::AnyMethuselahsVampire => st
                .minions_of(seat)
                .filter(|&m| st.minions[m.index()].is_vampire())
                .map(Some)
                .collect(),
            Actor::ActingCandidate
            | Actor::OtherMethuselahsMinion
            | Actor::AnyMethuselahsMinion => {
                // A grant "during a referendum" (Tegyrius, Rant!): the
                // user's ready minions, locked too, as votes are.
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
                    // "Only usable by a (locked) vampire in torpor"; unlocked
                    // unless the card says locked (rulebook: "Only unlocked
                    // minions can perform actions").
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
                    // "Usable by a locked …" (Blessing of the Name): locked
                    // or not.
                    st.minions_of(seat)
                        .filter(|&m| st.minions[m.index()].ready())
                        .map(Some)
                        .collect()
                } else if mode.requires.contains(&Requirement::LockedActor) {
                    // "Only usable by a locked vampire" (Force of Will).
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
            // A master card naming one of the player's ready vampires, not
            // locked by it (Grooming the Protégé).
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
            // In its player's master phase, for a ready unlocked minion.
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
            // A ready minion of the player's, out of the combat its
            // Methuselah's minion is in (an ally too: Winged Second; the
            // vampire cards' clan or circle requirements bar allies).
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
            // Any Methuselah's unlocked vampire out of the combat, in
            // torpor too (Martyr's Resilience).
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
            // Any Methuselah's vampire out of the combat, locked or in
            // torpor too (Bliss; ANK 20181101, LSJ 20020416).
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
            // The player's minion in the combat; ready, except in the
            // end-of-round window (Taste of Vitae's "not usable by a
            // vampire being burned or going to torpor" is the card's own
            // clause).
            Actor::Combatant => match &self.combat {
                Some(c) => c
                    .side_of(seat)
                    .map(|i| c.sides[i].minion)
                    .filter(|m| {
                        st.minions[m.index()].ready() || c.step == crate::combat::Step::EndOfRound
                    })
                    .map(|m| vec![Some(m)])
                    .unwrap_or_default(),
                None => vec![],
            },
        }
    }

    /// Ready unlocked minions of `seat` (other than the acting Methuselah's)
    /// that may play a reaction: woken or locked-only per the mode.
    fn reacting_candidates(&self, seat: SeatId, mode: &cards::ModeDef) -> Vec<Option<MinionId>> {
        let st = &self.state;
        match &self.action {
            Some(a) if a.seat != seat && self.combat.is_none() => {
                let needs_locked = mode.requires.contains(&Requirement::LockedActor);
                let either = mode.requires.contains(&Requirement::MayBeLocked);
                st.minions_of(seat)
                    .filter(|m| {
                        let v = &st.minions[m.index()];
                        // Expulsion: no reaction cards this turn; Unleashing
                        // the Bestial Soul: none this action.
                        if v.in_torpor
                            || v.incapacitated
                            || v.is_expelled()
                            || a.no_reactions.contains(m)
                            || self.state.blind_spots.contains(&(a.acting, *m))
                        {
                            return false;
                        }
                        // Helena: as if unlocked for Auspex reactions (the
                        // card checked by `play_options`).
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
            // An action card as it is played, its action not declared yet:
            // a reacting minion's cancel of it (Touch of Clarity: "can be
            // used to cancel all action cards", ANK 20200813-2) — ready
            // and unlocked or woken, another Methuselah's; a locked one's
            // wake, for that cancel (LSJ 20021011, rules-qa 96.4).
            None if self.combat.is_none()
                && matches!(&self.flow, Flow::AsPlayed { stack, .. }
                    if stack.last().is_some_and(|p| p.ctx.seat != seat)) =>
            {
                let cancel = mode
                    .effects
                    .iter()
                    .any(|e| matches!(e, Effect::CancelPlayed { .. }));
                // A wake with no effect on the action to come (not Forced
                // Awakening's burn if it does not block).
                let wake = mode.effects.contains(&Effect::Wake)
                    && mode
                        .effects
                        .iter()
                        .all(|e| matches!(e, Effect::Wake | Effect::AllySkipsNextUnlock))
                    && self.as_played_action_card();
                // Another's wake (Shadow Sentinel [OBL], Fillip), by its
                // actor locked if the card allows.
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

    /// Is the card at the as-played stack's bottom an action card, its
    /// action not declared yet (a wake's window: rules-qa 1.5, 2.4)?
    fn as_played_action_card(&self) -> bool {
        matches!(&self.flow, Flow::AsPlayed { stack, .. }
        if stack.first().is_some_and(|p| {
            LIBRARY[p.ctx.card as usize].types.contains(&CardType::Action)
        }))
    }

    /// `m`, `seat`'s, may wake now (Gracetius): ready, locked, not woken
    /// yet, out of combat, during another Methuselah's action or as they
    /// play an action card (ANK 20210817, rules-qa 96.4).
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

    /// What `seat` may use or play whenever it holds the impulse: the
    /// untimed abilities of cards in play and the cards timed so (Angel of
    /// Berlin, rules-qa 103.6).
    pub(crate) fn any_impulse_options(&self, seat: SeatId) -> Vec<Choice> {
        let mut out = self.ability_options(seat, Window::AnyImpulse);
        out.extend(self.play_options(seat, &[Window::AnyImpulse], None));
        out
    }

    /// What `seat` may play or use at an impulse in `windows`: the cards,
    /// the abilities of cards in play timed like them (Bowl of Convergence
    /// [AUS] on a block attempt), and the untimed abilities.
    pub(crate) fn impulse_options(&self, seat: SeatId, windows: &[Window]) -> Vec<Choice> {
        let mut out = self.play_options(seat, windows, None);
        for &w in windows {
            out.extend(self.ability_options(seat, w));
        }
        out.extend(self.any_impulse_options(seat));
        out
    }

    /// The vampire under Perfect Clarity a play of `card` (mode `mode`) by
    /// `actor` does not affect: a reaction card requiring Dominate or
    /// Presence, the actor not that vampire (whose own card is a modifier).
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

    /// Every legal play of a card from `seat`'s hand in any of `windows`,
    /// enumerated from the definitions.
    pub(crate) fn play_options(
        &self,
        seat: SeatId,
        windows: &[Window],
        played: Option<&PlayCtx>,
    ) -> Vec<Choice> {
        self.play_options_by(seat, windows, played, None)
    }

    /// `play_options`, an ally's `lobby` grant ("as a vampire") reaching the
    /// political action cards Charming Lobby names (RTR 20020501); a play from
    /// an ash heap at once offered only with one to make, Blood of the Cobra
    /// only with a strike to play.
    fn play_options_by(
        &self,
        seat: SeatId,
        windows: &[Window],
        played: Option<&PlayCtx>,
        lobby: Option<cards::AsVampire>,
    ) -> Vec<Choice> {
        let virtual_hand = self.virtual_hand(seat);
        let mut out = self.play_options_in(seat, windows, played, lobby, &virtual_hand);
        // Spiritual Guidance, Reality Mirror: only where a card they would
        // play is playable now, no legal no-op (owner, 2026-11-17: rules-qa
        // 122.215, an exception to 17.4).
        out.retain(|o| match *o {
            Choice::Play { card, mode, .. } => {
                let c = virtual_hand[card as usize].0;
                cards::lookup(c).is_none_or(|d| {
                    self.ash_play_offered(seat, windows, played, c, &d.modes[mode as usize])
                })
            }
            _ => true,
        });
        // Blood of the Cobra [QUI]: only with a strike to play (rules-digest
        // D14; advanced rules §1.6.5).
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

    /// Playable non-ranged strike `(card, mode, target)` triples from `seat`'s
    /// real hand requiring `disc` for `actor` (Blood of the Cobra [QUI];
    /// owner, rules-qa 131.5).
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

    /// `mode` of `card` plays from an ash heap at once (Spiritual Guidance,
    /// Reality Mirror): whether a card it would play is playable by `seat`
    /// in `windows` now (`played` the card whose as-played window it is),
    /// in the decision's own terms (`ash_plays_fit`); a copy of the card
    /// itself not counted (its limit bars it once played). Any other mode:
    /// true.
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

    /// The plays of `options` from an ash heap at once (`ash_play_source`)
    /// that fit the decision: at the aim decision on a chosen strike, aims
    /// only (owner, 2026-11-17: rules-qa 122.215).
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

    /// [`Engine::play_options_by`] over the virtual hand `virtual_hand`.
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
        // A card on a Fleshforge Chamber: played by a vampire of its clan.
        let store_clan = |i: usize| {
            // Spiritual Guidance's ash heap, Mikael's library: as if from
            // hand, no clan.
            if virtual_hand[i].1.is_some_and(crate::state::virtual_source) {
                return Some("");
            }
            virtual_hand[i].1.and_then(|loc| {
                cards::lookup(st.cards[loc.index()].card)?.modes[0]
                    .effects
                    .iter()
                    .find_map(|e| match e {
                        Effect::PlayableFromStore(c) => Some(*c),
                        _ => None,
                    })
            })
        };
        for (hi, &(card, _)) in virtual_hand.iter().enumerate() {
            // Copies alike (same card, same place): one play for them all
            // (owner, 2026-10-04).
            if virtual_hand[..hi].contains(&virtual_hand[hi]) {
                continue;
            }
            let Some(def) = cards::lookup(card) else {
                continue;
            };
            if def.out_of_turn && st.seats[seat.index()].out_of_turn.is_some() {
                continue; // never two out-of-turn cards between your turns
            }
            // "You cannot voluntarily contest cards with yourself" (rulebook
            // "Contested Cards"; spec §1.13.1): a unique card is not
            // playable while a copy of it is in play under this seat —
            // contested or not (rules-qa 7.1); its combat modes enter no
            // play (Spirit Claws, ANK 20180629), nor an out-of-turn mode
            // outside the master phase placing nothing (Vox Senis: to the
            // ash heap; Leadership Vacuum's enters play).
            let unique_held = st.controls_unique_copy(seat, card);
            for (mi, mode) in def.modes.iter().enumerate() {
                if !mode.windows.iter().any(|w| windows.contains(w)) {
                    continue;
                }
                let enters_no_play = mode.windows.iter().all(|w| w.is_combat())
                    || def.out_of_turn
                        && !mode.windows.contains(&Window::MasterPhase)
                        && !mode.effects.iter().any(|e| {
                            matches!(
                                e,
                                Effect::PutInPlay | Effect::PutOnTarget | Effect::PutOnActor
                            )
                        });
                if unique_held && !enters_no_play {
                    continue;
                }
                // The rulebook's one limited bleed increase per action; a
                // conditional one counts only while its condition holds,
                // read on the acting minion (Foreshadowing Destruction, PIB
                // 20110817).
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
                        continue;
                    }
                }
                let tags = LIBRARY[card as usize].modes[cards::library_mode(card, mi)].tags;
                let clans = LIBRARY[card as usize].clans;
                for actor in self.actor_candidates(seat, mode) {
                    // "They cannot play cards named Torn Signpost"
                    // (Preternatural Strength); Legion's fledgling, its
                    // vampire not ready.
                    if actor.is_some_and(|m| st.bars_playing(m, card) || !st.tether_holds(m)) {
                        continue;
                    }
                    // Fata Amria: "cards requiring any superior Disciplines";
                    // Withering [THN]: any Disciplines; the mode played
                    // (rules-digest D29).
                    if actor.is_some_and(|m| {
                        let any = st.bears(m, cards::Modifier::BearerCannotPlayDisciplines);
                        let superior = st.bears(m, cards::Modifier::BearerCannotPlaySuperior);
                        (any || superior)
                            && tags.iter().any(|t| {
                                cards::is_discipline(t)
                                    && (any || t.chars().all(|c| c.is_ascii_uppercase()))
                            })
                    }) {
                        continue;
                    }
                    // Helena, locked: reactions requiring Auspex only.
                    if let (Some(m), Some(a)) = (actor, action) {
                        if st.minions[m.index()].locked
                            && !a.woken.contains(&m)
                            && a.aus_unlocked.contains(&m)
                            && a.seat != seat
                            && !mode.requires.contains(&Requirement::LockedActor)
                            && !mode.requires.contains(&Requirement::MayBeLocked)
                            && !tags.iter().any(|t| t.eq_ignore_ascii_case("aus"))
                        {
                            continue;
                        }
                    }
                    // "Unlocks and attempts to block": only a minion that
                    // could.
                    if mode.requires.contains(&Requirement::CanAttemptBlock)
                        && !actor.is_some_and(|m| self.can_attempt_block(seat, m))
                    {
                        continue;
                    }
                    if mode.requires.contains(&Requirement::CanAttemptBlockLocked)
                        && !actor.is_some_and(|m| self.can_attempt_block_with(seat, m, true))
                    {
                        continue;
                    }
                    if (mode.requires.contains(&Requirement::NotPlayedThisGame)
                        || mode
                            .requires
                            .contains(&Requirement::NoMoreOnceReferendumFails)
                        || LIBRARY[card as usize].types.contains(&CardType::Event))
                        && st.once_played.contains(&card)
                    {
                        continue;
                    }
                    if mode
                        .requires
                        .contains(&Requirement::NotPlayedThisGameBySeat)
                        && st.once_played_by.contains(&(seat, card))
                    {
                        continue;
                    }
                    let last = st.seats[seat.index()].previous_turn;
                    if mode.requires.contains(&Requirement::NotPlayedByYouLastTurn)
                        && st.seats[seat.index()].played_at.0.iter().any(|&(c, t)| {
                            LIBRARY[c as usize].name == LIBRARY[card as usize].name && t == last
                        })
                    {
                        continue;
                    }
                    if mode.requires.contains(&Requirement::NotPlayedThisTurn)
                        && st.turn_played.contains(&card)
                    {
                        continue;
                    }
                    if mode.requires.contains(&Requirement::ActionCardToAsh)
                        && !action.is_some_and(|a| self.action_card_to_ash(a))
                    {
                        continue;
                    }
                    if mode.requires.contains(&Requirement::PoliticalCardToAsh)
                        && !action.is_some_and(|a| self.political_card_to_ash(a))
                    {
                        continue;
                    }
                    if mode.requires.contains(&Requirement::ActionWeaponEquippable)
                        && !action.is_some_and(|a| self.action_weapon_cost(a).is_some())
                    {
                        continue;
                    }
                    // "Play this card during your minion phase" (Emergency
                    // Preparations' alternative).
                    if mode.requires.contains(&Requirement::OwnMinionPhase)
                        && !self.in_own_minion_phase(seat)
                    {
                        continue;
                    }
                    if st.barred_this_turn.contains(&card) {
                        continue;
                    }
                    // Mimir: no other Methuselah's master card targets him,
                    // the bleeding vampire Archon Investigation burns
                    // included (LSJ 20010817, PIB 20131013).
                    if mode.effects.contains(&Effect::BurnActingMinion)
                        && action.is_some_and(|a| st.shielded_from_master(a.acting, seat, card))
                    {
                        continue;
                    }
                    // Approximation of Loyalty [PRE]: no more action
                    // modifiers on this action.
                    if action.is_some_and(|a| a.no_more_modifiers && a.seat == seat)
                        && LIBRARY[card as usize]
                            .types
                            .contains(&CardType::ActionModifier)
                        && matches!(mode.actor, Actor::ActingMinion | Actor::OtherOwnMinion)
                    {
                        continue;
                    }
                    // Perfect Clarity: no Dominate or Presence reaction
                    // this action, bleed redirection included (LSJ
                    // 20010621), but the polling step's own votes (rules-qa
                    // 71.25); with [THA], none from its combat opponent.
                    let shielded = self.clarity_shielded(card, mi, actor);
                    if let Some((v, superior)) = action.and_then(|a| a.clarity) {
                        let dom_pre = tags.iter().any(|t| {
                            t.eq_ignore_ascii_case("dom") || t.eq_ignore_ascii_case("pre")
                        });
                        let as_reaction = LIBRARY[card as usize]
                            .types
                            .contains(&CardType::Reaction)
                            && !matches!(mode.actor, Actor::ActingMinion | Actor::OtherOwnMinion);
                        let polling = referendum
                            .is_some_and(|r| r.step == crate::referendum::RefStep::Polling);
                        let opposing = superior
                            && combat.is_some_and(|c| {
                                c.side_of_minion(v)
                                    .is_some_and(|i| actor == Some(c.sides[1 - i].minion))
                            });
                        if dom_pre && (as_reaction && !polling || opposing) {
                            continue;
                        }
                    }
                    // Concoction of Vitality: no Discipline card for the
                    // acting vampire this action.
                    if action.is_some_and(|a| a.no_discipline_cards && a.seat == seat)
                        && LIBRARY[card as usize]
                            .modes
                            .iter()
                            .any(|lm| lm.tags.iter().any(|t| cards::is_discipline(t)))
                    {
                        continue;
                    }
                    // Arnulf Jormungandrsson, from his attempt on: the
                    // acting minion's modifiers by the mode played (D29), a
                    // dual card it plays a modifier (D18); Valerius Maior's
                    // its combat cards too. A card of either Discipline
                    // requires the one used (LSJ 20011204-3): barred only
                    // with no other the minion has.
                    if action.is_some_and(|a| {
                        let lib = &LIBRARY[card as usize];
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
                        // Blood Siege: any card played as an action modifier
                        // (LSJ 20001109), a dual one as a reaction not (D18).
                        modifier && a.no_modifiers
                            || actor == Some(a.acting)
                                && (modifier && hit(&a.modifier_bars)
                                    || lib.types.contains(&CardType::Combat) && hit(&a.combat_bars))
                    }) {
                        continue;
                    }
                    // "Gehenna events cannot be played" (The Fourth Cycle).
                    if LIBRARY[card as usize].labels.contains(&Label::Gehenna)
                        && st.gehenna_barred()
                    {
                        continue;
                    }
                    // A boon putting itself in play, on a minion too (Minor
                    // Boon): not played (rules-qa 115.7).
                    if LIBRARY[card as usize].labels.contains(&Label::Boon)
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
                        continue;
                    }
                    if mode.requires.contains(&Requirement::OnePerMethuselah)
                        && st.controls_card_copy(seat, card)
                        || mode.requires.contains(&Requirement::NoCopyInPlay)
                            && st.card_copy_in_play(card)
                    {
                        continue;
                    }
                    // The Holds: the one it goes to (a target's in the
                    // target filter).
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
                        continue;
                    }
                    // Hiding in the Open: no such card while its Laibon acts.
                    let titled_card = cards::requires_non_laibon_title(mode);
                    if titled_card
                        && action.is_some_and(|a| {
                            st.bears(a.acting, cards::Modifier::NoNonLaibonTitleCards)
                        })
                    {
                        continue;
                    }
                    // "Frenzy cards cannot be used on this vampire"
                    // (Tranquility Shield): checked on the minion it would
                    // be played on.
                    // The Path of the Scorched Heart: its bearer, in or out
                    // of combat.
                    let immune = |m: MinionId| {
                        st.frenzy_immune(m)
                            || combat.is_some_and(|c| {
                                c.side_of_minion(m)
                                    .is_some_and(|i| c.sides[i].frenzy_immune)
                            })
                    };
                    // Bloodlust: played on its picks, masked one by one.
                    let on = self
                        .frenzy_on(card, mi as u8, actor, Target::None)
                        .filter(|_| !frenzy_on_picks(card, mi as u8));
                    if on.is_some_and(immune) {
                        continue;
                    }
                    // Johann Matheson: a card aimed at him with no target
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
                        continue;
                    }
                    // Mummify [ser] and Carver's hostage counters: no leave
                    // torpor action, a card's included (LSJ 19980126: Rapid
                    // Healing).
                    if actor.is_some_and(|m| {
                        st.hosts(m, cards::Modifier::HostNoLeaveTorporAction)
                            || st.minions[m.index()].hostage > 0
                    }) && mode.effects.contains(&Effect::ActorLeavesTorpor)
                    {
                        continue;
                    }
                    // Martinelli's Ring: no shunned card its bearer would
                    // put on himself (LSJ 20080212).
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
                        continue;
                    }
                    // "Cancel an action card targeting this Laibon"
                    // (Supernatural Resistance).
                    if mode
                        .requires
                        .contains(&Requirement::PlayedActionTargetsActor)
                        && !played.zip(actor).is_some_and(|(p, m)| {
                            LIBRARY[p.card as usize].types.contains(&CardType::Action)
                                && p.target == Target::Minion(m)
                        })
                    {
                        continue;
                    }
                    // "Cancel a frenzy card as it is played" (Bliss).
                    if mode.requires.contains(&Requirement::PlayedFrenzy)
                        && (!played.is_some_and(|p| {
                            self.frenzy_on(p.card, p.mode, p.actor, p.target).is_some()
                        }) || actor.is_some_and(|m| self.frenzy_cancel_barred(m)))
                    {
                        continue;
                    }
                    // "Cancel a frenzy card played on this vampire as it is
                    // played" (Predator's Transformation [abo]).
                    if mode.requires.contains(&Requirement::PlayedFrenzyOnActor)
                        && (!played
                            .zip(actor)
                            .is_some_and(|(p, m)| self.frenzy_on_all(p).contains(&m))
                            || actor.is_some_and(|m| self.frenzy_cancel_barred(m)))
                    {
                        continue;
                    }
                    // "Cancel the opposing minion's strike card as it is
                    // played" (Anticipation [AUS]).
                    if mode.requires.contains(&Requirement::PlayedStrikeByOpponent)
                        && !played
                            .zip(actor)
                            .is_some_and(|(p, m)| self.strike_card_against(m, p))
                    {
                        continue;
                    }
                    // "As the opposing minion plays a card" (Botched Move).
                    if mode.requires.contains(&Requirement::PlayedByOpposingMinion)
                        && !played.zip(actor).is_some_and(|(p, m)| {
                            combat.is_some_and(|c| {
                                c.opponent_of(m).is_some_and(|o| p.actor == Some(o))
                            })
                        })
                    {
                        continue;
                    }
                    // "A strike card … or a grapple card as it is played by
                    // the opposing minion" (Charismatic Aura).
                    if mode
                        .requires
                        .contains(&Requirement::PlayedStrikeOrGrappleByOpponent)
                        && !played.zip(actor).is_some_and(|(p, m)| {
                            self.strike_card_against(m, p) || self.grapple_card_against(m, p)
                        })
                    {
                        continue;
                    }
                    if mode
                        .requires
                        .contains(&Requirement::PlayedRestrictsStrikesByOpponent)
                        && !played
                            .zip(actor)
                            .is_some_and(|(p, m)| self.restricts_strikes_of(m, p))
                    {
                        continue;
                    }
                    if mode
                        .requires
                        .contains(&Requirement::PlayedAimFrenzyGrappleByOpponent)
                        && !played
                            .zip(actor)
                            .is_some_and(|(p, m)| self.aim_frenzy_grapple_against(m, p))
                    {
                        continue;
                    }
                    if mode.requires.contains(&Requirement::CanAttemptBlockAnyone)
                        && !actor.is_some_and(|m| self.can_attempt_block_anyone(seat, m))
                    {
                        continue;
                    }
                    // Nothing in hand it could equip (Angel's Gift).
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
                            continue;
                        }
                    }
                    // Nothing in hand it could employ (Pack Alpha [ani]).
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
                                continue;
                            }
                        }
                    }
                    // Nothing Charming Lobby could call.
                    if let (Some(Terms::NamedReferendum), Some(m)) = (mode.terms, actor) {
                        if self.named_referendums(seat, m, (card, mi as u8)).is_empty() {
                            continue;
                        }
                    }
                    // No clan with a vampire younger than the actor
                    // (Condemn the Sins of the Father, rules-qa 121.28).
                    if let (Some(Terms::ChooseYoungerClan), Some(m)) = (mode.terms, actor) {
                        if crate::referendum::clans()
                            .into_iter()
                            .all(|k| st.younger_of_clan(k, m, seat).is_empty())
                        {
                            continue;
                        }
                    }
                    // An X blood cost with a printed minimum the actor
                    // cannot pay (Monkey Wrench: "X must be 1, 2 or 3").
                    if let (Some(Terms::XBloodIn { min, max }), Some(m)) = (mode.terms, actor) {
                        let ctx = PlayCtx::new(seat, card, mi as u8, Some(m), Target::None, 0);
                        if self.x_blood_in(&ctx, min, max).is_empty() {
                            continue;
                        }
                    }
                    // A political action card cannot be played if its terms
                    // cannot be met (LSJ 20100129).
                    if mode.effects.iter().any(|e| match (e, actor) {
                        (Effect::CallReferendum(r), Some(m)) => !r.feasible(st, seat, m, mode),
                        _ => false,
                    }) {
                        continue;
                    }
                    // Clan requirement: the playing minion's clan, or (a
                    // Methuselah's card) a ready vampire of the clan, or
                    // one playing as it (Abraham Mellon, Lady Scarlett
                    // Churchill), or recruiting it as if (Winterlich), or
                    // meeting it once (Vidal Jarbeaux, LSJ 20091015).
                    if !clans.is_empty() {
                        let keys: Vec<cards::MetKey> =
                            clans.iter().map(|&c| cards::MetKey::Clan(c)).collect();
                        let ok = match actor {
                            Some(m) => {
                                st.meets_clan(m, clans, false)
                                    || st.recruits_as_if(m, card)
                                    || st.once_key(m, &keys).is_some()
                            }
                            None => st.minions_of(seat).any(|m| {
                                st.minions[m.index()].ready()
                                    && (st.meets_clan(m, clans, true)
                                        || st.once_key(m, &keys).is_some())
                            }),
                        };
                        if !ok {
                            continue;
                        }
                    }
                    // Path icon: the playing minion follows the path, or
                    // (a Methuselah's card) a ready vampire of theirs does
                    // (rules-qa 49.7), or meets it once (Vidal Jarbeaux).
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
                            continue;
                        }
                    }
                    // "This vampire cannot recruit allies or employ
                    // retainers" (Depravity).
                    if let Some(m) = actor {
                        let hires = mode.effects.iter().any(|e| {
                            matches!(
                                e,
                                Effect::DeclareAction(ActionKind::Recruit | ActionKind::Employ)
                            )
                        });
                        if hires && st.cannot_recruit_or_employ(m) {
                            continue;
                        }
                        // Marlena "can perform only 1 recruit ally action
                        // each turn".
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
                            continue;
                        }
                    }
                    // An ally playing this card "as a vampire" (Spectral
                    // Servitor): the card's own requirements see an
                    // Independent vampire of the grant's capacity (LSJ
                    // 20020503; rulebook "Allies").
                    let as_vampire = actor
                        .and_then(|m| cards::plays_card_as_vampire(st, m, card, mi))
                        .or(lobby);
                    if let Some(m) = actor {
                        // Reality Mirror's lend (LSJ 20020426: only that).
                        let mirrored = virtual_hand[hi]
                            .1
                            .is_some_and(|f| crate::state::mirrored_ash(f).is_some());
                        // Persistent Echo's lend: its Discipline only (LSJ
                        // 20051114).
                        let echoed = virtual_hand[hi]
                            .1
                            .filter(|&f| !crate::state::virtual_source(f))
                            .and_then(|f| store_lend(st, f))
                            .is_some_and(|(d, superior)| {
                                cards::met_lending(st, m, card, mi, d, superior)
                            });
                        if !cards::has_disciplines(st, m, card, mi)
                            && !(mirrored && cards::met_lending_one_basic(st, m, card, mi))
                            && !echoed
                        {
                            continue;
                        }
                        // Inscription: its lent level only, "the basic
                        // ability" (the superior's: either).
                        let inscribed = virtual_hand[hi].1.is_some_and(|f| store_used_free(st, f));
                        if inscribed && !echoed {
                            continue;
                        }
                        // "Cannot use cards requiring Celerity" (Nehemiah):
                        // the mode played.
                        // Ferox: an opposing minion's bar too.
                        let opponent = self
                            .combat
                            .as_ref()
                            .and_then(|c| c.side_of_minion(m).map(|i| c.sides[1 - i].minion));
                        let barred = st.printed_mod(
                            m,
                            cards::Stat::CannotPlay,
                            crate::state::PrintedCtx {
                                card: Some((card, mi as u8)),
                                opponent,
                                // Aimee Laroux: a dual card barred only as
                                // a reaction (rules-digest D18).
                                reacting: self.action.as_ref().is_none_or(|a| a.acting != m),
                                ..Default::default()
                            },
                        );
                        if barred > 0 {
                            continue;
                        }
                        // One political action per minion per turn
                        // (rulebook "Political Action"); one Delaying
                        // Tactics canceled is not taken again this turn by
                        // the seat's minions.
                        if mode.effects.contains(&Effect::DeclareAction(
                            crate::decision::ActionKind::Political,
                        )) && (st.minions[m.index()].political_this_turn
                            || st.seats[seat.index()]
                                .forbidden_political
                                .contains(&ActionId::Card(card)))
                        {
                            continue;
                        }
                        // One bleed a minion each turn (rulebook "Bleed"),
                        // with a bleed action card too (Entrancement [pre]).
                        if mode
                            .effects
                            .contains(&Effect::DeclareAction(crate::decision::ActionKind::Bleed))
                            && (!st.may_bleed_now(m)
                                || mode.target.is_none_or(|t| t.kind != TargetKind::Seat)
                                    && st.bleed_barred(m, st.prey(seat)))
                        {
                            continue;
                        }
                        // NRA (rules-qa 1.4): same action card name once per
                        // minion per turn, again as many times as a card
                        // let it (Nocturn [OBT]).
                        if mode
                            .effects
                            .iter()
                            .any(|e| matches!(e, Effect::DeclareAction(_)))
                            && st.performed_this_turn(m, card) > st.repeats_of(m, card)
                        {
                            continue;
                        }
                        if self.discipline_barred(m, card, mi as u8) {
                            continue;
                        }
                        let x = self.terms_x(seat, card, mode).unwrap_or(0);
                        let ctx = PlayCtx::new(seat, card, mi as u8, Some(m), Target::None, x);
                        let (pool, blood) = self.play_cost(&ctx);
                        let (pool, blood) = self.with_potential(&ctx, pool, blood, 0);
                        // Burden the Mind's toll beyond the pool left: not
                        // offered (D3).
                        if pool > st.seats[seat.index()].pool
                            && self.unlock_toll(mode.effects, Some(m), Target::None, None, &[]) > 0
                        {
                            continue;
                        }
                        // A burn the card asks for, beyond its cost as paid
                        // (ANK 20210226).
                        let beyond = mode
                            .requires
                            .iter()
                            .find_map(|r| match r {
                                Requirement::ActorBloodAtLeast(n) => Some(*n),
                                _ => None,
                            })
                            .unwrap_or(0)
                            + cards::paid_discipline_blood(st, m, card, mi).unwrap_or(0)
                            // Matteus's title grant, burned as he plays the
                            // card (LSJ 20090722).
                            + match self.title_grant(&ctx) {
                                Some((b, false)) => b,
                                _ => 0,
                            };
                        if blood + beyond > st.minions[m.index()].blood {
                            continue;
                        }
                        // Determine: barred for this minion this turn; Shape
                        // Mastery: this action, or this combat outside one.
                        if st.barred_for_minion.contains(&(m, card))
                            || action.is_some_and(|a| a.barred_for_minion.contains(&(m, card)))
                            || action.is_none()
                                && combat.is_some_and(|c| c.barred_for_minion.contains(&(m, card)))
                        {
                            continue;
                        }
                        // Immense Size: grapple cards this combat.
                        if combat.is_some_and(|c| {
                            c.side_of_minion(m).is_some_and(|i| {
                                LIBRARY[card as usize]
                                    .labels
                                    .iter()
                                    .any(|l| c.sides[i].barred_labels.contains(l))
                            })
                        }) {
                            continue;
                        }
                        // "[n CONVICTION]": an imbued holding them.
                        let convictions = cards::conviction_cost(card, mi as u8, x) as usize;
                        if convictions > 0
                            && !(st.minions[m.index()].is_imbued()
                                && st.convictions(m).len() >= convictions)
                        {
                            continue;
                        }
                        // "This ally cannot have or use equipment or
                        // retainers" (Bone Shambler); "he cannot have or
                        // use retainers" (Angelo: no employ, LSJ 20050315).
                        let types = LIBRARY[card as usize].types;
                        if (st.no_equipment_or_retainers(m)
                            && types.contains(&crate::library::CardType::Equipment))
                            || (st.no_retainers(m)
                                && types.contains(&crate::library::CardType::Retainer))
                        {
                            continue;
                        }
                        // "This ally cannot have or use equipment"
                        // (Gravebound Drone); nor strike to steal one
                        // (Lorrie Dunsirn: LSJ 20050315, LSJ 20010210).
                        if st.no_equipment(m)
                            && (LIBRARY[card as usize]
                                .types
                                .contains(&crate::library::CardType::Equipment)
                                || mode
                                    .effects
                                    .contains(&Effect::Strike(cards::StrikeKind::StealEquipment)))
                        {
                            continue;
                        }
                        // Anachronism: no ranged weapon, from hand or
                        // becoming one (Zip Gun).
                        if st.ranged_barred(m, card) {
                            continue;
                        }
                        // An ally never pays a blood cost (advanced rules
                        // 5.5.1) nor plays political action cards (rulebook
                        // "Political action cards"), unless it plays the
                        // card "as a vampire" (rulebook "Allies"), action
                        // cards excepted where printed.
                        if st.minions[m.index()].is_ally() {
                            let lib = &LIBRARY[card as usize];
                            let as_vampire = as_vampire.is_some();
                            // Djeneba's toll is a minion's "blood or life":
                            // an ally pays it in life (rules-qa 42.2).
                            let toll =
                                self.strike_card_toll(m, card, mi as u8, cards::Target::None)
                                    + self.intercept_toll(card, mi as u8);
                            // The Shard can take a blood cost to 0 for it
                            // (ANK 20230621), announced with the card (LSJ
                            // 20090705).
                            if !as_vampire
                                && (blood.saturating_sub(toll) > 0
                                    || lib
                                        .types
                                        .contains(&crate::library::CardType::PoliticalAction))
                            {
                                continue;
                            }
                        }
                        // "A vampire can play only one X each round / combat /
                        // action" (a canceled play counted at announcement).
                        let name = LIBRARY[card as usize].name;
                        let hit =
                            |v: &[(MinionId, &str)]| v.iter().any(|&(a, n)| a == m && n == name);
                        let limited = match mode.limit {
                            None => false,
                            Some(Limit::PerRound) => combat.is_some_and(|c| hit(&c.played_round)),
                            Some(Limit::NotAfterLastRound) => {
                                combat.is_some_and(|c| hit(&c.played_last_round))
                            }
                            Some(Limit::PerCombat) => combat.is_some_and(|c| hit(&c.played_combat)),
                            Some(Limit::OnePerCombat) => combat
                                .is_some_and(|c| c.played_combat.iter().any(|&(_, n)| n == name)),
                            Some(Limit::PerCombatThisMode) => combat.is_some_and(|c| {
                                c.played_combat_modes.contains(&(m, card, mi as u8))
                            }),
                            Some(Limit::PerAction) => action.is_some_and(|a| hit(&a.played)),
                            Some(Limit::PerExchange) => {
                                combat.is_some_and(|c| hit(&c.played_exchange))
                            }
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
                        // Rulebook "Action Modifier" / "Reaction": once per
                        // minion per action, by name whatever the level
                        // (rules-qa 46.1), a canceled one counted (advanced
                        // rules §1.8.3).
                        let once = combat.is_none()
                            && once_per_action(card)
                            && action.is_some_and(|a| hit(&a.played));
                        if limited || once {
                            continue;
                        }
                        // Effect-derived combat legality (alternation, the
                        // limited additional strike, grapples).
                        if let Some(c) = combat {
                            // An actor out of the combat plays for its
                            // Methuselah's combatant (Touch of Valeren [FOR]).
                            if let Some(i) = c.side_of_minion(m).or_else(|| {
                                (mode.actor == Actor::OwnOutOfCombat)
                                    .then(|| c.side_of(seat))
                                    .flatten()
                            }) {
                                if !c.allows(st, mode, i) {
                                    continue;
                                }
                                // Strike at the True Flesh: a card prevents
                                // none of the hardened damage (LSJ
                                // 20001114: no prevention without damage).
                                if let crate::combat::Step::Prevent(p) = c.step {
                                    let hard = c.sides[p].hardened;
                                    if hard > 0
                                        && c.preventable(p) == 0
                                        && mode.effects.iter().any(|e| e.prevents())
                                    {
                                        continue;
                                    }
                                }
                                // Target Leg: a maneuver or press used now
                                // from a card played requiring one of these.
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
                                        continue;
                                    }
                                }
                                // Coordinate Attacks: no strike card this
                                // round; Thoughts Betrayed [DOM]: this
                                // combat — one played for its maneuver too
                                // (ANK 20210928-2).
                                if (c.sides[i].no_strike_cards_round == Some(c.round)
                                    || c.sides[i].no_strike_cards_combat)
                                    && mode.effects.iter().any(|e| {
                                        matches!(
                                            e,
                                            Effect::Strike(_)
                                                | Effect::CommittedStrike(_)
                                                | Effect::WeaponStrikePlus(_)
                                                | Effect::CommittedWeaponStrikePlus(_)
                                        )
                                    })
                                {
                                    continue;
                                }
                                // Under a Fortitude-proof strike, no
                                // prevention card requiring Fortitude, even to
                                // cycle (LSJ 20050628); pressing
                                // (Indomitability [FOR]) stays legal in
                                // Step::Press.
                                let prevention = c.step != crate::combat::Step::Press
                                    && mode.effects.iter().any(|e| e.prevents());
                                if c.sides[i].no_fortitude_prevention
                                    && prevention
                                    && tags.iter().any(|t| t.eq_ignore_ascii_case("for"))
                                {
                                    continue;
                                }
                                // Death of the Drum: only those requiring
                                // its Disciplines, even to cycle (LSJ
                                // 20050628).
                                if prevention
                                    && c.sides[i].prevention_only_by.is_some_and(|only| {
                                        !crate::combat::requires_any(tags, only)
                                    })
                                {
                                    continue;
                                }
                                // Strikes restricted to vampires (Waxen
                                // Poetica: "not usable against ... a
                                // retainer") cannot be aimed at a retainer via
                                // Target Retainer either.
                                if mode.effects.contains(&Effect::AimAtTargetRetainer) {
                                    let side = &c.sides[i];
                                    let no_retainer = side.strike_source.is_some_and(|cid| {
                                        cards::lookup(st.cards[cid.index()].card).is_some_and(|d| {
                                            d.abilities.iter().any(|a| {
                                                a.windows.contains(&Window::CombatStrikeDeclaration)
                                                    && a.requires
                                                        .contains(&Requirement::OpponentVampire)
                                            })
                                        })
                                    }) || side.strike_play.is_some_and(
                                        |(lib, m)| {
                                            cards::lookup(lib).is_some_and(|d| {
                                                d.modes[m as usize]
                                                    .requires
                                                    .contains(&Requirement::OpponentVampire)
                                            })
                                        },
                                    );
                                    if no_retainer {
                                        continue;
                                    }
                                }
                            }
                        }
                    }
                    // A woken minion ignores the requirement to be unlocked
                    // for a reaction card (On the Qui Vive; Touch of
                    // Clarity), before its action is declared too (rules-qa
                    // 96.4).
                    let woken_reaction = mode.actor == cards::Actor::ReactingMinion
                        && LIBRARY[card as usize].types.contains(&CardType::Reaction)
                        && actor.is_some_and(|m| {
                            st.pre_woken.contains(&m)
                                || action.is_some_and(|a| a.woken.contains(&m))
                        });
                    // Al-Ashrad: a strike played with Blood Sorcery in the
                    // first round.
                    let sorcery_first_round = actor.is_some_and(|m| st.sorcery_first_round(m))
                        && is_strike_mode(card, mi as u8)
                        && played_disciplines(card, mi as u8)
                            .iter()
                            .any(|d| d.eq_ignore_ascii_case("tha"));
                    if !mode.requires.iter().all(|&r| {
                        (woken_reaction && r == Requirement::ActorUnlocked)
                            || (sorcery_first_round && r == Requirement::NotFirstRound)
                            || actor.is_some_and(|m| {
                                cards::plays_as_sect_or_title(st, m, r, Some((card, mi as u8)))
                            })
                            || actor.is_some_and(|m| cards::meets_once(st, m, mode, r))
                            // An either/or requirement one alternative of
                            // which the actor meets as if (Matteus and
                            // Auto-da-fé's cardinal).
                            || actor.is_some_and(|m| match r {
                                Requirement::AnyOf(alts) => alts.iter().any(|alt| {
                                    alt.iter().all(|&q| {
                                        cards::plays_as_sect_or_title(
                                            st,
                                            m,
                                            q,
                                            Some((card, mi as u8)),
                                        ) || cards::holds(
                                            q,
                                            st,
                                            seat,
                                            actor,
                                            played,
                                            action,
                                            combat,
                                            referendum,
                                            mode.waives_needed,
                                        )
                                    })
                                }),
                                _ => false,
                            })
                            || actor.is_some_and(|m| {
                                let natural = |q| {
                                    cards::plays_as_sect_or_title(st, m, q, Some((card, mi as u8)))
                                        || cards::holds(
                                            q,
                                            st,
                                            seat,
                                            actor,
                                            played,
                                            action,
                                            combat,
                                            referendum,
                                            mode.waives_needed,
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
                                && st.minions_of(seat).any(|m| {
                                    st.minions[m.index()].ready()
                                        && cards::meets_once(st, m, mode, r)
                                })
                            || as_vampire.is_some_and(|g| match r {
                                Requirement::ActorSectIn(ss) => ss.contains(&g.sect),
                                Requirement::ActorCapacityAtLeast(n) => g.capacity >= n,
                                Requirement::ActorVampire => true,
                                Requirement::ActingAllyOrYounger => action.is_some_and(|a| {
                                    st.ally_or_younger(a.acting, g.capacity, seat)
                                }),
                                _ => false,
                            })
                            || !actor
                                .is_some_and(|m| cards::title_dormant_as_camarilla(st, m, mode, r))
                                && cards::holds(
                                    r,
                                    st,
                                    seat,
                                    actor,
                                    played,
                                    action,
                                    combat,
                                    referendum,
                                    mode.waives_needed,
                                )
                    }) {
                        continue;
                    }
                    let pool = st.seats[seat.index()].pool;
                    let declares_action = mode
                        .effects
                        .iter()
                        .any(|e| matches!(e, Effect::DeclareAction(_)));
                    // "Beast cannot play action cards": every action card —
                    // action, political action, ally, equipment, retainer
                    // (owner, 2026-10-09: rules-qa 60.4).
                    if LIBRARY[card as usize].types.iter().any(|t| {
                        matches!(
                            t,
                            CardType::Action
                                | CardType::PoliticalAction
                                | CardType::Ally
                                | CardType::Equipment
                                | CardType::Retainer
                        )
                    }) && actor.is_some_and(|m| {
                        st.printed_mod(m, cards::Stat::NoActionCards, Default::default()) > 0
                            || st.bears(m, cards::Modifier::BearerNoActionCards)
                    }) {
                        continue;
                    }
                    // Fantasy World: no card at all; The Eternal Mask: no
                    // reaction card.
                    // Polaris Coach: reactions only in a directed action
                    // targeting its vampire.
                    let reaction = LIBRARY[card as usize].types.contains(&CardType::Reaction);
                    if actor.is_some_and(|m| {
                        st.bears(m, cards::Modifier::BearerPlaysNoCards)
                            || (reaction && st.bears(m, cards::Modifier::BearerNoReactions))
                            || (reaction
                                && st.minions[m.index()].is_vampire()
                                && st.bears(
                                    m,
                                    cards::Modifier::BearerBlocksAndReactsOnlyWhenTargeted,
                                )
                                && !action.is_some_and(|a| {
                                    a.directed_seat(st).is_some()
                                        && a.target_minions().any(|t| t == m)
                                }))
                    }) {
                        continue;
                    }
                    // Minor Boon's player: not bled by its vampire, nor a
                    // bleed redirected to them (PIB 20130711).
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
                    if mode.effects.contains(&Effect::RedirectBleedToActingPrey)
                        && action.is_some_and(|a| st.bleed_barred(a.acting, st.prey(a.seat)))
                    {
                        continue;
                    }
                    let targets: Vec<Target> = match mode.target {
                        None => vec![Target::None],
                        Some(spec) => match spec.kind {
                            // A vampire in the player's uncontrolled region
                            // (Govern the Unaligned [DOM]).
                            TargetKind::Uncontrolled => {
                                (0..st.seats[seat.index()].uncontrolled.len())
                                    .filter(|&i| {
                                        self.uncontrolled_target_qualifies(seat, spec, actor, i)
                                    })
                                    .map(|i| Target::Uncontrolled(i as u8))
                                    .collect()
                            }
                            // A card in play (Far Mastery's retainer).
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
                                        // "Cannot be the target of directed
                                        // actions requiring Dominate or
                                        // Presence" (Aggressive Corpse).
                                        && !(declares_action
                                            && st.minions[id.index()].owner != seat
                                            && st.immune_to_directed(id, tags))
                                        // "Cards requiring Chimerstry can
                                        // not target him" (Draeven Softfoot):
                                        // a card printing it, any mode
                                        // played (rules-qa 17.4).
                                        && !st.shuns_card(id, card)
                                        // "Minions without Auspex cannot
                                        // perform actions directed at this
                                        // vampire" (Shadow Cloak [OBL]).
                                        && !(declares_action
                                            && st.minions[id.index()].owner != seat
                                            && actor.is_some_and(|a| !st.may_direct_at(a, id)))
                                        // An action to enter combat with a
                                        // minion its actor shuns (Reginald
                                        // Moore and the Tremere; The Oath).
                                        && !(mode.effects.contains(&Effect::EnterCombatWithTarget)
                                            && actor.is_some_and(|a| !st.may_rush(a, id)))
                                        // A take of control never contests
                                        // with oneself (owner, 2026-11-10).
                                        && !(mode.effects.iter().any(|e| e.takes_control())
                                            && st.controls_vampire_copy(seat, id))
                                        // Hiding in the Open: nor on it.
                                        && !(titled_card
                                            && st.bears(id, cards::Modifier::NoNonLaibonTitleCards))
                                        && spec.filter.iter().all(|&r| match r {
                                            // A vampire playing as the clan
                                            // the card requires (Lady
                                            // Scarlett, Toreador Grand
                                            // Ball's Toreador: ANK
                                            // 20220816-2).
                                            Requirement::TargetClan(c)
                                                if LIBRARY[card as usize]
                                                    .clans
                                                    .contains(&c) =>
                                            {
                                                st.meets_clan(id, &[c], actor != Some(id))
                                            }
                                            // "Another minion you control"
                                            // than the one playing it
                                            // (Netwar).
                                            Requirement::OtherThanPlayer => actor != Some(id),
                                            // The opposing vampire of a
                                            // combat of the action it fought
                                            // (Cardinal Sin:
                                            // Insubordination).
                                            Requirement::TargetFoughtPlayer => {
                                                action.is_some_and(|a| {
                                                    a.combats.iter().any(|p| {
                                                        p.contains(&id)
                                                            && actor.is_some_and(|x| {
                                                                x != id && p.contains(&x)
                                                            })
                                                    })
                                                })
                                            }
                                            // Younger than the one playing it,
                                            // a reacting minion too (Knotted
                                            // Cord).
                                            Requirement::YoungerThanPlayer => actor
                                                .is_some_and(|a| st.younger_by(id, a, seat)),
                                            // Coterie Tactics: two
                                            // Independents are of one sect.
                                            Requirement::SameSectAsPlayer => actor.is_some_and(|a| {
                                                st.sect_of(a).is_some()
                                                    && st.sect_of(a) == st.sect_of(id)
                                            }),
                                            // Save Face: the out-of-combat
                                            // player's clan.
                                            Requirement::SameClanAsPlayer => actor.is_some_and(|a| {
                                                let clan = st.minions[a.index()].clan();
                                                clan.is_some() && clan == st.minions[id.index()].clan()
                                            }),
                                            // The minion opposing the one
                                            // playing it, a blocker too
                                            // (Blissful Agony [VAL]).
                                            Requirement::TargetNotOfOpposingController => {
                                                cards::holds_for_minion(
                                                    r, st, seat, referendum, actor, id, action,
                                                )
                                            }
                                            Requirement::TargetFacesAggravatedStrike => {
                                                combat.is_some_and(|c| {
                                                    c.side_of_minion(id).is_some_and(|i| {
                                                        c.aggravated_strike_on(st, action, i)
                                                    })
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
                                        // "Unlock a locked Anarch you
                                        // control; that Anarch attempts to
                                        // block" (engine-checked).
                                        && (!spec.filter.contains(&Requirement::CanAttemptBlock)
                                            || self.can_attempt_block(seat, id))
                                        && (!spec
                                            .filter
                                            .contains(&Requirement::TargetOpposingSecond)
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
                                                            && tags.iter().any(|g| {
                                                                g.eq_ignore_ascii_case("for")
                                                            }))
                                                        && c.sides[t].prevention_only_by.is_none_or(
                                                            |only| {
                                                                crate::combat::requires_any(
                                                                    tags, only,
                                                                )
                                                            },
                                                        )
                                                })
                                            }))
                                })
                                .map(Target::Minion)
                                .collect(),
                            // A living Methuselah, an empty filter too (Curse
                            // of Nitocris).
                            TargetKind::Seat => (0..st.seats.len())
                                .map(|i| SeatId(i as u8))
                                .filter(|&t| {
                                    !st.seats[t.index()].ousted
                                        && !bars_bleed_at(t)
                                        && spec
                                            .filter
                                            .iter()
                                            .all(|&r| cards::holds_for_seat(r, st, seat, action, t))
                                        && !(mode.requires.contains(&Requirement::HoldRecipient(
                                            cards::Recipient::Target,
                                        )) && !st.may_take_hold(t, card, mode))
                                })
                                .map(Target::Seat)
                                .collect(),
                        },
                    };
                    let discount = actor.map_or(0, |m| recruit_off(st, (card, mi as u8), mode, m));
                    // Esbat: a second target besides the first, or none.
                    let second_needed = match mode.terms {
                        Some(Terms::SecondTarget { paired }) => Some(paired),
                        _ => None,
                    };
                    let several = targets.len() > 1;
                    for &target in &targets {
                        if second_needed.is_some() && !several {
                            continue;
                        }
                        // Sires Command: another of the target's clan and
                        // controller.
                        if let (Some(true), Target::Minion(m)) = (second_needed, target) {
                            if !targets.iter().any(|&u| match u {
                                Target::Minion(q) => q != m && st.same_clan_and_controller(m, q),
                                _ => false,
                            }) {
                                continue;
                            }
                        }
                        // An uncontrolled vampire to pick against the
                        // target: none, the card is not offered (Thicker
                        // than Blood).
                        if let (Some(Terms::OwnUncontrolled(f)), Target::Minion(m)) =
                            (mode.terms, target)
                        {
                            if cards::uncontrolled_picks(st, seat, m, f).is_empty() {
                                continue;
                            }
                        }
                        // Undue Influence [chi]: no other uncontrolled
                        // vampire to take blood from.
                        if let (Some(Terms::UncontrolledSourceAny), Target::Uncontrolled(_)) =
                            (mode.terms, target)
                        {
                            let slots: usize = st
                                .seats
                                .iter()
                                .filter(|x| !x.ousted)
                                .map(|x| x.uncontrolled.len())
                                .sum();
                            if slots < 2 {
                                continue;
                            }
                        }
                        // Bujo: no referendum to call from another's heap.
                        if let (Some(Terms::OthersAshReferendum), Some(a)) = (mode.terms, actor) {
                            let none = (0..st.seats.len() as u8).all(|o| {
                                self.others_ash_referendums(seat, a, SeatId(o)).is_empty()
                            });
                            if none {
                                continue;
                            }
                        }
                        // Inquisition: none to pick, not offered; Shared
                        // Nightmare [CHI]: fewer than three.
                        if let (Some(Terms::MinionPicks { filter, min, .. }), Some(a)) =
                            (mode.terms, actor)
                        {
                            if self.minion_pick_candidates(seat, a, filter, &[]).len()
                                < min as usize
                            {
                                continue;
                            }
                        }
                        // Dirty Contract, Contract: no vampire of the clan
                        // to choose.
                        if let Some(Terms::AnyVampireOfClan(clan)) = mode.terms {
                            if self.clan_vampires_to_choose(seat, clan).next().is_none() {
                                continue;
                            }
                        }
                        // Shadow of Taint: a card with nowhere to go.
                        if let (Some(Terms::CardDestination(h)), Target::Card(c)) =
                            (mode.terms, target)
                        {
                            let to = (0..st.minions.len()).map(|i| MinionId(i as u32));
                            if !to.into_iter().any(|m| {
                                self.card_destination_ok(seat, c, h, m)
                                    && actor.is_none_or(|a| st.may_direct_at(a, m))
                            }) {
                                continue;
                            }
                        }
                        // A master's equip from hand (Angel of Berlin): an
                        // equipment the targeted minion could take.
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
                                continue;
                            }
                        }
                        // Less the minion's printed reductions (Anne-Marie
                        // Bourgeois, Kuyén, Máddji).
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
                        // A free card, its player's pool run out too
                        // (Extremis Boon, as they are being ousted).
                        if cost <= pool.max(0) {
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
        // Light Intensifying Goggles: its bearer only; Mokolé Blood: its
        // bearer of the clan, read live (rules-qa 9.1). `Some(None)`: a
        // bearer's store no one may play from now.
        let store_bearer = |i: usize| {
            virtual_hand[i]
                .1
                .filter(|&loc| !crate::state::virtual_source(loc))
                .and_then(|loc| {
                    let c = &st.cards[loc.index()];
                    let who = store_markers(st, loc).iter().find_map(|e| match *e {
                        Effect::BearerAimStore => Some(cards::Bearer::Any),
                        Effect::BearerStore(who) => Some(who),
                        Effect::BearerUsesStoredAsIf { .. } => Some(cards::Bearer::Vampire),
                        _ => None,
                    })?;
                    Some(c.bearer().filter(|&b| who.is(st, b)))
                })
        };
        // Persistent Echo: any vampire of its controller's.
        let echoed = |i: usize| {
            virtual_hand[i]
                .1
                .filter(|&loc| !crate::state::virtual_source(loc))
                .and_then(|loc| store_lend(st, loc))
        };
        // Vestgeir's own plays.
        let from_others = |i: usize| {
            virtual_hand[i]
                .1
                .is_some_and(|f| crate::state::others_ash(f).is_some())
        };
        // Shadow Court Satyr's store: by him; his grant never reaches a hand
        // card needing a vampire.
        let stored_by = |i: usize| {
            virtual_hand[i]
                .1
                .filter(|&loc| !crate::state::virtual_source(loc))
                .and_then(|loc| {
                    let body = st.cards[loc.index()].body?;
                    (cards::stored_use_source(st, body) == Some(loc)).then_some(body)
                })
        };
        out.retain(|o| match *o {
            Choice::Play { card, actor, .. }
                if card as usize >= hand_len && stored_by(card as usize).is_some() =>
            {
                actor == stored_by(card as usize)
            }
            Choice::Play {
                card,
                mode,
                actor: Some(m),
                ..
            } if (card as usize) < hand_len && cards::stored_use_source(st, m).is_some() => {
                let c = virtual_hand[card as usize].0;
                let needs_vampire = !LIBRARY[c as usize].modes
                    [cards::library_mode(c, mode as usize)]
                .tags
                .is_empty()
                    || cards::blood_cost(st, c, 0) > 0;
                !needs_vampire || cards::plays_hand_card_as_vampire(st, m, c, mode as usize)
            }
            // Hay Ride: by the chosen minion, as an action.
            Choice::Play {
                card, mode, actor, ..
            } if card as usize >= hand_len
                && virtual_hand[card as usize].1 == Some(crate::state::ASH_NEXT_ACTION) =>
            {
                actor.is_some()
                    && actor == st.seats[seat.index()].next_from_ash.0.map(|(m, _)| m)
                    && cards::lookup(virtual_hand[card as usize].0).is_some_and(|d| {
                        d.modes[mode as usize]
                            .effects
                            .iter()
                            .any(|e| matches!(e, Effect::DeclareAction(_)))
                    })
            }
            Choice::Play { card, actor, .. }
                if card as usize >= hand_len
                    && virtual_hand[card as usize].1 == Some(crate::state::ASH_GRANTED) =>
            {
                actor.is_some_and(|m| st.plays_from_own_ash(m, virtual_hand[card as usize].0))
            }
            // Hukros: only by the minion they are on.
            Choice::Play { card, actor, .. }
                if card as usize >= hand_len
                    && virtual_hand[card as usize]
                        .1
                        .and_then(crate::state::minion_store_of)
                        .is_some() =>
            {
                actor.is_some()
                    && actor
                        == virtual_hand[card as usize]
                            .1
                            .and_then(crate::state::minion_store_of)
            }
            Choice::Play { card, actor, .. }
                if card as usize >= hand_len && from_others(card as usize) =>
            {
                actor.is_some_and(|m| {
                    st.printed_mod(
                        m,
                        cards::Stat::PlaysPoliticalFromOthersAsh,
                        Default::default(),
                    ) > 0
                })
            }
            Choice::Play { card, actor, .. }
                if card as usize >= hand_len && echoed(card as usize).is_some() =>
            {
                actor.is_some_and(|m| {
                    st.minions[m.index()].is_vampire() && st.minions[m.index()].owner == seat
                })
            }
            Choice::Play { card, actor, .. }
                if card as usize >= hand_len && store_bearer(card as usize).is_some() =>
            {
                actor.is_some() && actor == store_bearer(card as usize).flatten()
            }
            Choice::Play { card, actor, .. } if card as usize >= hand_len => {
                let clan = store_clan(card as usize);
                match actor {
                    // A store of no clan (The Erciyes Fragments): as if
                    // from hand, by any minion of its controller's or by
                    // the Methuselah.
                    None => clan == Some(""),
                    Some(m) => {
                        let v = &st.minions[m.index()];
                        v.owner == seat && (clan == Some("") || clan.is_some() && v.clan() == clan)
                    }
                }
            }
            _ => true,
        });
        out
    }

    pub(crate) fn master_request(&self) -> DecisionRequest {
        let s = self.state.active;
        let mut options = vec![Choice::Pass];
        if self.state.mpa_left(s) > 0 {
            options.extend(self.play_options(s, &[Window::MasterPhase], None));
            // Rulebook "Red List": a master phase action marks another's
            // Red List minion for the turn.
            options.extend(
                self.red_list_markable(s)
                    .into_iter()
                    .map(Choice::ChooseMinion),
            );
        }
        // "During their master phase" abilities of cards in play (Blood
        // Doll): no master phase action spent; and the untimed ones.
        options.extend(self.ability_options(s, Window::MasterPhase));
        options.extend(self.any_impulse_options(s));
        // A mandatory effect due (Brujah Debate): ordered among the rest,
        // no passing before it (rules-qa 33.1, 40.5).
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

    /// The Red List minions `s` may mark: another Methuselah's, in play,
    /// not marked by `s` yet this turn.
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
                            // Palatial Estate: its vampire gains the blood.
                            Effect::AddHostBlood(n) => {
                                if let Some(h) = self.state.cards[id.index()].bearer() {
                                    self.state.gain_blood(h, n);
                                }
                            }
                            // Snipe Hunt: "Burn this card during your next
                            // master phase".
                            Effect::BurnSelf => self.burn_card_in_play(id),
                            // Ex Nihilo: the controller's choice (ANK
                            // 20220503).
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
                            // Rico Loco: his controller's choice (rules-qa
                            // 121.40's reading of an "or").
                            Effect::NamedOntoHostElseDamage { name, damage } => {
                                self.interrupts.push(Interrupt::NamedOntoOrDamage {
                                    seat: s,
                                    minion: m,
                                    card: crate::state::find_library(name),
                                    damage,
                                });
                            }
                            // Pariah: his controller's choice, in torpor too
                            // (LSJ 20011022).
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

    /// The cards `seat` may play: its hand, then the cards on its stores
    /// (with the card they sit on: Fleshforge Chamber, Gift of Proteus,
    /// Shadow Court Satyr; Hukros's on a minion, `minion_store`), in ash
    /// heaps (`ASH_UNLOCK`, `ASH_PLAY`, `ASH_NEXT_ACTION`, Vestgeir's
    /// `ash_of`, Karsh's `ASH_GRANTED`, Reality Mirror's `mirror_of`) and a
    /// library aim found (`LIBRARY_PLAY`).
    pub fn virtual_hand(&self, seat: SeatId) -> Vec<(u16, Option<CardId>)> {
        self.virtual_hand_probing(seat, None)
    }

    /// [`Engine::virtual_hand`], with the ash heap a Spiritual Guidance or
    /// Reality Mirror played now would open (`ash_play_offered`).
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
        // Shadow Court Satyr: the card on him, while he may use it.
        for m in st.minions_of(seat) {
            if let Some(id) = cards::stored_use_source(st, m) {
                out.extend(st.cards[id.index()].stored.iter().map(|&s| (s, Some(id))));
            }
        }
        // Hukros: the cards on its minions, each its own.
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
        // The ash heap's convictions, one per name, in its own unlock phase
        // (rulebook "Appendix: Imbued Rules" 2).
        if seat == st.active && st.unlock_phase {
            out.extend(
                crate::state::distinct(&st.seats[seat.index()].ash, |c| {
                    LIBRARY[c as usize].types.contains(&CardType::Conviction)
                })
                .into_iter()
                .map(|c| (c, Some(crate::state::ASH_UNLOCK))),
            );
        }
        // Vestgeir: other Methuselahs' political action cards, one per name
        // and heap.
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
        // Hay Ride: the action card, while still in the ash heap and its
        // chosen minion still the seat's.
        if let Some((m, card)) = st.seats[seat.index()].next_from_ash.0 {
            if st.seats[seat.index()].ash.contains(&card)
                && st.minions[m.index()].present()
                && st.minions[m.index()].owner == seat
            {
                out.push((card, Some(crate::state::ASH_NEXT_ACTION)));
            }
        }
        // Karsh: the cards his text plays from the ash heap, one per name.
        if st.printed_in_play(cards::Stat::PlaysFromOwnAsh) {
            out.extend(
                crate::state::distinct(&st.seats[seat.index()].ash, |c| {
                    st.minions_of(seat).any(|m| st.plays_from_own_ash(m, c))
                })
                .into_iter()
                .map(|c| (c, Some(crate::state::ASH_GRANTED))),
            );
        }
        // Mikael Birkholm: the aim found in the library.
        if let Some(c) = self.combat.as_ref() {
            out.extend(
                c.sides
                    .iter()
                    .filter(|side| side.seat == seat)
                    .filter_map(|side| side.library_aim)
                    .map(|card| (card, Some(crate::state::LIBRARY_PLAY))),
            );
        }
        // Reality Mirror: the opposing minion's controller's.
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
        // Spiritual Guidance: the ash heap's combat cards, one per name.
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

    /// May `actor` of `seat` take an action at `target` — not an action
    /// directed at a vampire it may not direct actions at (Shadow Cloak
    /// [OBL])?
    pub(crate) fn may_direct(&self, seat: SeatId, actor: MinionId, target: Target) -> bool {
        match target {
            Target::Minion(t) => {
                self.state.minions[t.index()].owner == seat || self.state.may_direct_at(actor, t)
            }
            _ => true,
        }
    }

    /// May `actor` of `seat` take the action `ability` declares at `target`:
    /// one it may direct there (`may_direct`), not at another Methuselah's
    /// minion immune to directed actions requiring one of the ability's
    /// Disciplines (Blessing of Chaos [DEM] at Mary Johnson's steal,
    /// rules-qa 123.1), as a card's action is (`immune_to_directed`).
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

    /// The extra blood or life the next reaction card costs this action
    /// (Unleashing the Bestial Soul [DOM]), and a reaction mode granting
    /// intercept (Din of the Damned).
    pub(super) fn reaction_surcharge(&self, card: u16, mode: u8) -> u8 {
        match &self.action {
            Some(a) if LIBRARY[card as usize].types.contains(&CardType::Reaction) => {
                a.reaction_surcharge + self.intercept_toll(card, mode)
            }
            _ => 0,
        }
    }

    /// Din of the Damned's toll on a reaction card's mode, or a power's
    /// reaction (`mode` an ability), granting intercept: blood or life.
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

    /// Equipment cards in `seat`'s hand minion `m` could be equipped with
    /// now (Angel's Gift, Contraband): matching `filter`, requirements met,
    /// cost payable — its pool cost partly in blood with `blood_share`.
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
                let have = st.minions[m.index()].blood;
                let share = if blood_share {
                    (pool as u8 / 2).min(have.saturating_sub(blood)) as i32
                } else {
                    0
                };
                // Concealed Weapon: "cannot cost 3 or more pool", its cost
                // as modified in play (LSJ 20040701), announced reductions
                // and other sources aside (LSJ 20080125).
                let cheap = filter != cards::CardFilter::ConcealableWeapon || pool < 3;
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

    /// Filchware's Pawn Shop: each non-location equipment in a Methuselah's
    /// ash heap minion `m` could equip and pay for with the reductions it
    /// may take (rules-qa 38.5), by ash heap (not one played once a game
    /// already: LSJ 20040518).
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

    /// `payable_with_potential` for an equipment of `from`'s ash heap
    /// under Filchware's Pawn Shop.
    fn payable_from_ash(&self, m: MinionId, from: SeatId, card: u16) -> bool {
        let seat = self.state.minions[m.index()].owner;
        let ctx = crate::actions::found_play(seat, m, card, crate::copies::CopyId::NONE);
        let ash = if from == seat { 1 } else { -1 };
        self.payable_adjusted(&ctx, ash, false)
    }

    /// The most of `card`'s pool cost minion `m` may pay in blood
    /// (Contraband [OBF]: "up to half the cost rounded down").
    pub(super) fn blood_share_max(&self, seat: SeatId, m: MinionId, card: u16) -> u8 {
        let st = &self.state;
        let pool = cards::pool_cost(st, seat, card, Target::Minion(m));
        let have = st.minions[m.index()]
            .blood
            .saturating_sub(cards::blood_cost(st, card, 0));
        (pool as u8 / 2).min(have)
    }

    /// The least of `card`'s pool cost minion `m` must pay in blood: what
    /// the pool cannot.
    pub(super) fn blood_share_min(&self, seat: SeatId, m: MinionId, card: u16) -> u8 {
        let st = &self.state;
        let pool = cards::pool_cost(st, seat, card, Target::Minion(m));
        (pool - st.seats[seat.index()].pool).max(0) as u8
    }

    /// The `label` retainers in `seat`'s hand minion `m` could employ now,
    /// by card and mode, requirements met and cost affordable (Pack Alpha);
    /// with `ignore`, no clan or Discipline requirement: the basic version
    /// always, another as its Disciplines allow (Biothaumaturgic
    /// Experiment; LSJ 20080803).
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

    /// As `employable_from_hand`, by the play of `via` (Pack Alpha's
    /// retainer): a Discipline `via` was played with through Inceptor met
    /// for it too (LSJ 20080205-2).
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

    /// The (pool, blood) `m` pays to employ or recruit `card` in `mode`: its
    /// printed reductions and surcharges applied; Jenna Cross's
    /// (`blood_if_any`) is the caller's, after the reductions taken.
    pub(crate) fn employ_cost(&self, seat: SeatId, m: MinionId, card: u16, mode: u8) -> (i32, u8) {
        let st = &self.state;
        let mut pool = cards::pool_cost(st, seat, card, Target::Minion(m));
        let mut blood = cards::blood_cost(st, card, 0);
        st.printed_cost_off(m, card, mode)
            .apply(&mut pool, &mut blood);
        (pool, blood + self.card_surcharge(m, card, mode, 0))
    }

    /// As `employable_from_hand`, from `zone` (the library: Muricia's
    /// Call; the ash heap: Patrizia Giovanni), `off` blood or pool less
    /// (Children of Stone [VIS]); `via`: the card whose play brings it in, a
    /// Discipline Inceptor met for that card met for it too
    /// (`stored_name_brings`).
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
        let pile = match zone {
            crate::decision::Zone::Library => &st.seats[seat.index()].library,
            crate::decision::Zone::AshHeap => &st.seats[seat.index()].ash,
            crate::decision::Zone::Hand => &st.seats[seat.index()].hand,
        };
        for card in distinct(pile, |_| true) {
            let lib = &LIBRARY[card as usize];
            // A retainer the filter takes, or (none) any ally or retainer.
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
            // Its path icon too (Twisted Bloodhound: a follower of Caine).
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
                // Its sect or title (Crypt's Sons: an Anarch; Shaman: a
                // Laibon).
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
                let (mut pool, mut blood) = self.employ_cost(seat, m, card, mi as u8);
                reduce(&mut pool, &mut blood, off);
                let blood = self.blood_if_any(m, card, mi as u8, blood);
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

    /// The `of` retainers of `seat`'s ash heap minion `m` may employ with
    /// `extra` blood more, with the versions it may (a bit a mode; LSJ
    /// 20080803; Patrizia Giovanni).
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
            let (_, blood) = self.employ_cost(seat, m, card, mode);
            if self.blood_if_any(m, card, mode, blood) + extra > self.state.minions[m.index()].blood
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

    /// The referendums Charming Lobby's `m` may call: a political action
    /// card's mode in `seat`'s hand its requirements and cost allow now,
    /// none played as if from hand (ANK 20201029), or a political action a
    /// card in play grants it.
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

    pub(crate) fn discard_request(&self) -> DecisionRequest {
        let s = self.state.active;
        let seat = &self.state.seats[s.index()];
        // A burn due (The Uncoiling, Dragonbound): no passing the impulse
        // before it (rules-qa 40.5).
        let due: Vec<Choice> = self
            .discard_dues()
            .into_iter()
            .map(|u| Choice::ResolveRider { card: u.0 })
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
            // An event card put in play with a discard phase action, no
            // more than one each phase (rulebook "Discard Phase").
            if !seat.event_played {
                options.extend(self.play_options(s, &[Window::DiscardPhase], None));
            }
        }
        // Fiendish Tongue: "this Tzimisce", the clan read again in the
        // discard phase (rules-qa 54.5); Crusade: Rome's, at no blood.
        for m in self.state.minions_of(s) {
            let v = &self.state.minions[m.index()];
            if v.discard_unlock.is_some_and(|(clan, n, _)| {
                v.clan() == Some(clan) && v.ready() && v.locked && v.blood >= n
            }) {
                options.push(Choice::UnlockForBlood { minion: m });
            }
        }
        // "During your discard phase" abilities (Mora, the Death Seer), and
        // those spending a discard phase action (Ayse Dhanial).
        options.extend(self.ability_options(s, Window::DiscardPhase));
        options.extend(self.ability_options(s, Window::DiscardPhaseAction));
        options.extend(self.any_impulse_options(s));
        DecisionRequest::new(s, WindowLabel::DiscardPhase, options)
    }

    /// "During your discard phase" riders printed on the active
    /// Methuselah's vampires (Roy), applied as the impulse leaves them.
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
                        // Queued under Afifa: the blood or pool it takes is
                        // hers.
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
                        Effect::PreyBelowCapacityVampireAndHostGainBlood(n) => {
                            let prey = self.state.prey(s);
                            let st = &self.state;
                            let any = prey != s
                                && st.minions_of(prey).any(|v| {
                                    let x = &st.minions[v.index()];
                                    x.ready()
                                        && x.is_vampire()
                                        && st.capacity_of(v).is_some_and(|c| x.blood < c)
                                });
                            if any {
                                let doyle = Cause::Effect(Source::Minion(m));
                                self.caused(doyle, |e| {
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
                // Crusade: Rome's at no blood, no card: nothing paid.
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
                // The player spends whichever discard phase action serves
                // best: Powerbase: Los Angeles's on a card requiring an
                // Anarch or making a vampire Anarch, another one otherwise.
                let labels = LIBRARY[card as usize].labels;
                let anarch =
                    labels.contains(&Label::RequiresAnarch) || labels.contains(&Label::MakesAnarch);
                let unlock = anarch && seat.granted_dpa > 0;
                if unlock || seat.dpa == seat.granted_dpa {
                    seat.granted_dpa -= 1;
                }
                seat.dpa -= 1;
                self.state.discard_actions_used.push(s);
                // Port Authority: drawn back before unlocking (ANK
                // 20200129).
                if self
                    .state
                    .global(cards::Modifier::DiscardActionReplacesAtUnlock)
                    .is_some()
                {
                    self.state.seats[s.index()].held[crate::state::Release::NextUnlockPhase] += 1;
                } else {
                    self.replace(s, 1, None);
                }
                // Camarilla Threat: the additional pool, a last one ousting.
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
                    // Burned now; out of pool, ousted at once.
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
            // An event: a discard phase action — any; an ordinary one is
            // spent first, which leaves Powerbase: Los Angeles's unlock
            // open (rules-qa 40.1).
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

    /// The cards `m` played in the combat just ended still in `seat`'s ash
    /// heap, by copy, one per name (Marthe Dizier).
    pub(crate) fn combat_played_in_ash(&self, seat: SeatId, m: MinionId) -> Vec<u16> {
        self.played_in_ash(seat, m, false)
    }

    /// As `combat_played_in_ash`, over every combat of the action with
    /// `action` (Henry Taylor).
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

    /// The uncontrolled vampires of `s`'s region Undue Influence [chi] may
    /// take blood from: any but its target slot.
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

    /// The political action cards of `heap`, another Methuselah's ash heap,
    /// whose referendum `m` could call with the card from hand now, each
    /// with its first mode calling one: requirements, limits and spent
    /// once-a-game cards read as for a hand card (Bujo: LSJ 20050308).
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

    /// The minions `Terms::MinionPicks` lets `m` pick besides `picked`:
    /// any Methuselah's it may direct an action at (rules-digest D11).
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

    /// The picks of `Terms::MinionPicks` still present and qualifying.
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

    /// Does minion `id` qualify as the target of an ability of `host`'s?
    /// Read again at resolution for a granted action's target (spec
    /// §3.4.1).
    pub(crate) fn minion_target_qualifies(
        &self,
        seat: SeatId,
        spec: TargetSpec,
        host: Option<MinionId>,
        id: MinionId,
    ) -> bool {
        self.minion_target_qualifies_by(seat, seat, spec, host, None, id)
    }

    /// As `minion_target_qualifies`, `actor` the minion using the ability
    /// out of an action (the acting candidate of a granted action: Cave of
    /// Apples' "younger vampire"); `reader` reads capacities for Orun
    /// (`AbilitySource::player`).
    pub(crate) fn minion_target_qualifies_by(
        &self,
        seat: SeatId,
        reader: SeatId,
        spec: TargetSpec,
        host: Option<MinionId>,
        actor: Option<MinionId>,
        id: MinionId,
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
                cards::holds_for_minion(
                    r,
                    st,
                    if r.reads_capacity() { reader } else { seat },
                    self.referendum.as_ref(),
                    self.action.as_ref().map(|a| a.acting).or(actor).or(host),
                    id,
                    self.action.as_ref(),
                )
            })
    }

    /// Does an action's card, uncontrolled or Methuselah target still meet
    /// its filter as the action resolves: an action card's and a granted
    /// action's alike (each path reads a minion target itself)?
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
            // Tereza Rostas: the Edge burned during the action, the steal
            // still gets it (RTR 19980623, rules-qa 90.7).
            Target::Seat(t) => spec
                .filter
                .iter()
                .filter(|&&r| r != Requirement::TargetSeatHasEdgeAsDeclared)
                .all(|&r| cards::holds_for_seat(r, &self.state, seat, Some(a), t)),
            Target::Minion(_) | Target::None => true,
        }
    }

    /// Does the vampire in slot `i` of the seat's uncontrolled region
    /// qualify as the target of `actor`'s card or ability? Read again at
    /// resolution.
    pub(crate) fn uncontrolled_target_qualifies(
        &self,
        seat: SeatId,
        spec: TargetSpec,
        actor: Option<MinionId>,
        i: usize,
    ) -> bool {
        // The minion playing or using the card ("younger" than the Street
        // Cred player, the blocker too), else the acting one.
        let acting = actor.or(self.action.as_ref().map(|a| a.acting));
        // An imbued there only for a card naming one: "a vampire in your
        // uncontrolled region" cannot be an imbued (rulebook "Appendix:
        // Imbued Rules", card rulings).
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

    /// Does card `id` qualify as the target of an ability of `host`'s: in
    /// play, on a minion in play if on one? Read again at resolution.
    pub(crate) fn card_target_qualifies(
        &self,
        seat: SeatId,
        spec: TargetSpec,
        host: Option<MinionId>,
        id: CardId,
    ) -> bool {
        let st = &self.state;
        let c = &st.cards[id.index()];
        // Equipment on the host's opponent in combat (Heroic Might's
        // strike).
        // Gianna di Canneto, out of the combat: the opposing minion of her
        // Methuselah's combatant.
        let opposing = !spec
            .filter
            .contains(&Requirement::TargetOnOpposingCombatant)
            || self.combat.as_ref().is_some_and(|cb| {
                host.and_then(|h| cb.opponent_of(h))
                    .or_else(|| cb.side_of(seat).map(|i| cb.sides[1 - i].minion))
                    .is_some_and(|o| c.host == Some(o))
            });
        // A retainer in combat with damage pending (Martyr's Resilience).
        let damaged = !spec.filter.contains(&Requirement::TargetInCombatWithDamage)
            || self
                .combat
                .as_ref()
                .is_some_and(|cb| cb.retainer_pending.iter().any(|&(r, n)| r == id && n > 0));
        // Ghoul Retainer: a weapon its bearer has not struck with nor
        // committed to this round, nor another retainer picked.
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
        // Strike with Conviction: the weapon's own strike usable now.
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
        // Hard Case [FOR]: a card on the acting minion.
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

    /// "This combat, combat cards cost the opposing vampire +1 blood" (Terror
    /// Frenzy [ANI]) on `actor`'s combat cards, Wave of Lethargy's on its
    /// maneuver, press or strike cards, plus the opposing combatant's printed
    /// toll on its strike cards (`strike_card_toll`).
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
        // Wave of Lethargy: +1 once, a card both kinds (ANK 20241106).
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

    /// The strike tolls on a strike card committed at the maneuver, past its
    /// reductions: they count only on one played as the strike is chosen
    /// (LSJ 20090529, Jann Berger against Lucian).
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

    /// "In combat, strike cards cost the opposing minion +1 blood or life"
    /// (Djeneba): `actor`'s card played in a strike mode (a dodge
    /// included), printed on the minion in combat with it — an ally's paid
    /// in life (rules-qa 42.2).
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
        // Lucian's: none on a strike at a card on him (LSJ 20090528-2).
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

    /// `blood` left to pay for `card` once every reduction is off, with
    /// the payer's surcharge on any (Jenna Cross: her player orders the
    /// reductions first, ANK 20200709).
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

    /// The blood a card with no pool cost to pay (a bleed or political
    /// action card) costs `actor` as it is paid: its cost with X, its
    /// surcharges, less the actor's printed reductions (Roger de Camden);
    /// Jenna Cross's added after the action's reductions
    /// (`card_blood_due`).
    pub(crate) fn card_blood(&self, actor: MinionId, play: PlayCtx, x: u8) -> u8 {
        let mut blood = cards::blood_cost(&self.state, play.card, x)
            + play.grant_surcharge
            + self.card_surcharge(actor, play.card, play.mode, x);
        self.state
            .printed_cost_off_x(actor, play.card, play.mode, x)
            .apply(&mut 0, &mut blood);
        blood
    }

    /// What `actor`'s card costs more (mode `mode`), action cards paid at
    /// resolution included: "cards requiring a Discipline cost this
    /// vampire +n blood" (Enhanced Coagulant become: played using one,
    /// rules-qa 38.4), redirecting a bleed (Narrow Minds), reducing or
    /// redirecting the bleed of the current action's card (Suspension of
    /// Disbelief), superior (The Slow Withering), played in torpor (Torpid
    /// Blood), its printed blood again, `x` for an X (Thin-Blooded Seer).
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
        // Suspension of Disbelief [CHI]: its bleed's reducers and redirects.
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
                // Greater Curse: a combat card, blood for a vampire, life
                // for an ally (rules-qa 73.5).
                cards::Modifier::HostCombatCardsCost(n)
                    if st.cards[l.source.index()].host == Some(actor)
                        && LIBRARY[card as usize].types.contains(&CardType::Combat) =>
                {
                    n
                }
                // Decompose [THN]: a card giving a press.
                cards::Modifier::HostPressCost(n)
                    if st.cards[l.source.index()].host == Some(actor) && cards::gives_press(effects) =>
                {
                    n
                }
                // The Holds: the card on it, to its controller's vampires,
                // not allies (D16).
                cards::Modifier::StoredCardsCostBlood(n)
                    if v.is_vampire()
                        && st.card_controller(l.source) == v.owner
                        && st.cards[l.source.index()].stored.to_cards().first() == Some(&card) =>
                {
                    n
                }
                // Becoming of Ennoia: Earth Meld.
                cards::Modifier::NamedCardsCost(name, n)
                    if crate::library::LIBRARY[card as usize].name == name
                        && !st.gehenna_immune(actor) =>
                {
                    n
                }
                // Narrow Minds.
                cards::Modifier::RedirectCardsCost(n)
                    if effects.contains(&Effect::RedirectBleed) =>
                {
                    n
                }
                // The Slow Withering, paid with the normal cost (ANK
                // 20190625).
                cards::Modifier::SuperiorCardsCost(n)
                    if superior && !v.diablerie_shield && !st.gehenna_immune(actor) =>
                {
                    n
                }
                // Torpid Blood: an action card played in torpor.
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
            // Nocturn [OBT]: +1 blood for each time this turn (cumulative).
            + if st.repeats_of(actor, card) > 0 {
                st.performed_this_turn(actor, card)
            } else {
                0
            }
            // Borne by the minion opposing a vampire (Father Anthony).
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
            // Printed on the vampire (Scout Youngwood's reactions), or on its
            // opposing combatant (Murat).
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
                        // Not the acting minion (no action at all
                        // included): played as a reaction.
                        reacting: self.action.as_ref().is_none_or(|a| a.acting != actor),
                        ..Default::default()
                    },
                )
                .max(0) as u8
            // Thin-Blooded Seer: twice the printed blood (PIB 20150917), an
            // X once chosen (rules-qa 70.17).
            + match LIBRARY[card as usize].blood_cost {
                crate::library::Cost::Fixed(c) if st.bears(actor, cards::Modifier::DoublesBloodCosts) => c,
                crate::library::Cost::X if st.bears(actor, cards::Modifier::DoublesBloodCosts) => x,
                _ => 0,
            }
    }

    /// Blood a card requiring one of some Disciplines costs `actor` more
    /// while a minion bearing the surcharge is acting, attempting to block
    /// (not Trainer [ANI]'s) or in combat, not the bearer itself (Libertas);
    /// a failed block attempt no longer counts (LSJ 20080818).
    pub(crate) fn discipline_surcharge(&self, actor: MinionId, card: u16, mode: u8, x: u8) -> u8 {
        let st = &self.state;
        // The Disciplines the card is played using (rules-qa 38.4).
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
                // "Requiring" = played using (rules-qa 38.4): the played
                // mode's tags — every "[x][y]" card in the pool is a combo,
                // using both.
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

    /// Kduva's Mask: a reaction card played using its Disciplines while its
    /// bearer acts (a reaction and action modifier only as a reaction, PIB
    /// 20150924-2).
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

    /// A card requiring a barred Discipline, `actor` another Methuselah's
    /// than the bearer's, while the bearer acts or is in combat (The Path of
    /// the Scorched Heart); any actor's around a minion shunning it (Draeven
    /// Softfoot); a combatant's own bar this combat (Pseudo-Blindness [CHI]).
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
            // Draeven Softfoot: any Methuselah's minion, while he acts,
            // attempts or succeeds to block, or is in combat.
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
            // Blessing of Chaos: opposing vampires in its bearer's combats;
            // the acting vampire's action modifiers once it attempted to
            // block, a failed attempt too (LSJ 20080818).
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
