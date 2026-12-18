//! Replacements, draw-up, held draws, and card movement/location helpers.

use super::*;

impl Engine {
    /// Draw up to hand size (rulebook "Drawing Cards"); unreplaced cards count
    /// against it, and an empty library draws nothing.
    pub(crate) fn draw_up(&mut self, s: SeatId) {
        // Draw alternative applies: each draw is a choice (ANK 20200905).
        if self.draws_interrupt(s) {
            self.interrupts.push(Interrupt::DrawUp { seat: s });
            return;
        }
        let size = self.state.hand_size(s);
        while self.state.hand_load(s) < size {
            let seat = &mut self.state.seats[s.index()];
            match seat.library.take_top() {
                Some((c, copy)) => {
                    seat.hand.put(c, copy);
                    self.profiles[s.index()].record_draw();
                    self.offer_redraw(s, c);
                }
                None => break,
            }
        }
    }

    pub(crate) fn draw_rise(&mut self, s: SeatId, n: usize) {
        if self.draws_interrupt(s) {
            self.interrupts.push(Interrupt::DrawRise {
                seat: s,
                left: n as u8,
                may_top: false,
            });
            return;
        }
        for _ in 0..n {
            self.draw_top(s);
        }
    }

    pub(crate) fn replace_or_hold(&mut self, s: SeatId, n: usize, hold: bool) {
        if hold {
            let held = &mut self.state.seats[s.index()].held[crate::state::Release::AfterCombat];
            *held = held.saturating_add(n as u8);
        } else {
            self.replace(s, n, None);
        }
    }

    /// Whether `s` can currently offer `Stat::ReplacesFromPrey`.
    pub(crate) fn prey_replacement_open(&self, s: SeatId, except: Option<CardId>) -> bool {
        let st = &self.state;
        let prey = st.prey(s);
        !self.in_as_played
            && !(st.in_minion_phase && st.meddled(s))
            && prey != s
            && !st.seats[prey.index()].library.is_empty()
            && st.hand_load(s) < st.hand_size(s)
            && st
                .minions_of(s)
                .any(|m| st.printed_mod(m, cards::Stat::ReplacesFromPrey, Default::default()) > 0)
            && self.replacement_rider(s, except).is_none()
    }

    pub(crate) fn drain_as_played_window(&mut self, seat: SeatId) {
        if !self.in_as_played
            && self.state.seats[seat.index()].held[crate::state::Release::AsPlayedWindow] > 0
        {
            self.replace_held(seat, crate::state::Release::AsPlayedWindow, 0, None);
        }
    }

    /// Played card's replacement: from prey's library if a controlled vampire
    /// has `Stat::ReplacesFromPrey` (LSJ 20011202, LSJ 20100304); held is
    /// never one (LSJ 20020718).
    pub(crate) fn replace_played(&mut self, s: SeatId, except: Option<CardId>) {
        if self.prey_replacement_open(s, except) {
            self.interrupts
                .push(Interrupt::PreyReplacement { seat: s, except });
        } else {
            self.replace(s, 1, except);
        }
    }

    /// Replace `n` cards that left `s`'s hand, `except` this card's own
    /// rider (spec §6.8.3; ANK 20200905).
    pub(crate) fn replace(&mut self, s: SeatId, n: usize, except: Option<CardId>) {
        // Only wakes/cancels in as-played window, no draw (owner, 2026-11-06;
        // rules-qa 110.1).
        if n > 0 && self.in_as_played {
            let held = &mut self.state.seats[s.index()].held[Release::AsPlayedWindow];
            *held = held.saturating_add(n as u8);
            return;
        }
        if n > 0 && self.state.in_minion_phase && self.state.meddled(s) {
            let held = &mut self.state.seats[s.index()].held[Release::MinionPhaseEnd];
            *held = held.saturating_add(n as u8);
            return;
        }
        let mut drawn = 0usize;
        for _ in 0..n {
            if self.state.seats[s.index()].library.is_empty() {
                break;
            }
            let Some(id) = self.replacement_rider(s, except) else {
                drawn += 1;
                continue;
            };
            if self.draws_interrupt(s) {
                self.interrupts
                    .push(Interrupt::Replacement { seat: s, except });
            } else {
                self.apply_replacement_rider(id);
            }
        }
        // `ExtraDraws`: k more per card replaced, up to library (LSJ 20060620),
        // then discard down; multiple go one at a time (ANK 20180925-1).
        let k = self.state.seats[s.index()]
            .timed
            .total(TimedStat::ExtraDraws) as u8;
        if drawn > 0 && k > 0 && self.combat.is_some() && drawn > 1 {
            for _ in 0..drawn {
                self.interrupts
                    .push(Interrupt::PursuitDraw { seat: s, extra: k });
            }
            self.interrupts.push(Interrupt::DrawUp { seat: s });
            return;
        }
        self.draw_up_after_replacing(s, drawn, drawn > 0);
    }

