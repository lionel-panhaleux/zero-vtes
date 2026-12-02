//! Round transitions, free fights, combat close, Psyche!, and combat diablerie.

use super::{Bank, CombatNote, Range, Step};
use crate::actions::{ActionState, PsycheNext};
use crate::cards::{self, Effect};
use crate::game::{Engine, Flow};
use crate::ids::{MinionId, SeatId};
use crate::notes::{Cause, Rule, Source};
use crate::plays::ModeLayers;
use crate::state::{CardId, Expiry, Release, TimedStat};

impl Engine {
    /// After a combat effect that may have ousted a Methuselah: true when
    /// the game ended, the turn passed, or the combat ended (DESIGN §10).
    pub(crate) fn combat_ousts(&mut self) -> bool {
        if self.state.living() <= 1 {
            // Its `Ends` note flushes the deciding pair's held one.
            self.cut_combat();
            self.place_action_card();
            self.drop_action();
            self.flow = Flow::GameOver;
            return true;
        }
        if self.state.seats[self.state.active.index()].ousted {
            self.next_turn();
            return true;
        }
        // Suspended for a blood hunt: read as it resumes.
        if self
            .action
            .as_ref()
            .is_some_and(|a| a.hunt_in_combat.is_some())
        {
            return false;
        }
        let c = self.combat.as_ref().expect("combat context");
        if c.sides
            .iter()
            .any(|s| self.state.seats[s.seat.index()].ousted)
        {
            // A combatant's Methuselah ousted: the combat ends at once, no
            // end-of-round window; the action goes on without them.
            let st = &self.state;
            let a = self.action.as_mut().expect("action context");
            a.order.retain(|s| !st.seats[s.index()].ousted);
            self.end_combat();
            return true;
        }
        false
    }

    /// The combat's acting side re-read (`GameState::combat_order`): with
    /// Nar-Sheptha gone, the acting minion is the usual one again at once,
    /// for the rest of the combat (ANK 20211022). Read where no step names
    /// a side: as such a step advances, after each pair of strikes, as a
    /// round begins.
    pub(super) fn reorder_combat(&mut self) {
        let natural = self.combat.as_ref().expect("combat context").natural;
        let order = self.state.combat_order(natural[0], natural[1]);
        let c = self.combat.as_mut().expect("combat context");
        if c.sides[0].minion != order[0] {
            // Everything indexed by side follows it.
            c.sides.swap(0, 1);
            c.anathema_seen.swap(0, 1);
            c.start_blood.swap(0, 1);
            let flip = |i: &mut usize| *i = 1 - *i;
            c.last_maneuver.iter_mut().for_each(flip);
            c.last_press.iter_mut().for_each(flip);
            c.press_toll.iter_mut().for_each(flip);
            if let Some((i, _)) = c.held_strike.as_mut() {
                flip(i);
            }
            if let Some((_, i, _, _)) = c.coordinate.as_mut() {
                flip(i);
            }
            for (_, t) in &mut c.traps {
                if let Some((i, _)) = t.as_mut() {
                    flip(i);
                }
            }
            let first = c.sides[0].seat;
            if let Some(k) = c.ring.iter().position(|&s| s == first) {
                c.ring.rotate_left(k);
            }
            self.state.combatants = Some(order);
        }
    }

    pub(crate) fn new_round(&mut self) {
        self.round_end_counters();
        // The combat continues: after-combat effects are lost (RTR
        // 20020501).
        self.discard_held(true);
        for m in &mut self.state.minions {
            m.timed.retain(|&(_, until, _)| until != Expiry::Round);
        }
        self.reorder_combat();
        // Frenzy: its round's equipment bar lifted.
        let c = self.combat.as_ref().expect("combat context");
        let lifted: Vec<MinionId> = c
            .sides
            .iter()
            .filter(|s| s.no_equipment_round && !s.no_equipment && !s.frenzy_no_equipment)
            .map(|s| s.minion)
            .collect();
        self.state.equipment_barred.retain(|m| !lifted.contains(m));
        let c = self.combat.as_mut().expect("combat context");
        c.round_press = false;
        c.prev_close = c.range == Range::Close;
        c.round += 1;
        c.pair = 0;
        c.placed_this_round.clear();
        c.stolen_this_round.clear();
        // Rötschreck's torpor is lost as the combat continues (RTR
        // 20020501): the card stays, and so does its unlock ban.
        c.rotschreck = None;
        // Relentless Pursuit [POT]: another round started.
        for s in &mut c.sides {
            let n = std::mem::take(&mut s.hand_size_next_round);
            if n > 0 {
                self.state.seats[s.seat.index()].timed.add(
                    TimedStat::HandSize,
                    Expiry::Combat,
                    n as i8,
                );
            }
        }
        for s in &mut c.sides {
            s.new_round();
        }
        // Petaniqua: each round after the first, her opponent's damage
        // before range, staged with the round's others (ANK 20170930).
        let env = [0, 1].map(|i| {
            self.state
                .printed_mod(
                    c.sides[i].minion,
                    crate::cards::Stat::EnvironmentalBeforeRangeAfterFirstRound,
                    crate::state::PrintedCtx::default(),
                )
                .max(0) as u8
        });
        for i in 0..2 {
            c.sides[1 - i].pre_range_environmental += env[i];
        }
        c.retainer_picks.clear();
        // The next round's range, its first setter's (PIB 20120214).
        let next = c.next_round_range.take();
        let set = c.each_round_range.or(c.default_range).or(next);
        let default = if c.long_by_default {
            Range::Long
        } else {
            Range::Close
        };
        c.range = set.unwrap_or(default);
        c.range_set = set.is_some();
        c.range_by_default = false;
        c.only_hand_strikes = std::mem::take(&mut c.next_round_hand_only);
        c.last_maneuver = None;
        c.last_press = None;
        c.press_continue = false;
        c.round_over = false;
        c.continued = false;
        c.free_fight_ending = false;
        c.played_last_round = std::mem::take(&mut c.played_round);
        c.card_played_round = false;
        c.abilities_used_round.clear();
        // After-combat riders are lost when the combat continues (spec
        // §4.9.2).
        if let Some(a) = self.action.as_mut() {
            a.drop_continuations();
        }
        c.fresh_window(Step::BeforeRange);
    }

