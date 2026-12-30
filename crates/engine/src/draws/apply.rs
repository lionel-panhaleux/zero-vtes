//! Applying player choices for pending interrupts (`Engine::interrupt_apply`).

use super::{DrawSource, Interrupt, MinionPurpose, SecretGame};
use crate::cards::{self, CardFilter, Effect, Hook};
use crate::decision::{Choice, Zone};
use crate::game::Engine;
use crate::ids::{MinionId, SeatId};
use crate::notes::{Cause, Source};
use crate::plays::HookAt;
use crate::state::{CardId, CardInPlay, Release};

impl Engine {
    /// Trophy moved to `minion`: blood choice runs first (LSJ 20070309-1),
    /// then placement and entry effects.
    fn trophy_moved(&mut self, seat: SeatId, minion: crate::ids::MinionId, card: CardId) {
        if crate::cards::trophy_blood(self.state.cards[card.index()].card).is_some() {
            self.interrupts
                .insert(0, Interrupt::TakeChosen { seat, minion, card });
        }
        let mode = &crate::cards::lookup(self.state.cards[card.index()].card)
            .expect("a trophy")
            .modes[0];
        for e in mode.effects {
            match *e {
                crate::cards::Effect::CountersWhenAwarded(n) => {
                    self.state.cards[card.index()].counters += n;
                }
                crate::cards::Effect::AwardBecomesVampire { born, bank_blood } => {
                    let clan = self.state.minions[minion.index()].clan();
                    let sect = self.state.sect_of(minion);
                    if let Some(sect) = sect.filter(|_| !self.state.is_sterile(minion)) {
                        let to = self.state.minions[minion.index()].owner;
                        let c = &mut self.state.cards[card.index()];
                        c.host = None;
                        c.controller = to;
                        let m = self.card_becomes_vampire(to, card, clan, sect, born);
                        self.interrupts.insert(
                            0,
                            Interrupt::DisciplineSearch {
                                seat: to,
                                minion: m,
                                named: &[],
                                left: 1,
                                entering: false,
                                hand_or_burn: false,
                                no_hand: false,
                                library_only: false,
                                by_card: true,
                            },
                        );
                        self.state.gain_blood(m, bank_blood);
                    }
                }
                _ => {}
            }
        }
        // Awarded from out of play: entry terms chosen now.
        let c = &self.state.cards[card.index()];
        match mode.terms {
            Some(crate::cards::Terms::Discipline) if c.discipline.is_none() && c.host.is_some() => {
                self.interrupts.insert(
                    0,
                    Interrupt::PlacedDiscipline {
                        seat,
                        card,
                        among: &[],
                    },
                );
            }
            Some(crate::cards::Terms::Clan) if c.chosen_clan.0.is_none() => {
                self.interrupts
                    .insert(0, Interrupt::PlacedClan { seat, card });
            }
            _ => {}
        }
    }

    fn reveal_numbers(&mut self) {
        let picks = std::mem::take(&mut self.secret_numbers);
        let mut loss = vec![0i32; self.state.seats.len()];
        for &(s, n) in &picks {
            let undercut = picks.iter().any(|&(o, m)| o != s && m + 1 == n);
            if undercut {
                loss[s.index()] += n as i32;
            } else {
                self.state.gain_pool(s, n as i32);
            }
        }
        self.burn_pool_batch(&loss);
    }

    /// Resolve rock-paper-scissors (1 = rock, 2 = paper, 3 = scissors).
    fn reveal_rock_paper_scissors(
        &mut self,
        player: SeatId,
        other: SeatId,
        stakes: crate::cards::RpsStakes,
    ) {
        use crate::cards::RpsStakes;
        let picks = std::mem::take(&mut self.secret_numbers);
        let pick = |s: SeatId| picks.iter().find(|&&(o, _)| o == s).map_or(1, |&(_, n)| n);
        let (p, o) = (pick(player), pick(other));
        let winner = match (p + 3 - o) % 3 {
            0 => None,
            1 => Some((player, other)),
            _ => Some((other, player)),
        };
        if [player, other]
            .iter()
            .any(|s| self.state.seats[s.index()].ousted)
        {
            return;
        }
        match (stakes, winner) {
            (RpsStakes::Hands { tie_random }, None) => {
                for s in [player, other] {
                    let k = (tie_random as usize).min(self.state.seats[s.index()].hand.len());
                    self.discard_at_random(s, k);
                    self.replace(s, k, None);
                }
            }
            (RpsStakes::Hands { .. }, Some((_, loser))) => {
                let k = self.state.seats[loser.index()].hand.len();
                self.discard_at_random(loser, k);
                self.replace(loser, k, None);
            }
            (RpsStakes::Pool { stake, raise }, None) => {
                let game = SecretGame::RockPaperScissors {
                    player,
                    other,
                    stakes: RpsStakes::Pool {
                        stake: stake.saturating_add(raise),
                        raise,
                    },
                };
                self.push_rock_paper_scissors(game);
            }
            (RpsStakes::Pool { stake, .. }, Some((winner, loser))) => {
                let taken = (stake as i32).min(self.state.seats[loser.index()].pool.max(0));
                let mut loss = vec![0i32; self.state.seats.len()];
                loss[loser.index()] = stake as i32;
                self.state.gain_pool(winner, taken);
                self.burn_pool_batch(&loss);
                // The player ousted by its own master on its turn: the turn
                // passes, as after a deferred oust.
                self.after_deferred_oust();
            }
        }
    }

    pub(crate) fn push_rock_paper_scissors(&mut self, game: SecretGame) {
        let SecretGame::RockPaperScissors { player, other, .. } = game else {
            unreachable!("not rock-paper-scissors: {game:?}");
        };
        for (seat, last) in [(other, false), (player, true)] {
            self.interrupts.push(Interrupt::SecretNumber {
                seat,
                max: 3,
                last,
                game,
            });
        }
    }

    /// Settle control auction: winner pays controller (bid paid even if
    /// control change is stopped, LSJ 20040518), or half rounded up if self.
    fn settle_auction(&mut self, target: crate::ids::MinionId, high: Option<(SeatId, u8)>) {
        let Some((winner, bid)) = high else {
            return;
        };
        let controller = self.state.minions[target.index()].owner;
        let mut loss = vec![0i32; self.state.seats.len()];
        if winner == controller {
            loss[winner.index()] = (bid as i32 + 1) / 2;
            self.burn_pool_batch(&loss);
            return;
        }
        loss[winner.index()] = bid as i32;
        self.burn_pool_batch(&loss);
        self.state.gain_pool(controller, bid as i32);
        if self.state.minions[target.index()].present() && !self.state.seats[winner.index()].ousted
        {
            self.take_control(target, winner, crate::control::ControlTerm::ForGood);
        }
    }

    /// Settle time auction: top two bidders pay `player`; winner takes
    /// minion with its cards (ANK 20221207), or moves carried card onto
    /// own minion (LSJ 20030606; else burned, advanced rules §6.3.2).
    fn settle_time_auction(
        &mut self,
        player: SeatId,
        lot: crate::cards::Target,
        high: Option<(SeatId, u8)>,
        second: Option<(SeatId, u8)>,
    ) {
        let Some((winner, bid)) = high else {
            return;
        };
        let mut loss = vec![0i32; self.state.seats.len()];
        let mut gain = 0;
        for (s, b) in [Some((winner, bid)), second].into_iter().flatten() {
            loss[s.index()] += b as i32;
            gain += (b as i32).min(self.state.seats[s.index()].pool.max(0));
        }
        self.burn_pool_batch(&loss);
        self.state.gain_pool(player, gain);
        if self.state.seats[winner.index()].ousted {
            return;
        }
        match lot {
            crate::cards::Target::Minion(m) => {
                if self.state.minions[m.index()].present() {
                    self.take_control(m, winner, crate::control::ControlTerm::ForGood);
                }
            }
            crate::cards::Target::Card(c) => {
                if !self.state.cards[c.index()].present() {
                    return;
                }
                let k = &self.state.cards[c.index()];
                if let Some(m) = k.body {
                    if self.state.minions[m.index()].present() {
                        self.take_control(m, winner, crate::control::ControlTerm::ForGood);
                    }
                    return;
                }
                let carried = k.host.is_some()
                    && (self.state.is_retainer(c)
                        || crate::library::LIBRARY[k.card as usize]
                            .types
                            .contains(&crate::library::CardType::Equipment));
                self.take_card_control(c, winner);
                if !carried || !self.state.cards[c.index()].present() {
                    return;
                }
                let purpose = MinionPurpose::HostCardOn(c, crate::cards::Holder::WherePlayable);
                if self.minion_of_options(winner, winner, purpose).is_empty() {
                    self.burn_card_in_play(c);
                } else {
                    self.interrupts.insert(
                        0,
                        Interrupt::MinionOf {
                            seat: winner,
                            of: winner,
                            purpose,
                        },
                    );
                }
            }
            _ => unreachable!("a time auction's lot is a minion or a card"),
        }
    }

    fn reveal_guesses(&mut self, guesser: SeatId) {
        let picks = std::mem::take(&mut self.secret_numbers);
        let guesses = std::mem::take(&mut self.guesses);
        let mut loss = vec![0i32; self.state.seats.len()];
        for (of, guess) in guesses {
            let Some(&(_, held)) = picks.iter().find(|&&(s, _)| s == of) else {
                continue;
            };
            if guess == held {
                let taken = (held as i32).min(self.state.seats[of.index()].pool.max(0));
                loss[of.index()] += held as i32;
                self.state.gain_pool(guesser, taken);
            } else {
                self.state.gain_pool(of, held as i32);
            }
        }
        self.burn_pool_batch(&loss);
    }

    pub(super) fn choose_uncontrolled_for(&mut self, id: CardId, seat: SeatId, i: usize) {
        let u = &self.state.seats[seat.index()].uncontrolled[i];
        let (card, copy) = (u.card, u.copy);
        let c = &mut self.state.cards[id.index()];
        c.chosen_crypt = Some(card);
        c.chosen_copy = copy;
    }

    pub(super) fn set_chosen(&mut self, front: Interrupt, m: Option<crate::ids::MinionId>) {
        let Interrupt::ChooseForCard { card, second, .. } = front else {
            unreachable!("not a choice for a card");
        };
        let chosen = &mut self.state.cards[card.index()].chosen;
        if second {
            chosen.truncate(1);
            chosen.extend(m);
        } else {
            *chosen = m.into_iter().collect();
        }
    }

    /// Burn linked copies when one leaves ready across any chain (LSJ
    /// 20050117); if several leave together, controller keeps one
    /// (`Interrupt::DualFormKept`, LSJ 20050805; spec §2.4.2).
    fn burn_dual_forms(&mut self, ms: &[crate::ids::MinionId]) {
        let mut handled: Vec<crate::ids::MinionId> = Vec::new();
        for &m in ms {
            let st = &self.state;
            if !st.minions[m.index()].ready()
                || st.linked_leaving.contains(&m)
                || handled.contains(&m)
            {
                continue;
            }
            let root = st.minions[m.index()].dual_of.unwrap_or(m);
            let set: Vec<crate::ids::MinionId> = (0..st.minions.len())
                .map(|i| crate::ids::MinionId(i as u32))
                .filter(|&o| {
                    o != m
                        && (o == root || st.minions[o.index()].dual_of == Some(root))
                        && st.minions[o.index()].present()
                        && !st.linked_leaving.contains(&o)
                })
                .collect();
            let (together, others): (Vec<_>, Vec<_>) = set
                .into_iter()
                .partition(|o| ms.contains(o) && st.minions[o.index()].ready());
            if !together.is_empty() {
                handled.push(m);
                handled.extend(&together);
                let seat = st.minions[m.index()].owner;
                self.interrupts.push(Interrupt::DualFormKept {
                    seat,
                    root,
                    first: m,
                });
            }
            if others.is_empty() {
                continue;
            }
            self.state.linked_leaving.push(m);
            self.state.linked_leaving.extend(&together);
            self.lost_together(|e| {
                for o in others {
                    if e.state.minions[o.index()].present() {
                        e.burn_minion(o);
                    }
                }
            });
            self.state
                .linked_leaving
                .retain(|x| *x != m && !together.contains(x));
        }
    }

    /// Snapshot votes of ready titled vampires leaving for torpor/ash now
    /// (ANK 20211009) and offer `ReadyTitledLeft` to other seats.
    pub(crate) fn titled_leaving(&mut self, ms: &[crate::ids::MinionId]) {
        for &m in ms {
            let v = &self.state.minions[m.index()];
            if !(v.ready() && v.is_vampire()) || self.state.title_of(m) == crate::crypt::Title::None
            {
                continue;
            }
            let (of, votes) = (v.owner, self.state.votes_held(m));
            self.state.titled_left.push((of, votes));
            // Clockwise from active seat ("usable during your turn").
            let n = self.state.seats.len();
            for k in 0..n {
                let seat = SeatId(((self.state.active.0 as usize + k) % n) as u8);
                if seat != of
                    && !self.state.seats[seat.index()].ousted
                    && self.holds_card_for(seat, crate::cards::Window::ReadyTitledLeft)
                {
                    self.interrupts
                        .push(Interrupt::ReadyTitledLeft { seat, of });
                }
            }
        }
    }

    pub(crate) fn about_to_leave_ready(&mut self, ms: &[crate::ids::MinionId]) {
        self.burn_dual_forms(ms);
        for &m in ms {
            if !self.state.minions[m.index()].ready() {
                continue;
            }
            for ci in 0..self.state.cards.len() {
                let id = CardId(ci as u32);
                let c = &self.state.cards[ci];
                if !c.present() || c.host != Some(m) {
                    continue;
                }
                let n = cards::lookup(c.card).and_then(|d| {
                    d.modes[c.mode as usize]
                        .effects
                        .iter()
                        .find_map(|e| match e {
                            crate::cards::Effect::PoolWhenHostLeaves(n) => Some(*n),
                            _ => None,
                        })
                });
                if let Some(n) = n {
                    let seat = self.state.card_controller(id);
                    self.interrupts
                        .push(Interrupt::PoolForCard { seat, card: id, n });
                }
                // Any contract triggers riders for its chosen vampire's seat
                // (PIB 20150512, ANK 20180129-2).
                let contract = crate::library::LIBRARY[self.state.cards[ci].card as usize]
                    .labels
                    .contains(&crate::library::Label::Contract);
                if contract {
                    if let Some(&chosen) = self.state.cards[ci].chosen.first() {
                        let x = self.state.minions[chosen.index()].owner;
                        self.contract_riders(x);
                    }
                }
            }
        }
    }

    fn contract_riders(&mut self, x: SeatId) {
        let on = |c: &CardInPlay| !c.locked;
        let at = HookAt {
            seat: Some(x),
            ..HookAt::on(&on)
        };
        for (id, r) in self.fired_riders(Hook::ContractHostLeaves, &at) {
            for e in r.effects {
                match *e {
                    Effect::GainPool(n) => self.interrupts.push(Interrupt::LockForPool {
                        seat: x,
                        card: id,
                        n,
                    }),
                    other => unreachable!("not a contract rider effect: {other:?}"),
                }
            }
        }
    }

    /// Transfer control of a location; if borne by a minion, move it to a
    /// new controller's minion or burn it (RTR 19960112).
    pub(crate) fn give_location(&mut self, card: CardId, seat: SeatId) {
        self.give_card_control(card, seat);
        if self.state.cards[card.index()].host.is_none() {
            return;
        }
        if self
            .minion_of_options(seat, seat, MinionPurpose::HostCard(card))
            .is_empty()
        {
            self.burn_card_in_play(card);
        } else {
            self.interrupts.push(Interrupt::MinionOf {
                seat,
                of: seat,
                purpose: MinionPurpose::HostCard(card),
            });
        }
    }

    pub(crate) fn give_card_control(&mut self, card: CardId, seat: SeatId) {
        self.state.cards[card.index()].controller = seat;
        if let Some(m) = self.state.cards[card.index()].body {
            self.state.minions[m.index()].take_for_good(seat);
            self.enter_card_contest(m);
        }
        let def = cards::lookup(self.state.cards[card.index()].card);
        // Clear target chosen by old controller's ability.
        if def.is_some_and(|d| {
            d.abilities
                .iter()
                .any(|a| a.effects.contains(&crate::cards::Effect::CardChoosesTarget))
        }) {
            self.state.cards[card.index()].chosen.clear();
        }
        let effects = def.map_or(&[][..], |d| d.modes[0].effects);
        if effects.contains(&crate::cards::Effect::RechoosesOnControlChange)
            && effects.contains(&crate::cards::Effect::ChooseUncontrolledTarget)
        {
            self.state.cards[card.index()].chosen_crypt = None;
            self.interrupts
                .push(Interrupt::ChooseUncontrolledForCard { seat, card });
        } else if effects.contains(&crate::cards::Effect::RechoosesOnControlChange) {
            self.interrupts.push(Interrupt::ChooseForCard {
                seat,
                card,
                clan: None,
                second: false,
                of: None,
            });
        }
    }

    pub(crate) fn burn_slot(&mut self, seat: SeatId, i: usize) -> crate::state::UncontrolledSlot {
        let (slot, on) = self.state.take_slot(seat, i);
        for c in on {
            self.burn_card_in_play(c);
        }
        if let Some(b) = slot.banished.as_ref() {
            self.state
                .layers
                .retain(|l| l.scope == crate::cards::Scope::Action || !b.cards.contains(&l.source));
        }
        slot
    }

    pub(crate) fn remove_uncontrolled(&mut self, seat: SeatId, i: usize) {
        let slot = self.burn_slot(seat, i);
        if let Some(b) = slot.banished {
            for c in b.cards {
                let copy = *self.state.cards[c.index()].copy;
                if self.state.cards[c.index()].body.is_some() {
                    let card = self.state.cards[c.index()].card;
                    self.state.seats[seat.index()].removed.put(card, copy);
                    continue;
                }
                // Out of play on it: straight to its owner's ash heap.
                let (owner, card) = (
                    self.state.cards[c.index()].owner,
                    self.state.cards[c.index()].card,
                );
                self.state.seats[owner.index()].to_ash(card, copy);
            }
        }
        if slot.card != crate::state::CREATED {
            self.state.seats[seat.index()]
                .removed_crypt
                .put(slot.card, *slot.copy);
        }
    }

    /// Burn uncontrolled vampire `i` to owner's ash heap (not burned from
    /// play, ANK 20210813), returning counters and banished cards.
    pub(crate) fn burn_uncontrolled(&mut self, seat: SeatId, i: usize) {
        let slot = self.burn_slot(seat, i);
        let mut owner = seat;
        if let Some(b) = slot.banished {
            owner = self.state.minions[b.minion.index()].owner_seat();
            for c in b.cards {
                let k = &self.state.cards[c.index()];
                let (to, card, copy) = (k.owner, k.card, *k.copy);
                self.state.seats[to.index()].to_ash(card, copy);
            }
        }
        if slot.card != crate::state::CREATED {
            self.state.seats[owner.index()]
                .ash_crypt
                .put(slot.card, *slot.copy);
        }
    }

    pub(crate) fn start_purge(&mut self, host: MinionId, chooser_clan: &str) {
        let owner = self.state.minions[host.index()].owner;
        let chooses = self.state.minions_of(owner).any(|m| {
            let v = &self.state.minions[m.index()];
            v.ready() && v.is_vampire() && v.clan() == Some(chooser_clan)
        });
        self.purge_picks.clear();
        let mut any = false;
        for of in self.state.clockwise_from(owner) {
            if of == owner || self.state.seats[of.index()].ousted {
                continue;
            }
            if !self.purge_candidates(of, host).is_empty() {
                let seat = if chooses { owner } else { of };
                self.interrupts
                    .push(Interrupt::PurgePick { seat, of, host });
                any = true;
            }
        }
        if !any {
            self.finish_purge_if_done(host);
        }
    }

    /// Every pick made: the vampire and the chosen ones go to torpor at
    /// once, nothing played between (LSJ 20050111).
    pub(super) fn finish_purge_if_done(&mut self, host: MinionId) {
        if self
            .interrupts
            .iter()
            .any(|i| matches!(i, Interrupt::PurgePick { .. }))
        {
            return;
        }
        let mut ms = std::mem::take(&mut self.purge_picks);
        if self.state.minions[host.index()].ready() {
            ms.insert(0, host);
        }
        ms.retain(|&m| self.state.minions[m.index()].ready());
        if !ms.is_empty() {
            self.minions_to_torpor(&ms);
        }
    }