    /// Draw `s` up after `n` replacements, then extra combat draws if needed.
    pub(crate) fn draw_up_after_replacing(&mut self, s: SeatId, n: usize, drawing: bool) {
        let library_before = self.state.seats[s.index()].library.len();
        self.draw_up(s);
        if self.referendum.is_some() {
            self.show_referendum_replacements(s, library_before);
        }
        let k = self.state.seats[s.index()]
            .timed
            .total(TimedStat::ExtraDraws) as usize;
        if drawing && k > 0 && self.combat.is_some() {
            for _ in 0..n * k {
                let seat = &mut self.state.seats[s.index()];
                match seat.library.take_top() {
                    Some((c, copy)) => {
                        seat.hand.put(c, copy);
                        self.profiles[s.index()].record_draw();
                    }
                    None => break,
                }
            }
        }
    }

    pub(crate) fn show_referendum_replacements(&mut self, s: SeatId, before: usize) {
        let library = self.state.seats[s.index()].library.len();
        self.show_referendum_cards(s, before.saturating_sub(library));
    }

    pub(crate) fn show_referendum_choice(&mut self, s: SeatId) {
        if self.referendum.is_some() {
            self.show_referendum_cards(s, 1);
        }
    }

    fn show_referendum_cards(&mut self, s: SeatId, n: usize) {
        if self.notes.is_none() || n == 0 {
            return;
        }
        let drawn: Vec<u16> = self.state.seats[s.index()]
            .hand
            .iter()
            .rev()
            .take(n)
            .rev()
            .copied()
            .collect();
        let viewers: Vec<SeatId> = (0..self.state.seats.len())
            .map(|i| SeatId(i as u8))
            .filter(|&o| {
                o != s
                    && self.state.minions_of(o).any(|m| {
                        self.state.minions[m.index()].ready()
                            && self.state.printed_mod(
                                m,
                                cards::Stat::ShowsReferendumReplacements,
                                crate::state::PrintedCtx::default(),
                            ) > 0
                    })
            })
            .collect();
        for viewer in viewers {
            self.push_note(crate::notes::Note::Look(crate::game::Look {
                viewer,
                seat: s,
                cards: drawn.clone(),
                zone: crate::game::LookedZone::Hand,
            }));
        }
    }

    /// Extra draw offered after normal replacement is seen (LSJ 20050224-4);
    /// none from an empty library.
    pub(crate) fn offer_extra_draw(
        &mut self,
        s: SeatId,
        source: DrawSource,
        replaces: bool,
        group: u32,
    ) {
        // No draw in an as-played window (rules-qa 110.1).
        if self.in_as_played {
            self.window_draws.push((s, source, replaces, group));
            return;
        }
        if !self.state.seats[s.index()].library.is_empty() {
            self.interrupts.push(Interrupt::MayDrawExtra {
                seat: s,
                source,
                replaces,
                group,
            });
        }
    }