    /// "End a combat" outside strike resolution (Saulot's Guiding Wisdom):
    /// no strike resolves nor prevention, the end-of-round window still
    /// opens (advanced rules §4.7.2, §4.9).
    pub(crate) fn end_combat_now(&mut self) {
        let before_range = self
            .combat
            .as_ref()
            .is_some_and(|c| c.step == Step::BeforeRange);
        let pre_range = before_range
            && self.combat.as_ref().is_some_and(|c| {
                c.sides
                    .iter()
                    .any(|s| s.pre_range > 0 || s.pre_range_environmental > 0)
            });
        // Ended before range is determined: Weather Control's damage still
        // lands (LSJ 19971110, ANK 20190725), and the combatants' (Outside
        // the Hourglass; ANK 20180104), the weather then with the
        // before-range step's close.
        if before_range && !pre_range && self.weather_damage() {
            return;
        }
        self.discard_held(false);
        let c = self.combat.as_mut().expect("combat context");
        c.round_over = true;
        c.press_continue = false;
        for s in &mut c.sides {
            s.set_strike(None);
            s.committed = None;
            s.committed_ability = None;
            s.committed_range_set = false;
            s.additional = 0;
        }
        if pre_range && self.stage_pre_range_damage() {
            return;
        }
        let c = self.combat.as_mut().expect("combat context");
        c.fresh_window(Step::EndOfRound);
    }

    /// The weapons in play on `m` (Target Hand's "a weapon he or she has").
    pub(crate) fn weapons_on(&self, m: MinionId) -> Vec<CardId> {
        (0..self.state.cards.len())
            .map(|k| CardId(k as u32))
            .filter(|&id| {
                let c = &self.state.cards[id.index()];
                c.present() && c.host == Some(m) && cards::is_weapon(c.card)
            })
            .collect()
    }

    /// Haven Hunting: both combatants ready, an Anarch among them, no
    /// combat queued (RTR 20020501): the end waits for its controller.
    fn offer_new_combat(&mut self) -> bool {
        let Some(c) = self.combat.as_ref() else {
            return false;
        };
        let st = &self.state;
        if c.psyche
            || c.coordinate.is_some()
            || c.redirect.is_some()
            || c.illusion.is_some()
            || !c.both_ready(st)
        {
            return false;
        }
        let hook = crate::cards::Hook::OwnAnarchCombatEnded;
        let offer = (0..2).filter(|&i| !c.again_asked[i]).find_map(|i| {
            let s = &c.sides[i];
            (st.sect_of(s.minion) == Some(crate::crypt::Sect::Anarch))
                .then(|| self.fired_riders(hook, &crate::plays::HookAt::of(s.seat)))
                .and_then(|r| r.into_iter().next())
                .map(|(card, _)| (i, s.seat, card))
        });
        let Some((i, seat, card)) = offer else {
            return false;
        };
        self.combat.as_mut().expect("combat context").again_asked[i] = true;
        self.interrupts
            .push(crate::draws::Interrupt::MayNewCombat { seat, card });
        true
    }

    /// Free Fight's swap offered: before range once a round, or as its
    /// player's combatant left the ready region (`ending`) while the other
    /// is still ready, at the round's end only if a press continued the
    /// combat. True when asked.
    pub(super) fn offer_free_fight(&mut self, ending: bool) -> bool {
        let Some(c) = self.combat.as_ref() else {
            return false;
        };
        if ending && (c.free_fight_ending || c.psyche) {
            return false;
        }
        let st = &self.state;
        let due = c.free_fight.iter().position(|(seat, _, asked)| {
            let Some(i) = c.side_of(*seat) else {
                return false;
            };
            let gone = !st.minions[c.sides[i].minion.index()].ready();
            let other_ready = st.minions[c.sides[1 - i].minion.index()].ready();
            // Owner, rules-qa 124.89.
            let goes_on = c.step != Step::EndOfRound || c.continued || c.press_continue;
            !st.seats[seat.index()].ousted
                && if ending {
                    gone && other_ready && goes_on
                } else {
                    *asked != c.round && !c.round_over
                }
                && self
                    .free_fighters(*seat)
                    .iter()
                    .any(|&m| m != c.sides[i].minion && st.minions[m.index()].ready())
        });
        let Some(k) = due else {
            return false;
        };
        let c = self.combat.as_mut().expect("combat context");
        let seat = c.free_fight[k].0;
        if ending {
            c.free_fight_ending = true;
        } else {
            c.free_fight[k].2 = c.round;
        }
        self.interrupts.push(crate::draws::Interrupt::MinionOf {
            seat,
            of: seat,
            purpose: crate::draws::MinionPurpose::BecomeCombatant { ending },
        });
        true
    }

    /// The Blood Brothers `seat`'s Free Fight locked, its combatant aside.
    pub(crate) fn free_fighters(&self, seat: SeatId) -> Vec<MinionId> {
        let Some(c) = self.combat.as_ref() else {
            return Vec::new();
        };
        let now = c.side_of(seat).map(|i| c.sides[i].minion);
        c.free_fight
            .iter()
            .filter(|(s, ..)| *s == seat)
            .flat_map(|(_, ms, _)| ms.iter().copied())
            .filter(|&m| Some(m) != now)
            .collect()
    }

    /// `m` becomes `seat`'s combatant, the combat going on: a fresh side
    /// with its own per-combat bonuses (`swap_combatant`), the old
    /// combatant's combat effects its own (rules-qa Batch 124).
    pub(crate) fn become_combatant(&mut self, seat: SeatId, m: MinionId) {
        let Some(i) = self.combat.as_ref().expect("combat context").side_of(seat) else {
            return;
        };
        self.swap_combatant(i, m);
        let c = self.combat.as_mut().expect("combat context");
        // Free Fight [SAN]: its own press, this round (TOM 19960521).
        let round = c.round;
        if let Some(k) = c
            .free_fight_presses
            .iter()
            .position(|&(b, r)| b == m && r == round)
        {
            c.free_fight_presses.remove(k);
            c.sides[i].bank(Bank::Presses, &[]);
        }
    }

