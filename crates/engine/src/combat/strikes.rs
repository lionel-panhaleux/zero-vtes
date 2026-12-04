//! Strike resolution, prevention/reflection, `place_held`, and damage
//! application.

use super::ctx::{resolve_damage_costly, HitDue, Resolved};
use super::{
    all_prevented_rider, backfire, cleaves, drain_one, going_down, going_to_torpor, ranged_bonus,
    resolve_life_damage, retainer_uses_now, retainer_weapon_use, source_rider, strike_reaches,
    strike_rider, weapon_strike_kind, weather_amount, CombatNote, Damage, Held, Landed, Range,
    RetainerSpent, Step, StrikeHit,
};
use crate::cards::{self, Effect, StrikeKind, Window};
use crate::game::Engine;
use crate::ids::{MinionId, SeatId};
use crate::library::{Label, LIBRARY};
use crate::notes::{Cause, Rule, Source};
use crate::state::{CardId, Expiry};
use crate::window::OrderedWindow;

impl Engine {
    /// The pre-range damage the combatants inflicted (Outside the Hourglass
    /// [TEM]), all of it prevented and mended together as the before-range
    /// effects are done (ANK 20170930): staged for prevention. True when
    /// staged.
    pub(super) fn stage_pre_range_damage(&mut self) -> bool {
        let c = self.combat.as_mut().expect("combat context");
        // A torpor postponed past a new combat lands as it begins (LSJ
        // 20030214): its window opens with the pre-range damage.
        if c.sides.iter().all(|s| {
            s.pre_range == 0
                && s.pre_range_unpreventable == 0
                && s.pre_range_environmental == 0
                && !s.sent_to_torpor
        }) {
            return false;
        }
        let mut backfired = Vec::new();
        for i in 0..2 {
            let n = std::mem::take(&mut c.sides[i].pre_range);
            // The range set long before it (Neutral Guard, Sniper Rifle),
            // or long by default (Fear of the Void Below [dai]): the
            // Flamethrower too (LSJ 20100709).
            if n > 0 && (c.range_set || c.long_by_default) && c.range == Range::Long {
                backfired.extend(backfire(&self.state, c, i));
            }
            let (to, from) = (c.sides[i].minion, c.sides[1 - i].minion);
            let n = n.saturating_sub(self.state.damage_reduction(to, from));
            if n > 0 {
                c.sides[i].pending.normal += n;
            }
            c.sides[i].pending.normal += std::mem::take(&mut c.sides[i].pre_range_environmental);
            // A backfire too, its hit ignored or not (LSJ 20040802).
            c.sides[i].preventing |= c.sides[i].pending.total() > 0;
        }
        c.others_prevented = false;
        c.pre_range_damage = true;
        // Weather Control's damage this round joins it (rules-qa 78.32).
        let n = weather_amount(c);
        if n > 0 && c.weather_round != c.round {
            c.weather_round = c.round;
            c.weather_staged = n;
        }
        // Dawn Operation, Domain of Evernight [tem]: aggravated (ANK
        // 20220114).
        self.aggravate_vampires();
        for w in backfired {
            self.burn_card_in_play(w);
        }
        self.after_prevention_or_next();
        true
    }

    /// After strike resolution: the acting side prevents first, then the
    /// opponent; then all damage applies at once (spec §4.5.4).
    pub(super) fn after_prevention_or_next(&mut self) {
        {
            let c = self.combat.as_mut().expect("combat context");
            for i in 0..2 {
                if c.sides[i].preventing
                    && (c.sides[i].pending.total() > 0 || c.retainer_damage_on(&self.state, i))
                {
                    c.step = Step::Prevent(i);
                    return;
                }
            }
            // Then the others' prevention, all Methuselahs in turn from the
            // acting one (Martyr's Resilience).
            let pending = c.sides.iter().any(|s| s.pending.total() > 0)
                || c.retainer_pending.iter().any(|&(_, n)| n > 0);
            if pending && !c.others_prevented {
                c.others_prevented = true;
                c.step = Step::OthersPrevent;
                c.window = OrderedWindow::new(c.ring.clone());
                return;
            }
        }
        if self.stage_reflection() || self.open_damage_landing() {
            return;
        }
        let c = self.combat.as_mut().expect("combat context");
        let staged = std::mem::take(&mut c.weather_staged);
        if c.pre_range_damage && c.sides.iter().any(|s| s.pre_range_unpreventable > 0) {
            for s in &mut c.sides {
                let n = std::mem::take(&mut s.pre_range_unpreventable);
                s.pending
                    .add(n, std::mem::take(&mut s.pre_range_aggravated));
            }
            self.aggravate_vampires();
        }
        if staged > 0 {
            self.weather_hits(staged);
        }
        if self.marble_clamp() {
            return;
        }
        // Decapitate [POT]: the damage as it stands sends a vampire to
        // torpor; its opponent's player may replace that (RTR 20010711:
        // sequenced after the preventions).
        for i in 0..2 {
            let c = self.combat.as_ref().expect("combat context");
            // Either player, the acting one first (advanced rules 5.3.1).
            // Lorenzo Detuono: an ally burned, a vampire burned, too.
            // Ashes to Ashes [for]: its own vampire being burned.
            if c.sides[i].torpor_offered
                || !(going_to_torpor(&self.state, c, 1 - i)
                    || going_to_torpor(&self.state, c, i)
                    || going_down(&self.state, c, 1 - i)
                    || going_down(&self.state, c, i))
            {
                continue;
            }
            let seat = c.sides[i].seat;
            // Opened for what this moment offers only: an any-impulse
            // ability had the prevention window just closed (a recorded
            // game read through one, data/records).
            let w = [Window::CombatGoingToTorpor];
            if self.play_options(seat, &w, None).is_empty()
                && self.ability_options(seat, w[0]).is_empty()
            {
                continue;
            }
            self.combat.as_mut().expect("combat context").step = Step::GoingToTorpor(i);
            return;
        }
        if self.apply_damage() {
            return;
        }
        let c = self.combat.as_mut().expect("combat context");
        // Potio Martyrium's damage: its prevention, then applied; Byzar's
        // torpor after Amaranth: its going-to-torpor step.
        if std::mem::take(&mut c.martyrdom) || std::mem::take(&mut c.back_to_torpor) {
            self.after_prevention_or_next();
            return;
        }
        // Crawling Chamber [VIS]'s damage applied: the press step.
        if std::mem::take(&mut c.press_step_prevention) {
            if c.round_over {
                c.fresh_window(Step::EndOfRound);
            } else {
                c.fresh_window(Step::Press);
                self.trap_presses();
                self.damage_presses();
                self.press_step_draws();
            }
            return;
        }
        // Damage dealt at the end of the round (Pulled Fangs): back to it.
        if std::mem::take(&mut c.end_of_round_damage) {
            c.fresh_window(Step::EndOfRound);
            return;
        }
        // Pre-range damage mended: the before-range step closes on.
        if std::mem::take(&mut c.pre_range_damage) {
            c.step = Step::BeforeRange;
            self.combat_advance();
            return;
        }
        // Anesthetic Touch: its strike resolved, the combat ends; a strike
        // its first strike held back never resolves.
        let held = c.held_strike.as_ref().map(|&(j, _)| j);
        if (0..2).any(|i| c.sides[i].ends_combat_after && held != Some(i)) {
            c.round_over = true;
            c.held_strike = None;
            let enders = (0..2).filter(|&i| c.sides[i].ends_combat_after && held != Some(i));
            let enders: Vec<MinionId> = enders.map(|i| c.sides[i].minion).collect();
            if let Some(a) = self.action.as_mut() {
                a.ended_combat_early.extend(enders);
            }
        }
        // The strike a first strike held back: resolved now, if its minion
        // is still ready and the round goes on.
        if let Some((j, held)) = c.held_strike.take() {
            // Pounce with first strike: none once barred (LSJ 20011214).
            if !c.round_over
                && self.state.minions[c.sides[j].minion.index()].ready()
                && c.sides[j].no_strike_round != Some(c.round)
            {
                let s = &mut c.sides[j];
                s.strike = held.strike;
                s.unpreventable_strike = held.unpreventable_strike;
                s.bars_strikes_on_hit = held.bars_strikes_on_hit;
                s.dodged_rider = held.dodged_rider;
                s.strike_source = held.strike_source;
                s.strike_at = held.strike_at;
                s.strike_at_second = held.strike_at_second;
                s.strike_weapon = held.strike_weapon;
                s.fortitude_proof = held.fortitude_proof;
                s.equipment_proof = held.equipment_proof;
                s.nullifies_weapons = held.nullifies_weapons;
                s.undodgeable_strike = held.undodgeable_strike;
                s.aggravated_strike = held.aggravated_strike;
                s.self_strike_damage = held.self_strike_damage;
                s.plus_vs_ally = held.plus_vs_ally;
                s.strike_extra_normal = held.strike_extra_normal;
                c.others_prevented = false;
                c.held_pass = true;
                self.resolve_strikes_noted();
                self.combat.as_mut().expect("combat context").held_pass = false;
                self.after_prevention_or_next();
                return;
            }
        }
        // The held strike never resolved: its pair's note as it stands.
        if let Some(n) = self.held_note.take() {
            self.note(n);
        }
        // "Gets an additional strike (limited) each round" (Renegade Garou,
        // Lorrie Dunsirn): after the normal pair, mandatory (PIB 20121028,
        // LSJ 20051016), the limited slot taken.
        let each_round: Vec<usize> = {
            let c = self.combat.as_ref().expect("combat context");
            (0..2)
                .filter(|&i| {
                    c.pair == 0
                        && !c.round_over
                        && !c.sides[i].limited_used
                        && (c.sides[i].strikes_each_round > 0
                            || self
                                .state
                                .borne(c.sides[i].minion)
                                .any(|l| l.modifier == cards::Modifier::AdditionalStrikeEachRound)
                            || self.state.printed_mod(
                                c.sides[i].minion,
                                cards::Stat::AdditionalStrikeEachRound,
                                Default::default(),
                            ) > 0)
                })
                .collect()
        };
        // "Once each combat … an additional strike (limited)" (Black Spiral
        // Buddy): the same place, mandatory, the first round it can be taken.
        let once_each_combat: Vec<usize> = {
            let c = self.combat.as_ref().expect("combat context");
            (0..2)
                .filter(|&i| {
                    c.pair == 0
                        && !c.round_over
                        && !c.sides[i].limited_used
                        && !each_round.contains(&i)
                        && !c.sides[i].once_strike_taken
                        && self
                            .state
                            .borne(c.sides[i].minion)
                            .any(|l| l.modifier == cards::Modifier::AdditionalStrikeOnceEachCombat)
                })
                .collect()
        };
        let c = self.combat.as_mut().expect("combat context");
        for i in each_round {
            c.sides[i].additional += c.sides[i].strikes_each_round.max(1);
            c.sides[i].limited_used = true;
        }
        // Battle Frenzy: the same place, mandatory, the limit left alone.
        for s in &mut c.sides {
            if c.pair == 0 && !c.round_over {
                s.additional += s.free_strikes_each_round;
            }
        }
        for i in once_each_combat {
            c.sides[i].additional += 1;
            c.sides[i].limited_used = true;
            c.sides[i].once_strike_taken = true;
        }
        // Fractura [str]: its X hand strikes again, the round's limited
        // slot taken (rules-qa 68.4).
        for s in &mut c.sides {
            let x = s.hand_strikes_each_round;
            if c.pair == 0 && !c.round_over && !s.limited_used && x > 0 {
                s.additional += x;
                s.hand_only_strikes += x;
                s.limited_used = true;
            }
        }
        self.reorder_combat();
        let c = self.combat.as_mut().expect("combat context");
        // After every pair, the normal one and each additional one, a new
        // chance to gain additional strikes (rules-qa 48.2); the window
        // closes into the next additional pair, if any, else the press.
        if c.round_over {
            c.fresh_window(Step::EndOfRound);
        } else {
            c.fresh_window(Step::AdditionalStrikes);
        }
    }

    /// Blood of Acid: once the strikes' preventions are done, the damage they
    /// successfully inflict on its vampire (after immunities, rules-qa
    /// 116.138) staged on the opposing minion with its own prevention, the
    /// strikes' damage set aside meanwhile; the second time through, all
    /// of it back to land at once (ANK 20170427, LSJ 20040805): true while
    /// that prevention runs.
    fn stage_reflection(&mut self) -> bool {
        let c = self.combat.as_mut().expect("combat context");
        if let Some((sides, retainers)) = c.damage_shelf.take() {
            for (s, (pending, strike, unpreventable, aggravated)) in c.sides.iter_mut().zip(sides) {
                s.pending.normal += pending.normal;
                s.pending.aggravated += pending.aggravated;
                s.pending.gun += pending.gun;
                s.pending.gun_aggravated += pending.gun_aggravated;
                s.strike_damage = strike;
                s.unpreventable += unpreventable;
                s.unpreventable_aggravated += aggravated;
            }
            c.retainer_pending.extend(retainers);
            return false;
        }
        if !std::mem::take(&mut c.reflect_due)
            || c.sides.iter().all(|s| s.reflects_landed.is_none())
        {
            return false;
        }
        self.clamp_immunities();
        let c = self.combat.as_mut().expect("combat context");
        let landed: [Option<(u8, bool)>; 2] = std::array::from_fn(|j| {
            let s = &c.sides[j];
            let n = s.pending.total().min(s.strike_damage.total())
                + s.unpreventable
                + s.unpreventable_aggravated;
            s.reflects_landed.filter(|_| n > 0).map(|agg| (n, agg))
        });
        if landed.iter().all(Option::is_none) {
            return false;
        }
        c.shelve_damage();
        for (j, hit) in landed.into_iter().enumerate() {
            if let Some((n, aggravated)) = hit {
                let o = &mut c.sides[1 - j];
                o.pending.add(n, aggravated);
                o.preventing = true;
            }
        }
        c.others_prevented = false;
        self.after_prevention_or_next();
        true
    }

    /// Twisting the Knife's moment: a side whose hand or melee weapon strike
    /// just resolved, the preventions done, its damage (immunities applied,
    /// rules-qa 116.138) about to land: opened only with a card or ability
    /// there. True when it opens.
    fn open_damage_landing(&mut self) -> bool {
        let mut clamped = false;
        for i in 0..2 {
            let c = self.combat.as_ref().expect("combat context");
            let s = &c.sides[i];
            if s.landing_offered || !(s.hand_struck || s.melee_struck) {
                continue;
            }
            let seat = s.seat;
            let w = [Window::CombatDamageLanding];
            if !clamped {
                self.clamp_immunities();
                clamped = true;
            }
            if self.play_options(seat, &w, None).is_empty()
                && self.ability_options(seat, w[0]).is_empty()
            {
                continue;
            }
            self.combat.as_mut().expect("combat context").step = Step::DamageLanding(i);
            return true;
        }
        false
    }

    /// Damage `n` from side `i`'s minion, not its strike's, on the opposing
    /// minion after the preventions: the damage pending set aside meanwhile,
    /// that point prevented on its own (LSJ 20070930), all of it landing
    /// together; reduced by the target's own text (Nephandus: LSJ
    /// 20020108), aggravated by the striker's (`inflicts_aggravated_on`).
    pub(crate) fn inflict_after_prevention(&mut self, i: usize, n: u8) {
        let c = self.combat.as_ref().expect("combat context");
        let (from, to) = (c.sides[i].minion, c.sides[1 - i].minion);
        let n = n.saturating_sub(self.state.damage_reduction(to, from));
        let aggravated = self.state.inflicts_aggravated_on(from, to, true);
        if n == 0 {
            return;
        }
        let c = self.combat.as_mut().expect("combat context");
        if c.damage_shelf.is_none() {
            c.shelve_damage();
        }
        let o = &mut c.sides[1 - i];
        o.pending.add(n, aggravated);
        o.preventing = true;
        c.others_prevented = false;
    }

    /// Flesh of Marble: past a round's first damage, the rest is prevented
    /// (aggravated too at [PRO]), after other prevention; the superior's one
    /// point let through is its controller's pick (LSJ 20021001): true
    /// while that is asked.
    fn marble_clamp(&mut self) -> bool {
        let c = self.combat.as_mut().expect("combat context");
        for i in 0..2 {
            let Some(aggravated_too) = c.sides[i].marble else {
                continue;
            };
            let by = c.sides[i].seat;
            let s = &mut c.sides[i];
            let d = s.pending;
            if d.total() == 0 {
                continue;
            }
            if s.damaged_round {
                s.pending.normal = 0;
                s.pending.gun = 0;
                if aggravated_too {
                    s.pending.aggravated = 0;
                }
                if c.settle_source(i, d, false, by, Some(i)) {
                    return true;
                }
                continue;
            }
            if d.total() <= 1 {
                continue;
            }
            if !aggravated_too {
                // Aggravated damage all lands; one normal point only if
                // no aggravated one does.
                s.pending.normal = if d.aggravated > 0 { 0 } else { 1 };
                s.pending.gun = s.pending.gun.min(s.pending.normal);
                if c.settle_source(i, d, false, by, Some(i)) {
                    return true;
                }
            } else if d.normal > 0 && d.aggravated > 0 {
                c.step = Step::Allocate {
                    side: i,
                    n: d.total() - 1,
                    by: c.sides[i].seat,
                    back: Some(i),
                    with: c.sides[i].preventing_with,
                };
                return true;
            } else {
                s.pending.prevent(d.total() - 1, true);
                if c.settle_source(i, d, false, by, Some(i)) {
                    return true;
                }
            }
        }
        false
    }