    /// Extra draws per source (capped per source). `begun`: `ctx` is the action
    /// card whose action began on replacement; canceled, no action began
    /// (spec §1.9.1).
    pub(super) fn extra_draws(&self, ctx: &PlayCtx, begun: bool) -> ExtraDraws {
        let Some(m) = ctx.actor else {
            return ExtraDraws::default();
        };
        let printed = |stat| {
            let pctx = crate::state::PrintedCtx {
                card: Some((ctx.card, ctx.mode)),
                ..Default::default()
            };
            self.state.printed_mod(m, stat, pctx) > 0
        };
        let learjet = (begun || self.action.as_ref().is_some_and(|a| a.acting == m))
            && self
                .state
                .borne(m)
                .any(|l| l.modifier == cards::Modifier::ExtraDrawOnReplace);
        ExtraDraws {
            on_play: printed(cards::Stat::ExtraDrawOnPlay).then_some(DrawSource::Vampire(m)),
            on_replace: [
                learjet.then_some(DrawSource::Learjet),
                printed(cards::Stat::ExtraDrawOnReplace).then_some(DrawSource::Vampire(m)),
            ],
        }
    }

    /// Extra draw or hand look after another Methuselah plays a master,
    /// canceled or placed by another card too (ANK 20180512; ANK 20220705;
    /// rules-qa 131.4).
    pub(super) fn others_master_draws(&mut self, ctx: &PlayCtx) {
        self.others_master_draws_for(ctx.seat, ctx.card);
    }

    pub(crate) fn others_master_draws_for(&mut self, seat: SeatId, card: u16) {
        if !LIBRARY[card as usize].types.contains(&CardType::Master) {
            return;
        }
        let mut viewers: Vec<SeatId> = Vec::new();
        for m in (0..self.state.minions.len()).map(|i| MinionId(i as u32)) {
            let owner = self.state.minions[m.index()].owner;
            if self.state.minions[m.index()].present()
                && owner != seat
                && !viewers.contains(&owner)
                && self.state.printed_mod(
                    m,
                    cards::Stat::LooksAfterMaster,
                    crate::state::PrintedCtx::default(),
                ) > 0
            {
                viewers.push(owner);
            }
        }
        for o in viewers {
            self.peek(o, seat);
        }
        for i in 0..self.state.minions.len() {
            let m = MinionId(i as u32);
            let owner = self.state.minions[i].owner;
            let draws = self.state.minions[i].present()
                && owner != seat
                && self.state.printed_mod(
                    m,
                    cards::Stat::DrawAfterOthersMaster,
                    crate::state::PrintedCtx::default(),
                ) > 0;
            if draws {
                let st_seat = &mut self.state.seats[owner.index()];
                st_seat.draw_group += 1;
                let group = st_seat.draw_group;
                self.offer_extra_draw(owner, DrawSource::Vampire(m), false, group);
            }
        }
    }

    /// Replacements of `s` taken instead by a rider (none drawn); dropped if
    /// a draw alternative choice is pending.
    pub(crate) fn replacements_taken(&self, s: SeatId, except: Option<CardId>, n: usize) -> usize {
        if self.draws_interrupt(s) {
            return 0;
        }
        self.replacement_rider(s, except).map_or(0, |id| {
            n.min(self.state.cards[id.index()].counters as usize)
        })
    }

    /// Offer `extra` for a replaced card, or defer with held replacement
    /// (PIB 20110718); `taken`: nothing was drawn for it.
    pub(super) fn offer_extra_draws(
        &mut self,
        s: SeatId,
        extra: ExtraDraws,
        held_before: Held,
        taken: bool,
    ) {
        let seat = &mut self.state.seats[s.index()];
        seat.draw_group += 1;
        let group = seat.draw_group;
        if let Some(source) = extra.on_play {
            self.offer_extra_draw(s, source, false, group);
        }
        let seat = &mut self.state.seats[s.index()];
        let held = seat.held;
        let sources = extra.on_replace.into_iter().flatten();
        match held.rose_from(held_before) {
            Some(at) => seat.held_draws.extend(sources.map(|d| (at, d, group))),
            None if taken => {}
            None => {
                for source in sources {
                    self.offer_extra_draw(s, source, true, group);
                }
            }
        }
    }

    /// Release cards held until end of action/turn (spec §1.9.2: after all
    /// combats).
    pub(crate) fn release_action_holds(&mut self) {
        self.release_held(Release::EndOfAction);
        self.release_held(Release::Weakens);
    }