    /// A vampire may enter combat with the opposing minion as this combat
    /// of its controller's clanmate ends (Marie-Pierre; ANK 20180928-2: after
    /// "would end" effects, before after-combat ones): the end waits for
    /// the answer.
    fn offer_join_combat(&mut self) -> bool {
        let Some(c) = self.combat.as_ref().filter(|c| {
            !c.join_asked
                && !c.psyche
                && c.coordinate.is_none()
                && c.redirect.is_none()
                && c.illusion.is_none()
        }) else {
            return false;
        };
        let st = &self.state;
        let mut offer = None;
        for i in 0..2 {
            let (seat, fought) = (c.sides[i].seat, c.sides[i].minion);
            let opposing = c.sides[1 - i].minion;
            if st.seats[seat.index()].ousted
                || st.seats[c.sides[1 - i].seat.index()].ousted
                || !st.minions[opposing.index()].ready()
            {
                continue;
            }
            for m in st.minions_of(seat) {
                let v = &st.minions[m.index()];
                if m == fought || !v.ready() || v.locked {
                    continue;
                }
                let joins = self
                    .printed_riders(m, crate::cards::Hook::OwnClanCombatEnded, None)
                    .iter()
                    .flat_map(|r| r.effects)
                    .any(|e| {
                        matches!(*e, Effect::MayJoinCombat(clan)
                        if st.minions[fought.index()].clan() == Some(clan))
                    });
                if joins && offer.is_none() {
                    offer = Some((seat, m, i));
                }
            }
        }
        self.combat.as_mut().expect("combat context").join_asked = true;
        let Some((seat, minion, side)) = offer else {
            return false;
        };
        self.interrupts
            .push(crate::draws::Interrupt::MayJoinCombat {
                seat,
                minion,
                side: side as u8,
            });
        true
    }

    /// Combat over: back to the action's after-combat window (a combat
    /// begun at resolution then to after resolution, rules-qa 17.3).
    pub(crate) fn end_combat(&mut self) {
        // A diablerie made in the combat, the combat ended before its steps
        // (an oust settled first): they come first.
        if let Some((d, v)) = self.combat.as_mut().and_then(|c| c.diablerized.take()) {
            if self.suspend_for_hunt(d, v, true) {
                return;
            }
        }
        // Minor Boon: played after the combat ends (RTR 19950509-2), before
        // anything it ends with.
        if self.torpor_holds_combat_end() {
            return;
        }
        if self.offer_free_fight(true) || self.offer_new_combat() || self.offer_join_combat() {
            return;
        }
        // "After combat with Amelia, the opposing minion burns 1 blood or
        // life."
        if let Some(c) = self.combat.as_ref() {
            let pairs = [
                (c.sides[0].minion, c.sides[1].minion),
                (c.sides[1].minion, c.sides[0].minion),
            ];
            for (m, o) in pairs {
                let n = self.state.printed_mod(
                    m,
                    cards::Stat::AfterCombatOpponentBurns,
                    crate::state::PrintedCtx::default(),
                );
                // Jason: the vampire blocking him.
                let jason = self.action.as_ref().is_some_and(|a| {
                    a.acting == m
                        && a.blocker == Some(o)
                        && self.state.minions[o.index()].is_vampire()
                });
                let n = n + if jason {
                    self.state.printed_mod(
                        m,
                        cards::Stat::BlockerBurnsAfterBlockedCombat,
                        crate::state::PrintedCtx::default(),
                    )
                } else {
                    0
                };
                let printed = Cause::Effect(crate::notes::Source::Minion(m));
                if n > 0
                    && self.state.minions[o.index()].present()
                    && self.caused(printed, |e| e.state.burn_blood_or_life(o, n as u8))
                {
                    self.lifeless(o);
                }
            }
            // Caiaphas Smith: "Any vampire blocking Caiaphas is burned
            // after the combat", torpid too.
            let burned: Vec<(MinionId, CardId)> = pairs
                .iter()
                .filter_map(|&(m, o)| {
                    let st = &self.state;
                    let blocked = self
                        .action
                        .as_ref()
                        .is_some_and(|a| a.acting == m && a.blocker == Some(o));
                    let by = st
                        .borne(m)
                        .find(|l| l.modifier == cards::Modifier::BlockingVampireBurnedAfterCombat)?
                        .source;
                    (blocked && st.minions[o.index()].is_vampire() && st.minions[o.index()].in_play)
                        .then_some((o, by))
                })
                .collect();
            for (o, by) in burned {
                let cause = Cause::Effect(crate::notes::Source::Card(by));
                self.caused(cause, |e| e.burn_minion(o));
            }
        }
        // Escaped Mental Patient: burned in the combat, by its opponent
        // (advanced rules §5.4.1: FBI Special Affairs Division counts it,
        // LSJ 20100527), past any save ending the combat (LSJ 20070507).
        let at_end = self
            .combat
            .as_mut()
            .map_or(Vec::new(), |c| std::mem::take(&mut c.burn_self_at_end));
        for m in at_end {
            if !self.state.minions[m.index()].in_play {
                continue;
            }
            let c = self.combat.as_mut().expect("combat context");
            if let Some(by) = c.opponent_of(m) {
                let owner = self.state.minions[m.index()].owner;
                c.burned_minions.push((by, owner));
                self.burned_by(by, m);
            }
            self.burn_minion(m);
        }
        let stand_ins = self
            .combat
            .as_mut()
            .map_or(Vec::new(), |c| std::mem::take(&mut c.stand_ins));
        for id in stand_ins {
            self.burn_card_in_play(id);
        }
        self.burn_poisoned();
        self.close_combat();
    }