    /// Dawn Operation: the damage on the vampires in this combat is
    /// aggravated, whatever its source.
    fn aggravate_vampires(&mut self) {
        let c = self.combat.as_mut().expect("combat context");
        if !c.all_aggravated {
            return;
        }
        for s in &mut c.sides {
            if !self.state.minions[s.minion.index()].is_vampire() {
                continue;
            }
            for d in [&mut s.pending, &mut s.strike_damage] {
                // Psychic Assault's damage stays normal.
                let keep = s.keep_normal.min(d.normal);
                d.aggravated += d.normal - keep;
                d.normal = keep;
                d.gun = 0;
            }
        }
    }

    /// Superior Mettle [FOR]: in a later round's prevention step, the
    /// opposing initial strike's damage pending, its vampire is offered the
    /// burn (`Interrupt::MayPreventForBlood`), once a round.
    pub(crate) fn settle_burn_to_prevent(&mut self) {
        let Some(c) = self.combat.as_mut() else {
            return;
        };
        let Step::Prevent(i) = c.step else {
            return;
        };
        let s = &c.sides[i];
        // Stunt Cycle: "if the opposing minion has Celerity [cel], he or she
        // can burn 1 blood to prevent all damage from this strike".
        if let Some((n, card)) = s.celerity_burn_prevent {
            let m = s.minion;
            if s.preventing
                && s.strike_damage.total().min(s.pending.total()) > 0
                && self.state.has_discipline(m, "cel")
                && !self.state.minions[m.index()].is_ally()
                && self.state.minions[m.index()].blood >= n
            {
                let seat = s.seat;
                c.sides[i].celerity_burn_prevent = None;
                self.caused(Cause::Cost(card), |e| {
                    e.interrupts
                        .push(crate::draws::Interrupt::MayPreventForBlood { seat, minion: m, n })
                });
                return;
            }
        }
        let s = &c.sides[i];
        let Some((from, n, card)) = s.burn_to_prevent else {
            return;
        };
        let m = s.minion;
        if c.round <= from
            || c.pair != 0
            || !s.preventing
            || s.burn_to_prevent_asked == Some(c.round)
            || s.strike_damage.total().min(s.pending.total()) == 0
            || self.state.minions[m.index()].blood < n
        {
            return;
        }
        let seat = s.seat;
        c.sides[i].burn_to_prevent_asked = Some(c.round);
        self.caused(Cause::Cost(card), |e| {
            e.interrupts
                .push(crate::draws::Interrupt::MayPreventForBlood { seat, minion: m, n })
        });
    }

    /// Anathema: a combatant carrying one whose blood went from some to 0
    /// in this combat is burned, the opposing Methuselah gaining its
    /// capacity in pool (RTR 19980623; LSJ 20021120, 20021117).
    pub(crate) fn settle_anathema(&mut self) {
        let Some(c) = self.combat.as_ref() else {
            return;
        };
        let st = &self.state;
        let mut fired = None;
        for i in 0..2 {
            let m = c.sides[i].minion;
            let v = &st.minions[m.index()];
            if fired.is_none()
                && c.anathema_seen[i] > 0
                && v.blood == 0
                && v.present()
                && v.is_vampire()
            {
                fired = st
                    .hosted(m)
                    .find(|l| l.modifier == cards::Modifier::Anathema)
                    .map(|l| (i, l.source));
            }
        }
        let seen = std::array::from_fn(|i| st.minions[c.sides[i].minion.index()].blood);
        let c = self.combat.as_mut().expect("combat context");
        c.anathema_seen = seen;
        let Some((i, anathema)) = fired else {
            return;
        };
        let (m, opp) = (c.sides[i].minion, c.sides[1 - i].minion);
        let gainer = self.state.minions[opp.index()].owner;
        let cap = self.state.capacity_of(m).unwrap_or(0);
        self.burn_minion(m);
        if !self.state.seats[gainer.index()].ousted {
            let gain = Cause::Effect(Source::Card(anathema));
            self.caused(gain, |e| e.state.gain_pool(gainer, cap as i32));
        }
        if let Some(c) = self.combat.as_mut() {
            if !c.both_ready(&self.state) {
                c.round_over = true;
            }
        }
    }

    /// Fast Hands, Durga Syn: the equipment moves to the striker, if it can
    /// hold it (a steal, not an equip: no requirement or cost).
    fn steal_equipment(&mut self, w: CardId, to: MinionId) {
        let card = self.state.cards[w.index()].card;
        if self.state.minions[to.index()].present() && self.state.can_hold(to, card, &[]) {
            self.state.take_card(w, to);
            if let Some(c) = self.combat.as_mut() {
                c.stolen_this_round.push(w);
            }
        }
    }

    /// Expiate: the second of two rounds in a row at close range, the
    /// imbued still ready with 5 convictions burns them, itself and the
    /// opposing monster.
    pub(super) fn expiate_burns(&mut self) {
        let c = self.combat.as_ref().expect("combat context");
        if !(c.prev_close && c.range == Range::Close) {
            return;
        }
        for i in 0..2 {
            let c = self.combat.as_ref().expect("combat context");
            let (m, foe) = (c.sides[i].minion, c.sides[1 - i].minion);
            // No opposing monster (a mortal): the "otherwise" conviction.
            if c.sides[i].expiate == 0
                || c.sides[i].expiated
                || !self.state.minions[m.index()].ready()
                || !self.state.is_monster(foe)
                || self.state.convictions(m).len() < 5
            {
                continue;
            }
            self.combat.as_mut().expect("combat context").sides[i].expiated = true;
            let held = self.state.convictions(m);
            for card in held.into_iter().take(5) {
                self.burn_card_in_play(card);
            }
            self.lost_together(|e| {
                e.burn_minion(m);
                if e.state.minions[foe.index()].ready() {
                    e.burn_minion(foe);
                }
            });
        }
    }

    /// Improvised Tactics [aus]: a card drawn as the press step begins,
    /// then down to hand size (`Interrupt::PursuitDiscard`).
    pub(super) fn press_step_draws(&mut self) {
        let c = self.combat.as_ref().expect("combat context");
        let sides: Vec<(MinionId, SeatId)> = c.sides.iter().map(|s| (s.minion, s.seat)).collect();
        for (m, seat) in sides {
            let n = self
                .state
                .borne(m)
                .filter(|l| l.modifier == cards::Modifier::DrawEachPressStep)
                .count();
            for _ in 0..n {
                let st = &mut self.state.seats[seat.index()];
                if let Some((card, copy)) = st.library.take_top() {
                    st.hand.put(card, copy);
                }
                let excess = self.state.seats[seat.index()]
                    .hand
                    .len()
                    .saturating_sub(self.state.hand_size(seat));
                if excess > 0 {
                    self.interrupts
                        .push(crate::draws::Interrupt::PursuitDiscard {
                            seat,
                            left: excess as u8,
                        });
                }
            }
        }
    }

    /// Battle Frenzy: its Osebo burns its blood as the press step begins,
    /// what there is; none in a round the combat ended early, its press
    /// step never reached (LSJ 20010312).
    pub(super) fn press_step_burns(&mut self) {
        let c = self.combat.as_ref().expect("combat context");
        let burns: Vec<(MinionId, u8)> = c
            .sides
            .iter()
            .filter(|s| s.press_blood > 0)
            .map(|s| (s.minion, s.press_blood))
            .collect();
        for (m, n) in burns {
            if self.state.minions[m.index()].ready() {
                self.state.burn_blood(m, n);
            }
        }
    }

    /// Drawing Out the Beast [ANI]: 1 unpreventable environmental damage
    /// on each vampire it was played against, as the press step begins;
    /// Crawling Chamber [VIS]'s, preventable, sent to prevention first. True
    /// when the flow moved on (an oust, or that prevention).
    pub(super) fn press_step_damage(&mut self) -> bool {
        let c = self.combat.as_mut().expect("combat context");
        if c.sides
            .iter()
            .all(|s| s.press_damage == 0 && s.press_damage_round == 0 && s.press_env == 0)
        {
            return false;
        }
        // Dam the Heart's River: environmental damage too (PIB 20150520,
        // ANK 20181128).
        for s in &mut c.sides {
            let n = s.press_damage + s.press_damage_round;
            if n > 0 {
                s.unpreventable += n + s.more_damage_taken;
            }
        }
        // Crawling Chamber [VIS]: preventable, the press step opening once
        // it is applied.
        let mut prevent = false;
        for i in 0..2 {
            let n = c.sides[1 - i].press_env;
            if n > 0 {
                c.sides[i].pending.add(n, false);
                c.sides[i].preventing = true;
                prevent = true;
            }
        }
        if prevent {
            c.others_prevented = false;
            c.press_step_prevention = true;
            self.after_prevention_or_next();
            return true;
        }
        self.apply_damage()
    }

    /// Weather Control's damage, as the before-range step ends (ANK
    /// 20170930): unpreventable, environmental, on each combatant and its
    /// retainers, even if the combat is ending (LSJ 19971110, ANK
    /// 20190725). True when the flow moved on.
    pub(crate) fn weather_damage(&mut self) -> bool {
        let c = self.combat.as_mut().expect("combat context");
        let n = weather_amount(c);
        if n == 0 || c.weather_round == c.round {
            return false;
        }
        c.weather_round = c.round;
        self.weather_hits(n);
        self.apply_damage()
    }

    /// Weather Control's `n` on each combatant and its retainers.
    fn weather_hits(&mut self, n: u8) {
        let c = self.combat.as_mut().expect("combat context");
        let minions = [c.sides[0].minion, c.sides[1].minion];
        for s in &mut c.sides {
            s.pending.add(n, false);
        }
        self.aggravate_vampires();
        self.damage_retainers_on(&minions, n);
    }

    /// Duma Rafiki at close range, the normal pair: its controller chooses
    /// a weapon of the opposing minion's to burn, or the damage (with no
    /// weapon there, the damage).
    pub(super) fn ask_retainer_weapon_burn(&mut self) -> bool {
        let c = self.combat.as_ref().expect("combat context");
        if c.pair != 0 || c.held_pass || c.range != Range::Close {
            return false;
        }
        let st = &self.state;
        for i in 0..2 {
            let (m, o) = (c.sides[i].minion, c.sides[1 - i].minion);
            for l in st.hosted(m) {
                if matches!(
                    l.modifier,
                    cards::Modifier::RetainerBurnsWeaponOrDamagesClose(_)
                ) && !c.retainer_picks.iter().any(|p| p.0 == l.source)
                    && !self.weapons_on(o).is_empty()
                {
                    let seat = st.card_controller(l.source);
                    let retainer = l.source;
                    self.interrupts
                        .push(crate::draws::Interrupt::RetainerBurnsWeaponOrDamage {
                            seat,
                            retainer,
                            minion: o,
                        });
                    return true;
                }
            }
        }
        false
    }

    /// Darkness Within beside a steal strike that can land: the acting
    /// Methuselah orders the drain against the steals (LSJ 20020301,
    /// `Interrupt::DrainBeforeSteals`); true while that order is asked.
    pub(super) fn ask_drain_order(&mut self) -> bool {
        let c = self.combat.as_ref().expect("combat context");
        if c.drain_first.is_some() || c.pair != 0 || c.held_pass {
            return false;
        }
        let steals = (0..2).any(|i| match c.sides[i].strike {
            Some(StrikeKind::StealBlood { ranged, .. }) => {
                (ranged || c.range == Range::Close)
                    && !c.sides[i].aimed_aside()
                    && c.sides[1 - i].strike != Some(StrikeKind::Dodge)
                    && !c.sides[1 - i].also_dodges
            }
            _ => false,
        });
        let Some(&(card, _)) = c.live_drains(&self.state).first() else {
            return false;
        };
        if !steals {
            return false;
        }
        let seat = c.sides[0].seat;
        self.interrupts
            .push(crate::draws::Interrupt::DrainBeforeSteals { seat, card });
        true
    }

    /// The pair of strikes resolved, noted for a narrator when notes are on
    /// (`CombatNote::Strikes`); then the random discards they made due (Fear
    /// of the Void Below).
    pub(super) fn resolve_strikes_noted(&mut self) {
        let before = self.notes.as_ref().map(|_| {
            let c = self.combat.as_ref().expect("combat context");
            let pending = c.sides.each_ref().map(|s| s.pending.total());
            let unpreventable = c
                .sides
                .each_ref()
                .map(|s| s.unpreventable + s.unpreventable_aggravated);
            // Told before the strikes resolve: resolving clears their
            // sources and riders.
            let told: [Option<StrikeHit>; 2] = std::array::from_fn(|i| {
                let s = &c.sides[i];
                s.strike
                    .filter(|_| !s.aimed_aside())
                    .and_then(|k| c.strike_told(&self.state, self.action.as_ref(), i, k))
            });
            (
                c.sides.each_ref().map(|s| s.strike),
                told,
                pending,
                unpreventable,
            )
        });
        // The pair's note goes before the damage it tells.
        self.checkpoint();
        let at = self.note_at();
        let strikes = Cause::Effect(Source::Rule(Rule::Strikes));
        self.caused(strikes, Self::resolve_strikes);
        self.combat.as_mut().expect("combat context").reflect_due = true;
        self.apply_landed();
        let due = self
            .combat
            .as_mut()
            .map_or(Vec::new(), |c| std::mem::take(&mut c.discards_due));
        for (seat, n) in due {
            let k = (n as usize).min(self.state.seats[seat.index()].hand.len());
            self.discard_at_random(seat, k);
            self.replace(seat, k, None);
        }
        // Still in combat (an oust may have ended it).
        let (Some((strikes, told, pending, unpreventable)), Some(c)) =
            (before, self.combat.as_ref())
        else {
            return;
        };
        // Side i inflicts what side 1 - i now has pending, but its own
        // damage as it strikes, and its strike's unpreventable damage (kept
        // out of `pending`).
        let inflicted_unpreventable = [1, 0].map(|j: usize| {
            (c.sides[j].unpreventable + c.sides[j].unpreventable_aggravated)
                .saturating_sub(unpreventable[j])
        });
        let damage = [1, 0].map(|j: usize| {
            c.sides[j]
                .pending
                .total()
                .saturating_sub(pending[j] + c.sides[j].self_damage)
                + inflicted_unpreventable[1 - j]
        });
        let strike_damage = [1, 0]
            .map(|j: usize| c.sides[j].strike_damage.total() + inflicted_unpreventable[1 - j]);
        let n = CombatNote::Strikes {
            minions: c.sides.each_ref().map(|s| s.minion),
            round: c.round,
            pair: c.pair,
            range: c.range,
            strikes,
            told,
            damage,
            strike_damage,
        };
        let holding = c.held_strike.is_some() && !c.held_pass;
        match (self.held_note.take(), n) {
            // A strike held back by a first strike: the pair's note waits.
            (None, n) if holding => {
                self.held_note = Some(n);
                self.held_at = at;
            }
            // The held strike resolved: each side's strike as it resolved,
            // its damage over both passes (the first pass's retainers and
            // environment, the held pass's strike).
            (
                Some(CombatNote::Strikes {
                    strikes: s0,
                    told: t0,
                    damage: d0,
                    strike_damage: sd0,
                    ..
                }),
                CombatNote::Strikes {
                    minions,
                    round,
                    pair,
                    range,
                    strikes,
                    told,
                    damage,
                    strike_damage,
                },
            ) => {
                let now: [bool; 2] = std::array::from_fn(|i| strikes[i].is_some());
                let pick = |i: usize| if now[i] { 1 } else { 0 };
                // Before the first pass's damage too.
                let drained = self.notes_drained;
                let at = self.held_at.take().filter(|&(_, d)| d == drained).or(at);
                self.insert_note(
                    at,
                    CombatNote::Strikes {
                        minions,
                        round,
                        pair,
                        range,
                        strikes: std::array::from_fn(|i| [s0[i], strikes[i]][pick(i)]),
                        told: std::array::from_fn(|i| [t0[i], told[i]][pick(i)]),
                        damage: std::array::from_fn(|i| d0[i] + damage[i]),
                        strike_damage: std::array::from_fn(|i| sd0[i] + strike_damage[i]),
                    },
                );
            }
            (_, n) => self.insert_note(at, n),
        }
    }