    /// Release cards held until `at` (LSJ 20080805: whether or not the card is
    /// still in play).
    pub(crate) fn release_held(&mut self, at: Release) {
        for i in 0..self.state.seats.len() {
            // The longest delay wins (LSJ 20070320-1).
            if matches!(
                at,
                Release::EndOfAction | Release::Weakens | Release::AfterCombat
            ) && self.holds_unlocked(SeatId(i as u8))
            {
                let seat = &mut self.state.seats[i];
                let to = Release::WhileUnlocked;
                seat.held[to] += std::mem::take(&mut seat.held[at]);
                for d in seat.held_draws.iter_mut().filter(|d| d.0 == at) {
                    d.0 = to;
                }
                for r in seat.retakes.iter_mut().filter(|r| r.0 == at) {
                    r.0 = to;
                }
                for r in seat.research_holds.0.iter_mut().filter(|r| **r == at) {
                    *r = to;
                }
                self.state.move_card_holds(SeatId(i as u8), at, Some(to));
                continue;
            }
            let seat = &mut self.state.seats[i];
            if seat.held[at] > 0 && !seat.ousted {
                self.replace_held(SeatId(i as u8), at, 0, None);
            } else {
                seat.held[at] = 0;
                seat.held_draws.retain(|d| d.0 != at);
                seat.retakes.retain(|&(r, _, _)| r != at);
                seat.research_holds.0.retain(|&r| r != at);
                self.state.move_card_holds(SeatId(i as u8), at, None);
            }
        }
    }

    /// Replace `s`'s cards held until `at` plus `also`, deferring retakes
    /// first; extra draws follow (PIB 20110718) or wait if held again.
    pub(crate) fn replace_held(
        &mut self,
        s: SeatId,
        at: Release,
        also: usize,
        except: Option<CardId>,
    ) {
        self.state.move_card_holds(s, at, None);
        let seat = &mut self.state.seats[s.index()];
        let n = std::mem::take(&mut seat.held[at]);
        let due = seat.take_held_draws(at, n as usize);
        let meddled = seat.held[Release::MinionPhaseEnd];
        // Retake from ash heap runs before anything is drawn (no draw-up).
        let held_again = n > 0 && self.state.in_minion_phase && self.state.meddled(s);
        let retake = if held_again {
            None
        } else {
            self.next_retake(s, at)
        };
        if let Some((card, copy)) = retake {
            let seat = &mut self.state.seats[s.index()];
            seat.held_draws.extend(due.iter().map(|&(d, g)| (at, d, g)));
            self.interrupts.push(Interrupt::RetakeFromAsh {
                seat: s,
                card,
                copy,
                rest: (n as usize + also - 1) as u8,
                draws: 0,
                jet: n,
                except,
                at,
            });
            return;
        }
        let count = n as usize + also;
        let taken = self.replacements_taken(s, except, count);
        let research = if held_again {
            0
        } else {
            let seat = &mut self.state.seats[s.index()];
            let k = seat.research_holds.0.iter().filter(|&&r| r == at).count();
            seat.research_holds.0.retain(|&r| r != at);
            if seat.research.is_empty() {
                0
            } else {
                k.min(n as usize)
            }
        };
        for _ in 0..research {
            self.interrupts
                .push(Interrupt::ReplaceFromResearch { seat: s, except });
        }
        // `AsPlayedWindow` holds normal replacements only (rules-qa 110.1),
        // not card delays (LSJ 20020718); release one at a time for prey
        // replacement so `hand_load` keeps later slots out of `draw_up`.
        let rem = count - research;
        if at == Release::AsPlayedWindow && rem > 0 && self.prey_replacement_open(s, except) {
            let room = self
                .state
                .hand_size(s)
                .saturating_sub(self.state.hand_load(s));
            self.state.seats[s.index()].held[Release::AsPlayedWindow] =
                (rem - 1).min(room.saturating_sub(1)) as u8;
            self.replace_played(s, except);
        } else {
            self.replace(s, rem, except);
        }
        let seat = &mut self.state.seats[s.index()];
        if seat.held[Release::MinionPhaseEnd] > meddled {
            // Held again until MinionPhaseEnd: retakes wait too (LSJ 20100527).
            for r in &mut seat.retakes {
                if r.0 == at {
                    r.0 = Release::MinionPhaseEnd;
                }
            }
            for r in seat.research_holds.0.iter_mut().filter(|r| **r == at) {
                *r = Release::MinionPhaseEnd;
            }
            let later = Release::MinionPhaseEnd;
            seat.held_draws
                .extend(due.into_iter().map(|(d, g)| (later, d, g)));
        } else {
            self.offer_held_draws(s, due, count - taken);
        }
    }