    /// A diablerie made in the combat (Amaranth's, Liquefy [VIC]'s), its
    /// own steps done: the cards played on it and its blood hunt follow at
    /// once, the combat suspended (owner, 2026-11-11: rules-qa 113.10),
    /// `ending` it once over. Whether it was (none once the diablerist left
    /// play).
    pub(crate) fn suspend_for_hunt(&mut self, d: MinionId, v: MinionId, ending: bool) -> bool {
        if !self.state.minions[d.index()].in_play {
            return false;
        }
        let a = self.action.as_mut().expect("action context");
        a.hunt_in_combat = Some((a.state, ending));
        self.after_diablerie(d, v);
        true
    }

    /// Before any decision: a diablerie made in the combat, what it asked
    /// settled, the combat at rest between its steps.
    pub(crate) fn settle_combat_diablerie(&mut self) {
        let settled =
            self.interrupts.is_empty() && self.ousting.is_none() && !self.answer_pending();
        if !settled || !matches!(self.flow, Flow::Combat) {
            return;
        }
        if let Some((d, v)) = self.combat.as_mut().and_then(|c| c.diablerized.take()) {
            self.suspend_for_hunt(d, v, false);
        }
    }

    /// The suspended combat's blood hunt over, or none called: back into
    /// the combat where it was, a combatant's Methuselah ousted meanwhile
    /// ending it. Whether one was suspended.
    pub(crate) fn resume_hunted_combat(&mut self) -> bool {
        let Some((state, ending)) = self.action.as_mut().and_then(|a| a.hunt_in_combat.take())
        else {
            return false;
        };
        self.action.as_mut().expect("the action").state = state;
        self.flow = Flow::Combat;
        let held = self
            .combat
            .as_mut()
            .map_or(Vec::new(), |c| std::mem::take(&mut c.after_hunt_damage));
        for (m, n, aggravated, by) in held {
            if self.state.minions[m.index()].present() {
                let by = crate::notes::Cause::Effect(crate::notes::Source::Minion(by));
                self.caused(by, |e| e.damage_out_of_combat(m, n, aggravated));
            }
        }
        if !self.combat_ousts() && ending {
            self.end_combat();
        }
        true
    }

    /// A combat cut short with its action (its Methuselah ousted), ended as
    /// told.
    pub(crate) fn cut_combat(&mut self) {
        if let Some(c) = self.combat.take() {
            self.note(CombatNote::Ends {
                minions: c.sides.each_ref().map(|s| s.minion),
            });
            for &id in &c.stand_ins {
                self.burn_card_in_play(id);
            }
            self.persisted_to_torpor(c.sides.each_ref().map(|s| s.minion));
            self.record_combat_outcome(&c);
        }
        self.state.leave_combat();
    }

    /// Undead Persistence: to torpor now that the combat ended, a new
    /// combat past (LSJ 20030214).
    pub(crate) fn persisted_to_torpor(&mut self, combatants: [MinionId; 2]) {
        for m in combatants {
            let v = &mut self.state.minions[m.index()];
            if std::mem::take(&mut v.torpor_after_combat) && v.ready() {
                self.minions_to_torpor(&[m]);
            }
        }
    }

    /// The Crimson Sentinel: the round over, a counter on each weapon whose
    /// strike landed in it, still in play.
    fn round_end_counters(&mut self) {
        let due = self
            .combat
            .as_mut()
            .map_or(Vec::new(), |c| std::mem::take(&mut c.round_end_counters));
        for w in due {
            if self.state.cards[w.index()].present() {
                self.state.cards[w.index()].counters += 1;
            }
        }
    }