    /// A conviction card of `owner`'s gained by imbued `m`: on it, to its
    /// owner's ash heap above five (rulebook "Appendix: Imbued Rules" 2).
    pub(crate) fn gain_conviction(
        &mut self,
        m: MinionId,
        card: u16,
        copy: crate::copies::CopyId,
        owner: SeatId,
    ) {
        if self.state.minions[m.index()].present() && self.state.convictions(m).len() < 5 {
            self.enter_play(crate::state::CardInPlay::entering(
                card,
                copy,
                owner,
                Some(m),
                0,
            ));
        } else {
            self.state.seats[owner.index()].to_ash(card, copy);
        }
    }

    pub(crate) fn end_top_discards(&mut self, s: SeatId) {
        let seat = &mut self.state.seats[s.index()];
        seat.discards_may_top.0 = 0;
        let left = seat.top_discards.0.len() as u8;
        if left == 0 {
            return;
        }
        self.interrupts.push(Interrupt::AshToLibraryTop {
            seat: s,
            left,
            filter: CardFilter::Any,
            bottom: false,
            up_to: true,
            discarded: true,
        });
    }

    pub(crate) fn settle_moving_titles(&mut self) {
        let st = &self.state;
        let mut due = Vec::new();
        for (i, c) in st.cards.iter().enumerate() {
            let id = CardId(i as u32);
            let (Some(h), Some((clan, sect))) = (c.host, moving_title(c.card)) else {
                continue;
            };
            if !c.present() {
                continue;
            }
            let v = &st.minions[h.index()];
            let holds = v.ready() && v.clan() == Some(clan) && st.sect_of(h) == Some(sect);
            if holds
                && st
                    .older_ready_untitled(clan, sect, h, c.owner)
                    .next()
                    .is_none()
            {
                continue;
            }
            let pending = self
                .interrupts
                .iter()
                .any(|i| matches!(i, Interrupt::MoveCardToOldest { card, .. } if *card == id));
            if !pending && !self.oldest_for(id).is_empty() {
                due.push(Interrupt::MoveCardToOldest {
                    seat: st.card_controller(id),
                    card: id,
                });
            }
        }
        self.interrupts.extend(due);
    }

    pub(super) fn move_title_card(&mut self, card: CardId, m: MinionId) {
        self.state.set_host(card, m);
        if let Some(t) = self.state.cards[card.index()].represented_title() {
            self.gain_title(m, t, Some(card));
        }
    }

    pub(crate) fn interrupt_apply(&mut self, choice: &Choice) {
        match self.interrupt_cause().flatten() {
            Some(cause) => self.caused(cause, |e| e.interrupt_apply_now(choice)),
            None => self.interrupt_apply_now(choice),
        }
    }