    /// `Hook::CombatOpponentEvades` riders on the cards `m` bears, once a
    /// turn each (Creep Show).
    fn combat_opponent_evaded(&mut self, m: MinionId) {
        let on = |x: &crate::state::CardInPlay| x.bearer() == Some(m);
        let turn = self.state.turn;
        for (id, r) in self.fired_riders(
            cards::Hook::CombatOpponentEvades,
            &crate::plays::HookAt::on(&on),
        ) {
            if self.state.cards[id.index()].spent_turn == turn {
                continue;
            }
            self.state.cards[id.index()].spent_turn = turn;
            for &e in r.effects {
                match e {
                    Effect::AddHostBlood(n) => self.caused(Cause::Effect(Source::Card(id)), |e| {
                        e.state.gain_blood(m, n)
                    }),
                    other => unreachable!("not an evaded rider: {other:?}"),
                }
            }
        }
    }

    /// Strike resolution (rulebook "Resolve Strike"; spec §4.3.3, §4.7):
    /// a combat ends strike resolves first and alone; otherwise strikes
    /// resolve simultaneously, a dodge voiding the opposing strike, stolen
    /// blood moving before damage is mended.
    fn resolve_strikes(&mut self) {
        let st = &self.state;
        let c = self.combat.as_mut().expect("combat context");
        let strikes = [c.sides[0].strike, c.sides[1].strike];
        // A dodge, or a strike that is also one (Stutter-Step [CEL]).
        let evades: [bool; 2] = std::array::from_fn(|i| {
            strikes[i] == Some(StrikeKind::Dodge) || strikes[i].is_some() && c.sides[i].also_dodges
        });
        for (side, strike) in c.sides.iter_mut().zip(strikes) {
            // Blood of the Cobra: "this strike is not a hand strike".
            side.hand_struck = matches!(strike, Some(StrikeKind::Hand { .. })) && !side.as_ranged;
            // Bundi's hand strike is a melee weapon strike too (LSJ
            // 20090114), a printed "melee weapon"'s fixed damage (Gas-Powered
            // Chainsaw).
            let close_damage = matches!(strike, Some(StrikeKind::Damage { ranged: false, .. }));
            side.melee_struck = matches!(strike, Some(StrikeKind::Melee { .. }))
                || (side.hand_struck || close_damage)
                    && side.strike_source.is_some_and(|w| st.melee_weapon(w));
            side.hand_landed = false;
        }
        // Drink the Blood of Ahriman, Abyssal Hunter: inflicted, even if
        // prevented; any ranged strike with aggravated damage (Smite, a
        // clan's, Dragon's Breath Rounds'; PIB 20110818: at close range too).
        let action = self.action.as_ref();
        let scorched: Vec<CardId> = (0..2)
            .filter(|&i| {
                (strikes[i].is_some_and(|k| k.ranged()) || c.sides[i].as_ranged)
                    && c.aggravated_strike_on(st, action, 1 - i)
                    && !evades[1 - i]
            })
            .flat_map(|i| {
                self.state
                    .borne(c.sides[1 - i].minion)
                    .filter(|l| l.modifier == cards::Modifier::BurnedByRangedAggravated)
                    .map(|l| l.source)
            })
            .collect();
        for id in scorched {
            self.burn_card_in_play(id);
        }
        let c = self.combat.as_mut().expect("combat context");
        // Necrosis [THN], Dagon's Call: at close range, not dodged (LSJ
        // 20010612); lost if the combat ends first (no press step, LSJ
        // 20010312).
        for i in 0..2 {
            if let Some((n, each_round, vampire_only)) = c.sides[i].press_damage_rider.take() {
                let o = &self.state.minions[c.sides[1 - i].minion.index()];
                if c.range == Range::Close && !evades[1 - i] && (o.is_vampire() || !vampire_only) {
                    if each_round {
                        c.sides[1 - i].press_damage += n;
                    } else {
                        c.sides[1 - i].press_damage_round += n;
                    }
                }
            }
        }
        // A combat ends strike against a minion whose retainer bars it has
        // no effect (Dog Pack put on it after the strike was chosen, ANK
        // 20190412).
        let immune: [bool; 2] = std::array::from_fn(|i| {
            c.sides[i]
                .strike_source
                .is_some_and(|w| c.immune_to(1 - i, self.state.cards[w.index()].card))
        });
        // Eyes of Blades [AUS][CEL], Gemini's Mirror [OBF] on a tails: a
        // combat ends strike at the vampire has no effect on it, the combat
        // going on (rules-qa 113.120's reading).
        let mut void_ends = [false; 2];
        for i in 0..2 {
            if !matches!(strikes[i], Some(StrikeKind::CombatEnds { .. })) {
                continue;
            }
            let j = 1 - i;
            if c.sides[j].untouchable_round {
                void_ends[i] = true;
            } else if c.sides[j].mirror {
                if self.rng.effect().below(2) == 0 {
                    void_ends[i] = true;
                } else {
                    c.sides[j].mirror = false;
                }
            }
        }
        let barred: [bool; 2] = std::array::from_fn(|i| {
            self.state
                .combat_ends_barred(c.sides[i].minion, c.sides[1 - i].minion)
                || c.sides[i].no_combat_ends_round == Some(c.round)
                || c.sides[i].no_combat_ends_combat
                || immune[i]
                || void_ends[i]
        });
        // A Flash Grenade with no effect on the opposing vampire still
        // stuns its bearer at close range and burns (owner, 2026-11-10).
        for i in (0..2).filter(|&i| immune[i]) {
            let Some(w) = c.sides[i].strike_source else {
                continue;
            };
            if !matches!(strikes[i], Some(StrikeKind::CombatEnds { .. })) {
                continue;
            }
            let m = c.sides[i].minion;
            if source_rider(&self.state, Some(w), Effect::StunsAfterCombat)
                && c.range == Range::Close
                && !c.immune_to(i, self.state.cards[w.index()].card)
                && self.state.minions[m.index()].is_vampire()
            {
                let v = &mut self.state.minions[m.index()];
                v.locked = true;
                v.skip_unlock = true;
            }
            if source_rider(&self.state, Some(w), Effect::BurnAfterStrike) {
                c.burn_at_end.push(w);
            }
        }
        // Creep Show: the bearer's opponent dodged, or ended the combat as
        // a strike.
        let evaded: Vec<MinionId> = (0..2)
            .filter(|&i| {
                evades[i] || !barred[i] && matches!(strikes[i], Some(StrikeKind::CombatEnds { .. }))
            })
            .map(|i| c.sides[1 - i].minion)
            .collect();
        for m in evaded {
            self.combat_opponent_evaded(m);
        }
        let c = self.combat.as_mut().expect("combat context");
        let ends: Vec<usize> = (0..2)
            .filter(|&i| !barred[i] && matches!(strikes[i], Some(StrikeKind::CombatEnds { .. })))
            .collect();
        if !ends.is_empty() {
            let mut unlocks = Vec::new();
            for i in ends {
                let Some(StrikeKind::CombatEnds { unlock }) = strikes[i] else {
                    unreachable!()
                };
                let m = c.sides[i].minion;
                if let Some(a) = self.action.as_mut() {
                    a.ended_combat_early.push(m);
                }
                // Flash Grenade: after combat, the opposing vampire not
                // dodging, and its vampire bearer at close range, lock and
                // skip their next unlock (LSJ 20040601: again if unlocked
                // meanwhile; none if the combat goes on).
                if source_rider(
                    &self.state,
                    c.sides[i].strike_source,
                    Effect::StunsAfterCombat,
                ) {
                    let o = c.sides[1 - i].minion;
                    if !evades[1 - i] && self.state.minions[o.index()].is_vampire() {
                        c.after_combat_stun.push(o);
                    }
                    let own =
                        self.state.cards[c.sides[i].strike_source.expect("a weapon").index()].card;
                    if c.range == Range::Close
                        && self.state.minions[m.index()].is_vampire()
                        && !c.immune_to(i, own)
                    {
                        c.after_combat_stun.push(m);
                    }
                }
                // "Burn after use" with a combat ends strike (Flash
                // Grenade), against another combat ends too (LSJ
                // 20001127-2).
                if let Some(w) = c.sides[i]
                    .strike_source
                    .filter(|&w| source_rider(&self.state, Some(w), Effect::BurnAfterStrike))
                {
                    c.burn_at_end.push(w);
                }
                if unlock && !self.action.as_ref().is_some_and(|a| a.no_unlock) {
                    // "Unlock this vampire before combat ends": resolves with
                    // the strike, so it survives a continued combat (spec
                    // §4.9.2).
                    unlocks.push(m);
                }
                // Meld with the Land [vic]: likewise (RTR 20020501, LSJ
                // 20030717), a dodging opponent not (LSJ 19980526).
                if std::mem::take(&mut c.sides[i].unlock_opponent_rider)
                    && !evades[1 - i]
                    && !self.action.as_ref().is_some_and(|a| a.no_unlock)
                {
                    unlocks.push(c.sides[1 - i].minion);
                }
                // Catatonic Fear [PRE]: at close range, not dodged (LSJ
                // 19980526).
                if let Some(n) = c.sides[i].after_damage_rider.take() {
                    if (c.range == Range::Close || c.sides[i].after_damage_any) && !evades[1 - i] {
                        // A strike's damage after combat: reduced too (LSJ
                        // 20080630), and raised by Dam the Heart's River and
                        // Target Vitals' aim (ANK 20170111, PIB 20130319).
                        let target = c.sides[1 - i].minion;
                        let from = c.sides[i].minion;
                        let n = (n + c.sides[1 - i].more_damage_taken + c.sides[i].aim)
                            .saturating_sub(self.state.damage_reduction(target, from));
                        c.after_combat_damage
                            .push((target, n, from, c.sides[i].after_damage_any));
                    }
                }
                // Kiss of Cathari [OBF]/[PRE] likewise (LSJ 20070124).
                if std::mem::take(&mut c.sides[i].after_stun_rider)
                    && c.range == Range::Close
                    && !evades[1 - i]
                {
                    c.after_combat_stun.push(c.sides[1 - i].minion);
                }
                if let Some((h, blood, lock, close_only, only_one)) =
                    c.sides[i].after_put_rider.take()
                {
                    if (c.range == Range::Close || !close_only) && !evades[1 - i] {
                        c.after_combat_put
                            .push((h, c.sides[1 - i].minion, blood, lock, only_one));
                    }
                }
                // Oubliette [OBT]: even at long range, not dodged (LSJ
                // 19980526).
                if let Some(n) = c.sides[i].after_burn_rider.take() {
                    if !evades[1 - i] {
                        let from = c.sides[i].minion;
                        c.after_combat_burn.push((c.sides[1 - i].minion, n, from));
                    }
                }
                if let Some((n, by)) = c.sides[i].after_gain_rider.take() {
                    if !evades[1 - i] {
                        c.after_combat_blood.push((c.sides[1 - i].minion, n, by));
                    }
                }
                // Blissful Agony [VAL]: undodged (LSJ 20051020); a second
                // one lost (PIB 20120225).
                if let Some(t) = c.sides[i].redirect_rider.take() {
                    if !evades[1 - i] && (c.redirect.is_none() || c.redirect_first == Some(i)) {
                        c.redirect = Some((t, i));
                    }
                }
                if std::mem::take(&mut c.sides[i].continue_free)
                    && self.action.as_ref().is_some_and(|a| {
                        a.acting == c.sides[i].minion
                            && !a.resolved
                            && !a.failed
                            && a.outcome.is_none()
                    })
                {
                    self.action.as_mut().expect("action context").continue_free = true;
                }
                if let Some((blood, stealth)) = c.sides[i].continue_rider.take() {
                    // Form of Mist [PRO]: only the acting minion "was
                    // blocked" (RTR 19970630, LSJ 20070219, rules-qa 132.3).
                    if self.action.as_ref().is_some_and(|a| {
                        a.acting == c.sides[i].minion
                            && !a.resolved
                            && !a.failed
                            && a.outcome.is_none()
                    }) {
                        let a = self.action.as_mut().expect("action context");
                        a.continuation = Some((blood, stealth));
                    }
                }
            }
            c.round_over = true;
            for s in &mut c.sides {
                s.set_strike(None);
                s.strike_at = None;
            }
            for m in unlocks {
                self.unlock_minion(m);
            }
            // Combat ended before the other strike resolved: a card to be
            // put in play as it lands stays in the ash heap.
            self.discard_held(false);
            return;
        }
        // Ghoul Retainer using a weapon whose strike ends combat (Flash
        // Grenade): the combat ends before damage, its riders as its
        // strike's, the employer its bearer (LSJ 20080210; environmental
        // damage group: RTR 19941109).
        let ends: Vec<(usize, CardId)> = if c.pair == 0 && !c.held_pass {
            (0..2)
                .filter(|&i| !barred[i])
                .flat_map(|i| {
                    retainer_uses_now(&self.state, c, i)
                        .into_iter()
                        .filter(|&(_, w, _)| {
                            weapon_strike_kind(&self.state, w)
                                .is_some_and(|k| matches!(k, StrikeKind::CombatEnds { .. }))
                        })
                        .map(move |(_, w, _)| (i, w))
                })
                .collect()
        } else {
            Vec::new()
        };
        if !ends.is_empty() {
            for (i, w) in ends {
                let (m, o) = (c.sides[i].minion, c.sides[1 - i].minion);
                if source_rider(&self.state, Some(w), Effect::StunsAfterCombat) {
                    if self.state.minions[o.index()].is_vampire() {
                        c.after_combat_stun.push(o);
                    }
                    if c.range == Range::Close && self.state.minions[m.index()].is_vampire() {
                        c.after_combat_stun.push(m);
                    }
                }
                if source_rider(&self.state, Some(w), Effect::BurnAfterStrike) {
                    c.burn_at_end.push(w);
                }
            }
            c.round_over = true;
            for s in &mut c.sides {
                s.set_strike(None);
                s.strike_at = None;
            }
            self.discard_held(false);
            return;
        }
        // First strike (rulebook "First Strike"), a dodge still protecting;
        // the pool's only one (Donnybrook [obf]) burns equipment, so a
        // weapon burned loses its strike, below.
        let mut strikes = strikes;
        let first: Vec<usize> = (0..2)
            .filter(|&i| c.sides[i].first_strike && strikes[i].is_some())
            .collect();
        let equipment_first = |k: Option<StrikeKind>| {
            matches!(
                k,
                Some(
                    StrikeKind::BurnEquipment { .. }
                        | StrikeKind::RangedBurnEquipment
                        | StrikeKind::StealEquipment
                )
            )
        };
        if let [i] = first[..]
            .iter()
            .copied()
            .filter(|&i| equipment_first(strikes[i]))
            .collect::<Vec<_>>()[..]
        {
            let ranged = strikes[i] == Some(StrikeKind::RangedBurnEquipment);
            let steal = strikes[i] == Some(StrikeKind::StealEquipment);
            let j = 1 - i;
            let dodged = evades[j]
                && !self
                    .state
                    .undodgeable(c.sides[i].minion, c.sides[i].strike_source)
                && !c.sides[i].undodgeable_strike
                && !c.sides[i].undodgeable_round;
            let burned = c.sides[i].strike_weapon.filter(|w| {
                let wc = &self.state.cards[w.index()];
                // A dodge spares no retainer (rulebook "Dodge"; rules-qa
                // 113.86); Eyes of Blades [AUS][CEL] its cards too.
                (!dodged || self.state.is_retainer(*w))
                    && !c.sides[j].untouchable_round
                    && (ranged || c.range == Range::Close)
                    && wc.present()
                    && wc.host == Some(c.sides[j].minion)
            });
            strikes[i] = None;
            if let Some(w) = burned {
                let striker = self.combat.as_ref().expect("combat context").sides[i].minion;
                if steal {
                    self.steal_equipment(w, striker);
                } else {
                    let equipment = LIBRARY[self.state.cards[w.index()].card as usize]
                        .types
                        .contains(&crate::library::CardType::Equipment);
                    self.burn_card_in_play(w);
                    // Aye: the striker burned an equipment (rules-qa 109.6).
                    if equipment {
                        self.burn_one_burning(striker);
                    }
                }
            }
        }
        let c = self.combat.as_mut().expect("combat context");
        // Darkness Within: (its card, the minion drained) this round, at
        // either range, dodge or not (LSJ 20051123); before the steals if
        // the acting Methuselah ordered it so (LSJ 20020301).
        let mut drained: Vec<(CardId, MinionId)> = if c.pair == 0 && !c.held_pass {
            c.live_drains(&self.state)
        } else {
            Vec::new()
        };
        if c.drain_first == Some(true) {
            for (card, foe) in std::mem::take(&mut drained) {
                drain_one(&mut self.state, card, foe);
            }
        }
        // A strike from a card no longer on the striker has no effect (spec
        // §4.10.4); a card on nobody strikes for whoever uses it (Watchtower:
        // The Wolves Feed).
        let st = &self.state;
        let mut strikes: [Option<StrikeKind>; 2] = std::array::from_fn(|i| {
            let s = &c.sides[i];
            match s.strike_source {
                Some(w)
                    if !(st.cards[w.index()].present()
                        && st.cards[w.index()].bearer().is_none_or(|b| b == s.minion)) =>
                {
                    None
                }
                _ => strikes[i],
            }
        });
        // A vampire striking "with first strike" (Elimelech, Wise Frog's
        // read with the opponent): the opposing non-dodge strike waits for
        // its damage (`held_strike`, rulebook "First Strike").
        let printed_first: [bool; 2] = std::array::from_fn(|i| {
            let ctx = crate::state::PrintedCtx {
                opponent: Some(c.sides[1 - i].minion),
                ..Default::default()
            };
            // Ruth McGinley's, striking with a gun.
            let gun = c.sides[i]
                .strike_source
                .is_some_and(|w| cards::is_gun(st.cards[w.index()].card));
            st.printed_mod(c.sides[i].minion, cards::Stat::FirstStrike, ctx) > 0
                || st.bearer_always(c.sides[i].minion, cards::Stat::FirstStrike) > 0
                || c.sides[i].first_strike_round
                || c.sides[i].hand_melee_first_round
                    && (c.sides[i].hand_struck || c.sides[i].melee_struck)
                || c.pair == 0 && c.sides[i].initial_first_strike
                || gun && st.printed_mod(c.sides[i].minion, cards::Stat::GunFirstStrike, ctx) > 0
        });
        // A card's first strike on another strike (Anesthetic Touch [OBE])
        // holds the opposing strike back alike.
        let first: [bool; 2] = std::array::from_fn(|i| {
            printed_first[i] || (c.sides[i].first_strike && !equipment_first(strikes[i]))
        });
        for i in 0..2 {
            let j = 1 - i;
            if first[i]
                && !first[j]
                && !c.sides[j].first_strike
                && strikes[i].is_some()
                && !evades[i]
                && strikes[j].is_some()
                && !evades[j]
            {
                c.held_strike = Some((j, c.sides[j].clone()));
                strikes[j] = None;
            }
        }
        let strength: [u8; 2] =
            std::array::from_fn(|i| c.strike_strength(st, self.action.as_ref(), i));
        let close = c.range == Range::Close;
        // Ranged strikes aimed at a retainer: (retainer, amount, steal,
        // striking side), applied once the strikes are read.
        let mut retainer_hits: Vec<(CardId, u8, bool, usize)> = Vec::new();
        // Strikes aimed at the opposing Winged Second: (second, amount,
        // aggravated, steal, striking side).
        let mut second_hits: Vec<(MinionId, u8, bool, bool, usize)> = Vec::new();
        // Ghoul Retainer's weapon uses: the weapons burned after use and the
        // counters their damage burns.
        let mut retainer_spent = RetainerSpent::default();
        // Retainer damage, in the normal strike pair only (not repeated by
        // additional strikes, RTR 19941109), dodge or not (rulebook
        // "Environmental damage").
        if c.pair == 0 && !c.held_pass {
            for i in 0..2 {
                let mut n = st.retainer_damage(c.sides[i].minion);
                // At close range only (Dread Mastiff).
                if c.range == Range::Close {
                    let (m, o) = (c.sides[i].minion, c.sides[1 - i].minion);
                    n += st
                        .hosted(m)
                        .map(|l| st.retainer_damage_close(l, m, o))
                        .sum::<u8>();
                    // Duma Rafiki: its damage unless it burns a weapon.
                    n += st
                        .hosted(m)
                        .map(|l| match l.modifier {
                            cards::Modifier::RetainerBurnsWeaponOrDamagesClose(k)
                                if !c
                                    .retainer_picks
                                    .iter()
                                    .any(|p| p.0 == l.source && p.1.is_some()) =>
                            {
                                k
                            }
                            _ => 0,
                        })
                        .sum::<u8>();
                }
                // Ghoul Retainer: its weapon use instead of its damage.
                let uses = retainer_uses_now(st, c, i);
                if c.range == Range::Close {
                    let (m, o) = (c.sides[i].minion, c.sides[1 - i].minion);
                    for l in st
                        .hosted(m)
                        .filter(|l| uses.iter().any(|u| u.0 == l.source))
                    {
                        n = n.saturating_sub(st.retainer_damage_close(l, m, o));
                    }
                }
                // Carolina Vález: immune to retainers' damage; Eyes of Blades
                // [AUS][CEL]: none has an effect.
                let target = c.sides[1 - i].minion;
                let immune =
                    st.printed_mod(target, cards::Stat::NoRetainerDamage, Default::default()) > 0
                        || c.sides[1 - i].untouchable_round;
                if immune {
                    n = 0;
                }
                for (_, w, strength) in uses {
                    let weapon_immune = immune
                        || st.weapon_damage_immune(target, Some(st.cards[w.index()].card))
                        || c.sides[1 - i].weapon_proof;
                    retainer_weapon_use(st, c, i, w, strength, weapon_immune, &mut retainer_spent);
                }
                // Inflict: each damaging retainer takes its damage too.
                if n > 0 && c.sides[1 - i].reflects {
                    let striker = c.sides[i].minion;
                    for l in st.in_play_layers() {
                        let k = match l.modifier {
                            cards::Modifier::RetainerDamage(k) => k,
                            cards::Modifier::RetainerDamageWhen { n: k, who }
                                if who.is(st, striker) =>
                            {
                                k
                            }
                            cards::Modifier::RetainerDamageClose { .. }
                                if c.range == Range::Close =>
                            {
                                st.retainer_damage_close(l, striker, c.sides[1 - i].minion)
                            }
                            _ => continue,
                        };
                        if k > 0 && st.cards[l.source.index()].host == Some(striker) {
                            retainer_hits.push((l.source, k, false, i));
                        }
                    }
                }
                // Dam the Heart's River: a retainer's damage too; Walks-With-
                // Might's less.
                if n > 0 {
                    n += c.sides[1 - i].more_damage_taken;
                    n = n.saturating_sub(st.damage_less_each(c.sides[1 - i].minion));
                }
                c.sides[1 - i].pending.add(n, false);
                c.sides[1 - i].from_retainers += n;
                // Winged Second: the strike it chose beside its side's,
                // as if at close range, read with its own side standing
                // in; a dodge avoiding it, prevented as a strike from the
                // opposing minion. Its weapon gone, no effect.
                if let Some(mut second) = c.sides[i].second_strike.take() {
                    let w = second.minion;
                    let armed = second.strike_source.is_none_or(|x| {
                        st.cards[x.index()].present() && st.cards[x.index()].host == Some(w)
                    });
                    let dodged = evades[1 - i]
                        && !st.undodgeable(w, second.strike_source)
                        && !second.undodgeable_strike
                        && !second.undodgeable_round
                        || c.sides[1 - i].untouchable_round;
                    let k = second
                        .strike
                        .filter(|k| matches!(k, StrikeKind::Hand { .. } | StrikeKind::Melee { .. }))
                        .filter(|_| armed && !dodged && st.minions[w.index()].ready());
                    if let Some(k) = k {
                        std::mem::swap(&mut c.sides[i], &mut second);
                        let range = std::mem::replace(&mut c.range, Range::Close);
                        let strength = c.strike_strength(st, self.action.as_ref(), i);
                        let hit = c.strike_hit(st, self.action.as_ref(), i, k, strength);
                        c.range = range;
                        std::mem::swap(&mut c.sides[i], &mut second);
                        if let Some(h) = hit {
                            c.sides[1 - i].strike_hit(h.n, h.aggravated, false);
                        }
                    }
                    c.sides[i].second_strike = Some(second);
                }
                // Environmental damage (Carrion Crows): dodge or not.
                let mut n = c.sides[i].environmental;
                if c.range == Range::Close {
                    n += c.sides[i].environmental_close;
                }
                if let Some((k, r)) = c.sides[i].environmental_round {
                    if r == c.round {
                        n += k;
                    }
                }
                n += c.sides[i]
                    .environmental_while
                    .iter()
                    .filter(|&&(card, _)| st.cards[card.index()].present())
                    .map(|&(_, k)| k)
                    .sum::<u8>();
                if let Some((k, r)) = c.sides[i].resolution_damage {
                    if r == c.round {
                        c.sides[1 - i].unpreventable += k + c.sides[1 - i].more_damage_taken;
                    }
                }
                // Blissful Agony [val]: environmental, through a dodge (RTR
                // 19970630, RTR 19941109).
                let k = c.sides[i].resolution_damage_close;
                if k > 0 && c.range == Range::Close {
                    c.sides[1 - i].unpreventable += k + c.sides[1 - i].more_damage_taken;
                }
                // Dam the Heart's River: environmental damage too (ANK
                // 20181128); Walks-With-Might's less.
                if n > 0 {
                    n += c.sides[1 - i].more_damage_taken;
                    n = n.saturating_sub(st.damage_less_each(c.sides[1 - i].minion));
                }
                c.sides[1 - i].pending.add(n, false);
                // Fear of the Void Below [DAI]: dodge or not.
                let k = c.sides[i].discards_each_round;
                if k > 0 {
                    c.discards_due.push((c.sides[1 - i].seat, k));
                }
            }
        }
        for s in &mut c.sides {
            s.self_damage = 0;
        }
        // Breath of the Dragon at close range, Burst of Sunlight at any: the
        // striker takes its environmental aggravated damage, dodged or not
        // (LSJ 19970801, ANK 20221212).
        for (i, strike) in strikes.iter().enumerate() {
            let Some((n, close_only, aggravated)) = c.sides[i].self_strike_damage.take() else {
                continue;
            };
            if strike.is_some() && n > 0 && (!close_only || c.range == Range::Close) {
                c.sides[i].pending.add(n, aggravated);
                c.sides[i].self_damage += n;
            }
        }
        // Zip Gun, Bomb: its bearer takes environmental damage as it
        // strikes with it, once each combat; a weapon gone before its strike
        // resolves deals none (LSJ 19970801, LSJ 20100310).
        for (i, strike) in strikes.iter().enumerate() {
            if let Some(w) = c.sides[i].strike_source.filter(|_| strike.is_some()) {
                let n = cards::lookup(st.cards[w.index()].card).and_then(|d| {
                    d.abilities
                        .iter()
                        .flat_map(|m| m.effects)
                        .find_map(|e| match e {
                            Effect::BearerDamageOncePerCombat(n) => Some(*n),
                            _ => None,
                        })
                });
                if let Some(n) =
                    n.filter(|_| st.cards[w.index()].present() && !c.bearer_damaged.contains(&w))
                {
                    c.sides[i].pending.add(n, false);
                    c.sides[i].self_damage += n;
                    c.bearer_damaged.push(w);
                }
            }
        }
        // This pair's damage from the opposing strikes, apart.
        for s in &mut c.sides {
            s.strike_damage = Damage::default();
        }
        c.abilities_used_exchange.clear();
        c.played_exchange.clear();
        // A dodge has no effect on a strike that cannot be dodged
        // (Aggressive Corpse, Dust Up [ani]; LSJ 20030902-2).
        let dodged: [bool; 2] = std::array::from_fn(|i| {
            evades[1 - i]
                && !st.undodgeable(c.sides[i].minion, c.sides[i].strike_source)
                && !c.sides[i].undodgeable_strike
                && !c.sides[i].undodgeable_round
        });
        // A strike at the vampire with no effect on it: Eyes of Blades
        // [AUS][CEL] (its cards too), Gemini's Mirror [OBF] on a tails, a
        // coin each strike, heads ending it (its cards not: LSJ 20031118).
        // Not a dodge: an undodgeable strike too.
        let mut void = [false; 2];
        for i in 0..2 {
            let j = 1 - i;
            let Some(k) = strikes[i] else { continue };
            if matches!(k, StrikeKind::Dodge | StrikeKind::CombatEnds { .. })
                || c.sides[i].aimed_aside()
            {
                continue;
            }
            let on_cards = matches!(
                k,
                StrikeKind::BurnEquipment { .. }
                    | StrikeKind::RangedBurnEquipment
                    | StrikeKind::StealEquipment
                    | StrikeKind::BurnWeapon
            );
            if c.sides[j].untouchable_round {
                void[i] = true;
            } else if c.sides[j].mirror && !on_cards {
                if self.rng.effect().below(2) == 0 {
                    void[i] = true;
                } else {
                    c.sides[j].mirror = false;
                }
            }
        }
        // Does the strike land — in range, not dodged, not aimed at a
        // retainer?
        let lands: [bool; 2] = std::array::from_fn(|i| {
            !c.sides[i].aimed_aside()
                && !dodged[i]
                && !void[i]
                && match strikes[i] {
                    Some(StrikeKind::Hand { .. } | StrikeKind::Melee { .. }) => {
                        close || c.sides[i].as_ranged
                    }
                    Some(
                        StrikeKind::Damage { ranged, .. }
                        | StrikeKind::StealBlood { ranged, .. }
                        | StrikeKind::CardEffect { ranged },
                    ) => ranged || close || c.sides[i].as_ranged,
                    // A strike works at close range unless it says ranged
                    // (owner, 2026-09-26: rules-qa 21.1).
                    Some(
                        StrikeKind::TorporOrBurn
                        | StrikeKind::Torpor { .. }
                        | StrikeKind::Corrupt
                        | StrikeKind::StealOpponent { .. },
                    ) => close,
                    Some(
                        StrikeKind::BurnWeapon
                        | StrikeKind::RangedBurnEquipment
                        | StrikeKind::RangedStrength { .. }
                        | StrikeKind::BurnLife { .. }
                        | StrikeKind::Area { .. }
                        | StrikeKind::CapacityGap { .. }
                        | StrikeKind::ChosenWeaponDamage { .. },
                    ) => true,
                    Some(StrikeKind::ChosenWeaponPoolCost) => close || c.sides[i].as_ranged,
                    Some(StrikeKind::BurnEquipment { .. } | StrikeKind::StealEquipment) => close,
                    Some(StrikeKind::Dodge | StrikeKind::CombatEnds { .. }) | None => false,
                }
        });
        let mut taken_cards: Vec<(CardId, MinionId)> = Vec::new();
        for (i, &landed) in lands.iter().enumerate() {
            let (m, foe) = (c.sides[i].minion, c.sides[1 - i].minion);
            if let Some(n) = c.sides[i].liquefy_rider.take().filter(|_| landed) {
                if st.minions[foe.index()].is_ally() {
                    c.sides[1 - i].burned_by_strike = true;
                } else if st.younger_by(foe, m, st.minions[m.index()].owner) {
                    c.landed.push(Landed::Liquefy(foe, n));
                }
            }
            // Burned after use, dodged too; a no-op on an ally.
            if let Some(n) = c.sides[i].distill_rider.take() {
                if let Some(w) = c.sides[i].strike_source {
                    let on = landed && st.minions[foe.index()].is_vampire();
                    c.landed.push(Landed::Distill(on.then_some((foe, n)), w));
                }
            }
            if std::mem::take(&mut c.sides[i].diablerie_rider)
                && landed
                && st.younger_by(foe, m, st.minions[m.index()].owner)
            {
                c.diablerie = Some((m, foe));
                c.round_over = true;
            }
            if std::mem::take(&mut c.sides[i].stuns_on_hit) && landed {
                c.landed.push(Landed::Stun(foe));
            }
            // Escaped Mental Patient: a dodged or voided strike resolved
            // too, without effect on the opposing minion (rules-qa 122.62).
            if std::mem::take(&mut c.sides[i].burn_self_rider)
                && strikes[i].is_some()
                && !c.burn_self_at_end.contains(&m)
            {
                c.burn_self_at_end.push(m);
            }
            // Absorb the Mind [MYT]: still on the opposing minion, its
            // Discipline still not superior on the striker (LSJ
            // 20011205-2).
            if let Some(w) = c.sides[i].steal_card_on_hit.take().filter(|_| landed) {
                let wc = &st.cards[w.index()];
                if wc.present()
                    && wc.host == Some(foe)
                    && st
                        .card_discipline(w)
                        .is_some_and(|d| st.discipline_level(m, d) < 2)
                {
                    taken_cards.push((w, m));
                }
            }
            // Pounce: landing, no more strike this round; dodged, the
            // striker's environmental damage and the opposing press (LSJ
            // 19970801, TOM 19960521).
            if std::mem::take(&mut c.sides[i].bars_strikes_on_hit) && landed {
                c.sides[1 - i].no_strike_round = Some(c.round);
            }
            let n = std::mem::take(&mut c.sides[i].dodged_rider);
            if n > 0 && dodged[i] && strikes[i].is_some() {
                c.sides[i].pending.add(n, false);
                c.sides[i].self_damage += n;
                c.sides[1 - i].presses += 1;
            }
            // Autonomic Mastery [DOM]: "unless it is dodged".
            if dodged[i] && c.sides[i].ends_unless_dodged {
                c.sides[i].ends_combat_after = false;
            }
            if std::mem::take(&mut c.sides[i].burns_ally_on_hit)
                && landed
                && st.minions[c.sides[1 - i].minion.index()].is_ally()
            {
                c.sides[1 - i].burned_by_strike = true;
            }
        }
        // Smite: its strike resolving, dodged or not, burns the electronic
        // equipment on both combatants, every Smite's flag cleared.
        let smites = [0, 1].map(|i| std::mem::take(&mut c.sides[i].burns_electronic));
        let electronic: Vec<MinionId> = if (0..2).any(|i| smites[i] && strikes[i].is_some()) {
            vec![c.sides[0].minion, c.sides[1].minion]
        } else {
            Vec::new()
        };
        // A card the strike puts on the opposing minion, as it lands (else
        // it stays in the ash heap).
        let mut placed: Vec<(Held, MinionId)> = Vec::new();
        for (i, &landed) in lands.iter().enumerate() {
            if let Some(h) = c.sides[i].held.take() {
                let foe = c.sides[1 - i].minion;
                // "A minion can have only one" (Scorpion's Touch): still
                // played, not put on (rules-qa 99.2).
                let one = std::mem::take(&mut c.sides[i].held_only_one);
                if landed && !(one && st.holds_its_name(foe, h.card)) {
                    placed.push((h, foe));
                }
            }
            // Dodged or voided, the strike resolved: placed (rules-qa
            // 76.10, 122.62).
            if let Some(h) = c.sides[i].held_self.take() {
                placed.push((h, c.sides[i].minion));
            }
        }
        // A weapon put on the opposing vampire as its strike lands, becoming
        // another card (Enhanced Coagulant); dodged, it stays (ANK
        // 20220923).
        let mut becoming: Vec<(CardId, MinionId)> = Vec::new();
        for (i, &landed) in lands.iter().enumerate() {
            let opp = c.sides[1 - i].minion;
            if let Some(w) = c.sides[i].strike_source {
                // A weapon inflicting no damage (Blood Rage) still moves.
                if landed
                    && st.minions[opp.index()].is_vampire()
                    && source_rider(st, Some(w), Effect::BecomesOnOpponent)
                {
                    becoming.push((w, opp));
                }
            }
        }
        // Strike riders fire as the strike lands (LSJ 20040928) and reach
        // the weapon strikes resolving with it (ANK 20170519): Blood Rage,
        // Soul Burn.
        for (i, &landed) in lands.iter().enumerate() {
            let j = 1 - i;
            let s = &c.sides[i];
            if !(s.fortitude_proof || s.nullifies_weapons || s.equipment_proof) {
                continue;
            }
            if landed {
                let (fp, nw, ep) = (s.fortitude_proof, s.nullifies_weapons, s.equipment_proof);
                // "The opposing vampire's" weapons: not an ally's.
                let vampire = !st.minions[c.sides[j].minion.index()].is_ally();
                c.sides[j].no_fortitude_prevention |= fp;
                c.sides[j].no_equipment_prevention |= ep;
                c.sides[j].weapons_harmless |= nw && vampire;
            }
        }
        // Death of the Drum: landed, this round's prevention barred but by
        // cards requiring its Disciplines (LSJ 20050628).
        for (i, &landed) in lands.iter().enumerate() {
            if let Some(only) = c.sides[i].preventable_only_by.filter(|_| landed) {
                c.sides[1 - i].prevention_only_by = Some(only);
            }
        }
        // Weapon strikes that inflict no damage this round; Darkling
        // Trickery [MYT]'s, that strike.
        let harmless: [bool; 2] = std::array::from_fn(|i| {
            (c.sides[i].weapons_harmless || c.sides[i].strike_harmless)
                && c.sides[i]
                    .strike_source
                    .is_some_and(|w| cards::is_weapon(st.cards[w.index()].card))
        });
        // Weapon strikes the opposing minion is immune to: inflicted, never
        // successfully, none lands on it (rules-qa 116.138), any damage the
        // strike adds included (Mictlantecuhtli; TOM 19960225); its retainers
        // still hit.
        let weapon_proof: [bool; 2] = std::array::from_fn(|i| {
            c.sides[i]
                .strike_source
                .map(|w| st.cards[w.index()].card)
                .filter(|&w| cards::is_weapon(w))
                .is_some_and(|w| st.weapon_damage_immune(c.sides[1 - i].minion, Some(w)))
        });
        let mut steals = [0u8; 2];
        let mut life_burns: Vec<(MinionId, u8)> = Vec::new();
        // Contagion [DAI]: the striking sides whose corruption lands.
        let mut corrupts: Vec<usize> = Vec::new();
        // Coma [DEM]: the vampires that do not unlock as normal next.
        let mut comatose: Vec<MinionId> = Vec::new();
        let mut burn_weapons: Vec<CardId> = Vec::new();
        // Strikers whose strike burned an equipment (Aye, rules-qa 109.6).
        let mut equipment_burners: Vec<MinionId> = Vec::new();
        // Fast Hands: (weapon, striker) to move as the strikes land.
        let mut stolen_equipment: Vec<(CardId, MinionId)> = Vec::new();
        // Dagger: (struck side, weapon) watched for prevention.
        let mut dagger_watch: Vec<(usize, CardId)> = Vec::new();
        // Weapons losing counters per damage inflicted (Weighted Walking
        // Stick): the card and the points.
        let mut counter_hits: Vec<(CardId, u8)> = Vec::new();
        let struck_before = [c.sides[0].struck_round, c.sides[1].struck_round];
        let ammo = c.ammo.clone();
        for i in 0..2 {
            let j = 1 - i;
            let Some(k) = strikes[i] else {
                continue;
            };
            // Putrefaction [THN]: each strike it makes, dodged or not.
            let rot: u8 = st
                .borne(c.sides[i].minion)
                .map(|l| match l.modifier {
                    cards::Modifier::HostDamagedWhenStriking(n) => n,
                    _ => 0,
                })
                .sum();
            c.sides[i].unpreventable += rot;
            // "Burn after use" (Waxen Poetica, Molotov Cocktail): its strike
            // resolved, dodged too (owner: rules-qa 84.2); one combat ended
            // before never got here.
            if let Some(w) = c.sides[i]
                .strike_source
                .filter(|&w| source_rider(st, Some(w), Effect::BurnAfterStrike))
            {
                burn_weapons.push(w);
            }
            // Dragon's Breath Rounds: the gun burned after its strike
            // resolution, dodged too; not if combat ended first (LSJ
            // 19981006, LSJ 20001127-2).
            let breath = |w: CardId| {
                ammo.iter().find_map(|&(g, a)| match a {
                    cards::Ammo::AggravatedDamage { n } if g == w => Some(n),
                    _ => None,
                })
            };
            if let Some(w) = c.sides[i].strike_source.filter(|&w| breath(w).is_some()) {
                burn_weapons.push(w);
            }
            // Dagger: its resolved strike, dodged too.
            if let Some(w) = c.sides[i].strike_source {
                if strike_rider(st, w, k, Effect::BurnIfDamagePrevented) {
                    dagger_watch.push((j, w));
                }
                if let Some(d) = all_prevented_rider(st, w) {
                    c.sides[j].all_prevented_watch = Some((w, d));
                    c.sides[j].strike_prevented_by = (0, 0);
                }
                if strike_rider(st, w, k, Effect::OutOfPlayUntilActionEnd) {
                    c.sides[i].out_after = Some(w);
                }
            }
            if let Some(w) = c.sides[i]
                .strike_source
                .filter(|w| cards::is_weapon(st.cards[w.index()].card))
            {
                c.sides[i].used_weapons.push(w);
            }
            // "After the bearer strikes with this gun" (AK-47; Caseless
            // Rounds on it): struck, dodged or not; one limited
            // additional-strike source a round.
            if let Some(w) = c.sides[i].strike_source {
                if (source_rider(st, Some(w), Effect::AdditionalStrikeWithSource)
                    || c.ammo.contains(&(w, cards::Ammo::CaselessRounds)))
                    && !c.sides[i].limited_used
                {
                    c.sides[i].additional += 1;
                    c.sides[i].limited_used = true;
                    c.sides[i].additional_with = Some(w);
                }
            }
            // Valerius Maior: after a strike card his requirements take,
            // dodged or not, the same limit.
            let like = cards::Stat::StrikeGrantsLikeStrike;
            if c.sides[i].strike_play.is_some()
                && !c.sides[i].limited_used
                && st.printed_in_play(like)
                && st.printed_mod(
                    c.sides[i].minion,
                    like,
                    crate::state::PrintedCtx {
                        card: c.sides[i].strike_play,
                        ..Default::default()
                    },
                ) > 0
            {
                c.sides[i].additional += 1;
                c.sides[i].limited_used = true;
                c.sides[i].additional_like = Some(like);
            }
            let dodged = dodged[i] || void[i];
            // Resilient Mind: the opposing minion is immune to this strike
            // card's non-damage effects too (rules-qa 126.157).
            let card_immune = st
                .immune_to
                .0
                .contains(&(*c.sides[i].strike_copy, c.sides[j].minion));
            // Blood of the Cobra: a fixed-damage strike reaches at long range,
            // a hand or melee weapon's damage at close only (RTR 20010711).
            let close_i = close
                || c.sides[i].as_ranged
                    && matches!(k, StrikeKind::Damage { .. })
                    && !c.sides[i].strike_source.is_some_and(|w| st.melee_weapon(w));
            // Mayaparisatya [chi]: the opposing weapons inflict no damage
            // on it, none inflicted (not an immunity).
            let harmless_i = harmless[i]
                || c.sides[j].weapon_proof
                    && c.sides[i]
                        .strike_source
                        .is_some_and(|w| cards::is_weapon(st.cards[w.index()].card));
            // Strike at the True Flesh: the normal damage this weapon's
            // strike adds, preventable only by equipment or strikes.
            let hardened = c.sides[i].strike_source.is_some_and(|w| {
                c.sides[i]
                    .weapon_round
                    .iter()
                    .any(|&(x, .., h)| x == w && h)
            });
            let normal_before = c.sides[j].pending.normal;
            // Aimed at a retainer: a dodge does not protect it (rulebook
            // "Dodge"); gone or moved by now, the strike has no effect.
            if let Some(r) = c.sides[i].strike_at {
                let rc = &st.cards[r.index()];
                // Shell Break: no non-aggravated damage inflicted on it.
                let spared = |aggravated: bool| !aggravated && st.retainer_immune_non_aggravated(r);
                if rc.present() && rc.host == Some(c.sides[j].minion) {
                    match k {
                        StrikeKind::Damage { .. } if harmless[i] => {}
                        StrikeKind::Damage { aggravated, .. } if spared(aggravated) => {}
                        StrikeKind::Damage { n, ranged, .. } => {
                            let more =
                                ranged_bonus(st, c, i, ranged, cards::Stat::RangedStrikeDamage);
                            // Coagulate Blood: the opposing minion an ally,
                            // its retainer aimed at (advanced rules §4.2.3).
                            let ally = if n > 0 && st.minions[c.sides[j].minion.index()].is_ally() {
                                c.sides[i].plus_vs_ally as i32
                            } else {
                                0
                            };
                            retainer_hits.push((
                                r,
                                (n as i32 + more + ally).max(0) as u8,
                                false,
                                i,
                            ));
                        }
                        StrikeKind::StealBlood { n, ranged } => {
                            let more =
                                ranged_bonus(st, c, i, ranged, cards::Stat::RangedStrikeSteal);
                            retainer_hits.push((r, (n as i32 + more).max(0) as u8, true, i));
                        }
                        StrikeKind::RangedStrength { .. } if !harmless[i] => {
                            if let Some(h) = c
                                .strike_hit(st, self.action.as_ref(), i, k, strength[i])
                                .filter(|h| !spared(h.aggravated))
                            {
                                retainer_hits.push((r, h.n, false, i));
                            }
                        }
                        // Target Retainer: a hand or melee weapon strike at
                        // close range.
                        StrikeKind::Hand { .. } | StrikeKind::Melee { .. }
                            if close && !harmless[i] =>
                        {
                            if let Some(h) = c
                                .strike_hit(st, self.action.as_ref(), i, k, strength[i])
                                .filter(|h| !spared(h.aggravated))
                            {
                                retainer_hits.push((r, h.n, false, i));
                            }
                        }
                        _ => {}
                    }
                }
                continue;
            }
            // Aimed at the opposing Winged Second, as at a retainer: a dodge
            // does not protect it; gone or in torpor by now, no effect.
            if c.sides[i].strike_at_second {
                let second = c.sides[j].second.filter(|&w| st.minions[w.index()].ready());
                if let Some(w) = second {
                    match k {
                        StrikeKind::Damage {
                            n,
                            ranged,
                            aggravated,
                        } if !harmless[i] => {
                            let more =
                                ranged_bonus(st, c, i, ranged, cards::Stat::RangedStrikeDamage);
                            let n = (n as i32 + more).max(0) as u8;
                            second_hits.push((w, n, aggravated, false, i));
                        }
                        StrikeKind::StealBlood { n, ranged } => {
                            let more =
                                ranged_bonus(st, c, i, ranged, cards::Stat::RangedStrikeSteal);
                            let n = (n as i32 + more).max(0) as u8;
                            second_hits.push((w, n, false, true, i));
                        }
                        StrikeKind::RangedStrength { .. } if !harmless[i] => {
                            if let Some(h) =
                                c.strike_hit(st, self.action.as_ref(), i, k, strength[i])
                            {
                                second_hits.push((w, h.n, h.aggravated, false, i));
                            }
                        }
                        StrikeKind::Hand { .. } | StrikeKind::Melee { .. }
                            if close && !harmless[i] =>
                        {
                            if let Some(h) =
                                c.strike_hit(st, self.action.as_ref(), i, k, strength[i])
                            {
                                second_hits.push((w, h.n, h.aggravated, false, i));
                            }
                        }
                        _ => {}
                    }
                }
                continue;
            }
            // A strike the opposing minion is immune to, not dodged: none
            // lands, but it is inflicted (rules-qa 116.138).
            let ignored = if strike_reaches(k, close_i, harmless_i) && !dodged {
                c.immune_hit(st, self.action.as_ref(), i, k, strength[i])
            } else {
                0
            };
            if ignored > 0 {
                c.sides[j].immune_hit(ignored);
                if let Some(w) = c.sides[i].strike_source.filter(|&w| {
                    matches!(k, StrikeKind::Melee { .. })
                        && source_rider(st, Some(w), Effect::CountersPerDamage)
                }) {
                    counter_hits.push((w, ignored));
                }
            }
            match k {
                StrikeKind::Hand { .. } => {
                    if strike_reaches(k, close_i, harmless_i) && !dodged && !weapon_proof[i] {
                        let h = c.strike_hit(st, self.action.as_ref(), i, k, strength[i]);
                        let h = h.expect("a damage strike");
                        c.sides[j].strike_hit(h.n, h.aggravated, false);
                        c.sides[j].guard_hit(h.n);
                        // Inflict: the amount on the striker too, normal
                        // (owner, rules-qa 102.15), prevented or not, an
                        // immunity's too (116.44); King of the Mountain
                        // [FOR] this round, each copy.
                        let times = c.sides[j].reflects as u8 + c.sides[j].reflects_hand_round;
                        for _ in 0..times {
                            c.sides[i].pending.add(h.n + ignored, false);
                        }
                    }
                    // Forearm Block: this hand strike's damage, prevented as
                    // it resolves (RTR 20041202), the shield spent.
                    if strike_reaches(k, close_i, harmless_i) && !dodged {
                        let n = std::mem::take(&mut c.sides[j].hand_shield);
                        if n > 0 {
                            c.sides[j].prevent_strike(n, true);
                        }
                    }
                }
                StrikeKind::Melee { .. } => {
                    if strike_reaches(k, close_i, harmless_i) && !dodged && !weapon_proof[i] {
                        let h = c.strike_hit(st, self.action.as_ref(), i, k, strength[i]);
                        let StrikeHit { n, aggravated, .. } = h.expect("a damage strike");
                        c.sides[j].strike_hit(n, aggravated, false);
                        c.sides[j].guard_hit(n);
                        if !aggravated
                            && cleaves(self.action.as_ref(), c.sides[i].strike_source) > 0
                        {
                            c.sides[j].cleaved_hit += n;
                        }
                        // Meat Hook: once each combat, a hit at close range
                        // not dodged.
                        if let Some(w) = c.sides[i].strike_source.filter(|w| {
                            !c.hit_presses_had.contains(w)
                                && st.layers.iter().any(|l| {
                                    l.source == *w
                                        && l.modifier == cards::Modifier::ContinuePressOnHitOnce
                                })
                        }) {
                            c.hit_presses_had.push(w);
                            c.sides[i].continue_presses += 1;
                        }
                        let mend_cost = c.sides[i].strike_source.and_then(|w| {
                            st.layers.iter().find_map(|l| match l.modifier {
                                cards::Modifier::MendingCost(k) if l.source == w => Some(k),
                                _ => None,
                            })
                        });
                        if let Some(k) = mend_cost {
                            if aggravated {
                                c.sides[j].costly_aggravated += n;
                            } else {
                                c.sides[j].costly_hit += n;
                            }
                            c.sides[j].mend_cost = k;
                        }
                        // Inflict: the amount on the striker too, normal
                        // (owner, rules-qa 102.15), prevented or not.
                        if c.sides[j].reflects {
                            c.sides[i].pending.add(n, false);
                        }
                        // Inflicted, prevented or not (LSJ 20100519).
                        if let Some(w) = c.sides[i].strike_source {
                            if source_rider(st, Some(w), Effect::CountersPerDamage) {
                                counter_hits.push((w, n));
                            }
                        }
                    }
                }
                StrikeKind::Damage { .. }
                | StrikeKind::CapacityGap { .. }
                | StrikeKind::ChosenWeaponDamage { .. }
                | StrikeKind::ChosenWeaponPoolCost => {
                    let reaches = strike_reaches(k, close_i, harmless_i) && !weapon_proof[i];
                    // Hálito Negro: its retainers' damage through a dodge
                    // (rulebook "Dodge"; rules-qa 113.86).
                    let r = c.sides[i].retainer_strike_damage;
                    let r_aggravated = c.sides[i].retainer_strike_aggravated;
                    // Body of Sun: the striker's own retainers whatever the
                    // opposing minion does (a dodge protects only its side).
                    let own = c.sides[i].retainer_strike_own;
                    if reaches && r > 0 {
                        for (ri, rc) in st.cards.iter().enumerate() {
                            let id = CardId(ri as u32);
                            let opposing = rc.host == Some(c.sides[j].minion) && !void[i];
                            // Charnas the Imp on the striker: spared (LSJ
                            // 19971201's example; RTR 19941109).
                            let mine = own
                                && rc.host == Some(c.sides[i].minion)
                                && !st.immune_to_employer(id, c.sides[i].minion);
                            if rc.present()
                                && (opposing || mine)
                                && st.is_retainer(id)
                                && (r_aggravated || !st.retainer_immune_non_aggravated(id))
                            {
                                retainer_hits.push((id, r, false, i));
                            }
                        }
                    }
                    if reaches && !dodged {
                        let h = c.strike_hit(st, self.action.as_ref(), i, k, strength[i]);
                        let StrikeHit { n, aggravated, .. } = h.expect("a damage strike");
                        let gun = c.sides[i]
                            .strike_source
                            .is_some_and(|w| cards::is_gun(st.cards[w.index()].card));
                        let black_hand = c.sides[i].unpreventable_if_black_hand
                            && st.is_black_hand(c.sides[i].minion);
                        if black_hand
                            || c.sides[i].unpreventable_strike
                            || source_rider(
                                st,
                                c.sides[i].strike_source,
                                Effect::UnpreventableStrike,
                            )
                        {
                            // Dam the Heart's River: a damaging strike's
                            // too (RTR 19960221).
                            let n = if n > 0 {
                                n + c.sides[j].more_damage_taken
                            } else {
                                0
                            };
                            if aggravated {
                                c.sides[j].unpreventable_aggravated += n;
                                c.sides[j].struck_round_aggravated =
                                    c.sides[j].struck_round_aggravated.saturating_add(n);
                            } else {
                                c.sides[j].unpreventable += n;
                            }
                            c.sides[j].struck_round = c.sides[j].struck_round.saturating_add(n);
                        } else {
                            if c.sides[i].never_aggravated {
                                c.sides[j].keep_normal += n;
                            }
                            c.sides[j].strike_hit(n, aggravated, gun);
                            // Eruption of Vitae [QUI]: one strike, Dam the
                            // Heart's River's +1 once.
                            let x = c.sides[i].strike_extra_normal;
                            if x > 0 && n > 0 {
                                let dam = std::mem::take(&mut c.sides[j].more_damage_taken);
                                c.sides[j].strike_hit(x, false, false);
                                c.sides[j].more_damage_taken = dam;
                            }
                        }
                        // Dragon's Breath Rounds: +n aggravated beside the
                        // gun's own, none on a strike dealing none (LSJ
                        // 20030419-2, RTR 19960221).
                        if let Some(k) = c.sides[i].strike_source.and_then(breath).filter(|_| n > 0)
                        {
                            c.sides[j].strike_hit(k, true, true);
                        }
                    }
                }
                // Eye of Unforgiving Heaven: the opposing minion unless
                // dodged, its demon retainers regardless (a dodge spares
                // the dodger only; owner, 2026-11-10); the striking vampire
                // and its own demon retainers regardless, its part in its
                // own pending; the striker's bonuses on each (rules-qa
                // 113.87).
                StrikeKind::Area { n, self_normal } => {
                    let n = c.area_damage(st, i, n);
                    let demons = |h: MinionId| {
                        st.cards
                            .iter()
                            .enumerate()
                            .filter(move |(ri, rc)| {
                                rc.present()
                                    && rc.host == Some(h)
                                    && st.card_in_play_matches(
                                        CardId(*ri as u32),
                                        cards::CardFilter::Labeled(
                                            crate::library::CardType::Retainer,
                                            Label::Demon,
                                        ),
                                    )
                            })
                            .map(|(ri, _)| CardId(ri as u32))
                            .collect::<Vec<_>>()
                    };
                    if !dodged {
                        let h = c.strike_hit(st, self.action.as_ref(), i, k, strength[i]);
                        let hit = h.expect("a damage strike");
                        if hit.n > 0 {
                            c.sides[j].strike_hit(hit.n, hit.aggravated, false);
                        }
                    }
                    for r in demons(c.sides[j].minion) {
                        retainer_hits.push((r, n, false, i));
                    }
                    let me = c.sides[i].minion;
                    if st.minions[me.index()].is_vampire() {
                        c.sides[i].pending.add(n, !self_normal);
                        c.sides[i].self_damage += n;
                    }
                    for r in demons(me) {
                        retainer_hits.push((r, n, false, i));
                    }
                }
                // Earthshock: strength damage at any range.
                StrikeKind::RangedStrength { .. } => {
                    if strike_reaches(k, close_i, harmless_i) && !dodged && !weapon_proof[i] {
                        let h = c.strike_hit(st, self.action.as_ref(), i, k, strength[i]);
                        let StrikeHit { n, aggravated, .. } = h.expect("a damage strike");
                        c.sides[j].strike_hit(n, aggravated, false);
                    }
                }
                // Argent Baton: life burned, not damage.
                StrikeKind::BurnLife { n } => {
                    if !dodged && !card_immune {
                        life_burns.push((c.sides[j].minion, n));
                    }
                }
                StrikeKind::StealBlood { n, ranged } => {
                    if (ranged || close) && !dodged && !card_immune {
                        let ctx = crate::state::PrintedCtx {
                            opponent: Some(c.sides[j].minion),
                            card: c.sides[i].strike_play,
                            ..Default::default()
                        };
                        let more = ranged_bonus(st, c, i, ranged, cards::Stat::RangedStrikeSteal)
                            + st.printed_mod(c.sides[i].minion, cards::Stat::StrikeSteal, ctx);
                        let n = (n as i32 + more).max(0) as u8;
                        steals[i] = n.min(self.state.minions[c.sides[j].minion.index()].blood);
                        // Tunnel Runner: a vampire stealing its life takes
                        // as much environmental damage, with the strikes.
                        let (taker, from) = (c.sides[i].minion, c.sides[j].minion);
                        if st.minions[taker.index()].is_vampire()
                            && st.minions[from.index()].is_ally()
                            && st.bears(from, cards::Modifier::StealersTakeDamage)
                        {
                            c.sides[i].pending.add(steals[i], false);
                        }
                    }
                }
                StrikeKind::TorporOrBurn => {
                    if close && !dodged && !card_immune {
                        if st.minions[c.sides[j].minion.index()].is_ally() {
                            c.sides[j].burned_by_strike = true;
                        } else {
                            c.sides[j].sent_to_torpor = true;
                        }
                    }
                }
                StrikeKind::Corrupt => {
                    if close && !dodged && !card_immune {
                        corrupts.push(i);
                    }
                }
                // Taken as the round's damage is done (`apply_damage`).
                StrikeKind::StealOpponent { at_most } => {
                    if close && !dodged && !card_immune {
                        c.sides[i].steals_opponent = Some(at_most);
                    }
                }
                // Coma: a vampire only, wounded as it is sent.
                StrikeKind::Torpor { skip_unlock } => {
                    if close
                        && !dodged
                        && !card_immune
                        && st.minions[c.sides[j].minion.index()].is_vampire()
                    {
                        c.sides[j].sent_to_torpor = true;
                        let w = c.sides[i].strike_source;
                        if source_rider(st, w, Effect::TransfersToTorporedOpponent) {
                            c.sides[i].transfer_on_torpor = w;
                        }
                        if skip_unlock {
                            comatose.push(c.sides[j].minion);
                        }
                    }
                }
                StrikeKind::BurnWeapon
                | StrikeKind::BurnEquipment { .. }
                | StrikeKind::RangedBurnEquipment => {
                    let reaches = !matches!(k, StrikeKind::BurnEquipment { .. }) || close;
                    // Fractured Armament [POT]: its damage beside.
                    if let StrikeKind::BurnEquipment { damage } = k {
                        if damage > 0 && !dodged && close {
                            if let Some(h) =
                                c.strike_hit(st, self.action.as_ref(), i, k, strength[i])
                            {
                                c.sides[j].strike_hit(h.n, h.aggravated, false);
                            }
                        }
                    }
                    if reaches && !card_immune {
                        if let Some(w) = c.sides[i].strike_weapon {
                            let wc = &st.cards[w.index()];
                            // A dodge spares no retainer (rulebook "Dodge";
                            // rules-qa 113.86).
                            let through = !dodged || !void[i] && st.is_retainer(w);
                            if through && wc.present() && wc.host == Some(c.sides[j].minion) {
                                burn_weapons.push(w);
                                // Aye counts equipment, not a retainer.
                                if LIBRARY[wc.card as usize]
                                    .types
                                    .contains(&crate::library::CardType::Equipment)
                                {
                                    equipment_burners.push(c.sides[i].minion);
                                }
                            }
                        }
                    }
                }
                StrikeKind::StealEquipment => {
                    if !dodged && !card_immune && close {
                        if let Some(w) = c.sides[i].strike_weapon {
                            let wc = &st.cards[w.index()];
                            if wc.present() && wc.host == Some(c.sides[j].minion) {
                                stolen_equipment.push((w, c.sides[i].minion));
                            }
                        }
                    }
                }
                StrikeKind::Dodge
                | StrikeKind::CombatEnds { .. }
                | StrikeKind::CardEffect { .. } => {}
            }
            if hardened {
                let added = c.sides[j].pending.normal.saturating_sub(normal_before);
                c.sides[j].hardened += added;
            }
        }
        // Blood Agony [qui]: spent by a hand or melee weapon strike, dodged
        // or not.
        for side in &mut c.sides {
            if side.hand_struck || side.melee_struck {
                side.aggravate_next_hm = false;
            }
        }
        // Contagion: the counter lands with the strike; the steal, if
        // reached, is the striker's Methuselah's choice after it resolves
        // (`Interrupt::StealForCorruption`, ending the combat).
        let corrupted: Vec<(SeatId, MinionId)> = corrupts
            .into_iter()
            .map(|i| {
                (
                    self.state.minions[c.sides[i].minion.index()].owner,
                    c.sides[1 - i].minion,
                )
            })
            .collect();
        for m in comatose {
            self.state.minions[m.index()].skip_unlock = true;
        }
        for (seat, t) in corrupted {
            self.corrupt_may_steal(seat, t);
        }
        let c = self.combat.as_mut().expect("combat context");
        // Simultaneous steals: amounts from the pre-strike state, capacity
        // applied after both moves (Theft of Vitae rulings).
        for (i, &n) in steals.iter().enumerate() {
            self.state.lose_blood(c.sides[1 - i].minion, n);
        }
        for (i, &n) in steals.iter().enumerate() {
            self.state.gain_blood(c.sides[i].minion, n);
            self.state
                .note_taken(c.sides[i].minion, c.sides[1 - i].minion, n);
        }
        // Darkness Within not ordered first: after the steals, before
        // damage is mended (LSJ 20051123); an ally's last life taken burns
        // it with the damage.
        for (card, foe) in drained {
            drain_one(&mut self.state, card, foe);
        }
        // Argent Baton: life burned as a steal is, an ally at 0 burned with
        // the damage's casualties.
        for (m, n) in life_burns {
            self.state.burn_blood(m, n);
        }
        // On the opposing Winged Second, out of the combat: blood (an
        // ally's life) stolen moves at once, damage resolves as damage out
        // of combat once the strikes are read.
        let mut second_damage = Vec::new();
        for (w, n, aggravated, steal, i) in second_hits {
            if !steal {
                second_damage.push((w, Some((n, aggravated))));
                continue;
            }
            let taken = n.min(self.state.minions[w.index()].blood);
            self.state.lose_blood(w, taken);
            self.state.gain_blood(c.sides[i].minion, taken);
            if self.state.minions[w.index()].is_ally() && self.state.minions[w.index()].blood == 0 {
                second_damage.push((w, None));
            }
        }
        // Damage to a retainer waits for prevention (Martyr's Resilience);
        // life stolen from it moves at once, becoming blood.
        let mut lifeless = Vec::new();
        for (r, n, steal, i) in retainer_hits {
            if !steal {
                c.retainer_pending.push((r, n));
                continue;
            }
            let card = &mut self.state.cards[r.index()];
            let taken = n.min(card.counters);
            card.counters -= taken;
            self.state.gain_blood(c.sides[i].minion, taken);
            if self.state.cards[r.index()].counters == 0 {
                lifeless.push(r);
            }
        }
        // An aimed strike dealing damage (Target Vitals): +n of its kind,
        // preventable with the rest (RTR 19970630; rules-qa 55.1
        // superseded); on one dealing none, no effect (RTR 19960221).
        for i in 0..2 {
            // Quick Jab: the excess over its cap ignored, the aim's too.
            let landed = c.sides[i].strike_damage.total();
            let aim = c.sides[1 - i].strike_cap.map_or(c.sides[1 - i].aim, |cap| {
                c.sides[1 - i].aim.min(cap.saturating_sub(landed))
            });
            if aim > 0 && c.sides[i].strike_damage.total() > 0 {
                let aggravated = c.sides[i].strike_damage.aggravated > 0;
                if aggravated {
                    c.sides[i].struck_round_aggravated =
                        c.sides[i].struck_round_aggravated.saturating_add(aim);
                }
                c.sides[i].pending.add(aim, aggravated);
                c.sides[i].strike_damage.add(aim, aggravated);
                c.sides[i].struck_round = c.sides[i].struck_round.saturating_add(aim);
            }
        }
        // Improvised Flamethrower: a bearer struck at long range, the
        // damage prevented, ignored or not (LSJ 20040802).
        let mut backfired = Vec::new();
        if c.range == Range::Long {
            for (i, before) in struck_before.into_iter().enumerate() {
                if c.sides[i].struck_round > before {
                    backfired.extend(backfire(&self.state, c, i));
                }
            }
        }
        for (j, w) in dagger_watch {
            let dealt = c.sides[j].strike_damage.total();
            c.sides[j].prevented_watch = Some((w, dealt));
        }
        // Wooden Stake: what each strike inflicted, not dodged (a dodge
        // adds nothing), prevented or immune to it counting, as Haymaker's
        // "inflicts" (owner, 2026-11-12; rules-qa 116.74).
        let inflicted: [u8; 2] = std::array::from_fn(|i| {
            c.sides[1 - i]
                .struck_round
                .saturating_sub(struck_before[1 - i])
        });
        for (s, inflicted) in c.sides.iter_mut().zip(inflicted) {
            s.resolved_with = s.strike_source;
            s.resolved_inflicted = inflicted;
            s.set_strike(None);
            s.strike_at = None;
            s.preventing = s.pending.total() > 0;
        }
        for i in 0..2 {
            let on_retainer = c.retainer_damage_on(&self.state, i);
            c.sides[i].preventing |= on_retainer;
        }
        self.aggravate_vampires();
        for r in lifeless {
            self.burn_card_in_play(r);
        }
        for w in burn_weapons
            .into_iter()
            .chain(backfired)
            .chain(std::mem::take(&mut retainer_spent.burned))
        {
            self.burn_card_in_play(w);
        }
        for m in equipment_burners {
            if self.state.minions[m.index()].in_play {
                self.burn_one_burning(m);
            }
        }
        for (w, to) in stolen_equipment.into_iter().chain(taken_cards) {
            self.steal_equipment(w, to);
        }
        for (w, n) in counter_hits.into_iter().chain(retainer_spent.counters) {
            let card = &mut self.state.cards[w.index()];
            card.counters = card.counters.saturating_sub(n);
            if card.counters == 0 && card.in_play {
                self.burn_card_in_play(w);
            }
        }
        for (h, on) in placed {
            self.place_held(h, on);
        }
        let burned: Vec<CardId> = (0..self.state.cards.len())
            .map(|k| CardId(k as u32))
            .filter(|&id| {
                let card = &self.state.cards[id.index()];
                card.present()
                    && card.host.is_some_and(|h| electronic.contains(&h))
                    && LIBRARY[card.card as usize]
                        .labels
                        .contains(&crate::library::Label::Electronic)
            })
            .collect();
        for id in burned {
            self.burn_card_in_play(id);
        }
        for (w, on) in becoming {
            self.become_on(w, on);
        }
        // An ally's last life stolen: burned.
        for (w, hit) in second_damage {
            if !self.state.minions[w.index()].in_play {
                continue;
            }
            match hit {
                Some((n, aggravated)) => self.damage_out_of_combat(w, n, aggravated),
                None => self.burn_minion(w),
            }
        }
    }