    fn close_combat(&mut self) {
        self.round_end_counters();
        let mut ended = self.combat.take();
        for s in ended.iter().flat_map(|c| c.sides.iter()) {
            self.state.minions[s.minion.index()].as_vampire_spent = false;
        }
        if let (Some(c), Some(a)) = (&ended, self.action.as_mut()) {
            a.combat_rounds = a.combat_rounds.saturating_add(c.round);
            a.combat_played = c.played_cards.clone();
            a.action_combat_played
                .extend(c.played_cards.iter().copied());
        }
        // Yawp Court reads the acting vampire as the combat ends, before a
        // Rötschreck's torpor (LSJ 20080821).
        let acting_ready = self
            .action
            .as_ref()
            .is_some_and(|a| self.state.minions[a.acting.index()].ready());
        if let Some(c) = &ended {
            self.note(CombatNote::Ends {
                minions: c.sides.each_ref().map(|s| s.minion),
            });
            // Expiate unspent: a conviction a copy as the combat ends.
            for s in c.sides.iter().filter(|s| s.expiate > 0 && !s.expiated) {
                let held = self.state.convictions(s.minion).len();
                let n = (s.expiate as usize).min(held) as u8;
                if n > 0 && self.state.minions[s.minion.index()].present() {
                    self.interrupts
                        .push(crate::draws::Interrupt::BurnConvictions {
                            seat: s.seat,
                            minion: s.minion,
                            n,
                        });
                }
            }
        }
        // "Do not replace until after combat" (Lam Into): before a new
        // combat Psyche! queued too (LSJ 20001122).
        self.release_held(Release::AfterCombat);
        // Mind of a Killer: burned after a combat involving its host.
        for s in ended.iter().flat_map(|c| c.sides.iter()) {
            let m = s.minion;
            let on = |c: &crate::state::CardInPlay| c.host == Some(m);
            for (id, r) in
                self.fired_riders(cards::Hook::HostCombatEnded, &crate::plays::HookAt::on(&on))
            {
                for &e in r.effects {
                    self.apply_rider_effect(id, e, cards::Hook::HostCombatEnded);
                }
            }
        }
        // Horrid Reality: its weapon wherever it is, still in play (LSJ
        // 20001019), before the illusion leaves (LSJ 20040211), a new combat
        // queued or not (LSJ 20020313).
        for (id, back) in ended.iter().flat_map(|c| c.end_fate.clone()) {
            if self.state.cards[id.index()].in_play {
                if back {
                    self.shuffle_into_library(id);
                } else {
                    self.burn_card_in_play(id);
                }
            }
        }
        // Illusions of the Kindred: its vampire removed from the game, a
        // burned one left in the ash heap (PIB 20110810).
        for m in ended.iter().flat_map(|c| c.remove_at_end.clone()) {
            if self.state.minions[m.index()].in_play {
                self.remove_from_game(m);
            }
        }
        // Violet Tremain: for good (never below 1, LSJ 20000825), in torpor
        // too, a Psyche! combat next or not (LSJ 20020915).
        for (m, by) in ended.iter().flat_map(|c| c.shrink_at_end.clone()) {
            if self.state.minions[m.index()].in_play {
                self.caused(Cause::Effect(Source::Minion(by)), |e| {
                    e.state.minions[m.index()].capacity_less += 1
                });
            }
        }
        // Darkness Within: half the blood, rounded up, to its vampire; the
        // card burned with the rest, a new combat next too.
        for (id, to) in ended.iter().flat_map(|c| c.drains.clone()) {
            let n = std::mem::take(&mut self.state.cards[id.index()].counters).div_ceil(2);
            if self.state.minions[to.index()].present() {
                self.caused(Cause::Effect(Source::Card(id)), |e| {
                    e.state.gain_blood(to, n)
                });
            }
            if self.state.cards[id.index()].present() {
                self.burn_card_in_play(id);
            }
        }
        // Psyche! [CEL]: the new combat, both minions ready; this one's
        // after-combat effects lost, continuations included (RTR 20020501),
        // not its unlocks (LSJ 19980109).
        // Its natural order: Nar-Sheptha's re-read in the new combat.
        if let Some(c) = ended.as_ref().filter(|c| c.psyche) {
            let [x, y] = c.natural;
            let ready = |m: MinionId| self.state.minions[m.index()].ready();
            if ready(x) && ready(y) {
                if let Some(a) = self.action.as_mut() {
                    a.drop_continuations();
                    a.last_combat = Some([x, y]);
                    a.last_combat_inflicted.clear();
                    a.fought([x, y]);
                }
                let (at_resolution, after_resolution, queued, yawp) =
                    (c.at_resolution, c.after_resolution, c.queued, c.yawp);
                self.record_combat_outcome(c);
                self.state.leave_combat();
                let next = PsycheNext {
                    pair: [x, y],
                    at_resolution,
                    after_resolution,
                    queued,
                    yawp,
                };
                // A window before the new combat (rules-qa 88.10).
                if self.facing_acting(x, y) {
                    let a = self.action.as_mut().expect("action context");
                    a.psyche_next = Some((next, a.state));
                    a.state = ActionState::QueuedCombat;
                    a.fresh_window();
                    self.flow = Flow::Action;
                    return;
                }
                self.settle_hand_rises();
                self.begin_psyche_combat(next);
                return;
            }
        }
        // Coordinate Attacks, Follow the Alpha: the actor locks and enters
        // combat with the opposing minion, still ready, barred as the card
        // says in the first round.
        if let Some((c, (m, i, maneuver, bar))) =
            ended.as_ref().and_then(|c| c.coordinate.map(|k| (c, k)))
        {
            let opposing = c.sides[1 - i].minion;
            let ready = |m: MinionId| self.state.minions[m.index()].ready();
            if ready(m)
                && ready(opposing)
                && !self.state.minions[m.index()].locked
                && !self.state.sworn_apart(m, opposing)
                && !self.state.barred_from_new_combat(m)
                && !self.state.barred_from_new_combat(opposing)
            {
                let at_resolution = c.at_resolution;
                self.record_combat_outcome(c);
                self.state.leave_combat();
                self.settle_hand_rises();
                self.state.minions[m.index()].locked = true;
                let (x, y) = if i == 0 { (m, opposing) } else { (opposing, m) };
                self.begin_combat(x, y, at_resolution);
                let n = self.combat.as_mut().expect("the new combat");
                n.held_at_block.clear();
                match bar {
                    crate::cards::FirstRoundBar::StrikeCards if !c.joined => {
                        n.sides[1 - i].no_strike_cards_round = Some(1)
                    }
                    crate::cards::FirstRoundBar::StrikeCards => {}
                    crate::cards::FirstRoundBar::Maneuvers => {
                        n.sides[1 - i].no_maneuver_round = Some(1)
                    }
                }
                if maneuver {
                    n.sides[i].maneuvers += 1;
                }
                return;
            }
        }
        // Illusions of the Kindred: the crypt's bottom card, its blood before
        // its entry effects (ANK 20240724), in combat with the opposing
        // minion still ready, its player's own vampire need not be (ANK
        // 20180104); an imbued enters incapacitated (LSJ 20060323), no
        // combat; with none, it leaves as the action ends (LSJ 19991110).
        if let Some((c, (seat, i, full))) = ended.as_ref().and_then(|c| c.illusion.map(|k| (c, k)))
        {
            let opposing = c.sides[1 - i].minion;
            let at_resolution = c.at_resolution;
            let crypt = &mut self.state.seats[seat.index()].crypt;
            let bottom = (!crypt.is_empty()).then(|| crypt.take(0));
            if let Some((card, copy)) = bottom {
                let printed = &crate::crypt::CRYPT[card as usize];
                let blood = match (printed.imbued, full) {
                    (true, _) => 0,
                    (false, true) => printed.capacity,
                    (false, false) => printed.capacity / 2,
                };
                let m = self.add_minion(seat, card, blood, false);
                let v = &mut self.state.minions[m.index()];
                v.copy = crate::copies::Untracked(copy);
                v.incapacitated |= printed.imbued;
                self.state.illusions.0.push(m);
                self.vampire_entered(seat, m, card, false);
                let ready = |m: MinionId| self.state.minions[m.index()].ready();
                if ready(m)
                    && ready(opposing)
                    && !self.state.sworn_apart(m, opposing)
                    && !self.state.barred_from_new_combat(opposing)
                {
                    self.record_combat_outcome(c);
                    self.state.leave_combat();
                    self.settle_hand_rises();
                    let (x, y) = if i == 0 { (m, opposing) } else { (opposing, m) };
                    self.begin_combat(x, y, at_resolution);
                    let n = self.combat.as_mut().expect("the new combat");
                    n.held_at_block.clear();
                    n.remove_at_end.push(m);
                    return;
                }
                self.action
                    .as_mut()
                    .expect("an action")
                    .remove_at_end
                    .push(m);
            }
        }
        // Blissful Agony [VAL]: the opposing vampire, still ready, enters
        // combat with the chosen minion, still ready, going first (LSJ
        // 20011214-3, LSJ 20100604-1).
        if let Some((c, (m, i))) = ended.as_ref().and_then(|c| c.redirect.map(|k| (c, k))) {
            let opposing = c.sides[1 - i].minion;
            let ready = |m: MinionId| self.state.minions[m.index()].ready();
            if ready(m)
                && ready(opposing)
                && !self.state.sworn_apart(m, opposing)
                && !self.state.barred_from_new_combat(m)
                && !self.state.barred_from_new_combat(opposing)
            {
                let at_resolution = c.at_resolution;
                self.record_combat_outcome(c);
                self.state.leave_combat();
                self.settle_hand_rises();
                self.begin_combat(opposing, m, at_resolution);
                let n = self.combat.as_mut().expect("the new combat");
                n.held_at_block.clear();
                return;
            }
        }
        // The combat Hedonism queued begins as this one ends (`after_combat`).
        if let Some(c) = ended
            .as_mut()
            .filter(|c| !c.after_resolution && !c.queued && c.yawp.is_none())
        {
            if self.queued_combat_follows() {
                c.lose_after_combat_effects(true);
            }
        }
        // FBI Special Affairs Division: its unpreventable environmental
        // damage to the acting vampire after the combat; enough counters,
        // burned.
        let fbi = ended.as_ref().map_or(0, |c| c.fbi_damage);
        if fbi > 0 {
            let acting = ended
                .as_ref()
                .zip(self.action.as_ref())
                .map(|(c, a)| c.acting_in(a));
            if let Some(acting) = acting {
                if self.state.minions[acting.index()].present() {
                    let by = match ended.as_ref().and_then(|c| c.fbi_card) {
                        Some(f) => Source::Card(f),
                        None => Source::Rule(Rule::Strikes),
                    };
                    self.caused(Cause::Effect(by), |e| {
                        e.damage_out_of_combat(acting, fbi, false)
                    });
                }
            }
            if let Some((f, _, burn_at)) = self.state.ally_burned_in_combat() {
                if self.state.cards[f.index()].counters >= burn_at {
                    self.burn_card_in_play(f);
                }
            }
        }
        if let Some(c) = &ended {
            self.persisted_to_torpor(c.sides.each_ref().map(|s| s.minion));
        }
        // Rötschreck: locked and sent to torpor now that combat ended.
        if let Some(t) = ended.as_ref().and_then(|c| c.rotschreck) {
            if self.state.minions[t.index()].ready() {
                self.state.minions[t.index()].locked = true;
                self.minions_to_torpor(&[t]);
            }
        }
        // Who fought, for "after a combat involving this vampire ends"
        // (Monster).
        if let (Some(c), Some(a)) = (ended.as_ref(), self.action.as_mut()) {
            a.last_combat = Some(c.natural);
            a.last_combat_inflicted = c
                .sides
                .iter()
                .filter(|s| s.inflicted_combat > 0)
                .map(|s| s.minion)
                .collect();
            a.fought(c.natural);
            a.last_contracts = c.contracts.clone();
        }
        // Mummify: "goes into torpor; put this card on the vampire", in
        // that order; an ally so sent burns (LSJ 20100413).
        for m in ended.iter().flat_map(|c| c.torpor_after_combat.clone()) {
            if self.state.minions[m.index()].ready() {
                self.minions_to_torpor(&[m]);
            }
        }
        // "After combat ends, put this card on this vampire" (Pass Through
        // Shadow [OBL]).
        for h in ended.iter().flat_map(|c| c.after_combat.clone()) {
            self.place_held(h, h.minion);
        }
        // Catatonic Fear [PRE]: the vampire's damage, after combat, so no
        // combat card prevents it (LSJ 20010205; RTR 19970630).
        // Its striker's printed aggravation too, read as it lands: Samuel
        // Haight's Riposte on Selena (rules-qa 77.23, corrected).
        for (m, n, from, preventable) in ended.iter().flat_map(|c| c.after_combat_damage.clone()) {
            if self.state.minions[m.index()].present() {
                // Not "in combat" (advanced rules §4.4.3): printed text only.
                let aggravated = self.state.inflicts_aggravated_on(from, m, false);
                let strike = Cause::Effect(Source::Minion(from));
                self.caused(strike, |e| {
                    if preventable {
                        e.damage_out_of_combat_preventable(m, n, aggravated)
                    } else {
                        e.damage_out_of_combat(m, n, aggravated)
                    }
                });
            }
        }
        // Mariel, Lady Thunder: the retainers the combatants have now; an
        // immunity still holds (advanced rules §4.5.5).
        for (m, n, from) in ended
            .iter()
            .flat_map(|c| c.after_combat_retainer_damage.clone())
        {
            let retainers: Vec<CardId> = (0..self.state.cards.len())
                .map(|i| CardId(i as u32))
                .filter(|&r| {
                    let c = &self.state.cards[r.index()];
                    c.present()
                        && c.host == Some(m)
                        && self.state.is_retainer(r)
                        && !self.state.retainer_immune_non_aggravated(r)
                })
                .collect();
            let by = Cause::Effect(Source::Minion(from));
            for r in retainers {
                self.caused(by, |e| e.retainer_loses_life(r, n));
            }
        }
        // Kiss of Cathari [OBF]/[PRE]: locked again if it unlocked during
        // the combat (LSJ 20040601), and it does not unlock next time.
        // Oubliette [OBT]: an ally with no life left is burned.
        for (m, n, from) in ended.iter().flat_map(|c| c.after_combat_burn.clone()) {
            if self.state.minions[m.index()].present() {
                let strike = Cause::Effect(Source::Minion(from));
                self.caused(strike, |e| e.state.burn_blood(m, n));
                let v = &self.state.minions[m.index()];
                if v.is_ally() && v.blood == 0 {
                    self.lifeless(m);
                }
            }
        }
        // Mercy for the Weak: torpid or not (RTR 19970630).
        for (m, n, by) in ended.iter().flat_map(|c| c.after_combat_blood.clone()) {
            if self.state.minions[m.index()].present() {
                self.caused(Cause::Effect(by), |e| e.state.gain_blood(m, n));
            }
        }
        // Save Face, Imposing Phantasm: a minion still ready, whoever
        // controls it now (ANK 20220525).
        for (m, n, lost, by) in ended.iter().flat_map(|c| c.after_combat_gain.clone()) {
            let gain = if lost {
                ended
                    .iter()
                    .flat_map(|c| c.sides.iter())
                    .find(|s| s.minion == m)
                    .map_or(0, |s| s.combat_lost.saturating_sub(n))
            } else {
                n
            };
            if gain > 0 && self.state.minions[m.index()].ready() {
                self.caused(Cause::Effect(by), |e| e.state.gain_blood(m, gain));
            }
        }
        // Legacy of Power: together, an ally untouched (RTR 19960112).
        if let Some(c) = ended.as_ref().filter(|c| c.torpor_after) {
            let st = &self.state;
            let sent: Vec<MinionId> = c
                .sides
                .iter()
                .map(|s| s.minion)
                .filter(|&m| st.minions[m.index()].ready() && st.minions[m.index()].is_vampire())
                .collect();
            if !sent.is_empty() {
                self.minions_to_torpor(&sent);
            }
        }
        // Serpent's Numbing Kiss [PRE][SER]: the blood burned is mandatory
        // (ANK 20180420-2); locked again if unlocked meanwhile (LSJ
        // 20040601).
        for (h, on, blood, lock, only_one) in ended.iter().flat_map(|c| c.after_combat_put.clone())
        {
            if blood > 0 && self.state.minions[h.minion.index()].present() {
                let by = Cause::Effect(Source::Minion(h.minion));
                self.caused(by, |e| e.state.burn_blood(h.minion, blood));
            }
            // "A minion can have only one" (Unholy Penance): still played,
            // not put on (rules-qa 99.2).
            if self.state.minions[on.index()].present()
                && !(only_one && self.state.holds_its_name(on, h.card))
            {
                self.place_held(h, on);
                if lock {
                    self.state.minions[on.index()].locked = true;
                }
            }
        }
        for m in ended.iter().flat_map(|c| c.after_combat_stun.clone()) {
            let v = &mut self.state.minions[m.index()];
            if v.present() {
                v.locked = true;
                v.skip_unlock = true;
            }
        }
        if ended.as_ref().is_some_and(|c| c.at_resolution) {
            self.action.as_mut().expect("action context").resolved = true;
        }
        // Morbidity: the blood back to the vampire it came from, the card
        // burned.
        for (id, from) in ended.iter().flat_map(|c| c.morbidity.clone()) {
            let n = std::mem::take(&mut self.state.cards[id.index()].counters);
            if self.state.minions[from.index()].present() {
                self.caused(Cause::Effect(Source::Card(id)), |e| {
                    e.state.gain_blood(from, n)
                });
            }
            if self.state.cards[id.index()].present() {
                self.burn_card_in_play(id);
            }
        }
        // Inner Essence: its discount for this combat only.
        for id in ended.iter().flat_map(|c| c.burn_at_end.clone()) {
            if self.state.cards[id.index()].present() {
                self.burn_card_in_play(id);
            }
        }
        for m in ended.iter().flat_map(|c| c.burn_allies_at_end.clone()) {
            if self.state.minions[m.index()].present() {
                self.burn_minion(m);
            }
        }
        for id in ended.iter().flat_map(|c| c.return_at_end.clone()) {
            self.return_out_of_play(id);
        }
        // Trap, Conquer the Beast: burned as the combat ends.
        for (id, _) in ended.iter().flat_map(|c| c.traps.clone()) {
            if self.state.cards[id.index()].present() {
                self.burn_card_in_play(id);
            }
        }
        // Rage of Apedemak's hand size ends with the combat: the excess
        // discarded at once. Infernal Pursuit's draws, Aura Reading's open
        // hand end too.
        for s in ended.iter().flat_map(|c| c.sides.iter().map(|s| s.seat)) {
            self.state.seats[s.index()].timed.expire(Expiry::Combat);
            self.state.seats[s.index()].combat_open_hand = false;
        }
        // Abuse of Power: one combatant ready, the other not — the
        // controller of the ready one's opponent burns pool, the acting
        // minion's own if it is the one down (owner, 2026-10-08: rules-qa
        // 54.7).
        if let Some(c) = &ended {
            if let Some((n, card)) = c.one_ready_burn {
                let ready = |m: MinionId| self.state.minions[m.index()].ready();
                let [a, b] = [c.sides[0].minion, c.sides[1].minion];
                if ready(a) != ready(b) {
                    let down = if ready(a) { b } else { a };
                    let mut loss = vec![0; self.state.seats.len()];
                    loss[self.state.minions[down.index()].owner.index()] = n as i32;
                    self.caused(Cause::Effect(card), |e| e.burn_pool_batch(&loss));
                }
            }
            if let Some((n, card)) = c.one_ready_gains {
                let ready = |m: MinionId| self.state.minions[m.index()].ready();
                let [a, b] = [c.sides[0].minion, c.sides[1].minion];
                if ready(a) != ready(b) {
                    let m = if ready(a) { a } else { b };
                    self.caused(Cause::Effect(card), |e| e.state.gain_blood(m, n));
                }
            }
            // Pillars Fall: "if the opposing vampire is not ready, you can
            // put this card on this acting vampire" — one per vampire; the
            // action card enters play rather than the ash heap.
            if let Some(h) = c.put_if_opposing_down {
                let opposing = c.sides.iter().map(|s| s.minion).find(|&m| m != h.minion);
                let placed = (opposing.is_some_and(|o| !self.state.minions[o.index()].ready())
                    && self.state.minions[h.minion.index()].ready())
                .then(|| {
                    self.place_now(
                        crate::state::CardInPlay {
                            by: Some(h.minion),
                            ..crate::state::CardInPlay::entering(
                                h.card,
                                *h.copy,
                                h.seat,
                                Some(h.minion),
                                h.mode,
                            )
                        },
                        ModeLayers::Push,
                        true,
                    )
                })
                .flatten();
                if let (Some(_), Some(a)) = (placed, self.action.as_mut()) {
                    a.card_entered_play = true;
                }
            }
        }
        if let Some(c) = &ended {
            self.record_combat_outcome(c);
        }
        self.state.leave_combat();
        // Games of Instinct: after the combat (LSJ 20100324).
        if let Some((c, by)) = ended
            .as_ref()
            .and_then(|c| c.lone_ready_gains_capacity.map(|by| (c, by)))
        {
            let [a, b] = [c.sides[0].minion, c.sides[1].minion];
            let ready = |m: MinionId| self.state.minions[m.index()].ready();
            let winner = match (ready(a), ready(b)) {
                (true, false) => Some((a, b)),
                (false, true) => Some((b, a)),
                _ => None,
            };
            if let Some((w, l)) = winner {
                if self.state.minions[l.index()].is_vampire() {
                    let n = self.state.capacity_of(l).unwrap_or(0);
                    self.caused(Cause::Effect(by), |e| e.state.gain_blood(w, n));
                }
            }
        }
        if let Some((m, clan, n)) = ended.as_ref().and_then(|c| c.won_uncontrolled_blood) {
            let c = ended.as_ref().expect("combat");
            let other = c.sides.iter().find(|s| s.minion != m).map(|s| s.minion);
            let v = &self.state.minions[m.index()];
            if v.ready() && other.is_some_and(|o| !self.state.minions[o.index()].ready()) {
                self.interrupts
                    .push(crate::draws::Interrupt::UncontrolledBlood {
                        seat: v.owner,
                        clan: Some(clan),
                        n,
                        may: false,
                        cause: Cause::Effect(Source::Minion(m)),
                        older_than: None,
                    });
            }
        }
        let yawp = ended.as_ref().and_then(|c| {
            let acting = self.action.as_ref().map(|a| a.acting);
            let torpored = acting.is_some_and(|m| c.torpored.contains(&m));
            c.yawp.map(|yawp| (yawp, acting_ready && !torpored))
        });
        self.after_combat_ends(
            ended.as_ref().is_some_and(|c| c.after_resolution),
            ended.as_ref().is_some_and(|c| c.queued),
            yawp,
        );
    }