    pub(crate) fn offer_held_draws(
        &mut self,
        s: SeatId,
        mut due: Vec<(DrawSource, u32)>,
        drawn: usize,
    ) {
        crate::state::keep_cards(&mut due, drawn);
        for (source, group) in due {
            self.offer_extra_draw(s, source, true, group);
        }
    }

    /// Next ash-heap retake due at `at`; ineligible ones drop and draw instead.
    pub(crate) fn next_retake(
        &mut self,
        s: SeatId,
        at: Release,
    ) -> Option<(u16, crate::copies::CopyId)> {
        let st = &self.state;
        let seat = &st.seats[s.index()];
        let ready = |c: u16, copy| {
            cards::lookup(c).and_then(|d| d.retake_from_ash) != Some(cards::Retake::IfMinionReady)
                || seat
                    .retake_by
                    .0
                    .iter()
                    .find(|&&(k, _)| k == copy)
                    .is_some_and(|&(_, m)| st.minions[m.index()].ready())
        };
        let kept: Vec<_> = seat
            .retakes
            .iter()
            .copied()
            .filter(|&(r, c, copy)| {
                r != at || (st.ash_index(s, c, copy).is_some() && ready(c, copy))
            })
            .collect();
        let seat = &mut self.state.seats[s.index()];
        seat.retakes = kept;
        let k = seat.retakes.iter().position(|&(r, _, _)| r == at);
        let taken = k.map(|k| seat.retakes.remove(k));
        let retakes = &seat.retakes;
        seat.retake_by
            .0
            .retain(|&(copy, _)| retakes.iter().any(|&(_, _, c)| c == copy));
        taken.map(|(_, card, copy)| (card, copy))
    }

    pub(crate) fn discard_at_random(
        &mut self,
        seat: SeatId,
        n: usize,
    ) -> Vec<(u16, crate::copies::CopyId)> {
        (0..n)
            .map(|_| {
                let s = &mut self.state.seats[seat.index()];
                let i = self.rng.effect().below(s.hand.len());
                let (c, copy) = s.hand.take(i);
                s.to_ash(c, copy);
                (c, copy)
            })
            .collect()
    }

    /// Hold a replacement for `Weakens`, or draw now if hand is empty.
    pub(super) fn hold_weakened(&mut self, s: SeatId, in_play: Option<CardId>) {
        if self.state.seats[s.index()].hand.is_empty() {
            self.replace_held(s, Release::Weakens, 1, in_play);
        } else {
            self.state.seats[s.index()].held[Release::Weakens] += 1;
        }
    }

    pub(super) fn holds_unlocked(&self, s: SeatId) -> bool {
        self.state.active == s && self.state.has_unlocked_holder(s)
    }

    /// Release `WhileUnlocked` holds once no unlocked holder remains.
    pub(crate) fn settle_unlocked_holds(&mut self) {
        let at = Release::WhileUnlocked;
        for i in 0..self.state.seats.len() {
            let s = SeatId(i as u8);
            let seat = &self.state.seats[i];
            if seat.held[at] > 0 && !self.holds_unlocked(s) {
                if seat.ousted {
                    let seat = &mut self.state.seats[i];
                    seat.held[at] = 0;
                    seat.held_draws.retain(|d| d.0 != at);
                    seat.retakes.retain(|r| r.0 != at);
                    seat.research_holds.0.retain(|&r| r != at);
                } else {
                    self.replace_held(s, at, 0, None);
                }
            }
        }
    }