    /// Card `w` moves onto vampire `on` and becomes its windowless mode:
    /// that mode's layers replace its own (Enhanced Coagulant).
    pub(crate) fn become_on(&mut self, w: CardId, on: MinionId) {
        let c = &self.state.cards[w.index()];
        if !c.present() || !self.state.minions[on.index()].in_play {
            return;
        }
        let def = cards::lookup(c.card).expect("definition");
        let Some(mi) = def.modes.iter().position(|m| m.windows.is_empty()) else {
            return;
        };
        self.state.layers.retain(|l| l.source != w);
        self.state.set_host(w, on);
        self.state.cards[w.index()].mode = mi as u8;
        self.push_mode_layers(w);
    }

    /// `h` may go on its minion: still there, with no card of its name.
    pub(crate) fn may_put_held(&self, h: Held) -> bool {
        self.state.minions[h.minion.index()].present()
            && !self.state.holds_its_name(h.minion, h.card)
    }

    /// The card goes on minion `on`, if still in play, out of the ash heap
    /// (rules-qa 47.1); gone from there, an effect-only stand-in.
    pub(crate) fn place_held(&mut self, h: Held, on: MinionId) {
        self.place_held_at(h, on, None);
    }

    /// As `place_held`, on the card `on_card` in play on `on` (Forger's
    /// Hammer on its weapon).
    pub(crate) fn place_held_at(&mut self, h: Held, on: MinionId, on_card: Option<CardId>) {
        if !self.state.minions[on.index()].in_play {
            return;
        }
        // The card itself, out of the ash heap (by its copy, else a copy
        // of it); none there, its effect alone (rules-qa 21.1).
        let ash = &mut self.state.seats[h.seat.index()].ash;
        let k = (0..ash.len())
            .rev()
            .find(|&k| *h.copy != crate::copies::CopyId::NONE && ash.copy(k) == *h.copy)
            .or_else(|| ash.iter().rposition(|&c| c == h.card));
        let taken = k.map(|k| ash.take(k));
        let copy = taken.map_or(crate::copies::CopyId::NONE, |t| t.1);
        let id = self.enter_play(crate::state::CardInPlay {
            by: Some(h.minion),
            counters: h.counters,
            effect_only: taken.is_none(),
            on_card,
            ..crate::state::CardInPlay::entering(h.card, copy, h.seat, Some(on), h.mode)
        });
        self.push_mode_layers(id);
        // Molotov Cocktail: for this combat, not usable this round.
        let ends = cards::burns_at_combat_end(h.card, h.mode);
        if let Some(c) = self.combat.as_mut() {
            c.placed_this_round.push(id);
            if ends {
                c.burn_at_end.push(id);
            }
        }
    }