    /// Where the action goes as its combats are over: back to its
    /// after-resolution window, its step after a queued combat, Yawp Court's
    /// end (its Sabbat vampire, the acting one still ready), or the
    /// after-combat window.
    fn after_combat_ends(
        &mut self,
        after_resolution: bool,
        queued: bool,
        yawp: Option<((MinionId, CardId), bool)>,
    ) {
        if after_resolution {
            self.back_to_after_resolution();
        } else if queued {
            self.resume_after_queued_combat();
        } else if let Some(((sabbat, court), ready)) = yawp {
            self.after_yawp_combat(sabbat, court, ready);
        } else {
            self.after_combat();
        }
    }

    /// Psyche!'s combat begins, the same two minions: no block began it, so
    /// block riders and "when blocking" equipment (Sniper Rifle) do not
    /// carry over (LSJ 20010813, LSJ 20010814). Either one no longer ready
    /// after Obedience's window, the action goes on as the first combat
    /// ended.
    pub(crate) fn begin_psyche_combat(&mut self, next: PsycheNext) {
        let [x, y] = next.pair;
        let ready = |m: MinionId| {
            self.state.minions[m.index()].ready() && !self.state.barred_from_new_combat(m)
        };
        if !(ready(x) && ready(y)) {
            let a = self.action.as_mut().expect("action context");
            a.resolved |= next.at_resolution;
            let ready = self.state.minions[a.acting.index()].ready();
            let yawp = next.yawp.map(|yawp| (yawp, ready));
            self.after_combat_ends(next.after_resolution, next.queued, yawp);
            return;
        }
        self.begin_combat(x, y, next.at_resolution);
        let n = self.combat.as_mut().expect("the new combat");
        n.held_at_block.clear();
        n.after_resolution = next.after_resolution;
        n.queued = next.queued;
        n.yawp = next.yawp;
    }