    pub(super) fn holds_replacements_of(&self, m: MinionId) -> bool {
        self.state.printed_mod(
            m,
            cards::Stat::HoldsReplacementsWhileActing,
            crate::state::PrintedCtx::default(),
        ) > 0
    }

    /// `HostPlaysHeldUntil` on actor: turn discard phase, else end of action
    /// (declared or current; none outside an action).
    pub(super) fn cursed_hold(&self, actor: Option<MinionId>, declares: bool) -> Option<Release> {
        let m = actor?;
        let holds: Vec<Release> = self
            .state
            .borne(m)
            .filter_map(|l| match l.modifier {
                cards::Modifier::HostPlaysHeldUntil(r) => Some(r),
                _ => None,
            })
            .collect();
        if holds.contains(&Release::TurnDiscardPhase) {
            Some(Release::TurnDiscardPhase)
        } else {
            holds
                .into_iter()
                .find(|_| declares || self.action.is_some())
        }
    }

    pub(super) fn weakened_card(&self, ctx: &PlayCtx) -> bool {
        self.state
            .global(cards::Modifier::HoldDisciplineReplacements)
            .is_some()
            && ctx.actor.is_some_and(|m| {
                !self.state.minions[m.index()].diablerie_shield && !self.state.gehenna_immune(m)
            })
            && played_disciplines(ctx.card, ctx.mode)
                .iter()
                .any(|t| cards::is_discipline(t))
    }

    /// Resolve `Hook::InvestmentPlayed` (`id` `None` if canceled, still played:
    /// ANK 20190104), excluding `id` itself.
    pub(super) fn investment_played(&mut self, player: SeatId, id: Option<CardId>) {
        for (c, r) in self.fired_riders(Hook::InvestmentPlayed, &HookAt::ANY) {
            if Some(c) == id {
                continue;
            }
            for &e in r.effects {
                self.apply_rider_effect(c, e, Hook::InvestmentPlayed);
            }
        }
        let Some(id) = id else { return };
        for i in 0..self.state.minions.len() {
            let m = MinionId(i as u32);
            if !self.state.minions[i].present() {
                continue;
            }
            for r in self.printed_riders(m, Hook::InvestmentPlayed, Some(player)) {
                for &e in r.effects {
                    match e {
                        Effect::AddCounter(n) => self.state.cards[id.index()].counters += n,
                        other => unreachable!("not an investment rider effect: {other:?}"),
                    }
                }
            }
        }
    }

    /// Resolve `Hook::GehennaPlayed` (`id` `None` if canceled, still played:
    /// ANK 20190104) and strip `diablerie_shield`.
    pub(super) fn gehenna_played(&mut self, player: SeatId, id: Option<CardId>) {
        for m in &mut self.state.minions {
            m.diablerie_shield = false;
        }
        for (c, r) in self.fired_riders(Hook::GehennaPlayed, &HookAt::ANY) {
            if Some(c) == id {
                continue;
            }
            for &e in r.effects {
                self.apply_rider_effect(c, e, Hook::GehennaPlayed);
            }
        }
        let seat = &mut self.state.seats[player.index()];
        if id.is_some() && player == self.state.active && seat.phase_discards.is_some() {
            seat.gehenna_put = true;
        }
        let n = self.state.minions.len();
        for i in 0..n {
            let m = MinionId(i as u32);
            if !self.state.minions[i].in_play {
                continue;
            }
            for r in self.printed_riders(m, Hook::GehennaPlayed, Some(player)) {
                let owner = self.state.minions[i].owner;
                if r.requires.contains(&Requirement::HasEdge)
                    && !self.state.seats[owner.index()].has_edge
                {
                    continue;
                }
                let by = Cause::Effect(Source::Minion(m));
                self.caused(by, |en| {
                    for &e in r.effects {
                        match e {
                            Effect::HostBurnBlood(k) => en.state.burn_blood(m, k),
                            Effect::UnlockHost => en.unlock_minion(m),
                            Effect::GainEdge => en.gain_edge(owner),
                            Effect::GehennaPlayerBurnsPool(k) => {
                                let mut loss = vec![0; en.state.seats.len()];
                                loss[player.index()] = k as i32;
                                en.burn_pool_batch(&loss);
                            }
                            Effect::PreyBurnsPool(k) => {
                                let mut loss = vec![0; en.state.seats.len()];
                                loss[en.state.prey(owner).index()] = k as i32;
                                en.burn_pool_batch(&loss);
                            }
                            Effect::MayGainPool(k) => {
                                en.interrupts.push(crate::draws::Interrupt::MayGainPool {
                                    seat: owner,
                                    minion: m,
                                    n: k,
                                });
                            }
                            // Offered only while locked (rules-qa 48.7; checked
                            // in interrupt).
                            Effect::MayUnlock { once_each_turn } => {
                                en.interrupts.push(crate::draws::Interrupt::MayUnlock {
                                    seat: owner,
                                    minion: m,
                                    once_each_turn,
                                    blood: 0,
                                });
                            }
                            other => unreachable!("not a Gehenna-played printed effect: {other:?}"),
                        }
                    }
                });
            }
        }
        let capacity = Cause::Effect(Source::Rule(Rule::Capacity));
        self.caused(capacity, |e| e.state.drain_all_excess());
    }