    /// Delayed placements that will not happen — a strike that did not
    /// resolve, after-combat effects of a combat that continued: the cards
    /// stay in the ash heap.
    pub(super) fn discard_held(&mut self, after_combat: bool) {
        let c = self.combat.as_mut().expect("combat context");
        for s in &mut c.sides {
            s.held = None;
            s.held_self = None;
        }
        if after_combat {
            c.redirect = None;
            c.redirect_first = None;
            c.illusion = None;
            c.lose_after_combat_effects(false);
        }
    }

    /// Dagger, its damage prevented: burned; its ranged strike resolved: out
    /// of play until the action ends, or the combat without one. Poker, every
    /// point of its strike prevented by the watched sources: burned.
    fn dagger_after_prevention(&mut self) {
        let c = self.combat.as_mut().expect("combat context");
        let mut burned = Vec::new();
        let mut out = Vec::new();
        for s in &mut c.sides {
            if let Some((w, dealt)) = s.prevented_watch.take() {
                if s.strike_damage.total() < dealt {
                    burned.push(w);
                }
            }
            // Poker: every point prevented, by those cards only; immunity
            // prevents nothing (rules-qa 116.138).
            if let Some((w, _)) = s.all_prevented_watch.take() {
                let (by, other) = std::mem::take(&mut s.strike_prevented_by);
                if by > 0 && other == 0 && s.strike_damage.total() == 0 {
                    burned.push(w);
                }
            }
            out.extend(s.out_after.take());
        }
        for w in burned {
            if self.state.cards[w.index()].present() {
                self.burn_card_in_play(w);
            }
        }
        for w in out {
            if !self.state.cards[w.index()].present() {
                continue;
            }
            self.state.cards[w.index()].out_of_play = true;
            match self.action.as_mut() {
                Some(a) => a.return_at_end.push(w),
                None => self
                    .combat
                    .as_mut()
                    .expect("combat context")
                    .return_at_end
                    .push(w),
            }
        }
    }

