//! Replacements, draw-up, held draws, and card movement/location helpers.

use super::*;

impl Engine {
    /// Draw up to hand size from the library (rulebook "Drawing Cards"):
    /// the cards not replaced yet count against it; an empty library draws
    /// nothing.
    pub(crate) fn draw_up(&mut self, s: SeatId) {
        // A draw alternative applies: each card drawn is a choice (rules-qa
        // 9.4), made before any other decision.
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
                    self.offer_redraw(s, c);
                }
                None => break,
            }
        }
    }

    /// `n` cards drawn for a hand size risen (`settle_hand_rises`).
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

    /// `replace`, or with `hold` held until after combat (The Death of My
    /// Conscience).
    pub(crate) fn replace_or_hold(&mut self, s: SeatId, n: usize, hold: bool) {
        if hold {
            let held = &mut self.state.seats[s.index()].held[crate::state::Release::AfterCombat];
            *held = held.saturating_add(n as u8);
        } else {
            self.replace(s, n, None);
        }
    }

    /// A played card's own replacement, drawn now: from the prey's library
    /// if its player controls a vampire printing `Stat::ReplacesFromPrey`
    /// and chooses so (Agaitas; LSJ 20011202, LSJ 20100304), else
    /// `replace`. A replacement held is never one (LSJ 20020718).
    pub(crate) fn replace_played(&mut self, s: SeatId, except: Option<CardId>) {
        let st = &self.state;
        let prey = st.prey(s);
        let open = !self.in_as_played
            && !(st.in_minion_phase && st.meddled(s))
            && prey != s
            && !st.seats[prey.index()].library.is_empty()
            && st.hand_load(s) < st.hand_size(s)
            && st
                .minions_of(s)
                .any(|m| st.printed_mod(m, cards::Stat::ReplacesFromPrey, Default::default()) > 0)
            && self.replacement_rider(s, except).is_none();
        if open {
            self.interrupts
                .push(Interrupt::PreyReplacement { seat: s, except });
        } else {
            self.replace(s, 1, except);
        }
    }

    /// Replace `n` cards that left `s`'s hand, `except` this card's own
    /// rider (spec §6.8.3; rules-qa 8.3, 9.4; ANK 20200905).
    pub(crate) fn replace(&mut self, s: SeatId, n: usize, except: Option<CardId>) {
        // Nothing but wakes and cancels in an as-played window, no draw
        // either (owner, 2026-11-06; rules-qa 110.1).
        if n > 0 && self.in_as_played {
            let held = &mut self.state.seats[s.index()].held[Release::AsPlayedWindow];
            *held = held.saturating_add(n as u8);
            return;
        }
        // The Meddling of Semsith: held until the minion phase ends.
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
        // Infernal Pursuit [CEL]: k more drawn per card replaced, as many
        // as the library has (LSJ 20060620), then discarded down; several
        // replaced at once go one at a time (ANK 20180925-1).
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

    /// `s` drawn up after `n` cards replaced, the draws shown to Slag in a
    /// referendum, then Infernal Pursuit's extra draws if `drawing` (no
    /// replacement rider took them).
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
                    Some((c, copy)) => seat.hand.put(c, copy),
                    None => break,
                }
            }
        }
    }

    /// Slag: the cards `s` drew off its library's top since it held
    /// `before` cards, in a referendum, shown to each other Methuselah
    /// controlling a ready Slag.
    pub(crate) fn show_referendum_replacements(&mut self, s: SeatId, before: usize) {
        let library = self.state.seats[s.index()].library.len();
        self.show_referendum_cards(s, before.saturating_sub(library));
    }

    /// Slag: the card a replacement chosen in an interrupt just put into
    /// `s`'s hand (a draw alternative, the library, the ash heap or the
    /// research area), in a referendum.
    pub(crate) fn show_referendum_choice(&mut self, s: SeatId) {
        if self.referendum.is_some() {
            self.show_referendum_cards(s, 1);
        }
    }

    /// Slag: the last `n` cards put into `s`'s hand, shown to each other
    /// Methuselah controlling a ready Slag.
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

    /// "You may draw an additional card (discard afterward)",
    /// after the normal replacement is seen (LSJ 20050224-4); none from an
    /// empty library.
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

    /// The extra draws a card brings, each source its own (caps read
    /// narrowly): Ira Rivers's on the play, Duality's and those of Learjet's
    /// bearer as the acting minion on its replacement (its action's
    /// modifiers, combat cards in its combats; a canceled one too). `begun`:
    /// `ctx` is the action card, its action begun as it is replaced;
    /// canceled, no action began (rules-qa 73.2).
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

    /// "You can draw 1 card after another Methuselah plays a master card"
    /// (Sascha Vykos): a canceled one too, played as announced, and one put
    /// in play by another card (owner, rules-qa 131.4). Troglodytia's look
    /// at that hand, after its replacement (ANK 20180512), unasked: a look
    /// is never worse (rules-qa 106.21).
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

    /// How many of `n` replacements of `s` something takes instead (Visit
    /// from the Capuchin), nothing drawn for them. A choice between that and
    /// a draw comes later: `Interrupt::Replacement` then drops the offers.
    pub(crate) fn replacements_taken(&self, s: SeatId, except: Option<CardId>, n: usize) -> usize {
        if self.draws_interrupt(s) {
            return 0;
        }
        self.replacement_rider(s, except).map_or(0, |id| {
            n.min(self.state.cards[id.index()].counters as usize)
        })
    }

    /// Offer `extra`, for a card of `s` just replaced, or wait with its
    /// replacement if that was held (PIB 20110718); `held_before` as it
    /// stood before it, `taken` if nothing was drawn for it.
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

    /// The end of the action (or of the turn it could not outlive): the
    /// cards held back until then are replaced (Consign to Oblivion [OBL];
    /// spec §1.9.2: after all combats).
    pub(crate) fn release_action_holds(&mut self) {
        self.release_held(Release::EndOfAction);
        self.release_held(Release::Weakens);
    }

    /// Every Methuselah's cards held back until this condition are
    /// replaced ("do not replace until …"; LSJ 20080805: whether or not
    /// the card is still in play).
    pub(crate) fn release_held(&mut self, at: Release) {
        for i in 0..self.state.seats.len() {
            // The longest delay wins (Hagar Stone; LSJ 20070320-1).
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

    /// Seat `s`'s replacements held until `at`, plus `also`, drawn now (a
    /// Development's from the research area if its player picks) — deferred
    /// whole to `Interrupt::RetakeFromAsh` when a Steely Tenacity among them
    /// may come back from the ash heap, Learjet's draws with it; then Learjet's
    /// extra draw for each one its bearer played (PIB 20110718), waiting with
    /// them if the Meddling holds them again (rules-qa 73.1).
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
        // Steely Tenacity: a card still in the ash heap may be taken back
        // instead, before anything is drawn (no draw-up first).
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
        // Development's held replacement keeps its research option.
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
        self.replace(s, count - research, except);
        let seat = &mut self.state.seats[s.index()];
        if seat.held[Release::MinionPhaseEnd] > meddled {
            // The Meddling holds them again: the retakes wait with them
            // (LSJ 20100527).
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

    /// The extra draws due with `drawn` replacements just drawn.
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

    /// The next of seat `s`'s cards due at `at` that may be taken back from
    /// the ash heap (Steely Tenacity), out of `Seat::retakes`; those no
    /// longer there dropped, drawn for instead.
    pub(crate) fn next_retake(
        &mut self,
        s: SeatId,
        at: Release,
    ) -> Option<(u16, crate::copies::CopyId)> {
        let st = &self.state;
        let seat = &st.seats[s.index()];
        // Roll: its minion still ready as the replacement comes due.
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

    /// `n` cards of `seat`'s hand to the ash heap at random, one at a time:
    /// those discarded.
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

    /// Hold a replacement for Blood Weakens — drawn at once, with the ones
    /// held before, if the hand is empty.
    pub(super) fn hold_weakened(&mut self, s: SeatId, in_play: Option<CardId>) {
        if self.state.seats[s.index()].hand.is_empty() {
            self.replace_held(s, Release::Weakens, 1, in_play);
        } else {
            self.state.seats[s.index()].held[Release::Weakens] += 1;
        }
    }

    /// During `s`'s turn, is one of its vampires holding its replacements
    /// while unlocked (Hagar Stone)?
    pub(super) fn holds_unlocked(&self, s: SeatId) -> bool {
        self.state.active == s && self.state.has_unlocked_holder(s)
    }

    /// Hagar Stone locked or gone: what he held is replaced, read live as
    /// a vampire locks in dozens of ways.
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

    /// Does acting minion `m` hold its controller's replacements until the
    /// end of the action (Skidmark)?
    pub(super) fn holds_replacements_of(&self, m: MinionId) -> bool {
        self.state.printed_mod(
            m,
            cards::Stat::HoldsReplacementsWhileActing,
            crate::state::PrintedCtx::default(),
        ) > 0
    }

    /// Minor Curse on the minion playing a card: its replacement held to
    /// that turn's discard phase ([MAL]), else to the end of the action
    /// under way or the one it `declares` ([mal]; none outside one).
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

    /// Is this play's replacement held by Blood Weakens: a minion's card
    /// played using a Discipline (during an action, or declaring one), the
    /// minion no diablerist ignoring it?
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

    /// Any Methuselah played an investment card, `id` in play (`None`:
    /// canceled, still played, rules-qa 111.2): the riders of the cards in
    /// play, the card itself aside (Swiss Cut), and its player's vampires'
    /// extra counter on it (Alan Sovereign).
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

    /// A Gehenna event was played by `player`: the others' counters go
    /// down (Wormwood, Fueled by Heart's Blood), and diablerists no longer
    /// ignore Blood Weakens and The Slow Withering. `id` the card in play;
    /// `None` for one canceled as it was played, still played (rules-qa
    /// 111.2, ANK 20190104), not put in play.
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
        // The vampires' printed riders, scoped by who played it ("If you
        // play a Gehenna card": Jesse Menks; "any Methuselah": Antara).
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
                            // Al-Muntaquim: offered only while locked (rules-qa
                            // 48.7; the interrupt's own check).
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
        // Wormwood's ceiling, as it enters or its counters go down.
        let capacity = Cause::Effect(Source::Rule(Rule::Capacity));
        self.caused(capacity, |e| e.state.drain_all_excess());
    }

    /// May `seat`'s play move card `c` to `m` as `h` admits: another
    /// minion able to hold it, `OwnVampire` one of `seat`'s;
    /// `WherePlayable`, one its played mode's target filter takes for its
    /// owner, as if its minion played it now, not a vampire older than its
    /// host (Shadow of Taint [val]).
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

    /// Card `id` moves onto minion `m` by force (a weapon's transfer, Arcane
    /// Appraiser's text), a move and no play: burned instead if `m`'s
    /// controller already controls a copy of this unique card (rulebook
    /// "Contested Cards": a forced contest with oneself). A chosen move
    /// never reaches it (`Effect::takes_card`).
    pub(crate) fn move_card_onto(&mut self, id: CardId, m: MinionId) {
        let to = self.state.minions[m.index()].owner;
        if self.state.contests_itself(id, to) {
            self.burn_card_in_play(id);
        } else {
            self.state.set_host(id, m);
        }
    }

    /// Card `c` burned by an effect of `by`'s card: a location of another
    /// Methuselah's guarded by their Guardian Ghoul waits for their answer.
    pub(crate) fn burn_location_by(&mut self, c: CardId, by: SeatId) {
        self.burn_location_by_then(c, by, false);
    }

    /// `burn_location_by`; `emptied`: saved, it burns again at once if it
    /// still has no counters (LSJ 20001121).
    fn burn_location_by_then(&mut self, c: CardId, by: SeatId, emptied: bool) {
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

    /// Card `c` burned for having no counters: by the card of the seat that
    /// took its last one, if another's (`CardInPlay::emptied_by`).
    pub(crate) fn burn_without_counters(&mut self, c: CardId) {
        match self.state.cards[c.index()].emptied_by.0.take() {
            Some(by) => self.burn_location_by_then(c, by, true),
            None => self.burn_card_in_play(c),
        }
    }

    /// `by`'s card took counters from `c`: recorded if it took the last of a
    /// card burning without counters, until the card's own text takes one
    /// (whose it is read at the burn, `burn_location_by_then`).
    pub(crate) fn note_emptied(&mut self, c: CardId, by: SeatId) {
        let card = &mut self.state.cards[c.index()];
        let burns = cards::burns_without_counters(card.card);
        card.emptied_by.0 = (burns && card.counters == 0).then_some(by);
    }

    /// `seat`'s allies that may burn instead of their location (Guardian
    /// Ghoul): their cards, locked or not.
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

    /// The cards in play `seat` controls meeting `filter` (Goth Band's
    /// destinations).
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