    /// Whether `seat`'s move of `c` to `m` satisfies `h` (`WherePlayable` also
    /// checks target filter and host not older than `m`).
    pub(crate) fn card_destination_ok(
        &self,
        seat: SeatId,
        c: CardId,
        h: cards::Holder,
        m: MinionId,
    ) -> bool {
        let st = &self.state;
        let card = &st.cards[c.index()];
        let v = &st.minions[m.index()];
        if !(card.present() && v.present() && card.host != Some(m) && h.admits(v))
            || (h == cards::Holder::OwnVampire && v.owner != seat)
            || !st.can_hold(m, card.card, &[])
        {
            return false;
        }
        if h != cards::Holder::WherePlayable {
            return true;
        }
        let older = v.is_vampire()
            && card.host.is_some_and(|host| {
                st.minions[host.index()].is_vampire() && st.younger_than(host, m)
            });
        let playable = cards::lookup(card.card)
            .and_then(|d| d.modes.get(card.mode as usize))
            .and_then(|md| md.target)
            .filter(|t| t.kind == TargetKind::Minion)
            .is_none_or(|spec| self.minion_target_qualifies(card.owner, spec, card.by, m));
        !older && playable
    }

    /// Forced move of `id` onto `m`: burned if `m`'s controller already has a
    /// unique copy (rulebook "Contested Cards": forced self-contest).
    pub(crate) fn move_card_onto(&mut self, id: CardId, m: MinionId) {
        let to = self.state.minions[m.index()].owner;
        if self.state.contests_itself(id, to) {
            self.burn_card_in_play(id);
        } else {
            self.state.set_host(id, m);
        }
    }

    pub(crate) fn burn_location_by(&mut self, c: CardId, by: SeatId) {
        self.burn_location_by_then(c, by, false);
    }

    /// Burn `c` (prompting location guard); if `emptied` and saved, it burns
    /// again at once if still at 0 counters (LSJ 20001121).
    pub(crate) fn burn_location_by_then(&mut self, c: CardId, by: SeatId, emptied: bool) {
        let seat = self.state.card_controller(c);
        if seat != by
            && self
                .state
                .card_in_play_matches(c, cards::CardFilter::Location)
            && !self.location_guards(seat).is_empty()
        {
            self.interrupts
                .push(crate::draws::Interrupt::MayBurnAllyForLocation {
                    seat,
                    location: c,
                    emptied,
                });
            return;
        }
        self.burn_card_in_play(c);
    }