    /// Damage applied at once to both sides after prevention (rulebook
    /// "Damage Resolution"). True when the flow moved on: a rider (Fame)
    /// ousted a Methuselah (`combat_ousts`).
    pub(crate) fn apply_damage(&mut self) -> bool {
        let strikes = Cause::Effect(Source::Rule(Rule::Strikes));
        let moved = self.caused(strikes, Self::apply_damage_now);
        // Free Fight: its combatant left the ready region here, the swap
        // offered now, the newcomer going on from this point (owner,
        // rules-qa 124.89).
        if !moved
            && self
                .combat
                .as_ref()
                .is_some_and(|c| c.step != Step::EndOfRound)
            && self.offer_free_fight(true)
        {
            self.combat.as_mut().expect("combat context").free_fight_mid = true;
        }
        moved
    }

    /// Free Fight's newcomer in: mid-round, the round goes on where it
    /// was; at the round's end, a new round only if a press continued
    /// the combat (owner, rules-qa 124.89).
    pub(crate) fn free_fight_swapped(&mut self, seat: SeatId, m: MinionId) {
        self.become_combatant(seat, m);
        let c = self.combat.as_mut().expect("combat context");
        if !std::mem::take(&mut c.free_fight_mid) {
            self.new_round();
            return;
        }
        if !c.both_ready(&self.state) || self.state.combat_burn_wait.0.is_some() {
            return;
        }
        c.round_over = false;
        // The ended round's end window opened already: back to its press
        // step.
        if c.step == Step::EndOfRound {
            c.fresh_window(Step::Press);
            self.trap_presses();
            self.damage_presses();
            self.press_step_draws();
        }
    }