    fn interrupt_apply_now(&mut self, choice: &Choice) {
        let front = self.interrupts[0];
        let s = front.seat();
        match (front, *choice) {
            (
                Interrupt::Bid {
                    seat,
                    target,
                    high,
                    passes,
                },
                c,
            ) => {
                self.interrupts.remove(0);
                let (high, passes) = match c {
                    Choice::SetX(b) => (Some((seat, b)), 0),
                    _ => (high, passes + 1),
                };
                let bidders = self.state.clockwise_from(seat).len() as u8;
                let over = match high {
                    Some(_) => passes + 1 >= bidders,
                    None => passes >= bidders,
                };
                if over {
                    self.settle_auction(target, high);
                } else {
                    self.interrupts.insert(
                        0,
                        Interrupt::Bid {
                            seat: self.state.prey(seat),
                            target,
                            high,
                            passes,
                        },
                    );
                }
            }
            (
                Interrupt::RemoveClanVampireOrBurn {
                    seat, card, pool, ..
                },
                c,
            ) => {
                self.interrupts.remove(0);
                match c {
                    Choice::AshVampire(v) => {
                        let z = &mut self.state.seats[seat.index()];
                        let k = z
                            .ash_crypt
                            .iter()
                            .position(|&x| x == v)
                            .expect("in the ash heap");
                        let (_, copy) = z.ash_crypt.take(k);
                        z.removed_crypt.put(v, copy);
                    }
                    Choice::Slot(i) => {
                        self.state.seats[seat.index()].lose_pool(pool as i32);
                        self.remove_uncontrolled(seat, i as usize);
                    }
                    _ => self.burn_card_in_play(card),
                }
            }
            (
                Interrupt::TimeAuction {
                    seat,
                    player,
                    lot,
                    high,
                    second,
                    passes,
                },
                c,
            ) => {
                self.interrupts.remove(0);
                let (high, second, passes) = match c {
                    Choice::SetX(b) => {
                        let second = match high {
                            Some((h, _)) if h != seat => high,
                            _ => second,
                        };
                        (Some((seat, b)), second, 0)
                    }
                    _ => (high, second, passes + 1),
                };
                let bidders = self
                    .state
                    .clockwise_from(player)
                    .into_iter()
                    .filter(|&o| o != player && !self.state.seats[o.index()].ousted)
                    .count() as u8;
                let over = match high {
                    Some(_) => passes + 1 >= bidders,
                    None => passes >= bidders,
                };
                if over {
                    self.settle_time_auction(player, lot, high, second);
                } else {
                    let mut next = self.state.prey(seat);
                    if next == player {
                        next = self.state.prey(player);
                    }
                    self.interrupts.insert(
                        0,
                        Interrupt::TimeAuction {
                            seat: next,
                            player,
                            lot,
                            high,
                            second,
                            passes,
                        },
                    );
                }
            }
            (Interrupt::TakeCountersUpTo { seat, card, .. }, Choice::SetX(n)) => {
                self.interrupts.remove(0);
                self.state.cards[card.index()].counters -= n;
                self.state.gain_pool(seat, n as i32);
                if self.state.cards[card.index()].counters == 0 {
                    self.burn_without_counters(card);
                }
            }
            (Interrupt::TorporMassacre { .. }, Choice::Pass) => {
                self.interrupts.remove(0);
            }
            (Interrupt::TorporMassacre { seat, .. }, c) => {
                self.interrupts.remove(0);
                let st = &self.state;
                let all = match c {
                    Choice::ChooseMinion(m) if st.minions[m.index()].in_torpor => {
                        self.burn_minion(m);
                        false
                    }
                    Choice::ChooseMinion(m) => {
                        self.state.minions[m.index()].locked = true;
                        true
                    }
                    Choice::Discard(i) => {
                        let s = &mut self.state.seats[seat.index()];
                        let (card, copy) = s.hand.take(i as usize);
                        s.to_ash(card, copy);
                        self.replace(seat, 1, None);
                        true
                    }
                    other => unreachable!("not a massacre choice: {other:?}"),
                };
                if all {
                    let torpid: Vec<crate::ids::MinionId> = (0..self.state.minions.len())
                        .map(|i| crate::ids::MinionId(i as u32))
                        .filter(|&m| {
                            let v = &self.state.minions[m.index()];
                            v.present() && v.in_torpor && v.is_vampire()
                        })
                        .collect();
                    for m in torpid {
                        if self.state.minions[m.index()].present() {
                            self.burn_minion(m);
                        }
                    }
                }
            }
            (Interrupt::MayTakeEdge { .. }, Choice::Pass) => {
                self.interrupts.remove(0);
            }
            (Interrupt::MayTakeEdge { seat }, Choice::ChooseSeat(_)) => {
                self.interrupts.remove(0);
                self.gain_edge(seat);
            }
            (Interrupt::MaySkipTurn { seat }, Choice::Pass) => {
                self.interrupts.remove(0);
                self.begin_turn(seat);
            }
            (Interrupt::MaySkipTurn { seat }, Choice::SkipTurn) => {
                self.interrupts.remove(0);
                self.skip_turn(seat);
            }
            (
                Interrupt::MinionOf {
                    purpose: MinionPurpose::HuntBloodTo { hunter, n },
                    ..
                },
                Choice::Pass,
            ) => {
                self.interrupts.remove(0);
                self.state.gain_blood(hunter, n);
            }
            // Combatant selection declined as combatant left.
            (
                Interrupt::MinionOf {
                    purpose: MinionPurpose::BecomeCombatant { ending: true },
                    ..
                },
                Choice::Pass,
            ) => {
                self.interrupts.remove(0);
                self.free_fight_declined();
            }
            (
                Interrupt::StealForCorruption { .. }
                | Interrupt::BurnBloodToAnarch { .. }
                | Interrupt::MayJoinSect { .. }
                | Interrupt::GainVictimDiscipline { .. }
                | Interrupt::MakeAnarch { .. }
                | Interrupt::LockForPool { .. }
                | Interrupt::PoolForCard { .. }
                | Interrupt::MoveForBlood { .. }
                | Interrupt::CancelAttempt { .. }
                | Interrupt::MinionOf { .. },
                Choice::Pass,
            ) => {
                self.interrupts.remove(0);
            }
            (Interrupt::StealForCorruption { minion, .. }, Choice::ChooseMinion(_)) => {
                self.interrupts.remove(0);
                // Counters burn even if control change is stopped
                // (LSJ 20070222-2).
                let n = self.state.minions[minion.index()].corruption_of(s);
                self.state.burn_corruption(minion, s, n, s);
                self.take_control(minion, s, crate::control::ControlTerm::ForGood);
            }
            (Interrupt::SwapEquipFromPrey { seat, minion, play }, Choice::Pass) => {
                self.interrupts.remove(0);
                self.put_equipment(seat, minion, play);
            }
            // Paid for the original only, nothing of the taken one's terms
            // applying (LSJ 20080702-4); it stays its Methuselah's card.
            (Interrupt::SwapEquipFromPrey { seat, minion, play }, Choice::FindCard(taken)) => {
                self.interrupts.remove(0);
                let owner = self.played_card_owner(seat, play.from);
                let removing = self.played_from_removing_store(play.from);
                let dest = &mut self.state.seats[owner.index()];
                if removing {
                    dest.removed.put(play.card, *play.copy);
                } else {
                    dest.ash.put(play.card, *play.copy);
                }
                let prey = self.state.prey(seat);
                let hand = &mut self.state.seats[prey.index()].hand;
                let i = hand.iter().position(|&c| c == taken).expect("in hand");
                let (_, copy) = hand.take(i);
                let entering =
                    crate::state::CardInPlay::entering(taken, copy, prey, Some(minion), 0);
                if let Some(id) = self.place_now(entering, crate::plays::ModeLayers::Push, false) {
                    self.enter_library_contest(id);
                }
            }
            (
                Interrupt::BurnOrFail {
                    minion,
                    n,
                    card,
                    by,
                    to_card,
                    ..
                },
                choice,
            ) => {
                self.interrupts.remove(0);
                if let (true, Some(id), Choice::BurnBloodToAvoid) = (to_card, card, choice) {
                    self.state.lose_blood(minion, n);
                    self.state.cards[id.index()].counters += n;
                } else if matches!(choice, Choice::BurnBloodToAvoid) {
                    // Allies pay life; paying their last burns them.
                    if self.paying(|e| e.state.burn_blood_or_life(minion, n)) {
                        self.lifeless(minion);
                    }
                } else if let Some(id) = card {
                    self.burn_card_in_play(id);
                } else if let Some(a) = self.action.as_mut() {
                    a.failed = true;
                    let acting_seat = a.seat;
                    self.hinder(by, acting_seat);
                }
            }
            (Interrupt::MayNewCombat { card, .. }, choice) => {
                self.interrupts.remove(0);
                if matches!(choice, Choice::ResolveRider { .. }) {
                    self.burn_card_in_play(card);
                    self.combat.as_mut().expect("combat context").psyche = true;
                }
                self.end_combat();
            }
            (Interrupt::GainVictimDiscipline { minion, .. }, Choice::ChooseDiscipline(d)) => {
                self.interrupts.remove(0);
                self.state.minions[minion.index()].gained_levels.push(d);
            }
            (Interrupt::BurnBloodToAnarch { minion, .. }, Choice::ChooseMinion(_)) => {
                self.interrupts.remove(0);
                self.paying(|e| e.state.lose_blood(minion, 1));
                self.make_anarch(minion);
            }
            (Interrupt::MayJoinSect { minion, sect, .. }, Choice::ChooseMinion(_)) => {
                self.interrupts.remove(0);
                self.become_sect(minion, sect);
            }
            (Interrupt::MakeAnarch { card, minion, .. }, Choice::ResolveRider { .. }) => {
                self.interrupts.remove(0);
                self.make_anarch(minion);
                let c = &mut self.state.cards[card.index()];
                c.counters -= 1;
                if c.counters == 0 {
                    self.burn_without_counters(card);
                }
            }
            (Interrupt::LockForPool { card, n, .. }, Choice::ResolveRider { .. }) => {
                self.interrupts.remove(0);
                self.state.cards[card.index()].locked = true;
                let throne = Cause::Effect(Source::Card(card));
                self.caused(throne, |e| e.state.gain_pool(s, n as i32));
            }
            // Pool gained even if card burned with minion (PIB 20150512).
            (Interrupt::PoolForCard { card, n, .. }, Choice::ResolveRider { .. }) => {
                self.interrupts.remove(0);
                self.burn_card_in_play(card);
                let gain = Cause::Effect(Source::Card(card));
                self.caused(gain, |e| e.state.gain_pool(s, n as i32));
            }
            (Interrupt::ExchangeAnarch { ash: None, .. }, Choice::FindCard(card)) => {
                self.interrupts[0] = Interrupt::ExchangeAnarch {
                    seat: s,
                    ash: Some(card),
                };
            }
            (
                Interrupt::ExchangeAnarch {
                    ash: Some(card), ..
                },
                Choice::Discard(i),
            ) => {
                self.interrupts.remove(0);
                let seat = &mut self.state.seats[s.index()];
                let (held, held_copy) = seat.hand.take(i as usize);
                let k = seat
                    .ash
                    .iter()
                    .position(|&c| c == card)
                    .expect("named ash card");
                let (_, copy) = seat.ash.take(k);
                seat.to_ash(held, held_copy);
                seat.hand.put(card, copy);
            }
            (
                Interrupt::MayPutDiscardedOnActor {
                    seat, from, minion, ..
                },
                Choice::FindCard(card),
            ) => {
                self.interrupts.remove(0);
                let ash = &mut self.state.seats[from.index()].ash;
                let i = (0..ash.len())
                    .rev()
                    .find(|&i| ash[i] == card)
                    .expect("one of the discarded cards");
                let (card, copy) = ash.take(i);
                let play = cards::PlayCtx {
                    copy: crate::copies::Untracked(copy),
                    ..cards::PlayCtx::new(seat, card, 0, Some(minion), cards::Target::None, 0)
                };
                // Put, not equipped: no cost or requirement; the card stays
                // its owner's, controlled with its bearer.
                if let Some(id) = self.put_equipment(seat, minion, play) {
                    self.state.cards[id.index()].owner = from;
                }
            }
            (Interrupt::MayPutDiscardedOnActor { .. }, Choice::Pass) => {
                self.interrupts.remove(0);
            }
            (Interrupt::MayReadyChosen { seat, card }, Choice::ResolveRider { .. }) => {
                self.interrupts.remove(0);
                if let Some(i) = self.state.chosen_slot(card) {
                    let m = self.slot_to_ready(seat, i);
                    if self.entry_tolls(seat, m) {
                        if seat == self.state.active {
                            self.oust_and_pass(seat);
                        } else {
                            self.oust(seat);
                        }
                    }
                }
            }
            (Interrupt::MayReadyChosen { .. }, Choice::Pass) => {
                self.interrupts.remove(0);
            }
            (Interrupt::ChooseUncontrolledForCard { seat, card }, Choice::Slot(i)) => {
                self.interrupts.remove(0);
                self.choose_uncontrolled_for(card, seat, i as usize);
            }
            (Interrupt::ChooseForCard { .. }, Choice::ChooseMinion(m)) => {
                self.interrupts.remove(0);
                self.set_chosen(front, Some(m));
            }
            (Interrupt::AshurPicks { to_library, .. }, Choice::Pass) => {
                self.interrupts.remove(0);
                if to_library {
                    self.shuffle_library(s);
                }
            }
            (
                Interrupt::AshurPicks {
                    seat,
                    left,
                    to_library,
                },
                Choice::FindCard(card),
            ) => {
                let st = &mut self.state.seats[seat.index()];
                let i = st
                    .ash
                    .iter()
                    .position(|&c| c == card)
                    .expect("in the ash heap");
                let (card, copy) = st.ash.take(i);
                if to_library {
                    st.library.put(card, copy);
                } else {
                    st.hand.put(card, copy);
                }
                self.interrupts[0] = Interrupt::AshurPicks {
                    seat,
                    left: left - 1,
                    to_library: true,
                };
            }
            (
                Interrupt::AnarchConvert {
                    convert,
                    chosen: None,
                    ..
                },
                Choice::Pass,
            ) => {
                self.interrupts.remove(0);
                self.stage_contests(convert);
            }
            (
                Interrupt::AnarchConvert {
                    seat,
                    convert,
                    forced,
                    chosen: None,
                },
                Choice::ChooseMinion(m),
            ) => {
                // Removed from the game, the cards on him with him (none
                // yet: he is entering play).
                self.remove_from_game(convert);
                self.make_anarch(m);
                self.interrupts[0] = Interrupt::AnarchConvert {
                    seat,
                    convert,
                    forced,
                    chosen: Some(m),
                };
            }
            (Interrupt::AnarchConvert { seat, convert, .. }, Choice::Pass) => {
                self.interrupts.remove(0);
                let anarch = Cause::Effect(Source::Minion(convert));
                self.caused(anarch, |e| e.state.gain_pool(seat, 1));
            }
            // From an empty crypt, nothing (LSJ 20060620).
            (Interrupt::AnarchConvert { seat, .. }, Choice::DrawCrypt) => {
                self.interrupts.remove(0);
                let st = &mut self.state.seats[seat.index()];
                if let Some((card, copy)) = st.crypt.take_top() {
                    st.uncontrolled.push(crate::state::UncontrolledSlot {
                        card,
                        copy: crate::copies::Untracked(copy),
                        counters: 0,
                        banished: None,
                    });
                }
            }
            (Interrupt::BecomesAnarch { .. }, Choice::ChooseMinion(m)) => {
                self.interrupts.remove(0);
                self.make_anarch(m);
            }
            (Interrupt::UncontrolledBlood { n, cause, .. }, Choice::Slot(i)) => {
                self.interrupts.remove(0);
                self.caused(cause, |e| e.state.add_uncontrolled_blood(s, i as usize, n));
            }
            (Interrupt::UncontrolledBlood { .. }, Choice::Pass) => {
                self.interrupts.remove(0);
            }
            (Interrupt::MayRecycleCanceled { seat, card, .. }, Choice::ResolvePrinted { .. }) => {
                self.interrupts.remove(0);
                let s = &mut self.state.seats[seat.index()];
                let i = s
                    .ash
                    .iter()
                    .rposition(|&c| c == card)
                    .expect("in the ash heap");
                let (_, copy) = s.ash.take(i);
                s.library.put(card, copy);
                self.shuffle_library(seat);
            }
            (
                Interrupt::MayRecycleCanceled { .. } | Interrupt::MayMillCopy { .. },
                Choice::Pass,
            ) => {
                self.interrupts.remove(0);
            }
            // A search finding no copy only shuffles (rules-digest D14).
            (Interrupt::MayMillCopy { seat, card, .. }, Choice::ResolvePrinted { .. }) => {
                self.interrupts.remove(0);
                let s = &mut self.state.seats[seat.index()];
                if let Some(i) = s.library.iter().rposition(|&c| c == card) {
                    let (_, copy) = s.library.take(i);
                    s.to_ash(card, copy);
                    if let Some(a) = self
                        .action
                        .as_mut()
                        .filter(|a| a.card.is_some_and(|p| p.seat == seat && p.card == card))
                    {
                        a.copy_back = Some(card);
                    }
                }
                self.shuffle_library(seat);
            }
            (
                Interrupt::NameSlotPair {
                    seat,
                    of,
                    from: None,
                },
                Choice::Slot(i),
            ) => {
                self.interrupts[0] = Interrupt::NameSlotPair {
                    seat,
                    of,
                    from: Some(i),
                };
            }
            (
                Interrupt::NameSlotPair {
                    seat,
                    of,
                    from: Some(f),
                },
                Choice::Slot(i),
            ) => {
                self.interrupts.remove(0);
                let named = |s: SeatId, k: u8| {
                    (k, self.state.seats[s.index()].uncontrolled[k as usize].card)
                };
                let pair = (named(of, f), named(seat, i));
                self.action.as_mut().expect("action").slot_pair = Some(pair);
            }
            (Interrupt::NameUncontrolled { seat, .. }, Choice::Slot(i)) => {
                self.interrupts.remove(0);
                let card = self.state.seats[seat.index()].uncontrolled[i as usize].card;
                self.action.as_mut().expect("action").uncontrolled_named = Some((i, card));
            }
            (Interrupt::BeastDisciplines { minion, .. }, Choice::Slot(i)) => {
                let d = crate::cards::GREAT_BEAST_DISCIPLINES[i as usize];
                let v = &mut self.state.minions[minion.index()];
                if let Some(slot) = v.beast_disciplines.iter_mut().find(|s| s.is_none()) {
                    *slot = Some(d);
                }
                if v.beast_disciplines.iter().all(|s| s.is_some()) {
                    self.interrupts.remove(0);
                }
            }
            (Interrupt::StoreOwnAsh { seat, card: on }, Choice::FindCard(card)) => {
                self.interrupts.remove(0);
                let ash = &mut self.state.seats[seat.index()].ash;
                let i = ash
                    .iter()
                    .rposition(|&c| c == card)
                    .expect("in the ash heap");
                let (_, copy) = ash.take(i);
                self.state.cards[on.index()].stored.put(card, copy);
                self.state.cards[on.index()].stored_owner = Some(seat);
            }
            (
                Interrupt::StoreOwnHand {
                    seat,
                    card: on,
                    left,
                    of,
                    replace,
                    earmarked,
                    optional,
                    payer,
                },
                Choice::FindCard(card),
            ) => {
                self.interrupts.remove(0);
                // Acting vampire pays blood; its Methuselah pays pool.
                if let Some(p) = payer {
                    let (pool, blood) = self.store_cost(seat, card);
                    self.state.burn_blood(p, blood);
                    self.state.seats[seat.index()].lose_pool(pool);
                }
                let s = &mut self.state.seats[seat.index()];
                let i = (0..s.hand.len())
                    .rev()
                    .find(|&i| {
                        s.hand[i] == card && (!earmarked || s.earmarked.contains(&s.hand.copy(i)))
                    })
                    .expect("in hand");
                let (_, copy) = s.hand.take(i);
                if earmarked {
                    let k = s
                        .earmarked
                        .iter()
                        .position(|&c| c == copy)
                        .expect("earmarked");
                    s.earmarked.swap_remove(k);
                }
                self.state.cards[on.index()].stored.put(card, copy);
                self.state.cards[on.index()].stored_owner = Some(seat);
                if replace {
                    let keep = self
                        .interrupts
                        .iter()
                        .take_while(|i| {
                            i.seat() == seat
                                && matches!(
                                    i,
                                    Interrupt::PreyReplacement { .. }
                                        | Interrupt::Replacement { .. }
                                        | Interrupt::ReplaceFromResearch { .. }
                                        | Interrupt::DrawUp { .. }
                                )
                        })
                        .count();
                    self.with_tail_detached(keep, |e| e.replace(seat, 1, None));
                }
                if earmarked && left <= 1 {
                    self.state.seats[seat.index()].earmarked.clear();
                }
                if left > 1 {
                    self.interrupts.insert(
                        0,
                        Interrupt::StoreOwnHand {
                            seat,
                            card: on,
                            left: left - 1,
                            of,
                            replace,
                            earmarked,
                            optional,
                            payer,
                        },
                    );
                }
            }
            (
                Interrupt::StoreOwnHand {
                    seat, earmarked, ..
                },
                Choice::Pass,
            ) => {
                self.interrupts.remove(0);
                if earmarked {
                    self.state.seats[seat.index()].earmarked.clear();
                }
            }
            (
                Interrupt::StoreUpTo {
                    seat,
                    card: on,
                    left,
                    from_ash,
                },
                Choice::FindCard(card),
            ) => {
                self.interrupts.remove(0);
                let s = &mut self.state.seats[seat.index()];
                let pile = if from_ash { &mut s.ash } else { &mut s.hand };
                let i = pile.iter().rposition(|&c| c == card).expect("in the pile");
                let (_, copy) = pile.take(i);
                self.state.cards[on.index()].stored.put(card, copy);
                self.state.cards[on.index()].stored_owner = Some(seat);
                if !from_ash {
                    self.replace(seat, 1, None);
                }
                if left > 1 {
                    self.interrupts.insert(
                        0,
                        Interrupt::StoreUpTo {
                            seat,
                            card: on,
                            left: left - 1,
                            from_ash,
                        },
                    );
                }
            }
            (
                Interrupt::StoreUpTo {
                    seat,
                    card,
                    left,
                    from_ash,
                },
                Choice::Pass,
            ) => {
                self.interrupts.remove(0);
                if !from_ash {
                    self.interrupts.insert(
                        0,
                        Interrupt::StoreUpTo {
                            seat,
                            card,
                            left,
                            from_ash: true,
                        },
                    );
                }
            }
            (Interrupt::StoredToLibraryTop { seat, card: on }, Choice::FindCard(card)) => {
                self.interrupts.remove(0);
                let stored = &mut self.state.cards[on.index()].stored;
                let i = stored
                    .iter()
                    .rposition(|&c| c == card)
                    .expect("on the location");
                let (_, copy) = stored.take(i);
                self.state.seats[seat.index()].library.put(card, copy);
            }
            (Interrupt::StoreFromAshOf { card: on, from, .. }, Choice::FindCard(card)) => {
                self.interrupts.remove(0);
                self.store_from_ash(on, from, card);
            }
            (Interrupt::StorePreyAsh { seat, card: on }, Choice::FindCard(card)) => {
                self.interrupts.remove(0);
                let prey = self.state.prey(seat);
                let ash = &mut self.state.seats[prey.index()].ash;
                let i = ash
                    .iter()
                    .rposition(|&c| c == card)
                    .expect("in the prey's ash heap");
                let (_, copy) = ash.take(i);
                self.state.cards[on.index()].stored.put(card, copy);
                self.state.cards[on.index()].stored_owner = Some(prey);
                self.state.taken_across += 1;
            }
            (Interrupt::NameClan { .. }, Choice::ChooseClan(clan)) => {
                self.interrupts.remove(0);
                self.action.as_mut().expect("action").clan_named = Some(clan);
            }
            (Interrupt::NameOwnAshCard { upto: true, .. }, Choice::FindCard(card)) => {
                self.interrupts.remove(0);
                self.action.as_mut().expect("action").ash_names.push(card);
            }
            (Interrupt::NameOwnAshCard { upto: true, .. }, Choice::Pass) => {
                self.interrupts
                    .retain(|i| !matches!(i, Interrupt::NameOwnAshCard { upto: true, .. }));
            }
            (Interrupt::NameOwnAshCard { seat, .. }, Choice::FindCard(card)) => {
                self.interrupts.remove(0);
                let a = self.action.as_mut().expect("action");
                a.ash_named = Some(card);
                if std::mem::take(&mut a.ash_to_hand_on_name) {
                    self.ash_named_to_hand(seat, Some(card));
                }
            }
            (Interrupt::FoundVersion { ctx, then, .. }, Choice::Version { mode, .. }) => {
                self.interrupts.remove(0);
                use crate::plays::CostThen;
                // An action's flow, as the choice finding the card left it.
                let resume = matches!(then, CostThen::EquipFound | CostThen::EquipFree)
                    .then(|| std::mem::replace(&mut self.flow, crate::game::Flow::GameOver));
                self.found_versioned(cards::PlayCtx { mode, ..ctx }, then, resume);
            }
            (
                Interrupt::NameAshRetainer {
                    seat,
                    minion,
                    of,
                    extra,
                },
                Choice::FindCard(card),
            ) => {
                self.interrupts.remove(0);
                self.action.as_mut().expect("action").ash_named = Some(card);
                let versions = self
                    .ash_retainers(seat, minion, of, extra)
                    .into_iter()
                    .find_map(|(c, v)| (c == card).then_some(v))
                    .expect("an option of ash_retainers");
                let ctx = cards::PlayCtx::new(seat, card, 0, Some(minion), cards::Target::None, 0);
                self.found_version(ctx, versions, crate::plays::CostThen::AshNamed, None);
            }
            (Interrupt::NameOwnAshCard { .. }, Choice::Pass) => {
                self.interrupts.remove(0);
                self.action.as_mut().expect("action").ash_to_hand_on_name = false;
            }
            (Interrupt::NameAshVampire { .. }, Choice::AshVampire(card)) => {
                self.interrupts.remove(0);
                self.action.as_mut().expect("action").ash_vampire_named = Some(card);
            }
            (Interrupt::MayTakeTitle { .. }, Choice::Pass) => {
                self.interrupts.remove(0);
            }
            // Contested with its holder (rules-qa 3.1, superseded 2026-11-11).
            (Interrupt::MayTakeTitle { card, title, .. }, Choice::ResolveRider { .. }) => {
                self.interrupts.remove(0);
                let host = self.state.cards[card.index()].host.expect("a host");
                self.burn_card_in_play(card);
                self.gain_title(host, title, None);
            }
            (Interrupt::MastersFromHand { .. }, Choice::Pass) => {
                self.interrupts.remove(0);
            }
            // Played by effect, not normal fashion: no cost/reqs
            // (spec §1.8.2).
            (
                Interrupt::MastersFromHand { seat, minion, left },
                Choice::TakeFrom {
                    zone: Zone::Hand,
                    card,
                },
            ) => {
                self.interrupts[0] = Interrupt::MastersFromHand {
                    seat,
                    minion,
                    left: left - 1,
                };
                let copy = self.take_from_zone(seat, Zone::Hand, card);
                self.put_on_minion(seat, card, copy, minion);
                self.replace(seat, 1, None);
                self.others_master_draws_for(seat, card);
            }
            (Interrupt::LookedToHand { seat, .. }, Choice::Pass) => {
                self.interrupts.remove(0);
                self.shuffle_library(seat);
            }
            (Interrupt::LookedToHand { seat, n, left }, Choice::FindCard(card)) => {
                let lib = &mut self.state.seats[seat.index()].library;
                let len = lib.len();
                let k = (len.saturating_sub(n as usize)..len)
                    .rev()
                    .find(|&k| lib.to_cards()[k] == card)
                    .expect("one of the cards looked at");
                let (c, copy) = lib.take(k);
                self.state.seats[seat.index()].hand.put(c, copy);
                self.interrupts[0] = Interrupt::LookedToHand {
                    seat,
                    n: n - 1,
                    left: left - 1,
                };
            }
            (
                Interrupt::NameAshPair { .. } | Interrupt::NameTargetAshCard { .. },
                Choice::FindCard(card),
            ) => {
                self.interrupts.remove(0);
                self.action.as_mut().expect("action").ash_named = Some(card);
            }
            (
                Interrupt::MayCancelHuntingGround {
                    card,
                    ability,
                    user_seat,
                    user,
                    ..
                },
                Choice::ResolveRider { .. },
            ) => {
                self.interrupts.remove(0);
                self.spend_canceled_ability(card, ability, user_seat, user);
            }
            (
                Interrupt::MayCancelHuntingGround {
                    card,
                    ability,
                    target,
                    x,
                    user_seat,
                    user,
                    ..
                },
                Choice::Pass,
            ) => {
                self.interrupts.remove(0);
                self.resolve_cleared_ability(card, ability, target, x, user_seat, user);
            }
            (Interrupt::AllyFromAsh { named, .. }, Choice::FindCard(card)) => {
                self.interrupts.remove(0);
                if named {
                    self.action.as_mut().expect("action").ash_named = Some(card);
                } else {
                    self.raise_ash_ally(s, card, false);
                }
            }
            (Interrupt::MoveCardToTitled { card, .. }, Choice::ChooseMinion(m)) => {
                self.interrupts.remove(0);
                self.state.set_host(card, m);
            }
            (Interrupt::MoveOffBurnedBearer { card, .. }, Choice::ChooseMinion(m)) => {
                self.interrupts.remove(0);
                self.state.set_host(card, m);
            }
            (
                Interrupt::SearchEquipFor {
                    seat,
                    minion,
                    linked,
                },
                Choice::FindCard(card),
            ) => {
                self.interrupts.remove(0);
                let library = &mut self.state.seats[seat.index()].library;
                let k = library
                    .iter()
                    .rposition(|&c| c == card)
                    .expect("found card in the library");
                let (_, copy) = library.take(k);
                self.shuffle_library(seat);
                let (pool, blood) = match linked {
                    Some(_) => (0, 0),
                    None => self.alastor_cost(seat, minion, card),
                };
                self.state.burn_blood(minion, blood);
                // Put on, not equipped: its layers, inferior, nothing it
                // does as it is equipped (no cards stored, no minion
                // chosen: LSJ 20090506), no lock (LSJ 20090415).
                let entering =
                    crate::state::CardInPlay::entering(card, copy, seat, Some(minion), 0);
                if let Some(id) = self.place_now(entering, crate::plays::ModeLayers::Push, false) {
                    if let Some((by, _)) = linked {
                        self.state.cards[by.index()].chosen_card =
                            crate::state::SparseOption(Some(id));
                    }
                    // Store search holding nothing is burned.
                    if cards::searches_store(card) && self.state.cards[id.index()].stored.is_empty()
                    {
                        self.burn_card_in_play(id);
                    } else {
                        self.enter_library_contest(id);
                    }
                }
                // The last pool paid ousts (costs payable even so).
                let mut loss = vec![0i32; self.state.seats.len()];
                loss[seat.index()] = pool as i32;
                self.burn_pool_batch(&loss);
            }
            (Interrupt::SearchEquipFor { seat, .. }, Choice::Pass) => {
                self.interrupts.remove(0);
                self.shuffle_library(seat);
            }
            (Interrupt::GuessNumber { seat, of, last, .. }, Choice::SetX(n)) => {
                self.interrupts.remove(0);
                self.guesses.push((of, n));
                if last {
                    self.reveal_guesses(seat);
                }
            }
            (
                Interrupt::SecretNumber {
                    seat, last, game, ..
                },
                Choice::SetX(n),
            ) => {
                self.interrupts.remove(0);
                self.secret_numbers.push((seat, n));
                match game {
                    _ if !last => {}
                    SecretGame::Numbers => self.reveal_numbers(),
                    SecretGame::RockPaperScissors {
                        player,
                        other,
                        stakes,
                    } => self.reveal_rock_paper_scissors(player, other, stakes),
                }
            }
            (Interrupt::MoveOffBurnedBearer { card, .. }, Choice::Pass) => {
                self.interrupts.remove(0);
                self.burn_card_in_play(card);
            }
            (Interrupt::MoveForBlood { payer, n, .. }, Choice::ChooseMinion(m)) => {
                self.interrupts.remove(0);
                self.state.lose_blood(payer, n);
                self.leave_torpor(m);
            }
            (Interrupt::RemoveUncontrolled { .. }, Choice::Slot(i)) => {
                self.interrupts.remove(0);
                self.remove_uncontrolled(s, i as usize);
            }
            (Interrupt::PursuitDiscard { seat, left }, Choice::Discard(i)) => {
                let st = &mut self.state.seats[seat.index()];
                let (card, copy) = st.hand.take(i as usize);
                st.to_ash(card, copy);
                self.interrupts[0] = Interrupt::PursuitDiscard {
                    seat,
                    left: left - 1,
                };
            }
            (Interrupt::MayDrawExtra { seat, source, .. }, Choice::DrawLibrary) => {
                self.interrupts.remove(0);
                let n = match source {
                    DrawSource::Card { n, .. } => n,
                    _ => 1,
                };
                self.with_tail_detached(0, |e| {
                    for _ in 0..n {
                        e.draw_top(seat);
                    }
                });
            }
            (Interrupt::MayDrawExtra { .. }, Choice::Pass) => {
                self.interrupts.remove(0);
            }
            (
                Interrupt::RetakeFromAsh {
                    seat,
                    card,
                    copy,
                    rest,
                    draws,
                    jet,
                    except,
                    at,
                },
                choice,
            ) => {
                self.interrupts.remove(0);
                let mut draws = draws;
                match self.state.ash_index(seat, card, copy) {
                    Some(k) if choice == Choice::FindCard(card) => {
                        let s = &mut self.state.seats[seat.index()];
                        let (card, copy) = s.ash.take(k);
                        s.hand.put(card, copy);
                        self.show_referendum_choice(seat);
                    }
                    _ => draws += 1,
                }
                match self.next_retake(seat, at) {
                    Some((next, copy)) => self.interrupts.insert(
                        0,
                        Interrupt::RetakeFromAsh {
                            seat,
                            card: next,
                            copy,
                            rest: rest - 1,
                            draws,
                            jet,
                            except,
                            at,
                        },
                    ),
                    None => {
                        let count = (rest + draws) as usize;
                        self.with_tail_detached(0, |e| {
                            let taken = e.replacements_taken(seat, except, count);
                            let research = {
                                let st_seat = &mut e.state.seats[seat.index()];
                                let k = st_seat
                                    .research_holds
                                    .0
                                    .iter()
                                    .filter(|&&r| r == at)
                                    .count();
                                st_seat.research_holds.0.retain(|&r| r != at);
                                if st_seat.research.is_empty() {
                                    0
                                } else {
                                    k.min(count)
                                }
                            };
                            for _ in 0..research {
                                e.interrupts
                                    .push(Interrupt::ReplaceFromResearch { seat, except });
                            }
                            e.replace(seat, count - research, except);
                            let due = e.state.seats[seat.index()]
                                .take_held_draws(at, jet.min(rest + draws) as usize);
                            e.offer_held_draws(seat, due, count - taken);
                        });
                    }
                }
            }
            (Interrupt::ReplaceFromAsh { seat, .. }, Choice::DrawLibrary) => {
                self.interrupts.remove(0);
                self.with_tail_detached(0, |e| e.replace(seat, 1, None));
            }
            (Interrupt::ReplaceFromAsh { seat, except }, Choice::FindCard(c)) => {
                self.interrupts.remove(0);
                let s = &mut self.state.seats[seat.index()];
                let k = s
                    .ash
                    .pairs()
                    .enumerate()
                    .filter(|&(_, p)| p.0 == c && p != except)
                    .map(|(k, _)| k)
                    .last()
                    .expect("in the ash heap");
                let (card, copy) = s.ash.take(k);
                s.hand.put(card, copy);
            }
            (Interrupt::ReplaceFromResearch { seat, except }, choice) => {
                self.interrupts.remove(0);
                let s = &mut self.state.seats[seat.index()];
                match choice {
                    Choice::FindCard(c) => {
                        let k = s
                            .research
                            .iter()
                            .position(|&r| r == c)
                            .expect("in research");
                        let (card, copy) = s.research.take(k);
                        s.hand.put(card, copy);
                        self.show_referendum_choice(seat);
                    }
                    _ => self.with_tail_detached(0, |e| e.replace(seat, 1, except)),
                }
            }
            (Interrupt::BurnLocationsForPool { seat, burned }, Choice::Pass) => {
                self.interrupts.remove(0);
                self.state.gain_pool(seat, burned as i32);
            }
            (Interrupt::BurnLocationsForPool { .. }, Choice::ChooseCard(c)) => {
                if let Some(Interrupt::BurnLocationsForPool { burned, .. }) =
                    self.interrupts.first_mut()
                {
                    *burned += 1;
                }
                self.burn_card_in_play(CardId(c));
            }
            (Interrupt::PlacedClan { card, .. }, Choice::ChooseClan(k)) => {
                self.interrupts.remove(0);
                self.state.cards[card.index()].chosen_clan = crate::state::SparseOption(Some(k));
            }
            (Interrupt::PlacedDiscipline { card, .. }, Choice::ChooseDiscipline(d)) => {
                self.interrupts.remove(0);
                self.state.cards[card.index()].discipline = Some(d);
            }
            (Interrupt::PurgePick { host, .. }, Choice::ChooseMinion(m)) => {
                self.interrupts.remove(0);
                self.purge_picks.push(m);
                self.finish_purge_if_done(host);
            }
            (Interrupt::MoveBloodUpTo { from, to, .. }, Choice::SetX(n)) => {
                self.interrupts.remove(0);
                let n = n.min(self.state.minions[from.index()].blood);
                self.state.lose_blood(from, n);
                let b = self.state.minions[to.index()].blood + n;
                self.state.set_blood(to, b);
            }
            (
                Interrupt::BloodToCardUpTo {
                    from,
                    card,
                    burn_at,
                    ..
                },
                Choice::SetX(n),
            ) => {
                self.interrupts.remove(0);
                let k = n.min(self.state.minions[from.index()].blood);
                self.state.lose_blood(from, k);
                self.state.cards[card.index()].counters += k;
                if burn_at.is_some_and(|b| self.state.cards[card.index()].counters >= b) {
                    self.burn_card_in_play(card);
                }
            }
            (Interrupt::BurnBloodUpTo { from, .. }, Choice::SetX(n)) => {
                self.interrupts.remove(0);
                let n = n.min(self.state.minions[from.index()].blood);
                self.state.lose_blood(from, n);
            }
            (Interrupt::StealUpTo { from, to, .. }, Choice::SetX(n)) => {
                self.interrupts.remove(0);
                let n = n.min(self.state.minions[from.index()].blood);
                self.state.lose_blood(from, n);
                self.state.gain_blood(to, n);
                self.state.note_taken(to, from, n);
            }
            (Interrupt::RetainerDamageOrder { minion, n, .. }, c) => {
                self.interrupts.remove(0);
                let present = |e: &Self| e.state.minions[minion.index()].present();
                if c == Choice::ChooseMinion(minion) {
                    self.damage_out_of_combat(minion, n, false);
                    self.damage_retainers_on(&[minion], n);
                } else {
                    self.damage_retainers_on(&[minion], n);
                    if present(self) {
                        self.damage_out_of_combat(minion, n, false);
                    }
                }
            }
            (
                Interrupt::MayCancelCombat {
                    minion,
                    blood,
                    unlock,
                    burn,
                    ..
                },
                c,
            ) => {
                self.interrupts.remove(0);
                if c == Choice::CancelCombat {
                    if let Some(id) = burn {
                        self.burn_card_in_play(id);
                    }
                    self.state.lose_blood(minion, blood);
                    if unlock {
                        self.state.minions[minion.index()].locked = false;
                    }
                    if let Some(a) = self.action.as_mut() {
                        if a.blocked_by.contains(&minion) {
                            a.continued = true;
                        }
                    }
                    self.end_combat_now();
                }
            }
            (Interrupt::PowerSearch { minion, .. }, c) => {
                self.interrupts.remove(0);
                if let Choice::TakeFrom { zone, card } = c {
                    let copy = self.take_from_zone(s, zone, card);
                    let play = crate::cards::PlayCtx {
                        copy: crate::copies::Untracked(copy),
                        ..crate::cards::PlayCtx::new(
                            s,
                            card,
                            0,
                            Some(minion),
                            crate::cards::Target::Minion(minion),
                            0,
                        )
                    };
                    if zone == Zone::Hand {
                        self.equip_from_hand(s, minion, play);
                        self.replace(s, 1, None);
                    } else {
                        self.put_equipment(s, minion, play);
                    }
                }
                self.shuffle_library(s);
            }
            (Interrupt::NameConviction { .. }, Choice::BurnInPlay { card }) => {
                self.interrupts.remove(0);
                if let Some(a) = self.action.as_mut() {
                    a.conviction = Some(CardId(card));
                }
            }
            (Interrupt::AvengeImbued { acting, .. }, c) => {
                self.interrupts.remove(0);
                if let Choice::BurnInPlay { card } = c {
                    self.burn_card_in_play(CardId(card));
                    if self.state.minions[acting.index()].present() {
                        self.damage_out_of_combat(acting, 1, false);
                    }
                }
            }
            (Interrupt::XConvictions { .. }, Choice::Pass) => {
                self.interrupts.remove(0);
            }
            (Interrupt::XConvictions { card: x, .. }, Choice::BurnInPlay { card }) => {
                self.burn_card_in_play(CardId(card));
                let c = &mut self.state.cards[x.index()];
                c.fixed_x = c.fixed_x.saturating_add(1);
            }
            (Interrupt::BurnConvictions { .. }, Choice::BurnInPlay { card }) => {
                self.burn_card_in_play(CardId(card));
                if let Interrupt::BurnConvictions { n, .. } = &mut self.interrupts[0] {
                    *n -= 1;
                }
            }
            (Interrupt::GainConviction { minion, .. }, c) => {
                self.interrupts.remove(0);
                if let Choice::TakeFrom { zone, card } = c {
                    let copy = self.take_from_zone(s, zone, card);
                    self.gain_conviction(minion, card, copy, s);
                    if zone == Zone::Hand {
                        self.replace(s, 1, None);
                    }
                    if zone == Zone::Library {
                        self.shuffle_library(s);
                    }
                }
            }
            (
                Interrupt::AllySearch {
                    minion, recruit, ..
                },
                c,
            ) => {
                self.interrupts.remove(0);
                if let Choice::TakeFrom { zone, card } = c {
                    let versions = self.recruit_versions(s, minion, card).filter(|_| recruit);
                    let copy = self.take_from_zone(s, zone, card);
                    let ctx = crate::cards::PlayCtx {
                        copy: crate::copies::Untracked(copy),
                        ..crate::cards::PlayCtx::new(
                            s,
                            card,
                            0,
                            Some(minion),
                            crate::cards::Target::None,
                            0,
                        )
                    };
                    let then = crate::plays::CostThen::AllyFound {
                        recruit: versions.is_some(),
                        from_hand: zone == Zone::Hand,
                    };
                    self.found_version(ctx, versions.unwrap_or(1), then, None);
                } else {
                    self.shuffle_library(s);
                }
            }
            (
                Interrupt::RetainerSearch {
                    minion,
                    filter,
                    extra_life,
                    off,
                    hand,
                    ..
                },
                c,
            ) => {
                self.interrupts.remove(0);
                if let Choice::TakeFrom { zone, card } = c {
                    let Some(&(_, _, versions)) = self
                        .searched_retainers(s, minion, filter, off, hand)
                        .iter()
                        .find(|&&(z, k, _)| z == zone && k == card)
                    else {
                        unreachable!("a retainer offered")
                    };
                    let copy = self.take_from_zone(s, zone, card);
                    if zone == Zone::Hand {
                        self.replace(s, 1, None);
                    }
                    let ctx = crate::cards::PlayCtx {
                        copy: crate::copies::Untracked(copy),
                        ..crate::cards::PlayCtx::new(
                            s,
                            card,
                            0,
                            Some(minion),
                            crate::cards::Target::None,
                            0,
                        )
                    };
                    let then = crate::plays::CostThen::RetainerFound { extra_life, off };
                    self.found_version(ctx, versions, then, None);
                } else {
                    self.shuffle_library(s);
                }
            }
            (Interrupt::ShortfallPicks { seat, from, mut to }, Choice::ChooseMinion(m)) => {
                if let Some(slot) = to.iter_mut().find(|t| **t == Some(m)) {
                    *slot = None;
                }
                self.state.burn_blood(from, 1);
                self.state.gain_blood(m, 1);
                self.interrupts[0] = Interrupt::ShortfallPicks { seat, from, to };
            }
            (Interrupt::MoveCardToOldest { card, .. }, Choice::ChooseMinion(m)) => {
                self.interrupts.remove(0);
                self.move_title_card(card, m);
            }
            (
                Interrupt::PutInPlaySearch {
                    minion, vampire, ..
                },
                c,
            ) => {
                self.interrupts.remove(0);
                match c {
                    Choice::TakeFrom { zone, card } => {
                        let seat = &mut self.state.seats[s.index()];
                        let from = match zone {
                            Zone::Library => &mut seat.library,
                            Zone::AshHeap => &mut seat.ash,
                            Zone::Hand => unreachable!("Summon History searches no hand"),
                        };
                        let k = from.iter().rposition(|&x| x == card).expect("found card");
                        let (_, copy) = from.take(k);
                        self.shuffle_searched(s, false);
                        let lib = &crate::library::LIBRARY[card as usize];
                        // Put in play: played, though not recruited, employed
                        // or equipped: inferior, able to act this turn (LSJ
                        // 20100204).
                        if lib.types.contains(&crate::library::CardType::Ally) {
                            self.put_ally_in_play(s, card, copy);
                        } else if lib.types.contains(&crate::library::CardType::Retainer) {
                            let play = crate::cards::PlayCtx {
                                copy: crate::copies::Untracked(copy),
                                ..crate::cards::PlayCtx::new(
                                    s,
                                    card,
                                    0,
                                    Some(minion),
                                    crate::cards::Target::Minion(minion),
                                    0,
                                )
                            };
                            self.put_retainer(s, minion, play, true);
                        } else {
                            self.note_once_played(card);
                            let entering = CardInPlay::entering(card, copy, s, Some(minion), 0);
                            if let Some(id) =
                                self.place_now(entering, crate::plays::ModeLayers::Push, false)
                            {
                                self.enter_library_contest(id);
                            }
                            self.others_master_draws_for(s, card);
                        }
                    }
                    // Prefer the crypt's copy if present.
                    Choice::AshVampire(card) => {
                        let seat = &mut self.state.seats[s.index()];
                        let (pile, k) = match seat.crypt.iter().position(|&c| c == card) {
                            Some(k) => (&mut seat.crypt, k),
                            None => {
                                let k = seat
                                    .ash_crypt
                                    .iter()
                                    .position(|&c| c == card)
                                    .expect("in the ash heap");
                                (&mut seat.ash_crypt, k)
                            }
                        };
                        let (_, copy) = pile.take(k);
                        self.shuffle_searched(s, true);
                        let forced = self.state.controls_copy(s, card);
                        let m = self.add_minion(s, card, 0, false);
                        self.state.minions[m.index()].copy = crate::copies::Untracked(copy);
                        self.vampire_entered(s, m, card, forced);
                    }
                    _ => self.shuffle_searched(s, vampire),
                }
            }
            (
                Interrupt::DisciplineSearch {
                    seat,
                    minion,
                    named,
                    left,
                    entering,
                    hand_or_burn,
                    no_hand,
                    library_only,
                    by_card,
                },
                c,
            ) => {
                self.interrupts.remove(0);
                if hand_or_burn {
                    match c {
                        Choice::TakeFrom { zone, card } => {
                            let copy = self.take_from_zone(s, zone, card);
                            self.put_on_minion(s, card, copy, minion);
                            self.replace(s, 1, None);
                            if by_card {
                                self.others_master_draws_for(s, card);
                            }
                        }
                        _ => {
                            if self.state.minions[minion.index()].present() {
                                self.burn_minion(minion);
                            }
                        }
                    }
                    return;
                }
                if let Choice::TakeFrom { zone, card } = c {
                    let copy = self.take_from_zone(s, zone, card);
                    self.put_on_minion(s, card, copy, minion);
                    if left > 1 {
                        self.interrupts.insert(
                            0,
                            Interrupt::DisciplineSearch {
                                seat,
                                minion,
                                named,
                                left: left - 1,
                                entering,
                                hand_or_burn,
                                no_hand,
                                library_only,
                                by_card,
                            },
                        );
                    }
                    // Out of hand: replaced at once (advanced rules 6.8).
                    if zone == Zone::Hand {
                        self.replace(s, 1, None);
                    }
                    if by_card {
                        self.others_master_draws_for(s, card);
                    }
                    if left > 1 {
                        return;
                    }
                }
                self.shuffle_library(s);
                if entering && self.state.minions[minion.index()].present() {
                    self.stage_contests(minion);
                }
            }
            (Interrupt::Replacement { .. }, Choice::ResolveRider { card }) => {
                self.interrupts.remove(0);
                self.apply_replacement_rider(CardId(card));
                self.drop_replacement_draws(s);
            }
            (Interrupt::Replacement { .. }, Choice::DrawStored { card, stored }) => {
                self.interrupts.remove(0);
                self.take_stored(s, card, stored);
                self.show_referendum_choice(s);
            }
            (Interrupt::DrawUp { .. }, Choice::DrawLibrary) => {
                self.draw_top_ahead(s);
                self.show_referendum_choice(s);
            }
            (Interrupt::DrawUp { .. }, Choice::DrawStored { card, stored }) => {
                self.take_stored(s, card, stored);
                self.show_referendum_choice(s);
            }
            (Interrupt::DrawRise { left, may_top, .. }, c) => {
                match c {
                    Choice::DrawLibrary => self.draw_top_ahead(s),
                    Choice::DrawStored { card, stored } => self.take_stored(s, card, stored),
                    other => unreachable!("illegal draw choice {other:?}"),
                }
                self.interrupts[0] = Interrupt::DrawRise {
                    seat: s,
                    left: left - 1,
                    may_top,
                };
            }
            (Interrupt::Draws { left, drawn, .. }, c) => {
                match c {
                    Choice::DrawLibrary => self.draw_top_ahead(s),
                    Choice::DrawStored { card, stored } => self.take_stored(s, card, stored),
                    other => unreachable!("illegal draw choice {other:?}"),
                }
                self.interrupts[0] = Interrupt::Draws {
                    seat: s,
                    left: left - 1,
                    drawn: drawn + 1,
                };
            }
            (Interrupt::Bottom { left, top, .. }, Choice::Bottom(i)) => {
                let seat = &mut self.state.seats[s.index()];
                let (card, copy) = seat.hand.take(i as usize);
                // Under the cards moved before it: the last one chosen is
                // the bottom card; on top, the top card.
                if top {
                    seat.library.put(card, copy);
                } else {
                    seat.library.put_at(0, card, copy);
                }
                self.interrupts[0] = Interrupt::Bottom {
                    seat: s,
                    left: left - 1,
                    top,
                };
            }
            (
                Interrupt::StoreSearch {
                    card,
                    left,
                    filter,
                    from,
                    ..
                },
                Choice::FindCard(found),
            ) => {
                let library = &mut self.state.seats[s.index()].library;
                let k = library
                    .iter()
                    .rposition(|&c| c == found)
                    .expect("found card in the library");
                let (_, copy) = library.take(k);
                self.state.cards[card.index()].stored.put(found, copy);
                self.state.cards[card.index()].stored_owner = Some(s);
                self.interrupts[0] = Interrupt::StoreSearch {
                    seat: s,
                    card,
                    left: left - 1,
                    filter,
                    from,
                };
            }
            (
                Interrupt::StoreSearch {
                    card,
                    left,
                    filter,
                    from,
                    ..
                },
                Choice::TakeFrom { zone, card: found },
            ) if matches!(
                zone,
                crate::decision::Zone::AshHeap | crate::decision::Zone::Hand
            ) =>
            {
                let hand = zone == crate::decision::Zone::Hand;
                let seat = &mut self.state.seats[s.index()];
                let pile = if hand { &mut seat.hand } else { &mut seat.ash };
                let k = pile
                    .iter()
                    .rposition(|&c| c == found)
                    .expect("found card in its zone");
                let (_, copy) = pile.take(k);
                self.state.cards[card.index()].stored.put(found, copy);
                self.state.cards[card.index()].stored_owner = Some(s);
                if hand {
                    self.replace(s, 1, None);
                }
                self.interrupts[0] = Interrupt::StoreSearch {
                    seat: s,
                    card,
                    left: left - 1,
                    filter,
                    from,
                };
            }
            (
                Interrupt::StoreSearch {
                    card, filter, from, ..
                },
                Choice::Pass,
            ) => {
                self.interrupts[0] = Interrupt::StoreSearch {
                    seat: s,
                    card,
                    left: 0,
                    filter,
                    from,
                };
            }
            (Interrupt::EntryRemoveForLife { .. }, Choice::Pass) => {
                self.interrupts.remove(0);
            }
            (Interrupt::EntryRemoveForLife { seat, ally }, c) => {
                self.interrupts.remove(0);
                let s = &mut self.state.seats[seat.index()];
                match c {
                    Choice::TakeFrom { zone, card } => {
                        let pile = match zone {
                            crate::decision::Zone::Hand => &mut s.hand,
                            _ => &mut s.ash,
                        };
                        let k = pile.iter().position(|&x| x == card).expect("the card");
                        let (_, copy) = pile.take(k);
                        s.removed.put(card, copy);
                    }
                    Choice::AshVampire(card) => {
                        let k = s
                            .ash_crypt
                            .iter()
                            .position(|&x| x == card)
                            .expect("in the ash heap");
                        let (_, copy) = s.ash_crypt.take(k);
                        s.removed_crypt.put(card, copy);
                    }
                    other => unreachable!("illegal removal {other:?}"),
                }
                self.state.gain_blood(ally, 1);
                self.interrupts
                    .insert(0, Interrupt::EntryRemoveForLife { seat, ally });
            }
            (
                Interrupt::EntryRemoveOrBurn {
                    seat: who,
                    ally,
                    left,
                    taken,
                    any,
                },
                c,
            ) => {
                self.interrupts.remove(0);
                if left > 1 && c != Choice::Pass {
                    self.interrupts.insert(
                        0,
                        Interrupt::EntryRemoveOrBurn {
                            seat: who,
                            ally,
                            left: left - 1,
                            taken: taken + 1,
                            any,
                        },
                    );
                }
                let seat = &mut self.state.seats[s.index()];
                match c {
                    Choice::FindCard(card) => {
                        let k = seat
                            .ash
                            .iter()
                            .position(|&x| x == card)
                            .expect("in the ash heap");
                        let (_, copy) = seat.ash.take(k);
                        seat.removed.put(card, copy);
                    }
                    Choice::AshVampire(card) => {
                        let k = seat
                            .ash_crypt
                            .iter()
                            .position(|&x| x == card)
                            .expect("in the ash heap");
                        let (_, copy) = seat.ash_crypt.take(k);
                        seat.removed_crypt.put(card, copy);
                    }
                    Choice::Pass => self.burn_minion(ally),
                    other => unreachable!("illegal entry choice {other:?}"),
                }
            }
            (Interrupt::BlockToll { minion, n, .. }, Choice::PayBlockToll) => {
                self.interrupts.remove(0);
                self.state.burn_blood(minion, n);
            }
            (Interrupt::CancelAttempt { .. }, Choice::ChooseMinion(_)) => {
                self.interrupts.remove(0);
                self.resign_attempt();
            }
            (Interrupt::BlockToll { .. }, Choice::Pass) => {
                self.interrupts.remove(0);
                self.resign_attempt();
            }
            (Interrupt::MarginPool { .. }, Choice::AllocateTo { n, .. }) => {
                self.interrupts.remove(0);
                self.margin_to_pool(front, n);
            }
            (
                Interrupt::MarginBlood {
                    seat, left, clan, ..
                },
                Choice::ChooseMinion(m),
            ) => {
                self.state.gain_blood(m, 1);
                self.interrupts[0] = Interrupt::MarginBlood {
                    seat,
                    left: left - 1,
                    next: m.0 + 1,
                    clan,
                };
            }
            (
                Interrupt::MarginBlood {
                    seat, left, clan, ..
                },
                Choice::Pass,
            ) => {
                let skipped = self.margin_recipients(front)[0];
                self.interrupts[0] = Interrupt::MarginBlood {
                    seat,
                    left,
                    next: skipped.0 + 1,
                    clan,
                };
            }
            (
                Interrupt::DiscardFromHandOf {
                    seat,
                    of: None,
                    up_to,
                },
                Choice::ChooseSeat(of),
            ) => {
                self.interrupts[0] = Interrupt::DiscardFromHandOf {
                    seat,
                    of: Some(of),
                    up_to,
                };
            }
            (
                Interrupt::DiscardFromHandOf {
                    of: Some(of),
                    up_to: Some((_, done, _)),
                    ..
                },
                Choice::Pass,
            ) => {
                self.interrupts.remove(0);
                if done > 0 {
                    self.replace(of, done as usize, None);
                }
            }
            (
                Interrupt::DiscardFromHandOf {
                    seat,
                    of: Some(of),
                    up_to,
                },
                Choice::FindCard(card),
            ) => {
                let st = &mut self.state.seats[of.index()];
                let i = st.hand.iter().position(|&c| c == card).expect("in hand");
                let (_, copy) = st.hand.take(i);
                st.to_ash(card, copy);
                match up_to {
                    Some((left, done, kind)) => {
                        self.interrupts[0] = Interrupt::DiscardFromHandOf {
                            seat,
                            of: Some(of),
                            up_to: Some((left - 1, done + 1, kind)),
                        };
                    }
                    None => {
                        self.interrupts.remove(0);
                        self.replace(of, 1, None);
                    }
                }
            }
            (Interrupt::AvoidDamage { minion, damage, .. }, Choice::Pass) => {
                self.interrupts.remove(0);
                self.damage_out_of_combat(minion, damage, true);
            }
            (
                Interrupt::MayTakeAggravatedAsNormal {
                    minion, n, cause, ..
                },
                c,
            ) => {
                self.interrupts.remove(0);
                let normal = match (c, self.aggravated_as_normal_out_of_combat(minion)) {
                    (Choice::ResolvePrinted { .. }, Some((k, blood))) => {
                        self.state.lose_blood(minion, blood);
                        k
                    }
                    _ => 0,
                };
                let deal = |e: &mut Self| e.damage_out_of_combat_split(minion, n, normal);
                match cause {
                    Some(cause) => self.caused(cause, deal),
                    None => deal(self),
                }
            }
            (
                Interrupt::MayPreventOutOfCombat {
                    minion,
                    card,
                    n,
                    cause,
                    ..
                },
                Choice::SetX(k),
            ) => {
                self.interrupts.remove(0);
                let c = &mut self.state.cards[card.index()];
                c.counters = c.counters.saturating_sub(k);
                let rem = n.saturating_sub(k);
                if rem > 0 {
                    let deal = |e: &mut Self| e.apply_out_of_combat_after_prevent(minion, rem);
                    match cause {
                        Some(cause) => self.caused(cause, deal),
                        None => deal(self),
                    }
                }
            }
            (Interrupt::AvoidDamage { minion, blood, .. }, Choice::BurnBloodToAvoid) => {
                self.interrupts.remove(0);
                self.state.lose_blood(minion, blood);
            }
            (
                Interrupt::Reorder {
                    seat,
                    total,
                    placed,
                },
                Choice::FindCard(card),
            ) => {
                let lib = &mut self.state.seats[seat.index()].library;
                let n = lib.len();
                let to = n - 1 - placed as usize;
                let from = (n - total as usize..=to)
                    .rev()
                    .find(|&k| lib[k] == card)
                    .expect("the chosen card among the top ones");
                let (c, copy) = lib.take(from);
                lib.put_at(to, c, copy);
                self.interrupts[0] = Interrupt::Reorder {
                    seat,
                    total,
                    placed: placed + 1,
                };
            }
            (
                Interrupt::DiscardChosen {
                    seat,
                    left,
                    done,
                    of,
                    optional,
                    hold,
                },
                Choice::Discard(i),
            ) => {
                let st = &mut self.state.seats[seat.index()];
                let (card, copy) = st.hand.take(i as usize);
                st.to_ash(card, copy);
                self.interrupts[0] = Interrupt::DiscardChosen {
                    seat,
                    left: left - 1,
                    done: done + 1,
                    of,
                    optional,
                    hold,
                };
            }
            (
                Interrupt::DiscardChosen {
                    seat, done, hold, ..
                },
                Choice::Pass,
            ) => {
                self.interrupts.remove(0);
                self.replace_or_hold(seat, done as usize, hold);
            }
            (
                Interrupt::RemoveFromAsh {
                    seat,
                    of,
                    left,
                    pool,
                },
                c @ (Choice::FindCard(_) | Choice::AshVampire(_)),
            ) => {
                let st = &mut self.state.seats[of.index()];
                match c {
                    Choice::FindCard(card) => {
                        let i = st
                            .ash
                            .iter()
                            .position(|&x| x == card)
                            .expect("in the ash heap");
                        let (_, copy) = st.ash.take(i);
                        st.removed.put(card, copy);
                    }
                    Choice::AshVampire(card) => {
                        let i = st
                            .ash_crypt
                            .iter()
                            .position(|&x| x == card)
                            .expect("in the ash heap");
                        let (_, copy) = st.ash_crypt.take(i);
                        st.removed_crypt.put(card, copy);
                    }
                    _ => unreachable!(),
                }
                self.interrupts[0] = Interrupt::RemoveFromAsh {
                    seat,
                    of,
                    left: left - 1,
                    pool,
                };
            }
            (Interrupt::CorruptionOwner { seat, minion }, Choice::ChooseSeat(owner)) => {
                self.interrupts.remove(0);
                self.state.burn_corruption(minion, owner, 1, seat);
            }
            (
                Interrupt::MinionOf {
                    seat,
                    purpose: MinionPurpose::EquipFoundOn { card, copy },
                    ..
                },
                Choice::ChooseMinion(m),
            ) => {
                self.interrupts.remove(0);
                let ctx = crate::actions::found_play(seat, m, card, copy);
                self.equip_found_with_terms(ctx);
            }
            (
                Interrupt::MinionOf {
                    purpose: MinionPurpose::CancelManeuver(_),
                    ..
                },
                Choice::ChooseMinion(_),
            ) => {
                self.interrupts.remove(0);
                if let Some(c) = self.combat.as_mut() {
                    c.cancel_maneuver();
                }
            }
            (
                Interrupt::MinionOf {
                    seat,
                    purpose: MinionPurpose::BecomeCombatant { ending },
                    ..
                },
                Choice::ChooseMinion(m),
            ) => {
                self.interrupts.remove(0);
                if ending {
                    self.free_fight_swapped(seat, m);
                } else {
                    self.become_combatant(seat, m);
                }
            }
            (Interrupt::MinionOf { seat, purpose, .. }, Choice::ChooseMinion(m)) => {
                self.interrupts.remove(0);
                let v = &mut self.state.minions[m.index()];
                match purpose {
                    MinionPurpose::Lock
                    | MinionPurpose::LockReady
                    | MinionPurpose::LockReadyUnlocked
                    | MinionPurpose::LockVampire
                    | MinionPurpose::LockOtherAnarch(_)
                    | MinionPurpose::LockYoungerThan(_)
                    | MinionPurpose::LockOldest(..) => v.locked = true,
                    MinionPurpose::HostCard(c) => self.state.set_host(c, m),
                    // Counts as burned by acting minion for trophies
                    // (LSJ 20080608).
                    MinionPurpose::BurnAllyUpTo(_) => {
                        if let Some(a) = self.state.acting {
                            self.burned_by(a, m);
                        }
                        self.burn_minion(m)
                    }
                    MinionPurpose::MoveOntoAny(c, _) | MinionPurpose::Rearrange(c) => {
                        self.state.set_host(c, m)
                    }
                    MinionPurpose::MoveToYoungerLocked(c) => {
                        let from = self.state.cards[c.index()].host;
                        self.state.set_host(c, m);
                        if let Some(h) = from {
                            self.unlock_if_left_paid(h);
                        }
                    }
                    MinionPurpose::HealHost(h) => {
                        let heal = Cause::Effect(Source::Minion(m));
                        self.caused(heal, |e| {
                            e.state.lose_blood(m, 1);
                            let b = e.state.minions[h.index()].blood + 1;
                            e.state.set_blood(h, b);
                        });
                    }
                    MinionPurpose::BlindSpot(first) => self.state.blind_spots.push((first, m)),
                    MinionPurpose::Damage(n)
                    | MinionPurpose::DamageImbued { n, .. }
                    | MinionPurpose::DamageOtherVampire { n, .. }
                    | MinionPurpose::DamageOtherMinion { n, .. } => {
                        self.damage_out_of_combat(m, n, false)
                    }
                    MinionPurpose::WeaponDamage(n) => {
                        if !self.state.weapon_damage_immune(m, None) {
                            self.damage_out_of_combat(m, n, false)
                        }
                    }
                    MinionPurpose::EquipFoundOn { .. } => unreachable!("the found equipment"),
                    MinionPurpose::BloodTo { to, n, .. } => {
                        let k = n.min(v.blood);
                        self.state.lose_blood(m, k);
                        self.state.gain_blood(to, k);
                    }
                    MinionPurpose::StealFromTorpid {
                        actor,
                        steal,
                        younger,
                        clan,
                        ..
                    } => {
                        let stolen = steal.min(v.blood);
                        if stolen > 0 {
                            self.state.lose_blood(m, stolen);
                            self.state.gain_blood(actor, stolen);
                        }
                        let of_clan = self.state.minions[actor.index()].clan() == Some(clan);
                        if let Some(a) = self.action.as_mut() {
                            a.siphoned.push(m);
                            if stolen > 0 && of_clan {
                                a.ash_to_hand_on_name = true;
                                for _ in 0..stolen {
                                    self.interrupts.push(Interrupt::NameOwnAshCard {
                                        seat,
                                        of: cards::CardFilter::Any,
                                        upto: false,
                                    });
                                }
                            }
                        }
                        self.interrupts.push(Interrupt::MinionOf {
                            seat,
                            of: seat,
                            purpose: MinionPurpose::StealFromTorpid {
                                actor,
                                more: true,
                                steal,
                                younger,
                                clan,
                            },
                        });
                    }
                    MinionPurpose::DamageVampire(n) => {
                        if !self.state.gehenna_immune(m) {
                            self.damage_out_of_combat(m, n, false)
                        }
                    }
                    // A vampire fed by another hunting ground this turn
                    // still counts as one of the two.
                    MinionPurpose::OldestHuntingGround(first) => {
                        if !v.hunting_ground_fed {
                            v.hunting_ground_fed = true;
                            self.state.gain_blood(m, 1);
                        }
                        if first.is_none() {
                            self.interrupts.insert(
                                0,
                                Interrupt::MinionOf {
                                    seat,
                                    of: seat,
                                    purpose: MinionPurpose::OldestHuntingGround(Some(m)),
                                },
                            );
                        }
                    }
                    MinionPurpose::UnlockAnarch => self.unlock_minion(m),
                    MinionPurpose::GainBlood { n, .. } => self.state.gain_blood(m, n),
                    MinionPurpose::BloodFromTo { from, n, .. }
                    | MinionPurpose::BloodToBishopNotFull { from, n } => {
                        let k = n.min(self.state.minions[from.index()].blood);
                        self.state.lose_blood(from, k);
                        self.state.gain_blood(m, k);
                    }
                    MinionPurpose::GuessChosen { card, pool } => {
                        if !self.pay_pool_for_ability(seat, pool as i32)
                            && self.state.cards[card.index()].present()
                            && self.state.cards[card.index()].chosen.first() == Some(&m)
                        {
                            self.burn_card_in_play(card);
                        }
                    }
                    MinionPurpose::BecomeCombatant { .. } | MinionPurpose::CancelManeuver(_) => {
                        unreachable!("answered above")
                    }
                    MinionPurpose::JointBlocker(x, y) => {
                        self.joint_blocked(m, if m == x { y } else { x })
                    }
                    MinionPurpose::HostCardOn(c, _) => self.move_card_onto(c, m),
                    MinionPurpose::SecessionCity(c) => {
                        let Some(crate::state::TitleKey::City(city)) =
                            crate::state::title_key(self.state.claimed_title(m))
                        else {
                            unreachable!("a city's holder")
                        };
                        let t = crate::crypt::Title::Baron(city);
                        self.state.cards[c.index()].title = crate::state::SparseOption(Some(t));
                        if let Some(h) = self.state.cards[c.index()].host {
                            self.gain_title(h, t, Some(c));
                        }
                    }
                    MinionPurpose::HolderAtSuccess(..) => {
                        if let Some(a) = self.action.as_mut() {
                            a.holder = Some(m);
                        }
                    }
                    MinionPurpose::DamageVampireBy { n, by } => {
                        if !self.state.spared_damage_by(m, by) {
                            self.damage_out_of_combat(m, n, false)
                        }
                    }
                    MinionPurpose::HuntBloodTo { n, .. } => self.state.gain_blood(m, n),
                    MinionPurpose::BurnBloodOfClan(_) => self.state.lose_blood(m, 1),
                    MinionPurpose::Corrupt | MinionPurpose::CorruptAmong(_) => {
                        v.add_corruption(seat, 1)
                    }
                    MinionPurpose::BlockMark(by) => {
                        self.state
                            .unlock_marks
                            .push((crate::state::UnlockMark::Blocks, m, by))
                    }
                    MinionPurpose::BurnSelfContested(_) => self.burn_minion(m),
                    // Cap >= 6: ignored for game; immune vampires don't burn
                    // (LSJ 20081120-2).
                    MinionPurpose::BurnOfCrowdedClan(by) => {
                        if self.state.capacity_by(m, by).is_some_and(|c| c >= 6) {
                            self.state.seats[seat.index()].recalled_ignored = true;
                        }
                        if !self.state.gehenna_immune(m) {
                            self.burn_minion(m);
                        }
                    }
                }
            }
            (
                Interrupt::MoveBetween {
                    seat, from, how, ..
                },
                Choice::ChooseMinion(to),
            ) => {
                let other_blood = self.state.minions[to.index()].blood;
                self.interrupts[0] = Interrupt::MoveBetween {
                    seat,
                    from,
                    to: Some(to),
                    blood_done: false,
                    second: false,
                    other_blood,
                    how,
                };
            }
            // Excess over capacity goes to the bank (ANK 20170804).
            (
                Interrupt::MoveBetween {
                    seat,
                    from,
                    to: Some(to),
                    second,
                    other_blood,
                    how,
                    ..
                },
                Choice::SetX(n),
            ) => {
                self.state.lose_blood(from, n);
                self.state.gain_blood(to, n);
                self.interrupts[0] = Interrupt::MoveBetween {
                    seat,
                    from,
                    to: Some(to),
                    blood_done: true,
                    second,
                    other_blood,
                    how,
                };
            }
            (Interrupt::DiablerieEquipment { diablerist, .. }, Choice::ChooseCard(c)) => {
                self.state.set_host(CardId(c), diablerist);
            }
            (
                Interrupt::DiablerieEquipment {
                    diablerist,
                    victim,
                    diablerie,
                    ..
                },
                Choice::Pass,
            ) => {
                self.interrupts.remove(0);
                self.taken_from_burns(diablerist, victim, diablerie);
            }
            (
                Interrupt::MoveBetween {
                    to: Some(to),
                    second,
                    ..
                },
                Choice::ChooseCard(c),
            ) => {
                let id = CardId(c);
                self.state.set_host(id, to);
                if !second {
                    self.move_between_moved.push(id);
                }
            }
            (
                Interrupt::MoveBetween {
                    seat,
                    from,
                    to: Some(to),
                    second: false,
                    other_blood,
                    how,
                    ..
                },
                Choice::Pass,
            ) => {
                self.interrupts[0] = Interrupt::MoveBetween {
                    seat,
                    from: to,
                    to: Some(from),
                    blood_done: false,
                    second: true,
                    other_blood,
                    how,
                };
            }
            (Interrupt::MoveBetween { .. }, Choice::Pass) => {
                self.move_between_moved.clear();
                self.interrupts.remove(0);
            }
            // Immune recipient loses blood to bank (LSJ 20081120-2).
            (Interrupt::GiveBlood { from, .. }, Choice::ChooseMinion(to)) => {
                self.interrupts.remove(0);
                self.state.lose_blood(from, 1);
                if !self.state.gehenna_immune(to) {
                    self.state.gain_blood(to, 1);
                }
            }
            (Interrupt::Redraw { seat, minion, card }, Choice::DrawLibrary) => {
                self.interrupts.remove(0);
                self.state
                    .turn_uses
                    .push(crate::state::once_redraw_key(minion));
                let st = &mut self.state.seats[seat.index()];
                let i = st
                    .hand
                    .iter()
                    .rposition(|&c| c == card)
                    .expect("drawn card");
                let (card, copy) = st.hand.take(i);
                st.library.put_at(0, card, copy);
                // The new card is a library draw too, the use spent.
                if let Some((c, copy)) = st.library.take_top() {
                    st.hand.put(c, copy);
                }
            }
            (Interrupt::Redraw { .. }, Choice::Pass) => {
                self.interrupts.remove(0);
            }
            (Interrupt::PreyReplacement { seat, except }, Choice::DrawLibrary) => {
                self.interrupts.remove(0);
                self.with_tail_detached(0, |e| {
                    e.replace(seat, 1, except);
                    e.drain_as_played_window(seat);
                });
            }
            // Foreign card keeps owner (RTR 19970425; LSJ 20060921); extra
            // draws still come from own library (LSJ 20011202).
            (Interrupt::PreyReplacement { seat, .. }, Choice::ChooseSeat(prey)) => {
                self.interrupts.remove(0);
                let st = &mut self.state;
                let (card, copy) = st.seats[prey.index()]
                    .library
                    .take_top()
                    .expect("the prey has a card");
                st.seats[seat.index()].hand.put(card, copy);
                st.seats[seat.index()].face_up.0.push(copy);
                st.foreign.push((crate::copies::Untracked(copy), prey));
                self.with_tail_detached(0, |e| {
                    e.draw_up_after_replacing(seat, 1, true);
                    e.drain_as_played_window(seat);
                });
            }
            (Interrupt::MayGainPool { seat, n, minion }, Choice::ResolvePrinted { .. }) => {
                self.interrupts.remove(0);
                let own = Cause::Effect(Source::Minion(minion));
                self.caused(own, |e| e.state.gain_pool(seat, n as i32));
            }
            // Edge lost before pool gain so victory-point checks see it
            // (LSJ 20100207).
            (Interrupt::MayBurnEdgeForPool { seat, n, minion }, Choice::ResolvePrinted { .. }) => {
                self.interrupts.remove(0);
                self.lose_edge(seat);
                let own = Cause::Effect(Source::Minion(minion));
                self.caused(own, |e| e.state.gain_pool(seat, n as i32));
            }
            // An effect, not a cost (rules-digest D20).
            (
                Interrupt::MayBurnBloodToBurnPool {
                    minion,
                    of,
                    blood,
                    pool,
                    ..
                },
                Choice::ResolvePrinted { .. },
            ) => {
                self.interrupts.remove(0);
                self.state.burn_blood(minion, blood);
                let mut loss = vec![0; self.state.seats.len()];
                loss[of.index()] = pool as i32;
                self.burn_pool_batch(&loss);
            }
            (Interrupt::MayGainBlood { minion, n, .. }, Choice::ResolvePrinted { .. }) => {
                self.interrupts.remove(0);
                self.state.gain_blood(minion, n);
            }
            (Interrupt::MayHuntBloodToPool { seat, minion }, choice) => {
                self.interrupts.remove(0);
                match choice {
                    Choice::ResolvePrinted { .. } => {
                        let hunt = Cause::Effect(Source::Minion(minion));
                        self.caused(hunt, |e| e.state.gain_pool(seat, 1));
                    }
                    _ => self.state.gain_blood(minion, 1),
                }
            }
            (Interrupt::MayMoveEdgePool { seat, minion }, choice) => {
                self.interrupts.remove(0);
                match choice {
                    // Her own ability takes the Edge's pool: blood by her.
                    Choice::ResolvePrinted { .. } => {
                        let heather = Cause::Effect(Source::Minion(minion));
                        self.caused(heather, |e| e.state.gain_blood(minion, 1));
                    }
                    _ => {
                        let edge = Cause::Effect(Source::Rule(crate::notes::Rule::Edge));
                        self.caused(edge, |e| e.state.gain_pool(seat, 1));
                    }
                }
            }
            (Interrupt::MayGainHandSize { seat, minion, n }, Choice::ResolvePrinted { .. }) => {
                self.interrupts.remove(0);
                self.state
                    .turn_uses
                    .push(crate::state::once_hand_size_key(minion));
                self.state.seats[seat.index()].timed.add(
                    crate::state::TimedStat::HandSize,
                    crate::state::Expiry::EndOfTurn,
                    n as i8,
                );
                self.draw_up(seat);
            }
            (Interrupt::BurnOrder { .. }, Choice::ChooseSeat(next)) => {
                self.burn_order
                    .as_mut()
                    .expect("burn order")
                    .picked
                    .push(next);
            }
            (Interrupt::GiveCardTo { card, .. }, Choice::ChooseSeat(to)) => {
                self.interrupts.remove(0);
                self.give_card_control(card, to);
            }
            (
                Interrupt::AshToLibraryTop {
                    seat,
                    left,
                    filter,
                    bottom,
                    up_to,
                    discarded,
                },
                Choice::FindCard(card),
            ) => {
                let st = &mut self.state.seats[seat.index()];
                let (card, copy) = if discarded {
                    let k = st
                        .ash
                        .pairs()
                        .position(|(c, copy)| c == card && st.top_discards.0.contains(&copy))
                        .expect("a card discarded");
                    let (card, copy) = st.ash.take(k);
                    st.top_discards.0.retain(|&x| x != copy);
                    (card, copy)
                } else {
                    st.ash.take_card(card).expect("in the ash heap")
                };
                if bottom {
                    st.library.put_at(0, card, copy);
                } else {
                    st.library.put(card, copy);
                }
                self.interrupts[0] = Interrupt::AshToLibraryTop {
                    seat,
                    left: left - 1,
                    filter,
                    bottom,
                    up_to,
                    discarded,
                };
            }
            (Interrupt::AshToLibraryTop { seat, .. }, Choice::Pass) => {
                self.interrupts.remove(0);
                self.state.seats[seat.index()].top_discards.0.clear();
            }
            (Interrupt::CutLibrary { .. }, Choice::Pass) => {
                self.interrupts.remove(0);
            }
            (Interrupt::CutLibrary { seat }, Choice::SetX(n)) => {
                self.interrupts.remove(0);
                let library = &mut self.state.seats[seat.index()].library;
                let top = library.take_from(library.len() - n as usize);
                let rest = library.take_all();
                library.put_all(top.pairs().collect::<Vec<_>>());
                library.put_all(rest);
            }
            (Interrupt::DualFormKept { root, .. }, Choice::ChooseMinion(kept)) => {
                self.interrupts.remove(0);
                for c in self.state.dual_set(root) {
                    if c != kept {
                        self.burn_minion(c);
                    }
                }
            }
            (Interrupt::MayBurnAllyForLocation { location, .. }, Choice::Pass) => {
                self.interrupts.remove(0);
                self.burn_card_in_play(location);
            }
            (
                Interrupt::MayBurnAllyForLocation {
                    location, emptied, ..
                },
                Choice::BurnInPlay { card },
            ) => {
                self.interrupts.remove(0);
                if let Some(m) = self.state.cards[card as usize].body {
                    self.burn_minion(m);
                }
                // "It would immediately be burned again, since it has no
                // counters" (LSJ 20001121).
                if emptied && self.state.cards[location.index()].counters == 0 {
                    self.burn_card_in_play(location);
                }
            }
            (Interrupt::MaySaveEmptyLocation { location, by, .. }, Choice::Pass) => {
                self.interrupts.remove(0);
                match by {
                    Some(by) => self.burn_location_by_then(location, by, true),
                    None => self.burn_card_in_play(location),
                }
            }
            (
                Interrupt::MaySaveEmptyLocation {
                    seat,
                    location,
                    entering,
                    ..
                },
                Choice::UseAbility {
                    source: crate::cards::AbilitySource::Card(saver),
                    ability,
                    ..
                },
            ) => {
                self.interrupts.remove(0);
                self.resolve_ability(
                    crate::cards::AbilitySource::Card(saver),
                    ability,
                    crate::cards::Target::Card(location),
                    0,
                    seat,
                    None,
                );
                if entering && self.state.cards[location.index()].present() {
                    self.enter_library_contest(location);
                }
            }
            (Interrupt::CounterDestination { .. }, Choice::ChooseCard(c)) => {
                self.interrupts.remove(0);
                if let Some(a) = self.action.as_mut() {
                    a.counter_to = Some(CardId(c));
                }
            }
            (Interrupt::MayBurnInsteadOfUnlock { minion, unlock, .. }, Choice::Pass) => {
                self.interrupts.remove(0);
                if unlock {
                    self.unlock_minion(minion);
                }
            }
            (Interrupt::MayBurnInsteadOfUnlock { .. }, Choice::BurnInPlay { card })
            | (Interrupt::MayBurnWeapon { .. }, Choice::BurnInPlay { card }) => {
                self.interrupts.remove(0);
                self.burn_card_in_play(CardId(card));
            }
            (Interrupt::MayBurnWeapon { .. } | Interrupt::MaySetNextRange { .. }, Choice::Pass) => {
                self.interrupts.remove(0);
            }
            (Interrupt::BlockWouldSucceed { blocker, .. }, Choice::Pass) => {
                self.interrupts.remove(0);
                self.blocked(blocker);
            }
            (
                Interrupt::BlockWouldSucceed { seat, .. },
                Choice::Play {
                    card,
                    mode,
                    actor,
                    target,
                },
            ) => {
                self.interrupts.remove(0);
                let resume = self.flow.clone();
                self.announce_play(seat, card, mode, actor, target, resume);
            }
            (Interrupt::MaySetNextRange { .. }, Choice::SetX(n)) => {
                self.interrupts.remove(0);
                if let Some(c) = self.combat.as_mut() {
                    let r = if n == 0 {
                        crate::combat::Range::Close
                    } else {
                        crate::combat::Range::Long
                    };
                    c.next_round_range.get_or_insert(r);
                }
            }
            (Interrupt::ActionX { .. }, Choice::SetX(n)) => {
                self.interrupts.remove(0);
                if let Some(a) = self.action.as_mut() {
                    a.action_x = Some(n);
                }
            }
            (Interrupt::NamedX { .. }, Choice::SetX(n)) => {
                self.interrupts.remove(0);
                if let Some(a) = self.action.as_mut() {
                    a.named_x = Some(n);
                }
            }
            (Interrupt::ReductionAtResolution { .. }, Choice::ResolvePrinted { .. }) => {
                self.interrupts.remove(0);
                if let Some(p) = self.action.as_mut().and_then(|a| a.card.as_mut()) {
                    p.once_off = true;
                }
            }
            (Interrupt::MayFailAction { .. }, Choice::ResolvePrinted { .. }) => {
                self.interrupts.remove(0);
                if let Some(a) = self.action.as_mut() {
                    a.failed = true;
                }
            }
            // Entry effects run before next pick (LSJ 20070707); replace after
            // last.
            (
                Interrupt::ExtraHires {
                    seat,
                    minion,
                    left,
                    hired,
                },
                c,
            ) => {
                self.interrupts.remove(0);
                let Choice::EmployFromHand { card, mode } = c else {
                    self.replace(seat, hired as usize, None);
                    return;
                };
                let ctx = crate::cards::PlayCtx::new(
                    seat,
                    card,
                    mode,
                    Some(minion),
                    crate::cards::Target::Minion(minion),
                    0,
                );
                let then = crate::plays::CostThen::ExtraHire { left, hired };
                if !self.found_cost_choices(ctx, then, None) {
                    self.extra_hire(ctx, left, hired);
                }
            }
            (Interrupt::MayLockToFight { minion, acting, .. }, Choice::ResolvePrinted { .. }) => {
                self.interrupts.remove(0);
                self.state.minions[minion.index()].locked = true;
                self.start_combat_after_resolution(acting, minion);
            }
            (Interrupt::MayBurnForBlock { minion, n, .. }, Choice::ResolvePrinted { .. }) => {
                self.interrupts.remove(0);
                self.state
                    .turn_uses
                    .push(crate::state::once_block_burn_key(minion));
                let own = Cause::Effect(Source::Minion(minion));
                self.caused(own, |e| e.state.burn_blood(minion, n));
            }
            // After every discard and redraw (RTR 20030519): those still in
            // the ash heap.
            (Interrupt::MayReturnDiscards { seat, .. }, choice) => {
                self.interrupts.remove(0);
                let cards = self.state.seats[seat.index()]
                    .phase_discards
                    .take()
                    .unwrap_or_default();
                if matches!(choice, Choice::ResolvePrinted { .. }) {
                    let s = &mut self.state.seats[seat.index()];
                    for c in cards {
                        if let Some((card, copy)) = s.ash.take_card(c) {
                            s.library.put(card, copy);
                        }
                    }
                    self.shuffle_library(seat);
                }
                self.end_turn();
            }
            (Interrupt::MayLockCardForBlock { card, .. }, Choice::ResolveRider { .. }) => {
                self.interrupts.remove(0);
                self.state.cards[card.index()].locked = true;
            }
            (Interrupt::MayLockCardForBlock { minion, .. }, Choice::Pass) => {
                self.interrupts.remove(0);
                self.state.minions[minion.index()].locked = true;
            }
            (Interrupt::MayDiscardForBlock { seat, minion }, Choice::Discard(i)) => {
                self.interrupts.remove(0);
                self.state
                    .turn_uses
                    .push(crate::state::once_block_discard_key(minion));
                let s = &mut self.state.seats[seat.index()];
                let (c, copy) = s.hand.take(i as usize);
                s.to_ash(c, copy);
                self.replace(seat, 1, None);
            }
            (
                Interrupt::BoonAuction {
                    seat,
                    target,
                    card,
                    high,
                    out,
                },
                c,
            ) => {
                self.interrupts.remove(0);
                let (high, out) = match c {
                    Choice::SetX(b) => (Some((seat, b)), out),
                    _ => (high, out.with(seat)),
                };
                match self.next_boon_bidder(target, seat, high, out) {
                    Some(next) => self.interrupts.insert(
                        0,
                        Interrupt::BoonAuction {
                            seat: next,
                            target,
                            card,
                            high,
                            out,
                        },
                    ),
                    None => self.settle_boon_auction(target, card, high),
                }
            }
            (Interrupt::MayDiscardToKeep { seat, .. }, Choice::Discard(i)) => {
                self.interrupts.remove(0);
                let s = &mut self.state.seats[seat.index()];
                let (c, copy) = s.hand.take(i as usize);
                s.to_ash(c, copy);
                self.replace(seat, 1, None);
            }
            (Interrupt::MayDiscardToKeep { card, taker, .. }, Choice::Pass) => {
                self.interrupts.remove(0);
                self.take_card_control(card, taker);
            }
            (Interrupt::MayDiscardForBlock { minion, .. }, Choice::Pass) => {
                self.interrupts.remove(0);
                self.state.minions[minion.index()].locked = true;
            }
            (Interrupt::MayBurnForBlock { minion, .. }, Choice::Pass) => {
                self.interrupts.remove(0);
                self.state.minions[minion.index()].locked = true;
            }
            (Interrupt::MayBottomLooked { seat, minion, n }, Choice::ResolvePrinted { .. }) => {
                self.interrupts.remove(0);
                let own = Cause::Effect(Source::Minion(minion));
                self.caused(own, |e| e.state.burn_blood(minion, n));
                let library = &mut self.state.seats[seat.index()].library;
                if let Some((card, copy)) = library.take_top() {
                    library.put_at(0, card, copy);
                }
            }
            (Interrupt::MayMoveBlood { from, to, n, .. }, Choice::ResolvePrinted { .. }) => {
                self.interrupts.remove(0);
                let n = n.min(self.state.minions[from.index()].blood);
                self.state.lose_blood(from, n);
                self.state.gain_blood(to, n);
            }
            (
                Interrupt::MayUnlock {
                    seat,
                    minion,
                    once_each_turn,
                    blood,
                },
                Choice::ResolvePrinted { .. },
            ) => {
                self.interrupts.remove(0);
                if blood > 0 {
                    self.paying(|e| e.state.burn_blood(minion, blood));
                }
                if once_each_turn {
                    self.state
                        .turn_uses
                        .push(crate::state::once_unlock_key(minion));
                }
                let toll = self.state.unlock_toll_on(minion);
                if toll > 0 {
                    self.pay_pool_for_ability(seat, toll);
                    if self.state.seats[seat.index()].ousted {
                        return;
                    }
                }
                self.effect_unlock(minion);
            }
            (Interrupt::CombatStandIn { card, replaced, .. }, c) => {
                self.interrupts.remove(0);
                let by = match c {
                    Choice::ResolveRider { .. } => self.state.cards[card.index()].body,
                    _ => None,
                };
                if let Some(o) = by {
                    self.state.minions[o.index()].locked = true;
                }
                if self.in_combat(replaced) {
                    self.settle_rush_stand_in(replaced, by);
                } else if let (Some(o), Some(a)) = (by, self.action.as_mut()) {
                    a.blocker_stand_in = Some(o);
                }
            }
            (Interrupt::MayBurnBloodToPeek { seat, minion, of }, Choice::ResolvePrinted { .. }) => {
                self.interrupts.remove(0);
                self.state.burn_blood(minion, 1);
                self.peek(seat, of);
            }
            (Interrupt::MayPreventForBlood { minion, n, .. }, Choice::ResolvePrinted { .. }) => {
                self.interrupts.remove(0);
                self.state.burn_blood(minion, n);
                if let Some(c) = self.combat.as_mut() {
                    if let Some(i) = c.side_of_minion(minion) {
                        c.sides[i].prevent_strike(u8::MAX, true);
                    }
                }
            }
            (
                Interrupt::MayPutOn { .. }
                | Interrupt::MayAddCounter { .. }
                | Interrupt::MayStoreAim { .. }
                | Interrupt::MayBottomTop { .. }
                | Interrupt::MayTorture { .. }
                | Interrupt::MayLockForBlood { .. }
                | Interrupt::MayBurnLookedMaster { .. }
                | Interrupt::MayLockToDiscardLooked { .. }
                | Interrupt::MayGainPool { .. }
                | Interrupt::MayGainPoolForCard { .. }
                | Interrupt::MayBurnEdgeForPool { .. }
                | Interrupt::MayBurnBloodToBurnPool { .. }
                | Interrupt::MayGainHandSize { .. }
                | Interrupt::MayGainBlood { .. }
                | Interrupt::MayPreventForBlood { .. }
                | Interrupt::MayBurnBloodToPeek { .. }
                | Interrupt::MayUnlock { .. }
                | Interrupt::MayMoveBlood { .. }
                | Interrupt::MayFailAction { .. }
                | Interrupt::MayLockToFight { .. }
                | Interrupt::MayBottomLooked { .. }
                | Interrupt::MayLockForDisciplineSearch { .. }
                | Interrupt::ReductionAtResolution { .. },
                Choice::Pass,
            ) => {
                self.interrupts.remove(0);
            }
            (Interrupt::CoercedSide { minion, .. }, choice) => {
                self.interrupts.remove(0);
                let mut ctx = self.referendum.take().expect("referendum context");
                match choice {
                    Choice::CastVotes { favor, .. } => self.change_votes(&mut ctx, minion, favor),
                    _ => Self::abstain_minion(&mut ctx, minion),
                }
                self.referendum = Some(ctx);
            }
            (Interrupt::PlayedCardToHand { seat, minion }, Choice::FindCard(card)) => {
                self.interrupts.remove(0);
                let a = self.action.as_mut().expect("the action");
                let bound = a.acting == minion && a.seat == seat;
                let copies: Vec<crate::copies::CopyId> = a
                    .played_by
                    .iter()
                    .filter(|&&(m, c, _)| m == minion && c == card)
                    .map(|&(_, _, k)| k)
                    .collect();
                let ash = &mut self.state.seats[seat.index()].ash;
                match (0..ash.len())
                    .rev()
                    .find(|&k| ash.to_cards()[k] == card && copies.contains(&ash.copy(k)))
                {
                    Some(k) => {
                        let (c, copy) = ash.take(k);
                        self.state.seats[seat.index()].hand.put(c, copy);
                    }
                    // The action card, bound for the ash heap.
                    None if bound => a.card_to_hand = true,
                    None => {}
                }
            }
            // The vampire chosen as the lock is used, then the search, which
            // may fail: the blood still moves (LSJ 20031209).
            (
                Interrupt::MayLockForDisciplineSearch { seat, card, blood },
                Choice::ChooseMinion(m),
            ) => {
                self.interrupts.remove(0);
                self.lock_card(card);
                let by = Cause::Effect(Source::Card(card));
                self.caused(by, |e| e.state.gain_blood(m, blood));
                self.interrupts.insert(
                    0,
                    Interrupt::DisciplineSearch {
                        seat,
                        minion: m,
                        named: &[],
                        left: 1,
                        entering: false,
                        hand_or_burn: false,
                        no_hand: false,
                        library_only: false,
                        by_card: true,
                    },
                );
            }
            (
                Interrupt::MayPutOn {
                    held, action_card, ..
                },
                Choice::ChooseMinion(_),
            ) => {
                self.interrupts.remove(0);
                if action_card {
                    let from = self
                        .action
                        .as_ref()
                        .and_then(|a| a.card.and_then(|p| p.from));
                    let placed = self.place_now(
                        crate::state::CardInPlay {
                            by: Some(held.minion),
                            ..crate::state::CardInPlay::entering(
                                held.card,
                                *held.copy,
                                held.seat,
                                Some(held.minion),
                                held.mode,
                            )
                        },
                        crate::plays::ModeLayers::Push,
                        true,
                    );
                    if let Some(id) = placed {
                        self.stamp_played_entry(held.seat, id, from);
                        if let Some(a) = self.action.as_mut() {
                            a.card_entered_play = true;
                        }
                    }
                } else {
                    self.place_held(held, held.minion);
                }
            }
            (Interrupt::MayStoreAim { seat, store, card }, Choice::ResolveRider { .. }) => {
                self.interrupts.remove(0);
                let ash = &mut self.state.seats[seat.index()].ash;
                // The one just used: the latest copy on the heap.
                let i = ash
                    .iter()
                    .rposition(|&c| c == card)
                    .expect("in the ash heap");
                let (_, copy) = ash.take(i);
                self.state.cards[store.index()].stored.put(card, copy);
                self.state.cards[store.index()].stored_owner = Some(seat);
            }
            (Interrupt::MayBottomTop { seat, n, .. }, Choice::ResolveRider { .. }) => {
                self.interrupts.remove(0);
                let library = &mut self.state.seats[seat.index()].library;
                // Top first, each put under the last: their order kept.
                for _ in 0..n {
                    if let Some((card, copy)) = library.take_top() {
                        library.put_at(0, card, copy);
                    }
                }
            }
            (Interrupt::MayAddCounter { card, .. }, Choice::ResolveRider { .. }) => {
                self.interrupts.remove(0);
                self.state.cards[card.index()].counters += 1;
            }
            (Interrupt::CryptToReady { seat, blood, .. }, Choice::AshVampire(card)) => {
                self.interrupts.remove(0);
                let st = &mut self.state.seats[seat.index()];
                let k = st
                    .crypt
                    .iter()
                    .position(|&c| c == card)
                    .expect("in the crypt");
                let (_, copy) = st.crypt.take(k);
                self.shuffle_crypt(seat);
                let forced = self.state.controls_copy(seat, card);
                let m = self.add_minion(seat, card, blood, false);
                let v = &mut self.state.minions[m.index()];
                v.copy = crate::copies::Untracked(copy);
                v.recruited = true;
                self.vampire_entered(seat, m, card, forced);
            }
            (Interrupt::CryptToReady { seat, .. }, Choice::Pass) => {
                self.interrupts.remove(0);
                self.shuffle_crypt(seat);
            }
            (Interrupt::BurnFromLibraryTop { .. }, Choice::Pass) => {
                self.interrupts.remove(0);
            }
            (Interrupt::BurnFromLibraryTop { of, n, .. }, Choice::FindCard(card)) => {
                self.interrupts.remove(0);
                let lib = &mut self.state.seats[of.index()].library;
                let len = lib.len();
                let k = (len.saturating_sub(n as usize)..len)
                    .rev()
                    .find(|&k| lib.to_cards()[k] == card)
                    .expect("one of the top cards");
                let (c, copy) = lib.take(k);
                self.state.seats[of.index()].to_ash(c, copy);
            }
            (Interrupt::MayGainPoolForCard { seat, card, n }, Choice::ResolveRider { .. }) => {
                self.interrupts.remove(0);
                let by = Cause::Effect(Source::Card(card));
                self.caused(by, |e| e.state.gain_pool(seat, n as i32));
            }
            (Interrupt::MayLockForBlood { card, .. }, Choice::ResolveRider { .. }) => {
                self.interrupts.remove(0);
                let def = cards::lookup(self.state.cards[card.index()].card).expect("definition");
                let by = Cause::Effect(Source::Card(card));
                for r in def
                    .riders
                    .iter()
                    .filter(|r| matches!(r.hook, Hook::PreyLosesPool | Hook::ChosenMinionBlocked))
                {
                    for &e in r.effects {
                        self.caused(by, |en| en.apply_rider_effect(card, e, r.hook));
                    }
                }
            }
            (Interrupt::MayLockToDiscardLooked { card, of, .. }, Choice::ResolveRider { .. }) => {
                self.interrupts.remove(0);
                self.lock_card(card);
                let by = Cause::Effect(Source::Card(card));
                self.caused(by, |e| e.burn_library_top(of, 1));
            }
            (Interrupt::MayBurnLookedMaster { card, n, .. }, Choice::ResolveRider { .. }) => {
                self.interrupts.remove(0);
                let host = self.state.cards[card.index()].host.expect("a bearer");
                let by = Cause::Effect(Source::Card(card));
                self.caused(by, |e| e.state.burn_blood(host, n));
                self.burn_library_top(self.state.active, 1);
            }
            (Interrupt::MayTorture { card, minion, .. }, Choice::ResolveRider { .. }) => {
                self.interrupts.remove(0);
                self.state.cards[card.index()].locked = true;
                self.state.minions[minion.index()].torture += 1;
            }
            // Not paid: burned.
            (Interrupt::PayOrBurn { card, by, .. }, Choice::Pass) => {
                self.interrupts.remove(0);
                self.burn_location_by(card, by);
            }
            (
                Interrupt::PayOrBurn {
                    seat, pool, card, ..
                },
                Choice::PayToCancel,
            ) => {
                self.interrupts.remove(0);
                let upkeep = Cause::Cost(Source::Card(card));
                self.caused(upkeep, |e| e.pay_pool_for_ability(seat, pool as i32));
            }
            (Interrupt::BloodOrNoStrike { minion, n, .. }, Choice::BurnBloodToAvoid) => {
                self.interrupts.remove(0);
                self.state.burn_blood(minion, n);
            }
            (Interrupt::BloodOrNoStrike { minion, .. }, Choice::Pass) => {
                self.interrupts.remove(0);
                self.bar_strike_this_round(minion);
            }
            (Interrupt::NameActionDiscipline { .. }, Choice::ChooseDiscipline(d)) => {
                self.interrupts.remove(0);
                if let Some(a) = self.action.as_mut() {
                    a.named_discipline = Some(d);
                }
            }
            // Moved, not played: no cost, no equip action; a hand card
            // replaced (spec §6.8.3).
            (
                Interrupt::NamedOntoOrDamage { seat, minion, .. },
                Choice::TakeFrom { zone, card },
            ) => {
                self.interrupts.remove(0);
                let copy = self.take_from_zone(seat, zone, card);
                let play = crate::cards::PlayCtx {
                    copy: crate::copies::Untracked(copy),
                    ..crate::cards::PlayCtx::new(
                        seat,
                        card,
                        0,
                        Some(minion),
                        crate::cards::Target::Minion(minion),
                        0,
                    )
                };
                self.put_equipment(seat, minion, play);
                if zone == Zone::Hand {
                    self.replace(seat, 1, None);
                }
            }
            // Environmental, out of combat (RTR 19970630).
            (Interrupt::NamedOntoOrDamage { minion, damage, .. }, Choice::Pass) => {
                self.interrupts.remove(0);
                let own = Cause::Effect(Source::Minion(minion));
                self.caused(own, |e| e.damage_out_of_combat(minion, damage, false));
            }
            (Interrupt::DamageVoterForBlood { minion, n, .. }, Choice::ChooseMinion(v)) => {
                self.interrupts.remove(0);
                let own = Source::Minion(minion);
                self.caused(Cause::Cost(own), |e| e.state.lose_blood(minion, 1));
                self.caused(Cause::Effect(own), |e| e.damage_out_of_combat(v, n, false));
            }
            (Interrupt::DamageVoterForBlood { .. }, Choice::Pass) => {
                self.interrupts.remove(0);
            }
            (Interrupt::BloodOrCamarilla { minion, .. }, Choice::BurnBloodToAvoid) => {
                self.interrupts.remove(0);
                self.state.burn_blood(minion, 1);
            }
            // Its title kept (LSJ 20010714's reading).
            (Interrupt::BloodOrCamarilla { minion, .. }, Choice::Pass) => {
                self.interrupts.remove(0);
                self.state.minions[minion.index()].sect_override =
                    Some(crate::crypt::Sect::Camarilla);
            }
            (Interrupt::BloodOrBurned { minion, card, .. }, Choice::Pass) => {
                self.interrupts.remove(0);
                match card {
                    Some(c) => self.burn_card_in_play(c),
                    None => self.burn_minion(minion),
                }
            }
            (
                Interrupt::BloodOrBurned {
                    minion, n, card, ..
                },
                Choice::BurnBloodToAvoid,
            ) => {
                self.interrupts.remove(0);
                let kept = Cause::Cost(card.map_or(Source::Minion(minion), Source::Card));
                self.caused(kept, |e| e.state.burn_blood(minion, n));
            }
            // Gehenna-immune vampire is not locked (LSJ 20081120-2).
            (Interrupt::LockOrDiscard { minion, of, .. }, Choice::Pass) => {
                self.interrupts.remove(0);
                if of.is_some() || !self.state.gehenna_immune(minion) {
                    self.state.minions[minion.index()].locked = true;
                }
            }
            (Interrupt::LockOrDiscard { seat, of, .. }, Choice::Discard(i)) => {
                self.interrupts.remove(0);
                let s = &mut self.state.seats[seat.index()];
                let (c, copy) = s.hand.take(i as usize);
                s.to_ash(c, copy);
                if of.is_none() {
                    s.held[Release::MasterPhase] += 1;
                } else {
                    self.replace(seat, 1, None);
                }
            }
            (Interrupt::LockOrPay { card, .. }, Choice::ResolveRider { .. }) => {
                self.interrupts.remove(0);
                self.state.cards[card.index()].locked = true;
            }
            (Interrupt::LockOrPay { seat, pool, card }, Choice::BurnPool) => {
                self.interrupts.remove(0);
                let kept = Cause::Cost(Source::Card(card));
                self.caused(kept, |e| e.pay_pool_for_ability(seat, pool as i32));
            }
            (Interrupt::ContestPayment { seat, minion, left }, Choice::BurnPool) => {
                self.interrupts.remove(0);
                let contest = Cause::Cost(Source::Rule(crate::notes::Rule::Contest));
                self.caused(contest, |e| e.state.seats[seat.index()].lose_pool(1));
                if self.state.seats[seat.index()].pool <= 0 {
                    self.oust_and_pass(seat);
                } else if left > 1 {
                    self.interrupts.insert(
                        0,
                        Interrupt::ContestPayment {
                            seat,
                            minion,
                            left: left - 1,
                        },
                    );
                }
            }
            (
                Interrupt::ContestPayment {
                    seat,
                    minion: contested,
                    left,
                },
                Choice::BurnBloodFrom { minion },
            ) => {
                self.interrupts.remove(0);
                let contest = Cause::Cost(Source::Rule(crate::notes::Rule::Contest));
                self.caused(contest, |e| e.state.lose_blood(minion, 1));
                if left > 1 {
                    self.interrupts.insert(
                        0,
                        Interrupt::ContestPayment {
                            seat,
                            minion: contested,
                            left: left - 1,
                        },
                    );
                }
            }
            (Interrupt::BloodOrPool { seat, pool, .. }, Choice::BurnPool) => {
                self.interrupts.remove(0);
                let mut loss = vec![0; self.state.seats.len()];
                loss[seat.index()] = pool as i32;
                self.burn_pool_batch(&loss);
            }
            (Interrupt::BloodOrPool { blood, .. }, Choice::ChooseMinion(m)) => {
                self.interrupts.remove(0);
                self.state.burn_blood(m, blood);
            }
            (Interrupt::PoolOrNoTransfers { seat, pool }, Choice::BurnPool) => {
                self.interrupts.remove(0);
                self.pay_pool_for_ability(seat, pool as i32);
            }
            // Other effects adding blood to its uncontrolled vampires stay
            // usable (LSJ 20100527).
            // The effect's burn, not a cost: the last pool ousts (D3).
            (Interrupt::PoolOrMinionBurned { seat, pool, .. }, Choice::BurnPool) => {
                self.interrupts.remove(0);
                let mut loss = vec![0i32; self.state.seats.len()];
                loss[seat.index()] = pool as i32;
                self.burn_pool_batch(&loss);
            }
            (Interrupt::PoolOrMinionBurned { minion, .. }, Choice::Pass) => {
                self.interrupts.remove(0);
                self.burn_minion(minion);
            }
            (Interrupt::PoolOrNoTransfers { seat, .. }, Choice::Pass) => {
                self.interrupts.remove(0);
                self.state.seats[seat.index()].no_transfers_next = true;
            }
            (
                Interrupt::PoolOrVampire {
                    seat, pool, card, ..
                },
                Choice::BurnPool,
            ) => {
                self.interrupts.remove(0);
                let kept = Cause::Cost(Source::Card(card));
                self.caused(kept, |e| e.pay_pool_for_ability(seat, pool as i32));
            }
            (Interrupt::PoolOrVampire { card, .. }, Choice::ChooseMinion(m)) => {
                self.interrupts.remove(0);
                self.burn_minion(m);
                if self.state.cards[card.index()].present() {
                    self.burn_card_in_play(card);
                }
            }
            (Interrupt::CryptTopPick { seat, n }, Choice::AshVampire(card)) => {
                self.interrupts.remove(0);
                let st = &mut self.state.seats[seat.index()];
                let len = st.crypt.len();
                let from = len.saturating_sub(n as usize);
                let k = (from..len)
                    .rev()
                    .find(|&k| st.crypt[k] == card)
                    .expect("among the top cards");
                let (card, copy) = st.crypt.take(k);
                st.uncontrolled.push(crate::state::UncontrolledSlot {
                    card,
                    copy: crate::copies::Untracked(copy),
                    counters: 0,
                    banished: None,
                });
                for _ in 0..(len - from - 1) {
                    if let Some((c, copy)) = st.crypt.take_top() {
                        st.crypt.put_at(0, c, copy);
                    }
                }
            }
            (Interrupt::CryptSearch { seat, blood, .. }, Choice::AshVampire(card)) => {
                self.interrupts.remove(0);
                self.reveal(seat, card, true);
                let st = &mut self.state.seats[seat.index()];
                let k = st
                    .crypt
                    .iter()
                    .position(|&c| c == card)
                    .expect("in the crypt");
                let (card, copy) = st.crypt.take(k);
                st.uncontrolled.push(crate::state::UncontrolledSlot {
                    card,
                    copy: crate::copies::Untracked(copy),
                    counters: blood.min(crate::crypt::CRYPT[card as usize].capacity),
                    banished: None,
                });
                self.shuffle_crypt(seat);
            }
            (Interrupt::PutFoundOn { seat, minion, card }, Choice::FindCard(_)) => {
                self.interrupts.remove(0);
                self.put_found_on(seat, minion, card);
            }
            (Interrupt::PutFoundOn { .. }, Choice::Pass) => {
                self.interrupts.remove(0);
            }
            (
                Interrupt::LibraryToHand {
                    seat,
                    haven_on,
                    top,
                    shown,
                    ..
                },
                Choice::FindCard(card),
            ) => {
                self.interrupts.remove(0);
                if let Some(minion) = haven_on.filter(|_| {
                    crate::library::LIBRARY[card as usize]
                        .labels
                        .contains(&crate::library::Label::Haven)
                }) {
                    self.interrupts
                        .insert(0, Interrupt::PutFoundOn { seat, minion, card });
                }
                if shown {
                    self.reveal(seat, card, false);
                }
                let s = &mut self.state.seats[seat.index()];
                let k = s
                    .library
                    .iter()
                    .rposition(|&c| c == card)
                    .expect("found card in the library");
                let (_, copy) = s.library.take(k);
                self.shuffle_library(seat);
                let s = &mut self.state.seats[seat.index()];
                if top {
                    s.library.put(card, copy);
                } else {
                    s.hand.put(card, copy);
                }
            }
            (Interrupt::ResearchSearch { seat, left }, Choice::FindCard(card)) => {
                let s = &mut self.state.seats[seat.index()];
                let k = s
                    .library
                    .iter()
                    .rposition(|&c| c == card)
                    .expect("found card in the library");
                let (_, copy) = s.library.take(k);
                s.research.put(card, copy);
                self.interrupts[0] = Interrupt::ResearchSearch {
                    seat,
                    left: left - 1,
                };
            }
            (Interrupt::ResearchSearch { seat, .. }, Choice::Pass) => {
                self.interrupts[0] = Interrupt::ResearchSearch { seat, left: 0 };
            }
            (Interrupt::LibraryToHand { may: Some(_), .. }, Choice::Pass) => {
                self.interrupts.remove(0);
            }
            (
                Interrupt::LibraryToHand {
                    seat,
                    filter,
                    haven_on,
                    top,
                    shown,
                    may: Some(_),
                },
                Choice::ResolvePrinted { .. },
            ) => {
                self.interrupts[0] = Interrupt::LibraryToHand {
                    seat,
                    filter,
                    haven_on,
                    top,
                    shown,
                    may: None,
                };
            }
            (Interrupt::LibraryToHand { seat, .. }, Choice::Pass) => {
                self.interrupts.remove(0);
                self.shuffle_library(seat);
            }
            (Interrupt::FavorAuction { seat, offer, by }, c) => {
                self.interrupts.remove(0);
                if let Choice::SetX(_) = c {
                    self.state.gain_pool(seat, offer as i32);
                    let mut ctx = self.referendum.take().expect("the referendum");
                    let voters: Vec<crate::ids::MinionId> = self
                        .state
                        .minions_of(seat)
                        .filter(|&m| {
                            let v = &self.state.minions[m.index()];
                            v.ready() && v.is_vampire()
                        })
                        .collect();
                    for m in voters {
                        ctx.sides_set.retain(|&(x, _)| x != m);
                        self.force_cast(&mut ctx, m, true);
                    }
                    self.referendum = Some(ctx);
                } else {
                    let v = &self.state.minions[by.index()];
                    if v.present() && v.blood > 0 {
                        self.state.burn_blood(by, 1);
                        self.favor_auction_from(seat, offer + 1, by, false);
                    }
                }
            }
            (Interrupt::CryptSearch { seat, .. }, Choice::Pass) => {
                self.interrupts.remove(0);
                self.shuffle_crypt(seat);
            }
            (
                Interrupt::BloodForVotes {
                    seat,
                    min,
                    more,
                    votes,
                    extra,
                    passes,
                },
                c,
            ) => {
                self.interrupts.remove(0);
                let passes = match c {
                    Choice::ChooseMinion(m) => {
                        self.state.burn_blood(m, 1);
                        let n = if self.state.capacity_of(m).is_some_and(|c| c > more) {
                            votes + extra
                        } else {
                            votes
                        };
                        if let Some(r) = self.referendum.as_mut() {
                            match r.records.iter_mut().find(|v| {
                                v.source == crate::referendum::Source::Vampire(m) && !v.canceled
                            }) {
                                Some(v) => v.n += n,
                                None => r.bonus.push((m, n)),
                            }
                        }
                        0
                    }
                    _ => passes + 1,
                };
                if (passes as usize) < self.state.living() {
                    self.interrupts.insert(
                        0,
                        Interrupt::BloodForVotes {
                            seat: self.state.prey(seat),
                            min,
                            more,
                            votes,
                            extra,
                            passes,
                        },
                    );
                }
            }
            (
                Interrupt::StealFromSlot {
                    of,
                    n,
                    slot: None,
                    burn: true,
                    ..
                },
                Choice::Slot(i),
            ) => {
                self.interrupts.remove(0);
                let card = self.state.seats[of.index()].uncontrolled[i as usize].card;
                self.action.as_mut().expect("action").slot_steal = Some((i, card, n));
            }
            (
                Interrupt::StealFromSlot {
                    seat,
                    of,
                    to,
                    n,
                    slot: None,
                    burn,
                    affordable,
                },
                Choice::Slot(i),
            ) => {
                self.interrupts[0] = Interrupt::StealFromSlot {
                    seat,
                    of,
                    to,
                    n,
                    slot: Some(i),
                    burn,
                    affordable,
                };
            }
            (
                Interrupt::StealFromSlot {
                    of, slot: Some(i), ..
                },
                Choice::SetX(x),
            ) => {
                self.interrupts.remove(0);
                let card = self.state.seats[of.index()].uncontrolled[i as usize].card;
                self.action.as_mut().expect("action").slot_steal = Some((i, card, x));
            }
            (Interrupt::PreySlotToPool { of, .. }, Choice::Slot(i)) => {
                self.interrupts.remove(0);
                self.state.seats[of.index()].uncontrolled[i as usize].counters -= 1;
                self.state.gain_pool(of, 1);
            }
            (
                Interrupt::DistributeFrom {
                    seat,
                    from,
                    clan,
                    left,
                },
                Choice::Slot(i),
            ) => {
                let own = Cause::Effect(Source::Minion(from));
                self.caused(own, |e| {
                    e.state.lose_blood(from, 1);
                    e.state.add_uncontrolled_blood(seat, i as usize, 1);
                });
                self.interrupts[0] = Interrupt::DistributeFrom {
                    seat,
                    from,
                    clan,
                    left: left - 1,
                };
            }
            (
                Interrupt::CircleBlood {
                    seat,
                    among,
                    from,
                    equipment,
                    moving,
                    paired,
                    ..
                },
                Choice::ChooseMinion(m),
            ) => {
                let next = |from, to| Interrupt::CircleBlood {
                    seat,
                    among,
                    from,
                    to,
                    equipment,
                    moving: None,
                    paired,
                };
                match (from, moving) {
                    (None, None) => self.interrupts[0] = next(Some(m), None),
                    (Some(f), _) => self.interrupts[0] = next(Some(f), Some(m)),
                    (None, Some(c)) => {
                        self.state.set_host(c, m);
                        self.interrupts[0] = next(None, None);
                    }
                }
            }
            // Moving n blood is a single gain.
            (
                Interrupt::CircleBlood {
                    seat,
                    among,
                    from: Some(f),
                    to: Some(t),
                    equipment,
                    mut paired,
                    ..
                },
                Choice::SetX(n),
            ) => {
                // An ally moving its last life is burned (rules-qa 73.5).
                let lifeless = self.state.burn_blood_or_life(f, n);
                let b = self.state.minions[t.index()].blood + n;
                self.state.set_blood(t, b);
                if let Some(slot) = paired.iter_mut().find(|p| p.is_none()) {
                    *slot = Some((f, t));
                }
                self.interrupts[0] = Interrupt::CircleBlood {
                    seat,
                    among,
                    from: None,
                    to: None,
                    equipment,
                    moving: None,
                    paired,
                };
                if lifeless {
                    self.interrupts.remove(0);
                    self.lifeless(f);
                }
            }
            (
                Interrupt::CircleBlood {
                    seat,
                    among,
                    equipment,
                    paired,
                    ..
                },
                Choice::ChooseCard(c),
            ) => {
                self.interrupts[0] = Interrupt::CircleBlood {
                    seat,
                    among,
                    from: None,
                    to: None,
                    equipment,
                    moving: Some(CardId(c)),
                    paired,
                };
            }
            (Interrupt::BaseSearch { seat, minion, .. }, choice) => {
                self.interrupts.remove(0);
                let sv = &mut self.state.seats[seat.index()];
                let card = match choice {
                    Choice::AshVampire(card) => {
                        if let Some(k) = sv.crypt.iter().position(|&c| c == card) {
                            Some(sv.crypt.take(k))
                        } else {
                            let k = sv
                                .ash_crypt
                                .iter()
                                .position(|&c| c == card)
                                .expect("in the ash heap");
                            Some(sv.ash_crypt.take(k))
                        }
                    }
                    Choice::Slot(i) => {
                        let (slot, on) = self.state.take_slot(seat, i as usize);
                        self.slot_cards_onto(on, minion);
                        Some((slot.card, *slot.copy))
                    }
                    _ => None,
                };
                self.shuffle_crypt(seat);
                if let Some((card, copy)) = card {
                    self.merge(minion, card, copy);
                }
            }
            (Interrupt::PoolToVampires { seat, to: None }, Choice::ChooseMinion(m)) => {
                self.interrupts[0] = Interrupt::PoolToVampires { seat, to: Some(m) };
            }
            // Paid down to 0, the mover is ousted (its turn passes).
            (Interrupt::PoolToVampires { seat, to: Some(t) }, Choice::SetX(n)) => {
                self.interrupts[0] = Interrupt::PoolToVampires { seat, to: None };
                let b = self.state.minions[t.index()].blood + n;
                self.state.set_blood(t, b);
                self.pay_pool_for_ability(seat, n as i32);
            }
            (Interrupt::PoolToVampires { .. }, Choice::Pass) => {
                self.interrupts.remove(0);
            }
            (Interrupt::CircleBlood { .. }, Choice::Pass) => {
                self.interrupts.remove(0);
            }
            (Interrupt::ChooseCircle { .. }, Choice::Pass) => {
                self.interrupts.remove(0);
            }
            (Interrupt::AwardTrophy { .. }, Choice::Pass) => {
                self.interrupts.remove(0);
            }
            // Award stays in play for more trophies (rulebook "Red List").
            (Interrupt::AwardTrophy { seat, minion, .. }, Choice::ResolveRider { card }) => {
                let id = CardId(card);
                self.state.set_host(id, minion);
                self.push_mode_layers(id);
                self.trophy_moved(seat, minion, id);
            }
            (
                Interrupt::ExchangeLooked {
                    of, card, minion, ..
                },
                Choice::FindCard(other),
            ) => {
                self.interrupts.remove(0);
                self.state.burn_blood(minion, 1);
                let st = &mut self.state.seats[of.index()];
                let i = st.hand.iter().position(|&c| c == card).expect("in hand");
                let (c, copy) = st.hand.take(i);
                let j = st
                    .ash
                    .iter()
                    .rposition(|&a| a == other)
                    .expect("in the ash heap");
                let (o, ocopy) = st.ash.take(j);
                st.to_ash(c, copy);
                st.hand.put(o, ocopy);
            }
            (Interrupt::ExchangeLooked { .. }, Choice::Pass) => {
                self.interrupts.remove(0);
            }
            (Interrupt::LookPreySlot { seat, of }, Choice::Slot(i)) => {
                self.interrupts.remove(0);
                let slot = &self.state.seats[of.index()].uncontrolled[i as usize];
                // A banished created vampire: its own library card.
                let own = slot.banished.as_ref().and_then(|b| {
                    b.cards
                        .iter()
                        .find(|c| self.state.cards[c.index()].body == Some(b.minion))
                        .map(|c| self.state.cards[c.index()].card)
                });
                let (card, crypt) = match own.filter(|_| slot.card == crate::state::CREATED) {
                    Some(c) => (c, false),
                    None => (slot.card, true),
                };
                self.push_note(crate::notes::Note::Look(crate::game::Look {
                    viewer: seat,
                    seat: of,
                    cards: vec![card],
                    zone: crate::game::LookedZone::Uncontrolled { crypt },
                }));
            }
            (Interrupt::HideOneCard { seat, viewer }, Choice::Discard(i)) => {
                self.interrupts.remove(0);
                let hand = &self.state.seats[seat.index()].hand;
                let cards = (0..hand.len())
                    .filter(|&k| k != i as usize)
                    .map(|k| hand[k])
                    .collect();
                self.push_note(crate::notes::Note::Look(crate::game::Look {
                    viewer,
                    seat,
                    cards,
                    zone: crate::game::LookedZone::Hand,
                }));
            }
            (Interrupt::HandCardAway { seat }, Choice::Discard(i)) => {
                self.interrupts.remove(0);
                let st = &mut self.state.seats[seat.index()];
                let (card, copy) = st.hand.take(i as usize);
                st.to_ash(card, copy);
            }
            (Interrupt::HandCardAway { seat }, Choice::TakeFrom { card, .. }) => {
                self.interrupts.remove(0);
                let st = &mut self.state.seats[seat.index()];
                let i = st.hand.iter().position(|&c| c == card).expect("in hand");
                let (card, copy) = st.hand.take(i);
                st.library.put(card, copy);
            }
            (
                Interrupt::SearchOnto {
                    seat,
                    minion,
                    held,
                    from_hand,
                    left,
                    paired,
                    owed,
                },
                Choice::TakeFrom { zone, card },
            ) => {
                use crate::decision::Zone;
                let kind = held
                    .iter()
                    .copied()
                    .find(|&h| crate::state::holding_matches(card, h));
                let opens_pair = paired && owed.is_none();
                let done = !opens_pair && left <= 1;
                if done {
                    self.interrupts.remove(0);
                } else if let Some(Interrupt::SearchOnto { left, owed, .. }) =
                    self.interrupts.first_mut()
                {
                    if opens_pair {
                        *owed = held.iter().copied().find(|&h| Some(h) != kind);
                    } else {
                        *owed = None;
                        *left -= 1;
                    }
                }
                let copy = self.take_from_zone(seat, zone, card);
                // Library searches shuffle immediately; hand-first searches
                // after last.
                if if from_hand {
                    done
                } else {
                    zone == Zone::Library
                } {
                    self.shuffle_library(seat);
                }
                let entering =
                    crate::state::CardInPlay::entering(card, copy, seat, Some(minion), 0);
                self.place_now(entering, crate::plays::ModeLayers::Push, false);
                // Moved from hand: replaced (spec §6.8.3).
                if zone == Zone::Hand {
                    self.replace(seat, 1, None);
                }
                self.others_master_draws_for(seat, card);
            }
            // Put on: no cost, no fetch of its own; a hand card replaced
            // (spec §6.8.3).
            (Interrupt::SecondCopyOnto { seat, minion, .. }, Choice::TakeFrom { zone, card }) => {
                use crate::decision::Zone;
                self.interrupts.remove(0);
                let copy = self.take_from_zone(seat, zone, card);
                let play = crate::cards::PlayCtx {
                    copy: crate::copies::Untracked(copy),
                    ..crate::cards::PlayCtx::new(
                        seat,
                        card,
                        0,
                        Some(minion),
                        crate::cards::Target::Minion(minion),
                        0,
                    )
                };
                self.put_equipment(seat, minion, play);
                if zone == Zone::Hand {
                    self.replace(seat, 1, None);
                }
            }
            (Interrupt::SecondCopyOnto { .. }, Choice::Pass) => {
                self.interrupts.remove(0);
            }
            // Hand discards down as this resolves.
            (Interrupt::DrawUpTo { seat, .. }, Choice::SetX(n)) => {
                self.interrupts.remove(0);
                for _ in 0..n {
                    let s = &mut self.state.seats[seat.index()];
                    if let Some((c, copy)) = s.library.take_top() {
                        s.hand.put(c, copy);
                        self.offer_redraw(seat, c);
                    }
                }
            }
            (Interrupt::BindLocation { minion, .. }, Choice::ChooseCard(c)) => {
                self.interrupts.remove(0);
                self.state.minions[minion.index()].bound_location =
                    crate::state::SparseOption(Some(crate::state::CardId(c)));
            }
            (Interrupt::ReturnBeforeBurn { card, .. }, Choice::ResolveRider { .. }) => {
                self.interrupts.remove(0);
                self.return_out_of_play(card);
                if self.state.cards[card.index()].present() {
                    self.burn_card_in_play(card);
                }
            }
            (Interrupt::ReturnBeforeBurn { card, .. }, Choice::Pass) => {
                self.interrupts.remove(0);
                self.return_out_of_play(card);
            }
            (Interrupt::RedirectFirst { .. }, Choice::ChooseMinion(m)) => {
                self.interrupts.remove(0);
                if let Some(c) = self.combat.as_mut() {
                    c.redirect_first = c.side_of_minion(m);
                }
            }
            (Interrupt::RetainerBurnsWeaponOrDamage { retainer, .. }, c) => {
                self.interrupts.remove(0);
                let pick = match c {
                    Choice::BurnInPlay { card } => Some(CardId(card)),
                    _ => None,
                };
                if let Some(cb) = self.combat.as_mut() {
                    cb.retainer_picks.push((retainer, pick));
                }
            }
            (Interrupt::DrainBeforeSteals { .. }, Choice::ResolveRider { .. } | Choice::Pass) => {
                self.interrupts.remove(0);
                if let Some(c) = self.combat.as_mut() {
                    c.drain_first = Some(*choice != Choice::Pass);
                }
            }
            (Interrupt::SearchOnto { seat, .. }, Choice::Pass) => {
                self.interrupts.remove(0);
                self.shuffle_library(seat);
            }
            (Interrupt::AwardTrophy { seat, minion, .. }, Choice::TakeFrom { zone, card }) => {
                use crate::decision::Zone;
                if let Some(Interrupt::AwardTrophy { searched, .. }) = self.interrupts.first_mut() {
                    *searched = true;
                }
                let st = &mut self.state.seats[seat.index()];
                let pile = match zone {
                    Zone::Hand => &mut st.hand,
                    Zone::Library => &mut st.library,
                    Zone::AshHeap => &mut st.ash,
                };
                let i = pile.iter().rposition(|&c| c == card).expect("found");
                let (card, copy) = pile.take(i);
                // Reshuffle a library searched (rulebook "Red List").
                if zone == Zone::Library {
                    self.shuffle_library(seat);
                }
                let entering =
                    crate::state::CardInPlay::entering(card, copy, seat, Some(minion), 0);
                if let Some(id) = self.place_now(entering, crate::plays::ModeLayers::Push, false) {
                    let mode = &crate::cards::lookup(card).expect("a trophy").modes[0];
                    for e in mode.effects {
                        if let crate::cards::Effect::EnterWithCounters(n) = *e {
                            self.state.cards[id.index()].counters += n;
                        }
                    }
                    self.trophy_moved(seat, minion, id);
                }
                // Back up before the blood hunt, not when the action ends.
                if zone == Zone::Hand {
                    self.draw_up(seat);
                }
            }
            (Interrupt::TakeChosen { card, .. }, Choice::Pass) => {
                self.interrupts.remove(0);
                self.burn_card_in_play(card);
            }
            (Interrupt::TakeChosen { minion, card, .. }, Choice::ResolveRider { .. }) => {
                self.interrupts.remove(0);
                let seraph = self.state.is_black_hand(minion);
                self.state.layers.push(crate::cards::Layer {
                    scope: crate::cards::Scope::InPlay,
                    modifier: crate::cards::Modifier::HostBlackHand,
                    source: card,
                });
                if seraph {
                    self.state.layers.push(crate::cards::Layer {
                        scope: crate::cards::Scope::InPlay,
                        modifier: crate::cards::Modifier::HostSeraph,
                        source: card,
                    });
                }
                self.state.minions[minion.index()].sect_override = Some(crate::crypt::Sect::Sabbat);
                let trophy = Cause::Effect(Source::Card(card));
                let printed =
                    crate::cards::trophy_blood(self.state.cards[card.index()].card).unwrap_or(0);
                self.caused(trophy, |e| e.state.gain_blood(minion, printed));
                self.effect_unlock(minion);
            }
            (Interrupt::MoveClot { card, to, .. }, choice) => {
                self.interrupts.remove(0);
                if matches!(choice, Choice::ResolveRider { .. }) {
                    self.state.cards[card.index()].counters -= 1;
                    self.state.minions[to.index()].clots += 1;
                    self.state.minions[to.index()].clots_by =
                        Some(self.state.cards[card.index()].owner);
                }
            }
            (Interrupt::ClotFate { minion, .. }, choice) => {
                self.interrupts.remove(0);
                if matches!(choice, Choice::ChooseMinion(_)) {
                    self.burn_minion(minion);
                } else if self.state.minions[minion.index()].ready() {
                    self.state.minions[minion.index()].locked = true;
                    self.minions_to_torpor(&[minion]);
                }
            }
            (Interrupt::ChooseCardCircle { card, .. }, Choice::ChooseCircle(c)) => {
                self.interrupts.remove(0);
                self.state.cards[card.index()].chosen_circle = Some(c);
            }
            (Interrupt::ChooseCircle { minion, .. }, Choice::ChooseCircle(c)) => {
                self.interrupts.remove(0);
                self.state.minions[minion.index()].chosen_circle = Some(c);
            }
            (Interrupt::ReadyTitledLeft { .. }, Choice::Pass) => {
                self.interrupts.remove(0);
            }
            (
                Interrupt::ReadyTitledLeft { seat, .. },
                Choice::Play {
                    card,
                    mode,
                    actor,
                    target,
                },
            ) => {
                self.interrupts.remove(0);
                let resume = self.flow.clone();
                self.announce_play(seat, card, mode, actor, target, resume);
            }
            (Interrupt::NameMasterDiscipline { .. }, Choice::FindCard(card)) => {
                self.interrupts.remove(0);
                if let Some(a) = self.action.as_mut() {
                    a.named_master = Some(card);
                }
            }
            (Interrupt::NameAnyAshMinion { seat, from: None }, Choice::ChooseSeat(s)) => {
                self.interrupts[0] = Interrupt::NameAnyAshMinion {
                    seat,
                    from: Some(s),
                };
            }
            (
                Interrupt::NameAnyAshMinion { from: Some(s), .. },
                Choice::AshVampire(card) | Choice::FindCard(card),
            ) => {
                let crypt = matches!(choice, Choice::AshVampire(_));
                self.interrupts.remove(0);
                if let Some(a) = self.action.as_mut() {
                    a.ash_minion_named = Some((s, card, crypt));
                }
            }
            (Interrupt::RepresentPicks { .. }, Choice::Pass) => {
                self.interrupts.remove(0);
            }
            (
                Interrupt::BurnReplacement {
                    minion, to_torpor, ..
                },
                choice @ (Choice::ResolvePrinted { .. } | Choice::ResolveRider { .. }),
            ) => {
                self.interrupts.remove(0);
                let r = self
                    .burn_replacements(minion)
                    .into_iter()
                    .find(|r| r.choice(minion) == choice)
                    .expect("an offered replacement");
                self.apply_burn_replacement(minion, r, to_torpor);
            }
            (Interrupt::KeepSpentBlood { n, .. }, Choice::ChooseCard(c)) => {
                self.interrupts.remove(0);
                self.state.cards[c as usize].counters += n;
            }
            (
                Interrupt::BurnCopiesPick {
                    seat,
                    card,
                    left,
                    up_to,
                    of,
                },
                Choice::ChooseCard(c),
            ) => {
                self.burn_card_in_play(CardId(c));
                if left > 1 {
                    self.interrupts[0] = Interrupt::BurnCopiesPick {
                        seat,
                        card,
                        left: left - 1,
                        up_to,
                        of,
                    };
                } else {
                    self.interrupts.remove(0);
                    if up_to > 0 && !self.represent_slots(seat).is_empty() {
                        self.interrupts.insert(
                            0,
                            Interrupt::RepresentPicks {
                                seat,
                                left: up_to,
                                of,
                            },
                        );
                    }
                }
            }
            (Interrupt::RepresentPicks { seat, left, of }, Choice::Slot(i)) => {
                let (slot, on) = self.state.take_slot(seat, i as usize);
                let m = self.raise_represented(seat, slot.card, true, seat, slot.copy, of);
                self.slot_cards_onto(on, m);
                if left > 1 {
                    self.interrupts[0] = Interrupt::RepresentPicks {
                        seat,
                        left: left - 1,
                        of,
                    };
                } else {
                    self.interrupts.remove(0);
                }
            }
            (
                Interrupt::NameAshEquipment {
                    seat,
                    minion,
                    from: None,
                },
                Choice::ChooseSeat(s),
            ) => {
                self.interrupts[0] = Interrupt::NameAshEquipment {
                    seat,
                    minion,
                    from: Some(s),
                };
            }
            (Interrupt::NameAshEquipment { from: Some(s), .. }, Choice::FindCard(card)) => {
                self.interrupts.remove(0);
                if let Some(a) = self.action.as_mut() {
                    a.ash_pick = Some((s, card));
                }
            }
            (Interrupt::EquipFromHandOnEntry { minion, .. }, Choice::Pass) => {
                self.interrupts.remove(0);
                self.stage_contests(minion);
            }
            // Equipped, not by an equip action (LSJ 20080815): its cost as
            // normal (LSJ 20011214), the card replaced.
            (
                Interrupt::EquipFromHandOnEntry { seat, minion, .. },
                Choice::EmployFromHand { card, mode },
            ) => {
                self.interrupts.remove(0);
                let hand = &mut self.state.seats[seat.index()].hand;
                let i = hand.iter().position(|&c| c == card).expect("in hand");
                let (_, copy) = hand.take(i);
                let (mut pool, mut blood) = (
                    cards::pool_cost(&self.state, seat, card, cards::Target::Minion(minion)),
                    cards::blood_cost(&self.state, card, 0),
                );
                crate::plays::reduce(
                    &mut pool,
                    &mut blood,
                    self.state.equip_discount(minion, card),
                );
                self.state
                    .printed_cost_off_x(minion, card, mode, 0)
                    .apply(&mut pool, &mut blood);
                self.state.seats[seat.index()].lose_pool(pool);
                self.state.lose_blood(minion, blood);
                let play = cards::PlayCtx {
                    copy: crate::copies::Untracked(copy),
                    ..cards::PlayCtx::new(
                        seat,
                        card,
                        mode,
                        Some(minion),
                        cards::Target::Minion(minion),
                        0,
                    )
                };
                let id = self.equip_from_hand(seat, minion, play);
                self.ask_x_convictions(seat, minion, id);
                self.state.equipped_off_action.0.push((minion, card));
                self.replace(seat, 1, None);
                if !self.oust_if_out(seat) {
                    self.stage_contests(minion);
                }
            }
            (Interrupt::BuyTitle { minion, .. }, Choice::Pass) => {
                self.interrupts.remove(0);
                self.stage_contests(minion);
            }
            (
                Interrupt::BuyTitle {
                    seat,
                    minion,
                    offers,
                },
                Choice::SetX(n),
            ) => {
                self.interrupts.remove(0);
                let title = offers
                    .iter()
                    .find(|&&(p, _)| p == n)
                    .map(|&(_, t)| t)
                    .expect("an offered price");
                let mut loss = vec![0i32; self.state.seats.len()];
                loss[seat.index()] = n as i32;
                let price = Cause::Cost(Source::Minion(minion));
                self.caused(price, |e| e.burn_pool_batch(&loss));
                if !self.state.seats[seat.index()].ousted {
                    self.gain_title(minion, title, None);
                    self.stage_contests(minion);
                }
            }
            (Interrupt::DistributeFrom { from, .. }, Choice::Pass) => {
                self.interrupts.remove(0);
                self.stage_contests(from);
            }
            (
                Interrupt::EntryBurn { .. } | Interrupt::BurnOverCapacity { .. },
                Choice::BurnInPlay { card },
            ) => {
                self.interrupts.remove(0);
                self.burn_card_in_play(CardId(card));
            }
            (front, choice) => unreachable!("illegal choice {choice:?} for {front:?}"),
        }
    }

    pub(super) fn margin_to_pool(&mut self, front: Interrupt, n: u8) {
        let Interrupt::MarginPool {
            seat, left, clan, ..
        } = front
        else {
            unreachable!("not the pool step");
        };
        self.state.gain_pool(seat, n as i32);
        if left > n {
            self.interrupts.insert(
                0,
                Interrupt::MarginBlood {
                    seat,
                    left: left - n,
                    next: 0,
                    clan,
                },
            );
        }
    }
}

pub(super) fn moving_title(card: u16) -> Option<(&'static str, crate::crypt::Sect)> {
    cards::lookup(card)?.modes.iter().find_map(|m| {
        m.effects.iter().find_map(|e| match *e {
            Effect::MovesToOldestUntitled { clan, sect } => Some((clan, sect)),
            _ => None,
        })
    })
}