    /// Psyche!'s next combat is with the acting minion: reactions keyed to
    /// a minion "about to enter combat with" it may come first (Obedience,
    /// LSJ 19991025), the window elided when none can.
    fn facing_acting(&self, x: MinionId, y: MinionId) -> bool {
        self.action
            .as_ref()
            .is_some_and(|a| (x == a.acting) != (y == a.acting))
    }

    /// A diablerie in combat, its victim's controller asked: Amaranth's
    /// instead of torpor (rules-qa 113.10), a replaced one back to torpor;
    /// else Liquefy the Mortal Coil [VIC]'s.
    pub(crate) fn combat_diablerie(&mut self, d: MinionId, v: MinionId, amaranth: bool) {
        let rule = Cause::Effect(Source::Rule(Rule::Diablerie));
        if let Some(c) = self.combat.as_mut() {
            c.diablerizing = true;
        }
        let made = self.caused(rule, |e| e.diablerise_to(d, v, !amaranth));
        let Some(c) = self.combat.as_mut() else {
            return;
        };
        c.diablerizing = false;
        if made {
            c.diablerized = Some((d, v));
            c.round_over |= amaranth;
        } else if amaranth && self.state.minions[v.index()].ready() {
            if let Some(i) = c.side_of_minion(v) {
                c.sides[i].sent_to_torpor = true;
                c.back_to_torpor = true;
            }
        }
    }
}