    /// Free Fight's swap declined as its combatant left: mid-round the
    /// round ends as it would; at the round's end the combat ends.
    pub(crate) fn free_fight_declined(&mut self) {
        let c = self.combat.as_mut().expect("combat context");
        if !std::mem::take(&mut c.free_fight_mid) {
            self.end_combat();
        }
    }

    /// Immune to non-aggravated damage: none lands, none successfully
    /// inflicted (Tye Cooper; rules-qa 116.138), aggravated damage it treats
    /// as normal too (Ex Nihilo, LSJ 20040120; advanced rules §4.5.5).
    fn clamp_immunities(&mut self) {
        let action_long: Vec<MinionId> = self
            .action
            .as_ref()
            .map_or(Vec::new(), |a| a.aggravated_as_normal.clone());
        let c = self.combat.as_mut().expect("combat context");
        for s in &mut c.sides {
            // Ignore the Searing Flames [DAI]: every source, unpreventable
            // too (LSJ 20010627, LSJ 20090304-1).
            if s.immune_aggravated_round {
                s.pending.aggravated = 0;
                s.pending.gun_aggravated = 0;
                s.unpreventable_aggravated = 0;
                s.strike_damage.aggravated = 0;
                s.strike_damage.gun_aggravated = 0;
            }
            if self.state.immune_non_aggravated(s.minion) {
                s.pending.normal = s.cleaved_hit.min(s.pending.normal);
                s.pending.gun = 0;
                s.unpreventable = 0;
                s.strike_damage.normal = 0;
                s.strike_damage.gun = 0;
                if s.aggravated_as_normal
                    || action_long.contains(&s.minion)
                    || self.state.printed_mod(
                        s.minion,
                        cards::Stat::AggravatedAsNormal,
                        Default::default(),
                    ) > 0
                    || self
                        .state
                        .bearer_always(s.minion, cards::Stat::AggravatedAsNormal)
                        > 0
                    || self
                        .state
                        .bearer_always(s.minion, cards::Stat::AggravatedAsNormalInCombat)
                        > 0
                {
                    s.pending.aggravated = 0;
                    s.pending.gun_aggravated = 0;
                    s.unpreventable_aggravated = 0;
                    s.strike_damage.aggravated = 0;
                    s.strike_damage.gun_aggravated = 0;
                } else if s.aggravated_as_normal_points > 0 {
                    let k = s.aggravated_as_normal_points.min(s.pending.aggravated);
                    s.pending.aggravated -= k;
                    s.pending.gun_aggravated = s.pending.gun_aggravated.min(s.pending.aggravated);
                    s.strike_damage.aggravated =
                        s.strike_damage.aggravated.min(s.pending.aggravated);
                    s.strike_damage.gun_aggravated = s
                        .strike_damage
                        .gun_aggravated
                        .min(s.strike_damage.aggravated);
                }
            }
        }
    }

