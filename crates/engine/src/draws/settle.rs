//! Auto-settling non-choice interrupts (`Engine::settle_interrupts`, engine.md
//! §6.2).

use super::{Interrupt, MinionPurpose};
use crate::game::Engine;
use crate::ids::{MinionId, SeatId};
use crate::notes::Cause;
use crate::state::distinct;

impl Engine {
    /// Auto-settle front interrupts until one requires a decision; drop
    /// ousted seats' entries.
    pub(crate) fn settle_interrupts(&mut self) {
        let outer = self.cause;
        self.settle_interrupts_now(outer);
        self.end_cause(outer);
    }

    fn settle_interrupts_now(&mut self, outer: Option<Cause>) {
        while let Some(&front) = self.interrupts.first() {
            self.cause_front(outer);
            let s = front.seat();
            if self.state.seats[s.index()].ousted {
                self.interrupts.remove(0);
                // Card kept from its employer's burn: no seat to move it, burn.
                if let Interrupt::MoveOffBurnedBearer { card, .. } = front {
                    if self.state.cards[card.index()].in_play {
                        self.burn_card_in_play(card);
                    }
                }
                if let Interrupt::BurnOrder { .. } = front {
                    self.burn_in_order(true);
                    if self.ousting.is_some() {
                        break;
                    }
                }
                if let Interrupt::BurnReplacement {
                    minion, to_torpor, ..
                } = front
                {
                    if let Some(&r) = self.burn_replacements(minion).first() {
                        self.apply_burn_replacement(minion, r, to_torpor);
                    } else if self.state.minions[minion.index()].present() {
                        self.burn_minion_now(minion);
                    }
                }
                if let Interrupt::DiablerieEquipment {
                    diablerist,
                    victim,
                    diablerie,
                    ..
                } = front
                {
                    self.taken_from_burns(diablerist, victim, diablerie);
                }
                if let Interrupt::StoreOwnHand {
                    seat,
                    earmarked: true,
                    ..
                } = front
                {
                    self.state.seats[seat.index()].earmarked.clear();
                }
                continue;
            }
            let empty = self.state.seats[s.index()].library.is_empty();
            let choice = !self.draw_alternatives(s).is_empty();
            let attempting = |m: MinionId| {
                self.action
                    .as_ref()
                    .is_some_and(|a| a.state == crate::actions::ActionState::Attempt(m))
            };
            let present = |m: MinionId| self.state.minions[m.index()].present();
            let wait = match front {
                Interrupt::PreyReplacement { except, .. } => {
                    if self.prey_replacement_open(s, except) {
                        true
                    } else {
                        self.interrupts.remove(0);
                        self.with_tail_detached(0, |e| {
                            e.replace(s, 1, except);
                            e.drain_as_played_window(s);
                        });
                        continue;
                    }
                }
                Interrupt::Replacement { except, .. } => {
                    // Empty library: nothing replaced instead (spec §6.8.3).
                    match self.replacement_rider(s, except).filter(|_| !empty) {
                        None => false,
                        Some(_) if choice => true,
                        Some(id) => {
                            self.interrupts.remove(0);
                            self.apply_replacement_rider(id);
                            continue;
                        }
                    }
                }
                Interrupt::DrawRise { left, may_top, .. } => {
                    if left == 0 || empty {
                        if may_top && self.state.hand_excess(s) > 0 {
                            self.state.seats[s.index()].discards_may_top.0 = 1;
                        }
                        false
                    } else if choice {
                        true
                    } else {
                        self.draw_top_ahead(s);
                        self.interrupts[0] = Interrupt::DrawRise {
                            seat: s,
                            left: left - 1,
                            may_top,
                        };
                        continue;
                    }
                }
                Interrupt::DrawUp { .. } => {
                    if empty || self.state.hand_load(s) >= self.state.hand_size(s) {
                        false
                    } else if choice {
                        true
                    } else {
                        self.draw_top_ahead(s);
                        self.show_referendum_choice(s);
                        continue;
                    }
                }
                Interrupt::Draws { left, drawn, .. } => {
                    if left == 0 || empty {
                        self.interrupts[0] = Interrupt::Bottom {
                            seat: s,
                            left: drawn,
                            top: false,
                        };
                    } else if choice {
                        return;
                    } else {
                        self.draw_top_ahead(s);
                        self.interrupts[0] = Interrupt::Draws {
                            seat: s,
                            left: left - 1,
                            drawn: drawn + 1,
                        };
                    }
                    continue;
                }
                Interrupt::Bottom { left, .. } => {
                    left > 0 && !self.state.seats[s.index()].hand.is_empty()
                }
                Interrupt::StoreSearch { card, left, .. } => {
                    if left > 0 {
                        return;
                    }
                    self.interrupts.remove(0);
                    self.finish_store_search(s, card);
                    continue;
                }
                Interrupt::EntryRemoveOrBurn { ally, .. } => {
                    self.state.minions[ally.index()].in_play
                }
                Interrupt::EntryRemoveForLife { seat, ally } => {
                    self.state.minions[ally.index()].in_play
                        && !self.removable_for_life(seat).is_empty()
                }
                Interrupt::CancelAttempt { minion, .. } => attempting(minion),
                Interrupt::BlockToll { minion, n, .. } => {
                    let v = &self.state.minions[minion.index()];
                    let affordable = !v.is_ally() && v.blood >= n;
                    if attempting(minion) && !affordable {
                        self.interrupts.remove(0);
                        self.resign_attempt();
                        continue;
                    }
                    attempting(minion)
                }
                Interrupt::MarginPool { .. } => {
                    let range = self.margin_pool_range(front);
                    if range.len() > 1 {
                        return;
                    }
                    self.interrupts.remove(0);
                    self.margin_to_pool(front, range[0]);
                    continue;
                }
                Interrupt::MarginBlood { left, .. } => {
                    let open = self.margin_recipients(front);
                    if left > 0 && open.len() > left as usize {
                        return;
                    }
                    self.interrupts.remove(0);
                    for m in open.into_iter().take(left as usize) {
                        self.state.gain_blood(m, 1);
                    }
                    continue;
                }
                Interrupt::DiscardFromHandOf {
                    of: Some(of),
                    up_to: Some((left, done, kind)),
                    ..
                } => {
                    let z = &self.state.seats[of.index()];
                    if left > 0 && !z.ousted && z.hand.iter().any(|&c| kind.matches(c)) {
                        return;
                    }
                    self.interrupts.remove(0);
                    if done > 0 && !z.ousted {
                        self.replace(of, done as usize, None);
                    }
                    continue;
                }
                Interrupt::DiscardFromHandOf { of, .. } => {
                    let open = |s: SeatId| {
                        !self.state.seats[s.index()].ousted
                            && !self.state.seats[s.index()].hand.is_empty()
                    };
                    match of {
                        Some(of) => open(of),
                        None => (0..self.state.seats.len()).any(|i| open(SeatId(i as u8))),
                    }
                }
                Interrupt::AvoidDamage { minion, .. }
                | Interrupt::MayTakeAggravatedAsNormal { minion, .. } => present(minion),
                Interrupt::MayPreventOutOfCombat {
                    minion,
                    card,
                    n,
                    cause,
                    ..
                } => {
                    let c = &self.state.cards[card.index()];
                    if !present(minion) {
                        false
                    } else if !self.state.minions[minion.index()].ready()
                        || !c.present()
                        || c.host != Some(minion)
                        || c.counters == 0
                    {
                        self.interrupts.remove(0);
                        let deal = |e: &mut Self| e.apply_out_of_combat_after_prevent(minion, n);
                        match cause {
                            Some(cause) => self.caused(cause, deal),
                            None => deal(self),
                        }
                        continue;
                    } else {
                        true
                    }
                }
                Interrupt::Reorder {
                    seat,
                    total,
                    placed,
                } => {
                    let lib = &self.state.seats[seat.index()].library;
                    let n = lib.len();
                    let unplaced = &lib[n - total as usize..n - placed as usize];
                    let kinds = distinct(unplaced, |_| true).len();
                    if kinds > 1 {
                        return;
                    }
                    self.interrupts.remove(0);
                    continue;
                }
                Interrupt::DiscardChosen {
                    seat,
                    left,
                    done,
                    of,
                    optional,
                    hold,
                } => {
                    let fits = |c: u16| of.is_none_or(|f| f.matches(c));
                    let held = self.state.seats[seat.index()]
                        .hand
                        .iter()
                        .filter(|&&c| fits(c))
                        .count();
                    if left > 0 && (held > left as usize || optional && held > 0) {
                        return;
                    }
                    self.interrupts.remove(0);
                    let st = &mut self.state.seats[seat.index()];
                    let k = if left > 0 { held } else { 0 };
                    let cards = st.hand.take_unless(|c| !(fits(c) && k > 0));
                    st.to_ash_all(cards);
                    self.replace_or_hold(seat, done as usize + k, hold);
                    continue;
                }
                Interrupt::RemoveFromAsh { of, left, pool, .. } => {
                    // Library cards and burned vampires alike.
                    let st = &self.state.seats[of.index()];
                    let kinds =
                        distinct(&st.ash, |_| true).len() + distinct(&st.ash_crypt, |_| true).len();
                    if left > 0 && !st.ousted && kinds > 1 {
                        return;
                    }
                    self.interrupts.remove(0);
                    let seat = &mut self.state.seats[of.index()];
                    let n = (left as usize).min(seat.ash.len());
                    let removed = seat.ash.take_bottom(n);
                    seat.removed.put_all(removed);
                    let k = (left as usize - n).min(seat.ash_crypt.len());
                    let removed = seat.ash_crypt.take_bottom(k);
                    seat.removed_crypt.put_all(removed);
                    let mut loss = vec![0; self.state.seats.len()];
                    loss[of.index()] = pool as i32;
                    self.burn_pool_batch(&loss);
                    continue;
                }
                Interrupt::StealForCorruption { minion, .. } => present(minion),
                Interrupt::MakeAnarch { card, minion, .. } => {
                    let c = &self.state.cards[card.index()];
                    c.present() && c.counters > 0 && present(minion)
                }
                // Always asked: the original waits on its answer.
                Interrupt::SwapEquipFromPrey { .. } => true,
                Interrupt::GainVictimDiscipline { minion, victim, .. } => {
                    present(minion) && !self.victim_disciplines(minion, victim).is_empty()
                }
                // Always asked: its answer ends the combat.
                Interrupt::MayNewCombat { .. } => true,
                // Even with too little blood, passing must still be offered.
                Interrupt::BurnOrFail { .. } => true,
                Interrupt::BurnBloodToAnarch { minion, .. } => {
                    present(minion)
                        && self.state.minions[minion.index()].blood > 0
                        && self.state.sect_of(minion) != Some(crate::crypt::Sect::Anarch)
                }
                Interrupt::MayJoinSect { minion, sect, .. } => {
                    present(minion)
                        && self.state.minions[minion.index()].actual_sect() != Some(sect)
                }
                Interrupt::BurnLocationsForPool { .. } => true,
                Interrupt::PlacedClan { card, .. } => self.state.cards[card.index()].present(),
                Interrupt::LockForPool { card, .. } => {
                    let c = &self.state.cards[card.index()];
                    c.present() && !c.locked
                }
                Interrupt::PoolForCard { .. } => true,
                Interrupt::ExchangeAnarch { seat, .. } => {
                    !self.state.seats[seat.index()].hand.is_empty()
                }
                Interrupt::MayPutDiscardedOnActor { minion, .. } => {
                    present(minion) && !self.discarded_for_actor(front).is_empty()
                }
                Interrupt::MayReadyChosen { card, .. } => {
                    self.state.cards[card.index()].present()
                        && self.state.chosen_slot(card).is_some()
                }
                Interrupt::ChooseUncontrolledForCard { seat, card } => {
                    let n = self.state.seats[seat.index()].uncontrolled.len();
                    if n > 1 && self.state.cards[card.index()].present() {
                        return;
                    }
                    self.interrupts.remove(0);
                    if n == 1 && self.state.cards[card.index()].present() {
                        self.choose_uncontrolled_for(card, seat, 0);
                    }
                    continue;
                }
                Interrupt::ChooseForCard { card, .. } => {
                    let ready = self.choosable(front);
                    if ready.len() > 1 && self.state.cards[card.index()].present() {
                        return;
                    }
                    self.interrupts.remove(0);
                    self.set_chosen(front, ready.first().copied());
                    continue;
                }
                Interrupt::RemoveUncontrolled { seat } => {
                    match self.state.seats[seat.index()].uncontrolled.len() {
                        0 => false,
                        1 => {
                            self.interrupts.remove(0);
                            self.remove_uncontrolled(seat, 0);
                            continue;
                        }
                        _ => true,
                    }
                }
                Interrupt::StealUpTo { from, to, .. } => present(from) && present(to),
                Interrupt::BurnBloodUpTo { from, .. } => {
                    present(from) && self.state.minions[from.index()].blood > 0
                }
                Interrupt::MoveBloodUpTo { from, to, .. } => {
                    present(from) && present(to) && self.state.minions[from.index()].blood > 0
                }
                Interrupt::MayDrawExtra { seat, .. } => {
                    !self.state.seats[seat.index()].library.is_empty()
                }
                // A single option (the card left the ash heap) is elided:
                // the draw still happens.
                Interrupt::RetakeFromAsh { .. } => true,
                Interrupt::ReplaceFromResearch { .. } => true,
                Interrupt::ReplaceFromAsh { seat, except } => {
                    if self.ash_replacements(seat, except).is_empty() {
                        self.interrupts.remove(0);
                        self.with_tail_detached(0, |e| e.replace(seat, 1, None));
                        continue;
                    }
                    true
                }
                Interrupt::PlacedDiscipline { card, among, .. } => {
                    !self.placed_disciplines(card, among).is_empty()
                }
                // "Replace and draw extra cards individually …, discarding
                // each time X cards (where X is the number of extra cards
                // you drew)" (ANK 20180925-1).
                Interrupt::PursuitDraw { seat, extra } => {
                    self.draw_top_ahead(seat);
                    let mut drawn = 0;
                    for _ in 0..extra {
                        let st = &mut self.state.seats[seat.index()];
                        match st.library.take_top() {
                            Some((c, copy)) => st.hand.put(c, copy),
                            None => break,
                        }
                        drawn += 1;
                    }
                    self.interrupts[0] = Interrupt::PursuitDiscard { seat, left: drawn };
                    continue;
                }
                Interrupt::PursuitDiscard { seat, left } => {
                    left > 0 && !self.state.seats[seat.index()].hand.is_empty()
                }
                Interrupt::PurgePick { of, host, .. } => {
                    if self.purge_candidates(of, host).is_empty() {
                        self.interrupts.remove(0);
                        self.finish_purge_if_done(host);
                        continue;
                    }
                    true
                }
                Interrupt::RetainerDamageOrder { minion, .. } => present(minion),
                Interrupt::MayCancelCombat {
                    minion,
                    blood,
                    burn,
                    ..
                } => {
                    if self.state.minions[minion.index()].blood >= blood
                        && burn.is_none_or(|id| self.state.cards[id.index()].present())
                        && self
                            .combat
                            .as_ref()
                            .is_some_and(|c| c.side_of_minion(minion).is_some())
                    {
                        return;
                    }
                    self.interrupts.remove(0);
                    continue;
                }
                Interrupt::PowerSearch { minion, virtue, .. } => {
                    if present(minion) && self.power_sources(s, minion, virtue).len() > 1 {
                        return;
                    }
                    self.interrupts.remove(0);
                    self.shuffle_library(s);
                    continue;
                }
                Interrupt::NameConviction { minion, .. } => {
                    let held = self.state.convictions(minion);
                    let first = held.first().map(|c| self.state.cards[c.index()].card);
                    if held
                        .iter()
                        .all(|c| Some(self.state.cards[c.index()].card) == first)
                    {
                        self.interrupts.remove(0);
                        if let Some(a) = self.action.as_mut() {
                            a.conviction = held.first().copied();
                        }
                        continue;
                    }
                    return;
                }
                Interrupt::AvengeImbued { imbued, acting, .. } => {
                    if self.state.minions[imbued.index()].ready()
                        && present(acting)
                        && !self.state.convictions(imbued).is_empty()
                    {
                        return;
                    }
                    self.interrupts.remove(0);
                    continue;
                }
                Interrupt::XConvictions { minion, card, .. } => {
                    if self.state.convictions(minion).is_empty()
                        || !self.state.cards[card.index()].present()
                    {
                        self.interrupts.remove(0);
                        continue;
                    }
                    return;
                }
                Interrupt::ExtraHires {
                    seat,
                    minion,
                    left,
                    hired,
                } => {
                    if left > 0
                        && present(minion)
                        && !self
                            .employable_from_hand(seat, minion, None, false)
                            .is_empty()
                    {
                        return;
                    }
                    self.interrupts.remove(0);
                    self.replace(seat, hired as usize, None);
                    continue;
                }
                Interrupt::BurnConvictions { minion, n, .. } => {
                    let held = self.state.convictions(minion);
                    if n == 0 || held.is_empty() {
                        self.interrupts.remove(0);
                        continue;
                    }
                    let first = self.state.cards[held[0].index()].card;
                    if held
                        .iter()
                        .all(|c| self.state.cards[c.index()].card == first)
                    {
                        self.burn_card_in_play(held[0]);
                        if let Interrupt::BurnConvictions { n, .. } = &mut self.interrupts[0] {
                            *n -= 1;
                        }
                        continue;
                    }
                    return;
                }
                Interrupt::GainConviction {
                    minion, library, ..
                } => {
                    if present(minion) && self.conviction_sources(s, library).len() > 1 {
                        return;
                    }
                    self.interrupts.remove(0);
                    continue;
                }
                Interrupt::AllySearch {
                    minion, recruit, ..
                } => {
                    if present(minion) && !self.searched_allies(s, minion, recruit).is_empty() {
                        return;
                    }
                    self.interrupts.remove(0);
                    self.shuffle_library(s);
                    continue;
                }
                Interrupt::RetainerSearch {
                    minion,
                    filter,
                    off,
                    hand,
                    ..
                } => {
                    if present(minion)
                        && !self
                            .searched_retainers(s, minion, filter, off, hand)
                            .is_empty()
                    {
                        return;
                    }
                    self.interrupts.remove(0);
                    self.shuffle_library(s);
                    continue;
                }
                Interrupt::ShortfallPicks { from, to, .. } => {
                    if self.state.minions[from.index()].blood > 0 && to.iter().any(Option::is_some)
                    {
                        return;
                    }
                    self.interrupts.remove(0);
                    continue;
                }
                Interrupt::MoveCardToOldest { card, .. } => {
                    let to = self.oldest_for(card);
                    if to.len() > 1 && self.state.cards[card.index()].present() {
                        return;
                    }
                    self.interrupts.remove(0);
                    if let Some(&m) = to.first() {
                        self.move_title_card(card, m);
                    }
                    continue;
                }
                Interrupt::PutInPlaySearch {
                    minion, x, vampire, ..
                } => {
                    if present(minion) && !self.put_in_play_finds(s, minion, x, vampire).is_empty()
                    {
                        return;
                    }
                    self.interrupts.remove(0);
                    self.shuffle_searched(s, vampire);
                    continue;
                }
                Interrupt::DisciplineSearch {
                    minion,
                    named,
                    entering,
                    hand_or_burn,
                    no_hand,
                    library_only,
                    ..
                } => {
                    if present(minion)
                        && !self
                            .discipline_masters(
                                s,
                                minion,
                                named,
                                hand_or_burn,
                                no_hand,
                                library_only,
                            )
                            .is_empty()
                    {
                        return;
                    }
                    self.interrupts.remove(0);
                    // None in hand when required: burn the minion.
                    if hand_or_burn {
                        if present(minion) {
                            self.burn_minion(minion);
                        }
                        continue;
                    }
                    self.state.seats[s.index()]
                        .library
                        .shuffle(self.rng.library(s));
                    if entering && present(minion) {
                        self.stage_contests(minion);
                    }
                    continue;
                }
                Interrupt::CorruptionOwner { seat, minion } => {
                    if self.state.minions[minion.index()].corruption.len() > 1 {
                        return;
                    }
                    self.interrupts.remove(0);
                    if let [(owner, _)] = self.state.minions[minion.index()].corruption[..] {
                        self.state.burn_corruption(minion, owner, 1, seat);
                    }
                    continue;
                }
                Interrupt::MinionOf { seat, of, purpose } => {
                    if self.minion_of_options(seat, of, purpose).is_empty() {
                        if let MinionPurpose::HuntBloodTo { hunter, n } = purpose {
                            self.state.gain_blood(hunter, n);
                        }
                        if let (MinionPurpose::JointBlocker(..), Some(a)) =
                            (purpose, self.action.as_mut())
                        {
                            a.fail_attempt(&self.state);
                        }
                        false
                    } else {
                        true
                    }
                }
                Interrupt::AllyFromAsh { seat, of, .. } => !self.ash_allies(seat, of).is_empty(),
                Interrupt::NameAshVampire { seat, burned } => {
                    self.action.is_some() && !self.ash_vampire_names(seat, burned).is_empty()
                }
                Interrupt::BeastDisciplines { minion, .. } => {
                    self.state.minions[minion.index()].in_play
                }
                Interrupt::StoreOwnAsh { seat, card } => {
                    self.state.cards[card.index()].present()
                        && !self.state.seats[seat.index()].ash.is_empty()
                }
                Interrupt::StoreOwnHand {
                    seat,
                    card,
                    of,
                    earmarked,
                    payer,
                    ..
                } => {
                    let keep = self.state.cards[card.index()].present()
                        && !self
                            .paid_store_candidates(seat, of, earmarked, payer)
                            .is_empty();
                    if !keep && earmarked {
                        self.state.seats[seat.index()].earmarked.clear();
                    }
                    keep
                }
                Interrupt::StoredToLibraryTop { card, .. } => {
                    self.state.cards[card.index()].present()
                        && !self.state.cards[card.index()].stored.is_empty()
                }
                Interrupt::StoreUpTo { card, .. } => self.state.cards[card.index()].present(),
                Interrupt::StorePreyAsh { seat, card } => {
                    self.state.cards[card.index()].present()
                        && !self.state.seats[self.state.prey(seat).index()]
                            .ash
                            .is_empty()
                }
                Interrupt::NameAshPair { .. }
                | Interrupt::NameTargetAshCard { .. }
                | Interrupt::NameAshEquipment { .. }
                | Interrupt::NameAnyAshMinion { .. }
                | Interrupt::NameMasterDiscipline { .. }
                | Interrupt::NameUncontrolled { .. }
                | Interrupt::NameSlotPair { .. }
                | Interrupt::StealFromSlot { .. }
                | Interrupt::NameAshRetainer { .. }
                | Interrupt::NameOwnAshCard { .. }
                | Interrupt::NameClan { .. } => self.action.is_some(),
                Interrupt::MayRecycleCanceled { seat, card, .. } => {
                    self.state.seats[seat.index()].ash.contains(&card)
                }
                Interrupt::MayMillCopy { .. } | Interrupt::FoundVersion { .. } => true,
                Interrupt::MayPutOn {
                    held, action_card, ..
                } => {
                    if action_card {
                        self.action.is_some()
                            && self.state.minions[held.minion.index()].ready()
                            && !self.state.holds_its_name(held.minion, held.card)
                    } else {
                        self.may_put_held(held)
                    }
                }
                Interrupt::MayAddCounter { card, .. } => self.state.cards[card.index()].present(),
                Interrupt::MayStoreAim { seat, store, card } => {
                    self.state.cards[store.index()].present()
                        && self.state.seats[seat.index()].ash.contains(&card)
                }
                Interrupt::MayBottomTop { .. } | Interrupt::MaySkipTurn { .. } => true,
                Interrupt::MayTakeEdge { .. } => self.state.seats.iter().all(|x| !x.has_edge),
                Interrupt::TorporMassacre { .. } => true,
                Interrupt::TakeCountersUpTo { card, .. } => {
                    self.state.cards[card.index()].present()
                }
                Interrupt::CoercedSide { minion, .. } => {
                    self.referendum.is_some() && present(minion)
                }
                Interrupt::PlayedCardToHand { seat, minion } => {
                    !self.state.seats[seat.index()].ousted
                        && !self.memory_cards(seat, minion).is_empty()
                }
                Interrupt::MayLockForDisciplineSearch { seat, card, .. } => {
                    let c = &self.state.cards[card.index()];
                    c.present() && !c.locked && !self.ready_vampires_of(seat).is_empty()
                }
                Interrupt::MayTorture { card, minion, .. } => {
                    let c = &self.state.cards[card.index()];
                    c.present() && !c.locked && present(minion)
                }
                Interrupt::MayLockForBlood { card, .. } => {
                    let c = &self.state.cards[card.index()];
                    c.present() && !c.locked && c.host.is_some_and(present)
                }
                Interrupt::BurnFromLibraryTop { of, .. } => {
                    !self.state.seats[of.index()].library.is_empty()
                }
                Interrupt::MayTakeTitle { card, .. } => self.state.may_take_princes_title(card),
                Interrupt::MayCancelHuntingGround { .. } => true,
                Interrupt::MastersFromHand { seat, minion, left } => {
                    let masters =
                        crate::state::master_disciplines(&self.state.seats[seat.index()].hand);
                    if left == 0 || !present(minion) || masters.is_empty() {
                        self.interrupts.remove(0);
                        continue;
                    }
                    true
                }
                Interrupt::LookedToHand { seat, n, left } => {
                    if n == 0 || left == 0 || self.state.seats[seat.index()].library.is_empty() {
                        self.interrupts.remove(0);
                        self.shuffle_library(seat);
                        continue;
                    }
                    true
                }
                Interrupt::CryptToReady { .. } => true,
                Interrupt::BloodForVotes { .. } => self.referendum.is_some(),
                Interrupt::FavorAuction { .. } => self.referendum.is_some(),
                Interrupt::MayLockCardForBlock { card, minion, .. } => {
                    let c = &self.state.cards[card.index()];
                    if c.in_play && !c.locked {
                        true
                    } else {
                        self.interrupts.remove(0);
                        self.state.minions[minion.index()].locked = true;
                        continue;
                    }
                }
                Interrupt::BloodToCardUpTo { from, card, .. } => {
                    present(from)
                        && self.state.minions[from.index()].blood > 0
                        && self.state.cards[card.index()].in_play
                }
                Interrupt::StoreFromAshOf { card, from, of, .. } => {
                    self.state.cards[card.index()].present()
                        && self.state.seats[from.index()]
                            .ash
                            .iter()
                            .any(|&c| crate::library::LIBRARY[c as usize].types.contains(&of))
                }
                // Need not be unlocked to look, only to discard (LSJ 20001102).
                Interrupt::MayLockToDiscardLooked { card, of, .. } => {
                    let st = &self.state;
                    let c = &st.cards[card.index()];
                    let locked = match c.body {
                        Some(m) => st.minions[m.index()].locked,
                        None => c.locked,
                    };
                    c.present() && !locked && !st.seats[of.index()].library.is_empty()
                }
                Interrupt::MayBurnLookedMaster { card, n, .. } => {
                    let st = &self.state;
                    let c = &st.cards[card.index()];
                    c.present()
                        && c.host.is_some_and(|h| {
                            st.minions[h.index()].is_vampire() && st.minions[h.index()].blood >= n
                        })
                        && st.library_top_is(st.active, crate::library::CardType::Master)
                }
                Interrupt::MayGainPoolForCard { seat, card, .. } => {
                    !self.state.seats[seat.index()].ousted
                        && self.state.cards[card.index()].present()
                }
                Interrupt::MayGainPool { seat, .. }
                | Interrupt::MayMoveEdgePool { seat, .. }
                | Interrupt::MayHuntBloodToPool { seat, .. } => {
                    !self.state.seats[seat.index()].ousted
                }
                Interrupt::MayBurnEdgeForPool { seat, .. } => {
                    let s = &self.state.seats[seat.index()];
                    !s.ousted && s.has_edge
                }
                Interrupt::RepresentPicks { seat, .. } => {
                    !self.state.seats[seat.index()].ousted && !self.represent_slots(seat).is_empty()
                }
                Interrupt::BurnCopiesPick { seat, .. } => !self.state.seats[seat.index()].ousted,
                Interrupt::KeepSpentBlood {
                    minion, card, mode, ..
                } => !self
                    .state
                    .spent_blood_keepers(minion, card, mode)
                    .is_empty(),
                Interrupt::MayBurnBloodToBurnPool {
                    seat,
                    minion,
                    of,
                    blood,
                    ..
                } => {
                    !self.state.seats[seat.index()].ousted
                        && !self.state.seats[of.index()].ousted
                        && present(minion)
                        && self.state.minions[minion.index()].blood >= blood
                }
                Interrupt::ReadyTitledLeft { seat, of } => {
                    if !self.state.seats[seat.index()].ousted
                        && !self.titled_left_plays(seat, of).is_empty()
                    {
                        true
                    } else {
                        self.interrupts.remove(0);
                        continue;
                    }
                }
                Interrupt::EquipFromHandOnEntry {
                    seat,
                    minion,
                    filter,
                } => {
                    if present(minion)
                        && !self.state.seats[seat.index()].ousted
                        && !self
                            .equippable_from_hand(seat, minion, filter, false)
                            .is_empty()
                    {
                        true
                    } else {
                        self.interrupts.remove(0);
                        if present(minion) {
                            self.stage_contests(minion);
                        }
                        continue;
                    }
                }
                Interrupt::BuyTitle { seat, minion, .. } => {
                    if self.state.minions[minion.index()].present()
                        && !self.state.seats[seat.index()].ousted
                    {
                        true
                    } else {
                        self.interrupts.remove(0);
                        if self.state.minions[minion.index()].present() {
                            self.stage_contests(minion);
                        }
                        continue;
                    }
                }
                Interrupt::MayGainBlood { seat, minion, .. } => {
                    !self.state.seats[seat.index()].ousted && present(minion)
                }
                Interrupt::MayGainHandSize { seat, minion, .. } => {
                    !self.state.seats[seat.index()].ousted
                        && !self
                            .state
                            .turn_uses
                            .contains(&crate::state::once_hand_size_key(minion))
                }
                // Unlock toll must be payable (D3).
                Interrupt::MayUnlock {
                    seat,
                    minion,
                    blood,
                    ..
                } => {
                    present(minion)
                        && self.state.minions[minion.index()].locked
                        && self.state.minions[minion.index()].blood >= blood
                        && self.state.unlock_toll_on(minion) <= self.state.seats[seat.index()].pool
                }
                Interrupt::MayFailAction { .. } => self.action.is_some(),
                Interrupt::SearchOnto { minion, .. } => present(minion),
                Interrupt::ReturnBeforeBurn { card, .. } => {
                    let c = &self.state.cards[card.index()];
                    c.in_play && c.out_of_play
                }
                Interrupt::RedirectFirst { .. } | Interrupt::DrainBeforeSteals { .. } => {
                    self.combat.is_some()
                }
                Interrupt::RetainerBurnsWeaponOrDamage { minion, .. } => {
                    self.combat.is_some() && !self.weapons_on(minion).is_empty()
                }
                Interrupt::DrawUpTo { .. } => {
                    if empty {
                        self.interrupts.remove(0);
                        continue;
                    }
                    true
                }
                Interrupt::BindLocation { minion, .. } => {
                    if !present(minion) {
                        self.interrupts.remove(0);
                        continue;
                    }
                    if self.state.bindable_locations(minion).is_empty() {
                        self.interrupts.remove(0);
                        self.remove_from_game(minion);
                        continue;
                    }
                    true
                }
                Interrupt::SecondCopyOnto {
                    seat, minion, card, ..
                } => {
                    let s = &self.state.seats[seat.index()];
                    present(minion) && (s.hand.contains(&card) || s.ash.contains(&card))
                }
                Interrupt::ExchangeLooked {
                    of, card, minion, ..
                } => {
                    present(minion)
                        && self.state.minions[minion.index()].blood > 0
                        && self.state.seats[of.index()].hand.contains(&card)
                        && !self.state.seats[of.index()].ash.is_empty()
                }
                Interrupt::HandCardAway { seat } => {
                    if self.state.seats[seat.index()].hand.is_empty() {
                        self.interrupts.remove(0);
                        continue;
                    }
                    true
                }
                Interrupt::MayLockToFight { minion, acting, .. } => {
                    let v = &self.state.minions[minion.index()];
                    v.ready() && !v.locked && self.state.minions[acting.index()].ready()
                }
                Interrupt::MayMoveBlood { from, to, .. } => {
                    present(from) && present(to) && self.state.minions[from.index()].blood > 0
                }
                Interrupt::MayBurnForBlock { minion, .. }
                | Interrupt::MayDiscardForBlock { minion, .. } => present(minion),
                Interrupt::BoonAuction { .. } => true,
                Interrupt::LookPreySlot { of, .. } => {
                    !self.state.seats[of.index()].uncontrolled.is_empty()
                }
                Interrupt::HideOneCard { seat, .. } => {
                    self.state.seats[seat.index()].hand.len() > 1
                }
                Interrupt::MayDiscardToKeep { card, taker, .. } => {
                    self.state.cards[card.index()].present()
                        && !self.state.seats[taker.index()].ousted
                }
                Interrupt::MayReturnDiscards { .. } => true,
                Interrupt::MayBottomLooked { seat, minion, n } => {
                    present(minion)
                        && self.state.minions[minion.index()].blood >= n
                        && !self.state.seats[seat.index()].library.is_empty()
                }
                Interrupt::ReductionAtResolution { minion, .. }
                | Interrupt::ActionX { minion, .. }
                | Interrupt::NamedX { minion, .. } => {
                    self.action.as_ref().is_some_and(|a| a.acting == minion)
                }
                Interrupt::MayBurnInsteadOfUnlock { minion, card, .. } => {
                    let c = &self.state.cards[card.index()];
                    if !(c.present() && c.host == Some(minion)) {
                        self.interrupts.remove(0);
                        if self.state.minions[minion.index()].in_play {
                            self.unlock_minion(minion);
                        }
                        continue;
                    }
                    true
                }
                Interrupt::MayBurnWeapon { minion, .. } => !self.weapons_on(minion).is_empty(),
                Interrupt::MayBurnAllyForLocation { seat, location, .. } => {
                    if !self.state.cards[location.index()].present() {
                        self.interrupts.remove(0);
                        continue;
                    }
                    if self.location_guards(seat).is_empty() {
                        self.interrupts.remove(0);
                        self.burn_card_in_play(location);
                        continue;
                    }
                    true
                }
                Interrupt::MaySaveEmptyLocation {
                    seat,
                    location,
                    by,
                    entering,
                } => {
                    let loc = &self.state.cards[location.index()];
                    if !loc.present() || loc.counters > 0 {
                        let alive = loc.present();
                        self.interrupts.remove(0);
                        if entering && alive {
                            self.enter_library_contest(location);
                        }
                        continue;
                    }
                    if self.location_counter_savers(seat, location).is_empty() {
                        self.interrupts.remove(0);
                        match by {
                            Some(by) => self.burn_location_by_then(location, by, true),
                            None => self.burn_card_in_play(location),
                        }
                        continue;
                    }
                    true
                }
                Interrupt::CounterDestination { seat, filter } => {
                    !self.counter_destinations(seat, filter).is_empty()
                }
                Interrupt::BlockWouldSucceed { .. } => true,
                Interrupt::MaySetNextRange { .. } => {
                    self.combat.as_ref().is_some_and(|c| c.next_range_open())
                }
                Interrupt::DualFormKept { root, .. } => self.state.dual_set(root).len() > 1,
                Interrupt::AshToLibraryTop {
                    seat,
                    left,
                    filter,
                    discarded,
                    ..
                } => {
                    let heap = &self.state.seats[seat.index()];
                    let open = left > 0
                        && heap.ash.pairs().any(|(c, copy)| {
                            filter.matches(c) && (!discarded || heap.top_discards.0.contains(&copy))
                        });
                    if !open && discarded {
                        self.state.seats[seat.index()].top_discards.0.clear();
                    }
                    open
                }
                Interrupt::CutLibrary { seat } => self.state.seats[seat.index()].library.len() > 1,
                Interrupt::GiveCardTo { card, .. } => self.state.cards[card.index()].present(),
                Interrupt::BurnOrder { .. } => {
                    if self.burn_order_left().len() < 2 {
                        self.interrupts.remove(0);
                        self.burn_in_order(true);
                        if self.ousting.is_some() {
                            break;
                        }
                        continue;
                    }
                    true
                }
                Interrupt::CombatStandIn { card, replaced, .. } => {
                    let live = self.state.cards[card.index()].body.is_some_and(|o| {
                        let v = &self.state.minions[o.index()];
                        v.ready() && !v.locked
                    });
                    if !live && self.in_combat(replaced) {
                        self.interrupts.remove(0);
                        self.settle_rush_stand_in(replaced, None);
                        continue;
                    }
                    live
                }
                Interrupt::MayBurnBloodToPeek { minion, of, .. } => {
                    present(minion)
                        && self.state.minions[minion.index()].blood >= 1
                        && !self.state.seats[of.index()].ousted
                }
                Interrupt::MayPreventForBlood { minion, n, .. } => {
                    present(minion)
                        && self.state.minions[minion.index()].blood >= n
                        && self
                            .combat
                            .as_ref()
                            .is_some_and(|c| c.side_of_minion(minion).is_some())
                }
                Interrupt::Redraw { seat, minion, card } => {
                    self.redrawer(seat) == Some(minion)
                        && self.state.seats[seat.index()].hand.contains(&card)
                        && !self.state.seats[seat.index()].library.is_empty()
                }
                Interrupt::UncontrolledBlood {
                    seat,
                    clan,
                    older_than,
                    ..
                } => !self.uncontrolled_older(seat, clan, older_than).is_empty(),
                Interrupt::LockOrPay { card, .. } => self.state.cards[card.index()].present(),
                // The card gone before its effect resolves: nothing is due.
                Interrupt::PoolOrVampire { seat, card, .. } => {
                    !self.state.seats[seat.index()].ousted
                        && self.state.cards[card.index()].present()
                }
                Interrupt::PoolOrNoTransfers { seat, .. }
                | Interrupt::BloodOrPool { seat, .. }
                | Interrupt::ContestPayment { seat, .. } => !self.state.seats[seat.index()].ousted,
                Interrupt::PoolOrMinionBurned { seat, minion, .. } => {
                    !self.state.seats[seat.index()].ousted && present(minion)
                }
                Interrupt::LibraryToHand { seat, .. } => !self.state.seats[seat.index()].ousted,
                Interrupt::ResearchSearch { left, .. } => {
                    if left > 0 && !empty {
                        true
                    } else {
                        self.interrupts.remove(0);
                        self.shuffle_library(s);
                        continue;
                    }
                }
                Interrupt::PutFoundOn { seat, minion, card } => {
                    self.may_put_found_on(seat, minion, card)
                }
                Interrupt::CryptTopPick { seat, .. } => {
                    if self.state.seats[seat.index()].crypt.is_empty() {
                        self.interrupts.remove(0);
                        continue;
                    }
                    return;
                }
                Interrupt::CryptSearch { seat, .. } => {
                    if self.crypt_of_clan(front).is_empty() {
                        self.interrupts.remove(0);
                        self.shuffle_crypt(seat);
                        continue;
                    }
                    true
                }
                Interrupt::ChooseCircle { minion, .. } => {
                    self.state.minions[minion.index()].present()
                }
                Interrupt::CircleBlood { .. } | Interrupt::ChooseCardCircle { .. } => true,
                Interrupt::MoveClot { card, to, .. } => {
                    present(to) && self.state.cards[card.index()].counters > 0
                }
                Interrupt::ClotFate { minion, .. } => present(minion),
                Interrupt::AwardTrophy {
                    seat,
                    minion,
                    searched,
                } => present(minion) && !self.trophy_options(seat, minion, searched).is_empty(),
                Interrupt::TakeChosen { minion, card, .. } => {
                    present(minion) && self.state.cards[card.index()].present()
                }
                Interrupt::PoolToVampires { seat, .. } => !self.state.seats[seat.index()].ousted,
                Interrupt::BaseSearch { minion, .. } => {
                    let v = &self.state.minions[minion.index()];
                    v.present() && v.merged.is_none()
                }
                Interrupt::PreySlotToPool { of, transfers, .. } => {
                    (0..self.state.seats[of.index()].uncontrolled.len())
                        .any(|i| self.state.slot_gives_blood(of, i, transfers))
                }
                Interrupt::DistributeFrom {
                    seat,
                    from,
                    clan,
                    left,
                } => {
                    let v = &self.state.minions[from.index()];
                    if v.present()
                        && v.blood > 0
                        && left > 0
                        && !self.uncontrolled_of_clan(seat, clan).is_empty()
                    {
                        true
                    } else {
                        self.interrupts.remove(0);
                        if self.state.minions[from.index()].present() {
                            self.stage_contests(from);
                        }
                        continue;
                    }
                }
                Interrupt::BecomesAnarch { seat } => !self.untitled_vampires(seat).is_empty(),
                Interrupt::AnarchConvert {
                    seat,
                    convert,
                    chosen: None,
                    ..
                } => {
                    if !self.state.minions[convert.index()].in_play {
                        false
                    } else if self.converts(seat, convert).is_empty() {
                        self.interrupts.remove(0);
                        self.stage_contests(convert);
                        continue;
                    } else {
                        true
                    }
                }
                Interrupt::AnarchConvert { .. } => true,
                Interrupt::AshurPicks {
                    seat,
                    left,
                    to_library,
                } => {
                    if left > 0 && !self.state.seats[seat.index()].ash.is_empty() {
                        return;
                    }
                    self.interrupts.remove(0);
                    if to_library {
                        self.shuffle_library(seat);
                    }
                    continue;
                }
                Interrupt::SecretNumber { .. } | Interrupt::GuessNumber { .. } => true,
                Interrupt::Bid { .. } | Interrupt::TimeAuction { .. } => true,
                Interrupt::RemoveClanVampireOrBurn { card, .. } => {
                    self.state.cards[card.index()].present()
                }
                Interrupt::SearchEquipFor {
                    seat,
                    minion,
                    linked,
                } => {
                    if self.state.minions[minion.index()].present()
                        && !self.alastor_equipment(seat, minion, linked).is_empty()
                    {
                        true
                    } else {
                        self.interrupts.remove(0);
                        self.shuffle_library(seat);
                        continue;
                    }
                }
                Interrupt::MoveOffBurnedBearer { card, from, .. } => {
                    if !self.state.cards[card.index()].in_play {
                        false
                    } else if self.other_hosts(from).is_empty() {
                        self.interrupts.remove(0);
                        self.burn_card_in_play(card);
                        continue;
                    } else {
                        true
                    }
                }
                Interrupt::MoveCardToTitled { card, .. } => {
                    if !self.state.cards[card.index()].present() {
                        false
                    } else if self.titled_hosts(card).is_empty() {
                        self.interrupts.remove(0);
                        self.burn_card_in_play(card);
                        continue;
                    } else {
                        true
                    }
                }
                Interrupt::MoveForBlood {
                    payer, minion, n, ..
                } => {
                    let v = &self.state.minions[minion.index()];
                    let p = &self.state.minions[payer.index()];
                    v.present() && v.in_torpor && v.hostage == 0 && p.present() && p.blood >= n
                }
                Interrupt::GiveBlood {
                    seat,
                    from,
                    anarchs,
                } => {
                    let v = &self.state.minions[from.index()];
                    v.present()
                        && v.blood > 0
                        && !self.blood_recipients(seat, from, anarchs).is_empty()
                }
                Interrupt::BurnReplacement {
                    minion, to_torpor, ..
                } => match self.burn_replacements(minion)[..] {
                    [_, _, ..] => true,
                    [r] => {
                        self.interrupts.remove(0);
                        self.apply_burn_replacement(minion, r, to_torpor);
                        continue;
                    }
                    [] => {
                        self.interrupts.remove(0);
                        if present(minion) {
                            self.burn_minion_now(minion);
                        }
                        continue;
                    }
                },
                Interrupt::DiablerieEquipment {
                    diablerist,
                    victim,
                    diablerie,
                    ..
                } => {
                    if self.diablerie_equipment(diablerist, victim).is_empty() {
                        self.interrupts.remove(0);
                        self.taken_from_burns(diablerist, victim, diablerie);
                        continue;
                    }
                    true
                }
                Interrupt::MoveBetween {
                    seat,
                    from,
                    to,
                    blood_done,
                    second,
                    other_blood,
                    how,
                } => match to {
                    _ if !self.state.minions[from.index()].ready() => {
                        self.move_between_moved.clear();
                        false
                    }
                    None => !self.move_recipients(seat, from, how).is_empty(),
                    Some(to) if !self.state.minions[to.index()].ready() => {
                        self.move_between_moved.clear();
                        false
                    }
                    Some(_) if !blood_done => {
                        let cap = if second {
                            other_blood.min(self.state.minions[from.index()].blood)
                        } else {
                            self.state.minions[from.index()].blood
                        };
                        if cap == 0 {
                            self.interrupts[0] = Interrupt::MoveBetween {
                                seat,
                                from,
                                to,
                                blood_done: true,
                                second,
                                other_blood,
                                how,
                            };
                            continue;
                        }
                        true
                    }
                    Some(to) => {
                        if !self.movable_cards(from, to, how).is_empty() {
                            true
                        } else if !second {
                            self.interrupts[0] = Interrupt::MoveBetween {
                                seat,
                                from: to,
                                to: Some(from),
                                blood_done: false,
                                second: true,
                                other_blood,
                                how,
                            };
                            continue;
                        } else {
                            self.move_between_moved.clear();
                            false
                        }
                    }
                },
                Interrupt::PayOrBurn { card, .. } => self.state.cards[card.index()].present(),
                Interrupt::BloodOrBurned {
                    minion,
                    card: Some(c),
                    ..
                } => {
                    self.state.minions[minion.index()].in_play
                        && self.state.cards[c.index()].present()
                }
                Interrupt::LockOrDiscard { minion, .. }
                | Interrupt::BloodOrBurned { minion, .. } => {
                    self.state.minions[minion.index()].in_play
                }
                Interrupt::BloodOrCamarilla { minion, .. } => {
                    self.state.minions[minion.index()].in_play
                        && self.state.sect_of(minion) == Some(crate::crypt::Sect::Anarch)
                }
                Interrupt::NameActionDiscipline { minion, .. } => {
                    self.action.as_ref().is_some_and(|a| a.acting == minion)
                        && !self.state.others_superior_disciplines(minion).is_empty()
                }
                Interrupt::NamedOntoOrDamage { minion, .. } => present(minion),
                Interrupt::DamageVoterForBlood { minion, .. } => {
                    present(minion)
                        && self.state.minions[minion.index()].blood >= 1
                        && !self.against_voters().is_empty()
                }
                Interrupt::BloodOrNoStrike { minion, n, .. } => {
                    let in_combat = self
                        .combat
                        .as_ref()
                        .is_some_and(|c| c.side_of_minion(minion).is_some());
                    if in_combat && self.state.minions[minion.index()].blood < n {
                        self.interrupts.remove(0);
                        self.bar_strike_this_round(minion);
                        continue;
                    }
                    in_combat
                }
                Interrupt::BurnOverCapacity { host, .. } => {
                    self.over_capacity_burns(host).len() > 1
                }
                Interrupt::EntryBurn { ally, .. } => {
                    if self.state.minions[ally.index()].in_play
                        && self.entry_burn_options(s, ally).is_empty()
                    {
                        self.interrupts.remove(0);
                        self.burn_minion(ally);
                        continue;
                    }
                    self.state.minions[ally.index()].in_play
                }
            };
            if wait {
                return;
            }
            self.interrupts.remove(0);
        }
    }
}