    pub(crate) fn burn_without_counters(&mut self, c: CardId) {
        if !self.state.cards[c.index()].present() || self.state.cards[c.index()].counters > 0 {
            return;
        }
        if self.interrupts.iter().any(|i| {
            matches!(
                i,
                crate::draws::Interrupt::MaySaveEmptyLocation { location, .. }
                    | crate::draws::Interrupt::MayBurnAllyForLocation { location, .. }
                    if *location == c
            )
        }) {
            return;
        }
        let by = self.state.cards[c.index()].emptied_by.0.take();
        let seat = self.state.card_controller(c);
        // Any-time counter addition may save a zero-counter location before it
        // burns (LSJ 20050105-1).
        if !self.location_counter_savers(seat, c).is_empty() {
            self.interrupts
                .push(crate::draws::Interrupt::MaySaveEmptyLocation {
                    seat,
                    location: c,
                    by,
                    entering: false,
                });
            return;
        }
        match by {
            Some(by) => self.burn_location_by_then(c, by, true),
            None => self.burn_card_in_play(c),
        }
    }

    /// Unlocked any-time abilities controlled by `seat` that can add a counter
    /// to empty location `location` before it burns (LSJ 20050105-1).
    pub(crate) fn location_counter_savers(
        &self,
        seat: SeatId,
        location: CardId,
    ) -> Vec<(CardId, u8)> {
        let loc = &self.state.cards[location.index()];
        if !loc.present()
            || loc.counters > 0
            || !self
                .state
                .card_in_play_matches(location, cards::CardFilter::Location)
        {
            return Vec::new();
        }
        let mut out = Vec::new();
        for ci in 0..self.state.cards.len() {
            let id = CardId(ci as u32);
            let c = &self.state.cards[ci];
            if !c.present()
                || cards::became(c.card, c.mode)
                || self.state.text_suppressed(id)
                || self.state.card_controller(id) != seat
            {
                continue;
            }
            let Some(def) = cards::lookup(c.card) else {
                continue;
            };
            for (ai, m) in def.abilities.iter().enumerate() {
                if m.windows.contains(&Window::AnyImpulse)
                    && m.effects.contains(&Effect::LockSelf)
                    && m.effects
                        .iter()
                        .any(|e| matches!(e, Effect::AddCounterToTargetCard(_)))
                    && m.target.is_some_and(|spec| {
                        spec.kind == TargetKind::Card
                            && self.card_target_qualifies(seat, spec, None, location)
                    })
                    && self
                        .ability_gate(
                            seat,
                            Window::AnyImpulse,
                            AbilitySource::Card(id),
                            ai as u8,
                            None,
                        )
                        .is_some()
                {
                    out.push((id, ai as u8));
                }
            }
        }
        out
    }

    /// Record `by` if it emptied a burn-when-empty card; cleared when own text
    /// removes a counter.
    pub(crate) fn note_emptied(&mut self, c: CardId, by: SeatId) {
        let card = &mut self.state.cards[c.index()];
        let burns = cards::burns_without_counters(card.card);
        card.emptied_by.0 = (burns && card.counters == 0).then_some(by);
    }

    pub(crate) fn location_guards(&self, seat: SeatId) -> Vec<CardId> {
        self.state
            .minions_of(seat)
            .filter_map(|m| {
                let v = &self.state.minions[m.index()];
                let id = v.ally_id()?;
                let c = v.kind.ally_card()?;
                (v.present()
                    && cards::lookup(c).is_some_and(|d| {
                        d.modes
                            .iter()
                            .any(|md| md.effects.contains(&Effect::MayBurnInsteadOfOwnLocation))
                    }))
                .then_some(id)
            })
            .collect()
    }

    pub(crate) fn counter_destinations(&self, seat: SeatId, filter: &[Requirement]) -> Vec<CardId> {
        let st = &self.state;
        (0..st.cards.len())
            .map(|i| CardId(i as u32))
            .filter(|&id| {
                st.cards[id.index()].present()
                    && st.card_controller(id) == seat
                    && filter
                        .iter()
                        .all(|&r| cards::holds_for_card_target(r, st, seat, None, id))
            })
            .collect()
    }

    pub(crate) fn leave_torpor(&mut self, m: MinionId) {
        let v = &mut self.state.minions[m.index()];
        if v.in_torpor && v.hostage == 0 {
            v.in_torpor = false;
            v.no_unlock_in_torpor = crate::state::Sparse(0);
            self.release_held(Release::LeavesTorpor);
            self.leave_riders(Hook::HostLeavesTorpor, &[m]);
        }
    }
}