    fn apply_damage_now(&mut self) -> bool {
        self.dagger_after_prevention();
        let mut clots = Vec::new();
        let mut basilisk_burns: Vec<(MinionId, u8)> = Vec::new();
        let mut poxed = Vec::new();
        let mut corrupted = Vec::new();
        self.clamp_immunities();
        // Retainers burn life for the damage left on them (aggravated alike,
        // rulebook "Damage Resolution"); gone or moved by now, no effect.
        let c = self.combat.as_mut().expect("combat context");
        let hits = std::mem::take(&mut c.retainer_pending);
        let minions = [c.sides[0].minion, c.sides[1].minion];
        for (r, n) in hits {
            let card = &self.state.cards[r.index()];
            if n == 0 || !card.present() || !card.host.is_some_and(|h| minions.contains(&h)) {
                continue;
            }
            self.retainer_loses_life(r, n);
        }
        let c = self.combat.as_mut().expect("combat context");
        // An aimed strike that landed (Target Vitals): no press this round
        // (rules-qa 55.1).
        let mut hit_dues: Vec<(usize, HitDue)> = Vec::new();
        for i in 0..2 {
            let aim = std::mem::take(&mut c.sides[1 - i].aim);
            let no_press = std::mem::take(&mut c.sides[1 - i].aim_no_press);
            let landed = c.sides[i]
                .pending
                .total()
                .min(c.sides[i].strike_damage.total());
            if aim > 0 && no_press && landed > 0 {
                c.sides[i].no_press_round = true;
            }
            // Successfully inflicted (rules-qa 116.138): Target Hand, Head,
            // Leg's clauses, Cobra Fangs' riders.
            let hits = std::mem::take(&mut c.sides[1 - i].aim_hits);
            let ally_burn = std::mem::take(&mut c.sides[1 - i].burn_ally_later);
            let torpor = c.sides[1 - i].torpor_at_unlock.take();
            if landed == 0 {
                continue;
            }
            if let Some(w) = c.sides[1 - i]
                .resolved_with
                .filter(|&w| source_rider(&self.state, Some(w), Effect::CounterAtRoundEndIfHit))
            {
                if !c.round_end_counters.contains(&w) {
                    c.round_end_counters.push(w);
                }
            }
            for h in hits {
                hit_dues.push((i, HitDue::Aim(h)));
            }
            let struck = c.sides[i].minion;
            if ally_burn && self.state.minions[struck.index()].is_ally() {
                hit_dues.push((i, HitDue::BurnLater));
            }
            if let Some(h) = torpor.filter(|_| self.state.minions[struck.index()].is_vampire()) {
                hit_dues.push((i, HitDue::TorporAtUnlock(h)));
            }
        }
        for (i, due) in hit_dues {
            self.settle_hit_due(i, due);
        }
        let c = self.combat.as_mut().expect("combat context");
        let action_long = self
            .action
            .as_ref()
            .map_or(&[][..], |a| &a.aggravated_as_normal[..]);
        let results: Vec<Resolved> = c
            .sides
            .iter()
            .map(|s| {
                let m = &self.state.minions[s.minion.index()];
                let mut d = s.pending;
                d.normal += s.unpreventable;
                d.aggravated += s.unpreventable_aggravated;
                let mut d = s.landing(&self.state, d);
                // Aggravated as normal for the action (Aye's lock).
                if action_long.contains(&s.minion) {
                    d.normal += std::mem::take(&mut d.aggravated);
                }
                if m.is_ally() {
                    resolve_life_damage(m.blood, d)
                } else {
                    // Persisting, still wounded (Undead Persistence).
                    let wounded = m.in_torpor || s.persisting;
                    let heal = self.state.heal_per_blood(s.minion);
                    resolve_damage_costly(m.blood, d, wounded, s.costly_hit, s.mend_cost, heal)
                }
            })
            .collect();
        // Damage landing this round (Flesh of Marble), and the part from the
        // opposing strikes (Disarm: environmental damage does not count,
        // LSJ 20010812; prevention taking the other damage first).
        for i in 0..2 {
            let d = c.sides[i].pending.total() + std::mem::take(&mut c.sides[i].healed);
            debug_assert!(
                c.sides[i].strike_damage.total() <= d,
                "strike damage over pending"
            );
            let unpreventable = std::mem::take(&mut c.sides[i].unpreventable)
                + std::mem::take(&mut c.sides[i].unpreventable_aggravated);
            let from_strikes = d.min(c.sides[i].strike_damage.total()) + unpreventable;
            let d = d + unpreventable;
            c.sides[i].damaged_round |= d > 0;
            self.state.damage_counters(c.sides[i].minion, d);
            // Sympathetic Agony: from this moment of the round.
            if let Some(additional) = c.sides[i].agony.filter(|_| d > 0) {
                c.sides[1 - i].no_press_round = true;
                c.sides[1 - i].no_additional_round |= additional;
            }
            c.sides[i].damage_round = c.sides[i].damage_round.saturating_add(d);
            c.sides[i].combat_damage = c.sides[i].combat_damage.saturating_add(d);
            // Kraken's Kiss: the damage taken since its play; an ally sent
            // so burns (LSJ 20060409).
            if let Some((n, since)) = c.sides[i].torpor_at {
                if c.sides[i].combat_damage - since >= n {
                    c.sides[i].sent_to_torpor = true;
                }
            }
            c.sides[i].strike_damage = Damage::default();
            c.sides[1 - i].inflicted_round += from_strikes;
            c.sides[1 - i].inflicted_combat =
                c.sides[1 - i].inflicted_combat.saturating_add(from_strikes);
            // Wooden Stake: its damage summed over the combat, a retainer's
            // use of it included (LSJ 20080210).
            let s = &mut c.sides[1 - i];
            let dealt: Vec<(CardId, u8)> = s
                .resolved_with
                .map(|w| (w, s.resolved_inflicted))
                .into_iter()
                .chain(std::mem::take(&mut s.retainer_with))
                .collect();
            let victim = c.sides[i].minion;
            for (w, inflicted, n) in dealt.into_iter().filter_map(|(w, k)| {
                cards::lookup(self.state.cards[w.index()].card).and_then(|d| {
                    d.abilities
                        .iter()
                        .flat_map(|m| m.effects)
                        .find_map(|e| match e {
                            Effect::TorporAtWeaponDamage(n) => Some((w, k, *n)),
                            _ => None,
                        })
                })
            }) {
                if inflicted == 0 || !self.state.minions[victim.index()].is_vampire() {
                    continue;
                }
                let total = match c
                    .weapon_damage
                    .iter_mut()
                    .find(|(x, v, _)| *x == w && *v == victim)
                {
                    Some((.., t)) => {
                        *t = t.saturating_add(inflicted);
                        *t
                    }
                    None => {
                        c.weapon_damage.push((w, victim, inflicted));
                        inflicted
                    }
                };
                if total >= n {
                    c.sides[i].sent_to_torpor = true;
                    c.sides[1 - i].transfer_on_torpor = Some(w);
                }
            }
            let striker = c.sides[1 - i].minion;
            let key = crate::state::once_corrupt_key(striker);
            if from_strikes > 0
                && !c.abilities_used.contains(&key)
                && self.state.printed_mod(
                    striker,
                    cards::Stat::CorruptOnDamageOncePerCombat,
                    crate::state::PrintedCtx::default(),
                ) > 0
            {
                c.abilities_used.push(key);
                corrupted.push((c.sides[1 - i].seat, c.sides[i].minion));
            }
            c.sides[1 - i].hand_landed |= from_strikes > 0 && c.sides[1 - i].hand_struck;
            // Basilisk's Touch: successfully inflicted by a hand strike
            // this round (rules-qa 116.138).
            if let Some((r, n)) = c.sides[1 - i].hand_hit_down {
                if r == c.round && from_strikes > 0 && c.sides[1 - i].hand_struck {
                    c.sides[i].sent_to_torpor = true;
                    if n > 0 && self.state.minions[c.sides[i].minion.index()].is_vampire() {
                        basilisk_burns.push((c.sides[i].minion, n));
                    }
                }
            }
            if from_strikes > 0 && c.sides[1 - i].hand_struck {
                let striker = &mut c.sides[1 - i];
                // Each time, additional strikes included (PIB 20141210).
                if striker.hand_landed_last_round
                    && self.state.printed_mod(
                        striker.minion,
                        cards::Stat::PoxOnConsecutiveHandDamage,
                        crate::state::PrintedCtx::default(),
                    ) > 0
                {
                    poxed.push(c.sides[i].minion);
                }
                c.sides[1 - i].hand_landed_round = true;
            }
            // Violet Tremain: one hand strike's damage successfully
            // inflicted (rules-qa 116.138), a Bundi's too (LSJ 20090902).
            if c.sides[1 - i].hand_struck
                && self
                    .state
                    .printed_in_play(cards::Stat::HandStrikeShrinksCapacity)
            {
                let (striker, victim) = (c.sides[1 - i].minion, c.sides[i].minion);
                let n = self.state.printed_mod(
                    striker,
                    cards::Stat::HandStrikeShrinksCapacity,
                    crate::state::PrintedCtx::default(),
                );
                if n > 0
                    && from_strikes as i32 >= n
                    && self.state.minions[victim.index()].is_vampire()
                    && !c.shrink_at_end.iter().any(|&(v, _)| v == victim)
                {
                    c.shrink_at_end.push((victim, striker));
                }
            }
            if from_strikes > 0 && (c.sides[1 - i].hand_struck || c.sides[1 - i].melee_struck) {
                clots.push((
                    c.sides[1 - i].seat,
                    c.sides[1 - i].minion,
                    c.sides[i].minion,
                ));
            }
        }
        let mut wounded = Vec::new();
        let mut burned = Vec::new();
        let mut lifeless = Vec::new();
        let mut aye = Vec::new();
        let mut diablerized = Vec::new();
        let mut taken = Vec::new();
        // "Burned (without going into torpor) if he takes more than n damage
        // during a single combat" (Franciscus).
        let over = c.sides.each_ref().map(|s| {
            let cap = self.state.printed_mod(
                s.minion,
                cards::Stat::BurnedOverCombatDamage,
                crate::state::PrintedCtx::default(),
            );
            cap > 0 && s.combat_damage as i32 > cap
        });
        // Potio Martyrium: its Gargoyle downed burns instead, its damage
        // dealt below.
        let martyrs = c.sides.each_ref().map(|s| {
            self.state.hosted(s.minion).find_map(|l| match l.modifier {
                cards::Modifier::HostMartyrdom(n) => Some(n),
                _ => None,
            })
        });
        let mut martyrdom: Vec<(usize, u8)> = Vec::new();
        for (i, ((s, r), over)) in c.sides.iter_mut().zip(results).zip(over).enumerate() {
            self.state.lose_blood(s.minion, r.blood_burned);
            let m = &self.state.minions[s.minion.index()];
            s.lost_to_damage += r.blood_burned;
            s.combat_lost += r.blood_burned;
            if r.blood_burned > 0 {
                s.just_lost = 2;
            }
            s.pending = Damage::default();
            s.keep_normal = 0;
            s.cleaved_hit = 0;
            s.hardened = 0;
            s.from_retainers = 0;
            // Sent to torpor by the strike (Touch of Oblivion [OBL]): a
            // vampire wounded, an ally burned, an imbued incapacitated.
            let sent = std::mem::take(&mut s.sent_to_torpor);
            // Burned directly by the strike (Invoke Poison Glands, Entombment):
            // burns even an imbued (rules-qa 87.12).
            let burned_by_strike = std::mem::take(&mut s.burned_by_strike);
            // Decapitate [POT]: burned instead of going to torpor.
            let instead = std::mem::take(&mut s.burn_instead_of_torpor);
            // Amaranth: diablerized instead, now (rules-qa 113.10).
            let eaten = std::mem::take(&mut s.diablerized_instead_of_torpor);
            // Lorenzo Detuono: taken instead, whatever it kept.
            let taker = s.taken_instead.take();
            s.torpor_offered = false;
            s.landing_offered = false;
            // Ashes to Ashes [for]: for the rest of the combat, a vampire
            // burned goes to torpor instead.
            let instead_torpor = s.torpor_instead_of_burn && !m.is_ally();
            if let Some((to, life)) =
                taker.filter(|_| over || burned_by_strike || r.burned || r.wounded || sent)
            {
                if m.is_ally() && m.blood == 0 {
                    self.state.minions[s.minion.index()].raise_blood(life);
                }
                taken.push((s.minion, to));
            } else if instead_torpor
                && (over || burned_by_strike || instead || r.burned || r.wounded || sent)
            {
                if !s.persisting {
                    wounded.push(s.minion);
                }
            } else if eaten && (r.wounded || sent) && !m.is_ally() {
                diablerized.push(s.minion);
            } else if let Some(n) = martyrs[i].filter(|_| {
                over || burned_by_strike || r.burned || ((r.wounded || sent) && !s.persisting)
            }) {
                burned.push(s.minion);
                martyrdom.push((1 - i, n));
            } else if over || burned_by_strike || (instead && (r.wounded || sent)) {
                burned.push(s.minion);
            } else if m.is_imbued() && (r.burned || sent) {
                lifeless.push(s.minion);
            } else if r.burned || (sent && m.is_ally()) {
                burned.push(s.minion);
            } else if (r.wounded || sent) && !s.persisting {
                wounded.push(s.minion);
            }
        }
        // Basilisk's Touch [MYT]: its blood burned, the damage mended.
        for (m, n) in basilisk_burns {
            self.state.burn_blood(m, n);
        }
        let diablerized: Vec<(MinionId, MinionId)> = diablerized
            .into_iter()
            .filter_map(|v| c.side_of_minion(v).map(|i| (c.sides[1 - i].minion, v)))
            .collect();
        // Who burned whom (Predator's Transformation [ABO]), its title
        // read before it burns (Monty Coven).
        for i in 0..2 {
            let opp = c.sides[1 - i].minion;
            if burned.contains(&opp) {
                let owner = self.state.minions[opp.index()].owner;
                c.burned_minions.push((c.sides[i].minion, owner));
                if self.state.minions[opp.index()].is_vampire() {
                    let title = self.state.title_of(opp);
                    c.burned_titles.push((c.sides[i].minion, title));
                    if self.state.bears_contract(opp) {
                        c.burned_contracted.push(c.sides[i].minion);
                    }
                }
                // Aye: one per minion its strikes burned (rules-qa 109.6).
                aye.push(c.sides[i].minion);
            }
        }
        // Eye of Unforgiving Heaven: its striker burned by this resolution.
        let eye: Vec<_> = c
            .sides
            .iter_mut()
            .filter_map(|s| Some((s.seat, s.pool_if_burned.take()?, s.minion)))
            .filter(|(_, _, m)| burned.contains(m))
            .collect();
        for (seat, (n, by), _) in eye {
            self.caused(Cause::Effect(by), |e| e.state.gain_pool(seat, n as i32));
        }
        let c = self.combat.as_mut().expect("combat context");
        // A vampire burned by the strike of the opposing weapon (Sword of the
        // Archangel's unlock).
        for i in 0..2 {
            let opp = c.sides[1 - i].minion;
            if let Some(w) = c.sides[i].resolved_with.take() {
                if burned.contains(&opp) && self.state.minions[opp.index()].is_vampire() {
                    c.burned_by.push(w);
                }
            }
        }
        for m in poxed {
            let v = &mut self.state.minions[m.index()];
            v.pox = v.pox.saturating_add(1);
        }
        for (seat, m) in corrupted {
            self.state.minions[m.index()].add_corruption(seat, 1);
        }
        // Burns and torpors land at once, their riders with them (rules-qa
        // 6.4): a Methuselah may be ousted here.
        for (seat, striker, to) in clots {
            if self.state.sect_of(striker) == Some(crate::crypt::Sect::Anarch) {
                let sources: Vec<CardId> = self
                    .state
                    .cards
                    .iter()
                    .enumerate()
                    .filter_map(|(i, card)| {
                        let id = CardId(i as u32);
                        (card.present()
                            && card.counters > 0
                            && self.state.card_controller(id) == seat
                            && self.state.layers.iter().any(|l| {
                                l.source == id && l.modifier == cards::Modifier::MovesClotsOnHit
                            }))
                        .then_some(id)
                    })
                    .collect();
                for card in sources {
                    self.interrupts
                        .push(crate::draws::Interrupt::MoveClot { seat, card, to });
                }
            }
        }
        // Liquefy [VIC]: its strike's diablerie, made with the damage that
        // lands beside it, if both are still there (rules-qa 113.155).
        let liquefy = self.combat.as_mut().and_then(|c| c.diablerie.take());
        let st = &self.state;
        let liquefy = liquefy.filter(|(d, _)| st.minions[d.index()].ready());
        // An ally a Methuselah may save (Left for Dead) waits, still in play.
        let burned = self.defer_combat_burns(burned);
        self.lost_together(|e| {
            for &m in &burned {
                let by = e.combat.as_ref().and_then(|c| c.opponent_of(m));
                if let Some(by) = by {
                    e.burned_by(by, m);
                }
                e.burn_minion(m);
            }
            for m in aye {
                if e.state.minions[m.index()].in_play {
                    e.burn_one_burning(m);
                }
            }
            e.incapacitate(&lifeless);
            if !wounded.is_empty() {
                e.minions_to_torpor(&wounded);
            }
        });
        // The weapon follows the vampire its strike sent to torpor, one
        // whose torpor waits for the combat's end (Undying Tenacity) too.
        let c = self.combat.as_mut().expect("combat context");
        let transfers: Vec<(CardId, MinionId, bool)> = (0..2)
            .filter_map(|i| {
                let w = c.sides[i].transfer_on_torpor.take()?;
                Some((w, c.sides[1 - i].minion, c.sides[1 - i].persisting))
            })
            .collect();
        for (w, victim, persisting) in transfers {
            let v = &self.state.minions[victim.index()];
            if v.present() && (v.in_torpor || persisting) {
                self.state.minions[victim.index()].no_unlock_in_torpor = crate::state::Sparse(1);
                // Burned on a vampire unable to hold it (LSJ 19980831).
                let card = self.state.cards[w.index()].card;
                if self.state.cards[w.index()].present() {
                    if self.state.can_hold(victim, card, &[]) {
                        self.move_card_onto(w, victim);
                    } else {
                        self.burn_card_in_play(w);
                    }
                }
            }
        }
        let st = &self.state;
        let liquefy = liquefy
            .filter(|(d, v)| st.minions[d.index()].present() && st.minions[v.index()].present());
        // A diablerie's own oust (Sandra White's pool burn) is read by
        // `oust_now`'s game over, `after_deferred_oust`,
        // `settle_acting_ousted` or `resume_hunted_combat`.
        let diableries = liquefy
            .map(|(d, v)| (d, v, false))
            .into_iter()
            .chain(diablerized.into_iter().map(|(d, v)| (d, v, true)));
        for (diablerist, v, amaranth) in diableries {
            let then = crate::control::BurnThen::CombatDiablerie {
                diablerist,
                amaranth,
            };
            if !self.ask_burn(v, then) {
                self.combat_diablerie(diablerist, v, amaranth);
            }
        }
        // Range does not matter (ANK 20181024); the opposing minion and its
        // retainers may prevent it with combat cards (LSJ 20100205).
        let c = self.combat.as_mut().expect("combat context");
        for (j, n) in martyrdom {
            let o = c.sides[j].minion;
            if !self.state.minions[o.index()].present() {
                continue;
            }
            c.sides[j].pending.aggravated += n;
            c.sides[j].preventing = true;
            c.others_prevented = false;
            c.martyrdom = true;
            for (ri, card) in self.state.cards.iter().enumerate() {
                if card.present()
                    && card.host == Some(o)
                    && self.state.is_retainer(CardId(ri as u32))
                {
                    c.retainer_pending.push((CardId(ri as u32), n));
                }
            }
        }
        // Pentweret: the strike's condition read again as it lands (D13).
        for i in 0..2 {
            if let Some(n) = c.sides[i].steals_opponent.take() {
                let (o, seat) = (c.sides[1 - i].minion, c.sides[i].seat);
                if self.state.capacity_or_cost_by(o, seat).unwrap_or(0) <= n {
                    taken.push((o, seat));
                }
            }
        }
        if !c.both_ready(&self.state) || self.state.combat_burn_wait.0.is_some() {
            c.round_over = true;
        }
        if (!wounded.is_empty() || !burned.is_empty() || !lifeless.is_empty())
            && self.combat_ousts()
        {
            return true;
        }
        // Taken for good once the round's damage is done, ending the combat
        // (LSJ 20020618), unless a card stops it.
        let mut ended = false;
        for (m, to) in taken {
            if self.state.minions[m.index()].present() {
                self.take_control(m, to, crate::control::ControlTerm::ForGood);
                ended |= self.state.minions[m.index()].owner == to;
            }
        }
        ended
    }

    /// What the opposing strike owes as its damage is successfully
    /// inflicted on side `i`'s minion (`HitDue`).
    fn settle_hit_due(&mut self, i: usize, due: HitDue) {
        let c = self.combat.as_mut().expect("combat context");
        let (struck, seat) = (c.sides[i].minion, c.sides[1 - i].seat);
        // "This action": the combat's without one.
        let until = if self.action.is_some() {
            Expiry::Action
        } else {
            Expiry::Combat
        };
        let owner = self.state.minions[struck.index()].owner;
        match due {
            // LSJ 20011214-5: nor a card providing one.
            HitDue::Aim(cards::AimHit::NoAdditionalNorPress) => {
                c.sides[i].no_press_round = true;
                c.sides[i].no_additional_round = true;
            }
            // An earlier setter keeps it (PIB 20120214).
            HitDue::Aim(cards::AimHit::MaySetNextRange) => {
                if c.next_range_open() {
                    self.interrupts
                        .push(crate::draws::Interrupt::MaySetNextRange { seat, may: true });
                }
            }
            HitDue::Aim(cards::AimHit::StrengthThisAction(n)) => {
                self.state.minions[struck.index()].timed.push((
                    cards::Lasting::Strength(n),
                    until,
                    owner,
                ));
            }
            HitDue::Aim(cards::AimHit::MayBurnWeapon) => {
                if !self.weapons_on(struck).is_empty() {
                    self.interrupts
                        .push(crate::draws::Interrupt::MayBurnWeapon {
                            seat,
                            minion: struck,
                        });
                }
            }
            HitDue::Aim(cards::AimHit::ManeuversPressesOnlyRequiring(tags)) => {
                self.state.minions[struck.index()].timed.push((
                    cards::Lasting::Hobbled(tags),
                    until,
                    owner,
                ));
            }
            HitDue::Aim(cards::AimHit::VampireSkipsNextUnlock) => {
                if self.state.minions[struck.index()].is_vampire() {
                    self.state.minions[struck.index()].skip_unlock = true;
                }
            }
            HitDue::BurnLater => match self.action.as_mut() {
                Some(a) => a.burn_minions_at_end.push(struck),
                None => c.burn_allies_at_end.push(struck),
            },
            // The card itself stays in the ash heap: its effect alone on
            // the vampire.
            HitDue::TorporAtUnlock(h) => {
                self.enter_play(crate::state::CardInPlay {
                    by: Some(h.minion),
                    effect_only: true,
                    ..crate::state::CardInPlay::entering(
                        h.card,
                        crate::copies::CopyId::NONE,
                        h.seat,
                        Some(struck),
                        h.mode,
                    )
                });
            }
        }
    }

    /// What strikes landed that burns blood or cards, after they resolved.
    fn apply_landed(&mut self) {
        let Some(c) = self.combat.as_mut() else {
            return;
        };
        let mut end = false;
        for l in std::mem::take(&mut c.landed) {
            match l {
                Landed::Stun(v) => {
                    let x = &mut self.state.minions[v.index()];
                    x.locked = true;
                    x.skip_unlock = true;
                }
                Landed::Liquefy(v, n) => {
                    self.state.burn_blood(v, n);
                    end |= self.state.minions[v.index()].blood == 0;
                }
                Landed::Distill(v, weapon) => {
                    let card = self.state.cards[weapon.index()].card;
                    self.burn_card_in_play(weapon);
                    let Some((v, n)) = v else { continue };
                    self.state.burn_blood(v, n);
                    let owner = self.state.minions[v.index()].owner;
                    let mut stand_in = crate::state::CardInPlay::entering(
                        card,
                        crate::copies::CopyId::NONE,
                        owner,
                        Some(v),
                        1,
                    );
                    stand_in.effect_only = true;
                    self.place_now(stand_in, crate::plays::ModeLayers::Push, false);
                }
            }
        }
        if end {
            self.end_combat_now();
        }
    }
}
