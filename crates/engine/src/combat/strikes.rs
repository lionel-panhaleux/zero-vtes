//! Strike resolution, prevention/reflection, `place_held`, and damage
//! application.

use super::ctx::{resolve_damage_costly, HitDue, Resolved};
use super::{
    all_prevented_rider, backfire, cleaves, drain_one, going_down, going_to_torpor, ranged_bonus,
    resolve_life_damage, retainer_uses_now, retainer_weapon_use, source_rider, strike_reaches,
    strike_rider, weapon_strike_kind, weather_amount, Damage, Held, Landed, PendingDamage, Range,
    ResolvedStrikes, RetainerSpent, ShelfReason, Step, StrikeHit,
};
use crate::cards::{self, Effect, StrikeKind, Window};
use crate::game::Engine;
use crate::ids::{MinionId, SeatId};
use crate::library::{Label, LIBRARY};
use crate::notes::{Cause, Rule, Source};
use crate::state::{CardId, Expiry};
use crate::window::OrderedWindow;

impl Engine {
    /// Stage pre-range damage for combined prevention and mending once
    /// before-range effects finish (ANK 20170930).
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
            // Backfires trigger if range is already long by setter or default
            // (LSJ 20100709).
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
        // Round weather damage joins pre-range prevention (ANK 20170930).
        let n = weather_amount(c);
        if n > 0 && c.weather_round != c.round {
            c.weather_round = c.round;
            c.weather_staged = n;
        }
        // Apply combat-wide vampire aggravation to pre-range damage (ANK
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
            let pending = c.sides.iter().any(|s| s.pending.total() > 0)
                || c.retainer_pending.iter().any(|&(_, n)| n > 0);
            if pending && !c.others_prevented {
                c.others_prevented = true;
                c.step = Step::OthersPrevent;
                c.window = OrderedWindow::new(c.ring.clone());
                return;
            }
        }
        if !self
            .combat
            .as_ref()
            .expect("combat context")
            .pre_range_damage
            && self
                .combat
                .as_ref()
                .expect("combat context")
                .damage_shelf
                .is_none()
            && self.marble_clamp()
        {
            return;
        }
        if self.stage_aim_damage() || self.stage_reflection() || self.open_damage_landing() {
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
        // Going-to-torpor replacements run after preventions (RTR 20010711).
        for i in 0..2 {
            let c = self.combat.as_ref().expect("combat context");
            // Either player may respond, acting first (advanced rules 5.3.1).
            if c.sides[i].torpor_offered
                || !(going_to_torpor(&self.state, c, 1 - i)
                    || going_to_torpor(&self.state, c, i)
                    || going_down(&self.state, c, 1 - i)
                    || going_down(&self.state, c, i))
            {
                continue;
            }
            let seat = c.sides[i].seat;
            // Window-specific options only (any-impulse used the just-closed
            // prevention window; affects data/records replay).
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
        // Re-run prevention/torpor for martyrdom damage or replaced diablerie.
        if std::mem::take(&mut c.martyrdom) || std::mem::take(&mut c.back_to_torpor) {
            self.after_prevention_or_next();
            return;
        }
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
        if std::mem::take(&mut c.end_of_round_damage) {
            c.fresh_window(Step::EndOfRound);
            return;
        }
        if std::mem::take(&mut c.pre_range_damage) {
            c.step = Step::BeforeRange;
            self.combat_advance();
            return;
        }
        // End-after-strike ends the round and drops any held opposing strike.
        if c.sides.iter().any(|s| s.ends_combat_after) {
            c.round_over = true;
            c.held_strike = None;
            c.normal_pass_pending = false;
            let enders: Vec<MinionId> = c
                .sides
                .iter()
                .filter(|s| s.ends_combat_after)
                .map(|s| s.minion)
                .collect();
            if let Some(a) = self.action.as_mut() {
                a.ended_combat_early.extend(enders);
            }
        }
        let held = c.held_strike.take();
        let run_normal = std::mem::take(&mut c.normal_pass_pending);
        if held.is_some() || run_normal {
            let both_ready = self.state.minions[c.sides[0].minion.index()].ready()
                && self.state.minions[c.sides[1].minion.index()].ready();
            if !c.round_over && both_ready {
                // Held strike does not resolve if barred from striking (LSJ
                // 20011214), though normal env/retainer damage still does.
                if let Some((j, h)) = held {
                    if c.sides[j].no_strike_round != Some(c.round) {
                        c.sides[j].strike_state = h;
                    }
                }
                c.others_prevented = false;
                c.held_pass = true;
                c.step = Step::BeforeResolution;
                self.run_normal_pass();
                return;
            }
        }
        // The held strike never resolved: its pair's note as it stands.
        if let Some(n) = self.held_note.take() {
            self.note(n);
        }
        // Mandatory per-round limited additional strikes after normal pair
        // (PIB 20121028, LSJ 20051016).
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
        // Per-round hand-only strikes take the limited slot.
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
        // chance to gain additional strikes (spec §4.3.5); the window
        // closes into the next additional pair, if any, else the press.
        if c.round_over {
            c.fresh_window(Step::EndOfRound);
        } else {
            c.fresh_window(Step::AdditionalStrikes);
        }
    }

    /// Defer `AimExtraDamage` until base strike damage survives prevention
    /// and immunities, then open nested prevention for preventable bonus
    /// damage (LSJ 20070930, LSJ 20090709, LSJ 20100908).
    fn stage_aim_damage(&mut self) -> bool {
        let c = self.combat.as_mut().expect("combat context");
        if c.damage_shelf
            .as_ref()
            .is_some_and(|s| s.reason == ShelfReason::Aim)
        {
            c.unshelve_damage();
            return self.marble_clamp();
        }
        if !c.sides.iter().any(|s| s.aim > 0) {
            return false;
        }
        self.clamp_immunities();
        let c = self.combat.as_mut().expect("combat context");
        struct StagedAim {
            bonus: u8,
            aggravated: bool,
            gun: bool,
            hardened: bool,
            keep_normal: bool,
        }
        let mut staged: [Option<StagedAim>; 2] = [None, None];
        let mut counter_hits: Vec<(CardId, u8)> = Vec::new();
        for i in 0..2 {
            let aim = std::mem::take(&mut c.sides[1 - i].aim);
            let no_press = std::mem::take(&mut c.sides[1 - i].aim_no_press);
            if aim == 0 {
                continue;
            }
            let s = &c.sides[i];
            let prev_n = s.pending.normal.min(s.pending.strike.normal);
            let prev_a = s.pending.aggravated.min(s.pending.strike.aggravated);
            let unprev_n = s
                .pending
                .unpreventable_strike_hit
                .0
                .min(s.pending.unpreventable);
            let unprev_a = s
                .pending
                .unpreventable_strike_hit
                .1
                .min(s.pending.unpreventable_aggravated);
            let healed = s.healed;
            let landed =
                (prev_n + prev_a + healed).min(s.pending.strike.total()) + unprev_n + unprev_a;
            if landed == 0 {
                continue;
            }
            if no_press {
                c.sides[i].no_press_round = true;
            }
            let cap = match (
                c.sides[1 - i].strike_cap,
                self.state.damage_cap(c.sides[i].minion),
            ) {
                (Some(a), Some(b)) => Some(a.min(b)),
                (a, b) => a.or(b),
            };
            let base_dealt = landed.max(c.sides[1 - i].resolved_inflicted);
            let bonus = cap.map_or(aim, |cap| aim.min(cap.saturating_sub(base_dealt)));
            if bonus == 0 {
                continue;
            }
            let aggravated = prev_a > 0
                || unprev_a > 0
                || (prev_n > 0 && c.sides[i].strike_treated_normal > 0)
                || (healed > 0 && c.sides[i].pending.strike.aggravated > 0);
            let unpreventable = unprev_n + unprev_a > 0 && prev_n + prev_a + healed == 0;
            let gun =
                c.sides[i].pending.strike.gun > 0 || c.sides[i].pending.strike.gun_aggravated > 0;
            let hardened = !aggravated && c.sides[i].pending.hardened > 0;
            let keep_normal = !aggravated && c.sides[i].pending.keep_normal > 0;
            if aggravated {
                c.sides[i].struck_round_aggravated =
                    c.sides[i].struck_round_aggravated.saturating_add(bonus);
            }
            c.sides[i].struck_round = c.sides[i].struck_round.saturating_add(bonus);
            c.sides[1 - i].resolved_inflicted =
                c.sides[1 - i].resolved_inflicted.saturating_add(bonus);
            if let Some((_, dealt)) = c.sides[i].prevented_watch.as_mut() {
                *dealt = dealt.saturating_add(bonus);
            }
            // Extra aim damage is from the strike (LSJ 20100504).
            if let Some(w) = c.sides[1 - i]
                .resolved_with
                .filter(|&w| source_rider(&self.state, Some(w), Effect::CountersPerDamage))
            {
                counter_hits.push((w, bonus));
            }
            if unpreventable {
                if aggravated {
                    c.sides[i].pending.unpreventable_aggravated += bonus;
                    c.sides[i].pending.unpreventable_strike_hit.1 += bonus;
                } else {
                    c.sides[i].pending.unpreventable += bonus;
                    c.sides[i].pending.unpreventable_strike_hit.0 += bonus;
                }
            } else {
                staged[i] = Some(StagedAim {
                    bonus,
                    aggravated,
                    gun,
                    hardened,
                    keep_normal,
                });
            }
        }
        for (w, n) in counter_hits {
            let card = &mut self.state.cards[w.index()];
            card.counters = card.counters.saturating_sub(n);
            if card.counters == 0 && card.in_play {
                self.burn_card_in_play(w);
            }
        }
        if staged.iter().all(Option::is_none) {
            return false;
        }
        let c = self.combat.as_mut().expect("combat context");
        c.shelve_damage(ShelfReason::Aim);
        for (i, hit) in staged.into_iter().enumerate() {
            if let Some(StagedAim {
                bonus,
                aggravated,
                gun,
                hardened,
                keep_normal,
            }) = hit
            {
                let s = &mut c.sides[i];
                if keep_normal {
                    s.pending.keep_normal += bonus;
                }
                s.pending.damage.add(bonus, aggravated);
                s.pending.strike.add(bonus, aggravated);
                if gun {
                    if aggravated {
                        s.pending.damage.gun_aggravated += bonus;
                        s.pending.strike.gun_aggravated += bonus;
                    } else {
                        s.pending.damage.gun += bonus;
                        s.pending.strike.gun += bonus;
                    }
                }
                if hardened {
                    s.pending.hardened += bonus;
                }
                s.preventing = true;
            }
        }
        self.aggravate_vampires();
        let c = self.combat.as_mut().expect("combat context");
        c.others_prevented = false;
        self.after_prevention_or_next();
        true
    }

    /// Stage reflected landed damage for its own prevention while shelving
    /// strike damage, then recombine (ANK 20170427, LSJ 20040805; rules-qa
    /// 116.138).
    fn stage_reflection(&mut self) -> bool {
        let c = self.combat.as_mut().expect("combat context");
        if c.unshelve_damage() {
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
            let n = s.pending.total().min(s.pending.strike.total())
                + s.pending.unpreventable
                + s.pending.unpreventable_aggravated;
            s.reflects_landed.filter(|_| n > 0).map(|agg| (n, agg))
        });
        if landed.iter().all(Option::is_none) {
            return false;
        }
        c.shelve_damage(ShelfReason::Reflection);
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

    /// Open `CombatDamageLanding` after prevention and immunities when a
    /// hand/melee strike resolved and options exist (rules-qa 116.138).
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

    /// Inflict post-prevention non-strike damage `n` on opponent, shelving
    /// pending damage first (LSJ 20070930; reduced live, LSJ 20020108).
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
            c.shelve_damage(ShelfReason::AfterPrevention);
        }
        let o = &mut c.sides[1 - i];
        o.pending.add(n, aggravated);
        o.preventing = true;
        c.others_prevented = false;
    }

    /// Clamp post-prevention damage to 1 (or 0 if already damaged this
    /// round); superior lets controller pick mixed point (LSJ 20021001).
    fn marble_clamp(&mut self) -> bool {
        let c = self.combat.as_mut().expect("combat context");
        for i in 0..2 {
            let Some(aggravated_too) = c.sides[i].marble else {
                continue;
            };
            let by = c.sides[i].seat;
            let s = &mut c.sides[i];
            let d = s.pending.damage;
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

    fn aggravate_vampires(&mut self) {
        let c = self.combat.as_mut().expect("combat context");
        if !c.all_aggravated {
            return;
        }
        for s in &mut c.sides {
            if !self.state.minions[s.minion.index()].is_vampire() {
                continue;
            }
            let keep = s.pending.keep_normal;
            for d in [&mut s.pending.damage, &mut s.pending.strike] {
                let keep = keep.min(d.normal);
                d.aggravated += d.normal - keep;
                d.normal = keep;
                d.gun = 0;
            }
        }
    }

    pub(crate) fn settle_burn_to_prevent(&mut self) {
        let Some(c) = self.combat.as_mut() else {
            return;
        };
        let Step::Prevent(i) = c.step else {
            return;
        };
        let s = &c.sides[i];
        if let Some((n, card)) = s.celerity_burn_prevent {
            let m = s.minion;
            if s.preventing
                && s.pending.strike.total().min(s.pending.total()) > 0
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
            || s.pending.strike.total().min(s.pending.total()) == 0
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

    /// Burn a combatant reduced from >0 to 0 blood with `Modifier::Anathema`
    /// (RTR 19980623; LSJ 20021120, 20021117).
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
                if !matches!(
                    c.step,
                    Step::EndOfRound
                        | Step::Prevent(_)
                        | Step::Allocate { .. }
                        | Step::AllocateSource { .. }
                        | Step::OthersPrevent
                        | Step::GoingToTorpor(_)
                        | Step::DamageLanding(_)
                ) {
                    c.fresh_window(Step::EndOfRound);
                }
            }
        }
    }

    /// Steal equipment `w` to `to` if holdable (no equip requirements or
    /// cost).
    fn steal_equipment(&mut self, w: CardId, to: MinionId) {
        let card = self.state.cards[w.index()].card;
        if self.state.minions[to.index()].present() && self.state.can_hold(to, card, &[]) {
            self.state.take_card(w, to);
            if let Some(c) = self.combat.as_mut() {
                c.stolen_this_round.push(w);
            }
        }
    }

    pub(super) fn expiate_burns(&mut self) {
        let c = self.combat.as_ref().expect("combat context");
        if !(c.prev_close && c.range == Range::Close) {
            return;
        }
        for i in 0..2 {
            let c = self.combat.as_ref().expect("combat context");
            let (m, foe) = (c.sides[i].minion, c.sides[1 - i].minion);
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

    /// Burn press-step blood; skipped if combat ended before reaching press
    /// (LSJ 20010312).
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

    pub(super) fn press_step_damage(&mut self) -> bool {
        let c = self.combat.as_mut().expect("combat context");
        if c.sides
            .iter()
            .all(|s| s.press_damage == 0 && s.press_damage_round == 0 && s.press_env == 0)
        {
            return false;
        }
        // Extra-damage-taken applies to environmental damage (PIB 20150520, ANK
        // 20181128).
        for s in &mut c.sides {
            let n = s.press_damage + s.press_damage_round;
            if n > 0 {
                s.pending.unpreventable += n + s.more_damage_taken;
            }
        }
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

    /// Apply unpreventable weather damage as before-range ends (ANK
    /// 20170930), even if combat is ending (LSJ 19971110, ANK 20190725).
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

    fn weather_hits(&mut self, n: u8) {
        let c = self.combat.as_mut().expect("combat context");
        let minions = [c.sides[0].minion, c.sides[1].minion];
        for s in &mut c.sides {
            s.pending.add(n, false);
        }
        self.aggravate_vampires();
        self.damage_retainers_on(&minions, n);
    }

    pub(super) fn run_normal_pass(&mut self) {
        if self.ask_drain_order() || self.ask_retainer_weapon_burn() {
            return;
        }
        self.resolve_strikes_noted();
        let Some(c) = self.combat.as_mut() else {
            return;
        };
        c.held_pass = false;
        self.finish_normal_pass();
        self.after_prevention_or_next();
    }

    fn will_defer_normal_pass(&self) -> bool {
        let c = self.combat.as_ref().expect("combat context");
        if c.pair != 0 || c.held_pass {
            return false;
        }
        let st = &self.state;
        let mut strikes = [c.sides[0].strike, c.sides[1].strike];
        let evades = pair_evades(c, strikes);
        let equip_first: Vec<usize> = (0..2)
            .filter(|&i| c.sides[i].first_strike && is_equipment_first(strikes[i]))
            .collect();
        if let [i] = equip_first[..] {
            strikes[i] = None;
        }
        let strikes = live_strikes(st, c, strikes);
        let first = first_strike_sides(st, c, strikes);
        (0..2).any(|i| first[i] && strikes[i].is_some() && !evades[i])
    }

    pub(super) fn ask_retainer_weapon_burn(&mut self) -> bool {
        let c = self.combat.as_ref().expect("combat context");
        if c.pair != 0 || c.range != Range::Close || (!c.held_pass && self.will_defer_normal_pass())
        {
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

    /// Ask acting Methuselah to order round drains vs a landing steal
    /// strike (LSJ 20020301).
    pub(super) fn ask_drain_order(&mut self) -> bool {
        let c = self.combat.as_ref().expect("combat context");
        if c.drain_first.is_some() || c.pair != 0 || (!c.held_pass && self.will_defer_normal_pass())
        {
            return false;
        }
        let steals = (0..2).any(|i| match c.sides[i].strike {
            Some(StrikeKind::StealBlood { ranged, .. }) => {
                (ranged || c.range == Range::Close)
                    && !c.sides[i].aimed_aside()
                    && c.sides[1 - i].strike != Some(StrikeKind::Dodge)
                    && !c.sides[1 - i].also_dodges
                    && !(c.held_pass && c.pair_evades[1 - i])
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

    /// The resolved strike pair, recorded on `CombatCtx::resolved_strikes` and
    /// noted for `CombatNote::Strikes`, then any due random discards.
    pub(super) fn resolve_strikes_noted(&mut self) {
        let (strikes, told, pending, unpreventable) = {
            let c = self.combat.as_ref().expect("combat context");
            let pending = c.sides.each_ref().map(|s| s.pending.total());
            let unpreventable = c
                .sides
                .each_ref()
                .map(|s| s.pending.unpreventable + s.pending.unpreventable_aggravated);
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
        };
        // The pair's note goes before the damage it tells.
        self.checkpoint();
        let at = self.note_at();
        let strikes_cause = Cause::Effect(Source::Rule(Rule::Strikes));
        self.caused(strikes_cause, Self::resolve_strikes);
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
        let Some(c) = self.combat.as_mut() else {
            return;
        };
        // Side i inflicts side 1 - i's pending, excluding self-damage and
        // unpreventable strike damage (kept out of `pending`).
        let inflicted_unpreventable = [1, 0].map(|j: usize| {
            (c.sides[j].pending.unpreventable + c.sides[j].pending.unpreventable_aggravated)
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
            .map(|j: usize| c.sides[j].pending.strike.total() + inflicted_unpreventable[1 - j]);
        let current = ResolvedStrikes {
            minions: c.sides.each_ref().map(|s| s.minion),
            round: c.round,
            pair: c.pair,
            range: c.range,
            strikes,
            told,
            damage,
            strike_damage,
        };
        let resolved = match (c.held_pass, c.resolved_strikes) {
            (true, Some(first)) => first.merge(current),
            _ => current,
        };
        c.resolved_strikes = Some(resolved);
        let holding = (c.held_strike.is_some() || c.normal_pass_pending) && !c.held_pass;
        if self.notes.is_none() {
            return;
        }
        let held_note = self.held_note.take();
        if holding && held_note.is_none() {
            // A strike held back by a first strike: the pair's note waits.
            self.held_note = Some(resolved.into_note());
            self.held_at = at;
        } else if held_note.is_some() {
            // Before the first pass's damage too.
            let drained = self.notes_drained;
            let at = self.held_at.take().filter(|&(_, d)| d == drained).or(at);
            self.insert_note(at, resolved.into_note());
        } else {
            self.insert_note(at, resolved.into_note());
        }
    }

    /// `Hook::CombatOpponentEvades` riders on cards `m` bears, once/turn each.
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
    /// combat-ending strikes resolve first alone; else simultaneously, dodges
    /// voiding the opposing strike, steals moving before damage is mended.
    fn resolve_strikes(&mut self) {
        let st = &self.state;
        let c = self.combat.as_mut().expect("combat context");
        let strikes = [c.sides[0].strike, c.sides[1].strike];
        // Dodge or hybrid dodge strike (preserved from the first-strike pass).
        let evades = pair_evades(c, strikes);
        if !c.held_pass {
            c.pair_evades = evades;
        }
        for (side, strike) in c.sides.iter_mut().zip(strikes) {
            // Strike explicitly marked as not a hand strike.
            side.hand_struck = matches!(strike, Some(StrikeKind::Hand { .. })) && !side.as_ranged;
            // Hand strikes counting as melee weapon strikes (LSJ 20090114),
            // and printed melee weapons with fixed damage.
            let close_damage = matches!(strike, Some(StrikeKind::Damage { ranged: false, .. }));
            side.melee_struck = matches!(strike, Some(StrikeKind::Melee { .. }))
                || (side.hand_struck || close_damage)
                    && side.strike_source.is_some_and(|w| st.melee_weapon(w));
            if !c.held_pass {
                side.hand_landed = false;
            }
        }
        // Aggravated damage tracking (even if prevented) and ranged
        // aggravated strikes (PIB 20110818: at close range too).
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
        // A combat-ends strike against a minion whose retainer bars it has no
        // effect (e.g. attached after choosing, ANK 20190412).
        let immune: [bool; 2] = std::array::from_fn(|i| {
            c.sides[i]
                .strike_source
                .is_some_and(|w| c.immune_to(1 - i, self.state.cards[w.index()].card))
        });
        // Nullified combat-ends strike: has no effect on the vampire and
        // combat continues (ANK 20190425).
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
        // Nullified self-stunning combat-ends weapon still stuns its bearer
        // at close range and burns (owner, 2026-11-10).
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
        // Trigger evade hooks when opponent dodges or ends combat as a strike.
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
                // Close-range combat-ends stun: if not dodged and combat ends,
                // lock bearers and skip next unlock (LSJ 20040601).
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
                // "Burn after use" on a combat-ends strike, even against
                // another combat-ends strike (LSJ 20001127-2).
                if let Some(w) = c.sides[i]
                    .strike_source
                    .filter(|&w| source_rider(&self.state, Some(w), Effect::BurnAfterStrike))
                {
                    c.burn_at_end.push(w);
                }
                if unlock && !self.action.as_ref().is_some_and(|a| a.no_unlock) {
                    // "Unlock before combat ends" resolves with the strike,
                    // surviving a continued combat (spec §4.9.2).
                    unlocks.push(m);
                }
                // Combat-ends untap/action-end rider (RTR 20020501, LSJ
                // 20030717), skipped if opponent dodged (LSJ 19980526).
                if std::mem::take(&mut c.sides[i].unlock_opponent_rider)
                    && !evades[1 - i]
                    && !self.action.as_ref().is_some_and(|a| a.no_unlock)
                {
                    unlocks.push(c.sides[1 - i].minion);
                }
                // Close-range combat-ends blood loss, unless dodged (LSJ
                // 19980526).
                if let Some(n) = c.sides[i].after_damage_rider.take() {
                    if (c.range == Range::Close || c.sides[i].after_damage_any) && !evades[1 - i] {
                        // Post-combat strike damage: reductions apply before
                        // conditional aim bonus (LSJ 20071011, LSJ 20080630,
                        // ANK 20170111, PIB 20130319).
                        let target = c.sides[1 - i].minion;
                        let from = c.sides[i].minion;
                        let aim = std::mem::take(&mut c.sides[i].aim);
                        c.sides[i].aim_no_press = false;
                        let base = (n + c.sides[1 - i].more_damage_taken)
                            .saturating_sub(self.state.damage_reduction(target, from));
                        let aggravated = self.state.inflicts_aggravated_on(from, target, false);
                        let immune = self
                            .state
                            .immune_to
                            .0
                            .contains(&(*c.sides[i].strike_copy, target))
                            || (!aggravated && self.state.immune_non_aggravated(target));
                        let total = if base > 0 && !immune {
                            base + aim
                        } else {
                            base
                        };
                        c.after_combat_damage.push((
                            target,
                            total,
                            from,
                            c.sides[i].after_damage_any,
                        ));
                    }
                }
                // Post-combat burn rider unless dodged (LSJ 20070124).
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
                // Post-combat rider applies at any range if undodged (LSJ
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
                // Delayed-burn rider if undodged (LSJ 20051020); a second
                // copy is lost (PIB 20120225).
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
                    // Only the acting minion counts as "blocked" (RTR
                    // 19970630, LSJ 20070219, rules-qa 132.3).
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
            }
            for m in unlocks {
                self.unlock_minion(m);
            }
            return;
        }
        // First strike (rulebook "First Strike"), dodges still apply; if it
        // burns equipment, a burned weapon loses its strike below.
        let mut strikes = strikes;
        let first: Vec<usize> = (0..2)
            .filter(|&i| c.sides[i].first_strike && strikes[i].is_some())
            .collect();
        if let [i] = first[..]
            .iter()
            .copied()
            .filter(|&i| is_equipment_first(strikes[i]))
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
                // Dodges spare no retainer (rulebook "Dodge");
                // strike-nullification spares attached cards too.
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
                    // Track strikers burning equipment (rules-qa 109.6).
                    if equipment {
                        self.burn_one_burning(striker);
                    }
                }
            }
        }
        let c = self.combat.as_mut().expect("combat context");
        // Strike from a detached card has no effect (spec §4.10.4); an
        // unattached card strikes for its user.
        let st = &self.state;
        let mut strikes = live_strikes(st, c, strikes);
        // First-strike holds opposing non-dodge strikes until its damage
        // resolves (`held_strike`, rulebook "First Strike").
        let first = first_strike_sides(st, c, strikes);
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
                c.held_strike = Some((j, std::mem::take(&mut c.sides[j].strike_state)));
                strikes[j] = None;
            }
        }
        // Environmental/retainer/drain effects wait for normal strike
        // resolution (RTR 19941109, TOM 19951216, PIB 20140324, ANK 20200422,
        // LSJ 20070509).
        let any_first = (0..2).any(|i| first[i] && strikes[i].is_some() && !evades[i]);
        if c.pair == 0
            && !c.held_pass
            && any_first
            && (c.held_strike.is_some() || has_normal_resolution_effects(st, c))
        {
            c.normal_pass_pending = true;
        }
        let normal_pass = c.pair == 0 && (c.held_pass || !c.normal_pass_pending);
        // Retainer using a combat-ends weapon resolves during normal strike
        // resolution, never before first strike (LSJ 20080210, LSJ 20100518,
        // RTR 19941109).
        if normal_pass {
            let ends: Vec<(usize, CardId)> = (0..2)
                .filter(|&i| !barred[i])
                .flat_map(|i| {
                    retainer_uses_now(st, c, i)
                        .into_iter()
                        .filter(|&(_, w, _)| {
                            weapon_strike_kind(st, w)
                                .is_some_and(|k| matches!(k, StrikeKind::CombatEnds { .. }))
                        })
                        .map(move |(_, w, _)| (i, w))
                })
                .collect();
            if !ends.is_empty() {
                for (i, w) in ends {
                    let (m, o) = (c.sides[i].minion, c.sides[1 - i].minion);
                    if source_rider(st, Some(w), Effect::StunsAfterCombat) {
                        if st.minions[o.index()].is_vampire() {
                            c.after_combat_stun.push(o);
                        }
                        if c.range == Range::Close && st.minions[m.index()].is_vampire() {
                            c.after_combat_stun.push(m);
                        }
                    }
                    if source_rider(st, Some(w), Effect::BurnAfterStrike) {
                        c.burn_at_end.push(w);
                    }
                }
                c.round_over = true;
                for s in &mut c.sides {
                    s.set_strike(None);
                }
                return;
            }
        }
        // Pre-damage drain effect at either range, dodge or not (LSJ
        // 20051123); before steals if acting Methuselah ordered (LSJ 20020301).
        let mut drained: Vec<(CardId, MinionId)> = if normal_pass {
            c.live_drains(&self.state)
        } else {
            Vec::new()
        };
        if c.drain_first == Some(true) {
            for (card, foe) in std::mem::take(&mut drained) {
                drain_one(&mut self.state, card, foe);
            }
        }
        let st = &self.state;
        let strength: [u8; 2] =
            std::array::from_fn(|i| c.strike_strength(st, self.action.as_ref(), i));
        let close = c.range == Range::Close;
        // (retainer, amount, steal, side), applied once strikes are read.
        let mut retainer_hits: Vec<(CardId, u8, bool, usize)> = Vec::new();
        // (second, amount, agg, steal, side) aimed at an opposing second.
        let mut second_hits: Vec<(MinionId, u8, bool, bool, usize)> = Vec::new();
        // Weapons burned after retainer use and counters burned by damage.
        let mut retainer_spent = RetainerSpent::default();
        // Retainer and environmental damage: normal strike resolution only,
        // never on additional strikes or a first-strike pass (RTR 19941109,
        // PIB 20140324, ANK 20200422).
        if normal_pass {
            for i in 0..2 {
                let mut n = st.retainer_damage(c.sides[i].minion);
                // Close-range retainer damage only.
                if c.range == Range::Close {
                    let (m, o) = (c.sides[i].minion, c.sides[1 - i].minion);
                    n += st
                        .hosted(m)
                        .map(|l| st.retainer_damage_close(l, m, o))
                        .sum::<u8>();
                    // Damage applies unless this retainer burns a weapon.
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
                // Weapon-using retainer strikes instead of printed damage.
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
                // Target immune to retainer damage, or retainers nullified.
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
                // Reflective damage: each damaging retainer takes it too.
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
                // Retainer damage modifiers (boosts and reductions).
                if n > 0 {
                    n += c.sides[1 - i].more_damage_taken;
                    n = n.saturating_sub(st.damage_less_each(c.sides[1 - i].minion));
                }
                c.sides[1 - i].pending.add(n, false);
                c.sides[1 - i].pending.from_retainers += n;
                // Second minion's strike: resolves as close range using its
                // own side's read; prevented as a strike, voided by a dodge,
                // and lost if its weapon is gone.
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
                // Environmental damage applies whether dodged or not.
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
                        c.sides[1 - i].pending.unpreventable +=
                            k + c.sides[1 - i].more_damage_taken;
                    }
                }
                // Delayed environmental damage, through a dodge (RTR
                // 19970630, RTR 19941109).
                let k = c.sides[i].resolution_damage_close;
                if k > 0 && c.range == Range::Close {
                    c.sides[1 - i].pending.unpreventable += k + c.sides[1 - i].more_damage_taken;
                }
                // Environmental damage modifiers apply too (ANK 20181128).
                if n > 0 {
                    n += c.sides[1 - i].more_damage_taken;
                    n = n.saturating_sub(st.damage_less_each(c.sides[1 - i].minion));
                }
                c.sides[1 - i].pending.add(n, false);
                // Random-discard environmental rider: dodge or not.
                let k = c.sides[i].discards_each_round;
                if k > 0 {
                    c.discards_due.push((c.sides[1 - i].seat, k));
                }
            }
        }
        for s in &mut c.sides {
            s.self_damage = 0;
        }
        // Striker takes own environmental aggravated damage (range-gated if
        // any), dodged or not (LSJ 19970801, ANK 20221212).
        for (i, strike) in strikes.iter().enumerate() {
            let Some((n, close_only, aggravated)) = c.sides[i].self_strike_damage.take() else {
                continue;
            };
            if strike.is_some() && n > 0 && (!close_only || c.range == Range::Close) {
                c.sides[i].pending.add(n, aggravated);
                c.sides[i].self_damage += n;
            }
        }
        // Weapon bearer's self-environmental damage on strike, once/combat;
        // none if weapon left before resolution (LSJ 19970801, LSJ 20100310).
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
            s.pending.strike = Damage::default();
            s.pending.unpreventable_strike_hit = (0, 0);
            s.strike_treated_normal = 0;
        }
        c.abilities_used_exchange.clear();
        c.played_exchange.clear();
        // Dodges have no effect on undodgeable strikes (LSJ 20030902-2).
        let dodged: [bool; 2] = std::array::from_fn(|i| {
            evades[1 - i]
                && !st.undodgeable(c.sides[i].minion, c.sides[i].strike_source)
                && !c.sides[i].undodgeable_strike
                && !c.sides[i].undodgeable_round
        });
        // Strike nullification (permanent or per-strike coin flip; LSJ
        // 20031118 for attached cards). Distinct from dodge: blocks undodgeable
        // strikes too.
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
            // Dodged or voided strikes still resolve (without effect on the
            // opposing minion; spec §4.6.2).
            if std::mem::take(&mut c.sides[i].burn_self_rider)
                && strikes[i].is_some()
                && !c.burn_self_at_end.contains(&m)
            {
                c.burn_self_at_end.push(m);
            }
            // Stolen-discipline effect still requires target and lack of
            // superior Discipline on striker (LSJ 20011205-2).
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
            // Landing cancels remaining strikes; if dodged, striker takes
            // environmental damage and opponent gets a press (LSJ 19970801,
            // TOM 19960521).
            if std::mem::take(&mut c.sides[i].bars_strikes_on_hit) && landed {
                c.sides[1 - i].no_strike_round = Some(c.round);
            }
            let n = std::mem::take(&mut c.sides[i].dodged_rider);
            if n > 0 && dodged[i] && strikes[i].is_some() {
                c.sides[i].pending.add(n, false);
                c.sides[i].self_damage += n;
                c.sides[1 - i].presses += 1;
            }
            // Untap-opponent rider applies unless dodged.
            if dodged[i] && c.sides[i].ends_unless_dodged {
                c.sides[i].ends_combat_after = false;
            }
            if std::mem::take(&mut c.sides[i].burns_ally_on_hit)
                && landed
                && st.minions[c.sides[1 - i].minion.index()].is_ally()
            {
                c.sides[1 - i].burned_by_strike = true;
            }
            // Delayed close-range non-dodged press damage (LSJ 20010612);
            // lost if combat ends first (LSJ 20010312).
            if let Some((n, each_round, vampire_only)) = c.sides[i].press_damage_rider.take() {
                let o = &st.minions[c.sides[1 - i].minion.index()];
                if strikes[i].is_some()
                    && c.range == Range::Close
                    && !evades[1 - i]
                    && (o.is_vampire() || !vampire_only)
                {
                    if each_round {
                        c.sides[1 - i].press_damage += n;
                    } else {
                        c.sides[1 - i].press_damage_round += n;
                    }
                }
            }
        }
        // Resolving strike (dodged or not) burns electronic equipment on both
        // combatants; clear flag on every matching effect.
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
                // Unique-per-minion strike card: still resolves, not attached
                // if already present (spec §1.1.3).
                let one = std::mem::take(&mut c.sides[i].held_only_one);
                if landed && !(one && st.holds_its_name(foe, h.card)) {
                    placed.push((h, foe));
                }
            }
            // Placed when strike resolved, even if dodged or voided
            // (ANK 20200203-1; spec §4.6.2).
            if let Some(h) = c.sides[i].held_self.take() {
                placed.push((h, c.sides[i].minion));
            }
        }
        // Equipment transferred to opposing vampire as strike lands (and
        // transforming); stays put if dodged (ANK 20220923).
        let mut becoming: Vec<(CardId, MinionId)> = Vec::new();
        for (i, &landed) in lands.iter().enumerate() {
            let opp = c.sides[1 - i].minion;
            if let Some(w) = c.sides[i].strike_source {
                // Weapon inflicting zero damage still transfers.
                if landed
                    && st.minions[opp.index()].is_vampire()
                    && source_rider(st, Some(w), Effect::BecomesOnOpponent)
                {
                    becoming.push((w, opp));
                }
            }
        }
        // Strike riders fire as the strike lands (LSJ 20040928) and cover
        // weapon strikes resolving with it (ANK 20170519).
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
        // On land, bar damage prevention this round except by cards requiring
        // the card's Disciplines (LSJ 20050628).
        for (i, &landed) in lands.iter().enumerate() {
            if let Some(only) = c.sides[i].preventable_only_by.filter(|_| landed) {
                c.sides[1 - i].prevention_only_by = Some(only);
            }
        }
        // Flag weapon strikes inflicting no damage this round (or just this
        // strike).
        let harmless: [bool; 2] = std::array::from_fn(|i| {
            (c.sides[i].weapons_harmless || c.sides[i].strike_harmless)
                && c.sides[i]
                    .strike_source
                    .is_some_and(|w| cards::is_weapon(st.cards[w.index()].card))
        });
        // Weapon damage the opponent is immune to is inflicted, never
        // successfully, so none lands including added damage (TOM 19960225;
        // rules-qa 116.138); retainers still hit.
        let weapon_proof: [bool; 2] = std::array::from_fn(|i| {
            c.sides[i]
                .strike_source
                .map(|w| st.cards[w.index()].card)
                .filter(|&w| cards::is_weapon(w))
                .is_some_and(|w| st.weapon_damage_immune(c.sides[1 - i].minion, Some(w)))
        });
        let mut steals = [0u8; 2];
        let mut life_burns: Vec<(MinionId, u8)> = Vec::new();
        let mut corrupts: Vec<usize> = Vec::new();
        let mut comatose: Vec<MinionId> = Vec::new();
        let mut burn_weapons: Vec<CardId> = Vec::new();
        // Strikers whose strike burned equipment (rules-qa 109.6).
        let mut equipment_burners: Vec<MinionId> = Vec::new();
        // (weapon, striker) stolen as strikes land.
        let mut stolen_equipment: Vec<(CardId, MinionId)> = Vec::new();
        // (struck side, weapon) watched for damage prevention.
        let mut dagger_watch: Vec<(usize, CardId)> = Vec::new();
        // (card, points): weapons losing counters per damage inflicted.
        let mut counter_hits: Vec<(CardId, u8)> = Vec::new();
        let struck_before = [c.sides[0].struck_round, c.sides[1].struck_round];
        let ammo = c.ammo.clone();
        for i in 0..2 {
            let j = 1 - i;
            let Some(k) = strikes[i] else {
                continue;
            };
            // Extra burn rider on each strike, dodged or not.
            let rot: u8 = st
                .borne(c.sides[i].minion)
                .map(|l| match l.modifier {
                    cards::Modifier::HostDamagedWhenStriking(n) => n,
                    _ => 0,
                })
                .sum();
            c.sides[i].pending.unpreventable += rot;
            // "Burn after use" on resolved strikes, dodged too (owner:
            // LSJ 20001127-2); if combat ended earlier, execution stopped.
            if let Some(w) = c.sides[i]
                .strike_source
                .filter(|&w| source_rider(st, Some(w), Effect::BurnAfterStrike))
            {
                burn_weapons.push(w);
            }
            // Gun burned after strike resolution, dodged too; not if combat
            // ended first (LSJ 19981006, LSJ 20001127-2).
            let breath = |w: CardId| {
                ammo.iter().find_map(|&(g, a)| match a {
                    cards::Ammo::AggravatedDamage { n } if g == w => Some(n),
                    _ => None,
                })
            };
            if let Some(w) = c.sides[i].strike_source.filter(|&w| breath(w).is_some()) {
                burn_weapons.push(w);
            }
            // Mark resolved strike for post-prevention check, dodged too.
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
            // "After bearer strikes with this gun" (dodged or not); limit one
            // restricted additional-strike source per round.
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
            // After a qualifying strike card, dodged or not; same round limit.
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
            // Opposing minion immune to this strike card's non-damage effects
            // too (LSJ 20031125).
            let card_immune = st
                .immune_to
                .0
                .contains(&(*c.sides[i].strike_copy, c.sides[j].minion));
            // Fixed-damage non-hand strike reaches at long range; hand/melee
            // weapon damage applies at close range only (RTR 20010711).
            let close_i = close
                || c.sides[i].as_ranged
                    && matches!(k, StrikeKind::Damage { .. })
                    && !c.sides[i].strike_source.is_some_and(|w| st.melee_weapon(w));
            // Opposing weapons deal zero damage here (not an immunity).
            let harmless_i = harmless[i]
                || c.sides[j].weapon_proof
                    && c.sides[i]
                        .strike_source
                        .is_some_and(|w| cards::is_weapon(st.cards[w.index()].card));
            // Added normal weapon damage preventable only by equipment/strikes.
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
                // Immune to non-aggravated damage on this retainer.
                let spared = |aggravated: bool| !aggravated && st.retainer_immune_non_aggravated(r);
                if rc.present() && rc.host == Some(c.sides[j].minion) {
                    match k {
                        StrikeKind::Damage { .. } if harmless[i] => {}
                        StrikeKind::Damage { aggravated, .. } if spared(aggravated) => {}
                        StrikeKind::Damage { n, ranged, .. } => {
                            let more =
                                ranged_bonus(st, c, i, ranged, cards::Stat::RangedStrikeDamage);
                            // Opposing ally's retainer targeted for steal
                            // (advanced rules §4.2.3).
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
                        // Close-range hand/melee strike redirected to retainer.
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
            // Aimed at opposing second (as at a retainer): dodges do not
            // protect it; gone or in torpor by now, no effect.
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
                        // Reflected damage on striker too, normal (owner),
                        // even if prevented or immune
                        // (116.44), once per round per source copy.
                        let times = c.sides[j].reflects as u8 + c.sides[j].reflects_hand_round;
                        for _ in 0..times {
                            c.sides[i].pending.add(h.n + ignored, false);
                        }
                    }
                    // Hand-strike damage prevented as it resolves (RTR
                    // 20041202), spending the shield.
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
                        // Once/combat rider on an undodged close-range hit.
                        if let Some(w) = c.sides[i].strike_source.filter(|w| {
                            !c.hit_presses_had.contains(w)
                                && st.in_play_layers().any(|l| {
                                    l.source == *w
                                        && l.modifier == cards::Modifier::ContinuePressOnHitOnce
                                })
                        }) {
                            c.hit_presses_had.push(w);
                            c.sides[i].continue_presses += 1;
                        }
                        let mend_cost = c.sides[i].strike_source.and_then(|w| {
                            st.in_play_layers().find_map(|l| match l.modifier {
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
                        // Reflected damage on striker too, normal (owner),
                        // prevented or not.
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
                    // Retainers' damage applies through a dodge (rulebook
                    // "Dodge").
                    let r = c.sides[i].retainer_strike_damage;
                    let r_aggravated = c.sides[i].retainer_strike_aggravated;
                    // Striker's own retainers take damage regardless (a dodge
                    // protects only its side).
                    let own = c.sides[i].retainer_strike_own;
                    if reaches && r > 0 {
                        for (ri, rc) in st.cards.iter().enumerate() {
                            let id = CardId(ri as u32);
                            let opposing = rc.host == Some(c.sides[j].minion) && !void[i];
                            // Striker's immune retainer is spared (LSJ
                            // 19971201; RTR 19941109).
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
                            // Damaging strike boosts apply too (RTR 19960221).
                            let n = if n > 0 {
                                n + c.sides[j].more_damage_taken
                            } else {
                                0
                            };
                            if aggravated {
                                c.sides[j].pending.unpreventable_aggravated += n;
                                c.sides[j].pending.unpreventable_strike_hit.1 += n;
                                c.sides[j].struck_round_aggravated =
                                    c.sides[j].struck_round_aggravated.saturating_add(n);
                            } else {
                                c.sides[j].pending.unpreventable += n;
                                c.sides[j].pending.unpreventable_strike_hit.0 += n;
                            }
                            c.sides[j].struck_round = c.sides[j].struck_round.saturating_add(n);
                        } else {
                            if c.sides[i].never_aggravated {
                                c.sides[j].pending.keep_normal += n;
                            }
                            c.sides[j].strike_hit(n, aggravated, gun);
                            // Single split strike gets +1 modifier once.
                            let x = c.sides[i].strike_extra_normal;
                            if x > 0 && n > 0 {
                                let dam = std::mem::take(&mut c.sides[j].more_damage_taken);
                                c.sides[j].strike_hit(x, false, false);
                                c.sides[j].more_damage_taken = dam;
                            }
                        }
                        // Extra aggravated damage alongside weapon's own;
                        // none on zero-damage strike (LSJ 20030419-2, RTR
                        // 19960221).
                        if let Some(k) = c.sides[i].strike_source.and_then(breath).filter(|_| n > 0)
                        {
                            c.sides[j].strike_hit(k, true, true);
                        }
                    }
                }
                // Symmetrical strike: target unless dodged, own side & demon
                // retainers regardless (dodge spares dodger only; owner,
                // 2026-11-10); striker bonuses on each.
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
                // Strength-based damage at any range.
                StrikeKind::RangedStrength { .. } => {
                    if strike_reaches(k, close_i, harmless_i) && !dodged && !weapon_proof[i] {
                        let h = c.strike_hit(st, self.action.as_ref(), i, k, strength[i]);
                        let StrikeHit { n, aggravated, .. } = h.expect("a damage strike");
                        c.sides[j].strike_hit(n, aggravated, false);
                    }
                }
                // Life burned directly, not damage.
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
                        // Vampire stealing life from this target takes matching
                        // environmental damage alongside the strikes.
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
                // Forced-torpor rider: vampires only, wounded as sent.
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
                    // Additional damage from modifier alongside strike.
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
                            // A dodge spares no retainer (rulebook "Dodge").
                            let through = !dodged || !void[i] && st.is_retainer(w);
                            if through && wc.present() && wc.host == Some(c.sides[j].minion) {
                                burn_weapons.push(w);
                                // Counts equipment, not retainers.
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
                c.sides[j].pending.hardened += added;
            }
        }
        // Spent by a hand or melee weapon strike, dodged or not.
        for side in &mut c.sides {
            if side.hand_struck || side.melee_struck {
                side.aggravate_next_hm = false;
            }
        }
        // Corruption counter lands with strike; steal, if reached, is chosen
        // after resolution (`Interrupt::StealForCorruption`, ending combat).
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
        // Simultaneous steals: compute amounts from pre-strike state, then
        // apply capacity after both moves.
        for (i, &n) in steals.iter().enumerate() {
            self.state.lose_blood(c.sides[1 - i].minion, n);
        }
        for (i, &n) in steals.iter().enumerate() {
            self.state.gain_blood(c.sides[i].minion, n);
            self.state
                .note_taken(c.sides[i].minion, c.sides[1 - i].minion, n);
        }
        // Delayed drain (not ordered first): after steals, before damage is
        // mended (LSJ 20051123); burning an ally's last life burns it too.
        for (card, foe) in drained {
            drain_one(&mut self.state, card, foe);
        }
        // Direct life burn moves like a steal; allies at 0 burn with damage
        // casualties.
        for (m, n) in life_burns {
            self.state.burn_blood(m, n);
        }
        // On an opposing second (outside combat): stolen blood/life moves at
        // once; damage resolves as out-of-combat damage once strikes are read.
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
        // Retainer damage waits for prevention; stolen life moves immediately
        // as blood.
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
        // Bearer struck at long range takes burn check even if damage is
        // prevented or ignored (LSJ 20040802).
        let mut backfired = Vec::new();
        if c.range == Range::Long {
            for (i, before) in struck_before.into_iter().enumerate() {
                if c.sides[i].struck_round > before {
                    backfired.extend(backfire(&self.state, c, i));
                }
            }
        }
        for (j, w) in dagger_watch {
            let dealt = c.sides[j].pending.strike.total();
            c.sides[j].prevented_watch = Some((w, dealt));
        }
        // Track undodged damage inflicted per strike, counting prevented or
        // immune damage ("inflicts": owner, 2026-11-12; RTR 19960221).
        let inflicted: [u8; 2] = std::array::from_fn(|i| {
            c.sides[1 - i]
                .struck_round
                .saturating_sub(struck_before[1 - i])
        });
        for (s, inflicted) in c.sides.iter_mut().zip(inflicted) {
            s.resolved_with = s.strike_source;
            s.resolved_inflicted = inflicted;
            s.clear_resolved_strike();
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

    /// Card `w` moves onto vampire `on` and becomes its windowless mode,
    /// replacing its own layers.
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

    /// As `place_held`, attaching to `on_card` in play on `on`.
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
        // Held for this combat; cannot be used again this round.
        let ends = cards::burns_at_combat_end(h.card, h.mode);
        if let Some(c) = self.combat.as_mut() {
            c.placed_this_round.push(id);
            if ends {
                c.burn_at_end.push(id);
            }
        }
    }

    /// Prevented melee weapon: burned; resolved ranged weapon: out of play
    /// until action ends (or combat if no action). Burn weapon if every point
    /// of its strike is prevented by watched sources.
    fn dagger_after_prevention(&mut self) {
        let c = self.combat.as_mut().expect("combat context");
        let mut burned = Vec::new();
        let mut out = Vec::new();
        for s in &mut c.sides {
            if let Some((w, dealt)) = s.prevented_watch.take() {
                if s.pending.strike.total() < dealt {
                    burned.push(w);
                }
            }
            // Every point prevented by watched cards only; immunity prevents
            // nothing (rules-qa 116.138).
            if let Some((w, _)) = s.all_prevented_watch.take() {
                let (by, other) = std::mem::take(&mut s.strike_prevented_by);
                if by > 0 && other == 0 && s.pending.strike.total() == 0 {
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

    /// Apply damage to both sides at once after prevention (rulebook "Damage
    /// Resolution"). True if an oust ended the flow (`combat_ousts`).
    pub(crate) fn apply_damage(&mut self) -> bool {
        let strikes = Cause::Effect(Source::Rule(Rule::Strikes));
        let moved = self.caused(strikes, Self::apply_damage_now);
        // Mid-round replacement: if combatant left the ready region here,
        // offer swap and resume from this point (owner, rules-qa 124.89).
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

    /// Combatant replacement enters: mid-round resumes in place; at round
    /// end, starts a new round only if a press continued (owner, rules-qa
    /// 124.89).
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

    /// Combatant replacement declined: mid-round ends the round normally; at
    /// round end, ends the combat.
    pub(crate) fn free_fight_declined(&mut self) {
        let c = self.combat.as_mut().expect("combat context");
        if !std::mem::take(&mut c.free_fight_mid) {
            self.end_combat();
        }
    }

    /// Immune to non-aggravated damage (including aggravated treated as
    /// normal: LSJ 20040120; advanced rules §4.5.5): none lands or is
    /// successfully inflicted (rules-qa 116.138).
    fn clamp_immunities(&mut self) {
        let action_long: Vec<MinionId> = self
            .action
            .as_ref()
            .map_or(Vec::new(), |a| a.aggravated_as_normal.clone());
        let c = self.combat.as_mut().expect("combat context");
        for s in &mut c.sides {
            // Aggravated damage ignored from every source, even unpreventable
            // (LSJ 20010627, LSJ 20090304-1).
            if s.immune_aggravated_round {
                s.pending.damage.aggravated = 0;
                s.pending.damage.gun_aggravated = 0;
                s.pending.unpreventable_aggravated = 0;
                s.pending.unpreventable_strike_hit.1 = 0;
                s.pending.strike.aggravated = 0;
                s.pending.strike.gun_aggravated = 0;
            }
            if self.state.immune_non_aggravated(s.minion) {
                s.pending.damage.normal = s.cleaved_hit.min(s.pending.damage.normal);
                s.pending.damage.gun = 0;
                s.pending.unpreventable = 0;
                s.pending.unpreventable_strike_hit.0 = 0;
                s.pending.strike.normal = 0;
                s.pending.strike.gun = 0;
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
                    s.pending.damage.aggravated = 0;
                    s.pending.damage.gun_aggravated = 0;
                    s.pending.unpreventable_aggravated = 0;
                    s.pending.unpreventable_strike_hit.1 = 0;
                    s.pending.strike.aggravated = 0;
                    s.pending.strike.gun_aggravated = 0;
                } else if s.aggravated_as_normal_points > 0 {
                    let k = s
                        .aggravated_as_normal_points
                        .min(s.pending.damage.aggravated);
                    s.aggravated_as_normal_points -= k;
                    s.pending.damage.aggravated -= k;
                    s.pending.damage.gun_aggravated = s
                        .pending
                        .damage
                        .gun_aggravated
                        .min(s.pending.damage.aggravated);
                    s.pending.strike.aggravated =
                        s.pending.strike.aggravated.min(s.pending.damage.aggravated);
                    s.pending.strike.gun_aggravated = s
                        .pending
                        .strike
                        .gun_aggravated
                        .min(s.pending.strike.aggravated);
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
        let mut hit_dues: Vec<(usize, HitDue)> = Vec::new();
        for i in 0..2 {
            c.sides[1 - i].strike_cap = None;
            let landed = c.sides[i]
                .pending
                .total()
                .min(c.sides[i].pending.strike.total())
                + c.sides[i]
                    .pending
                    .unpreventable_strike_hit
                    .0
                    .min(c.sides[i].pending.unpreventable)
                + c.sides[i]
                    .pending
                    .unpreventable_strike_hit
                    .1
                    .min(c.sides[i].pending.unpreventable_aggravated);
            // Riders requiring damage to be successfully inflicted (rules-qa
            // 116.138).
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
                let mut d = s.pending.damage;
                d.normal += s.pending.unpreventable;
                d.aggravated += s.pending.unpreventable_aggravated;
                let mut d = s.landing(&self.state, d);
                // Treat aggravated damage as normal for the action.
                if action_long.contains(&s.minion) {
                    d.normal += std::mem::take(&mut d.aggravated);
                }
                if m.is_ally() {
                    resolve_life_damage(m.blood, d)
                } else {
                    // Persisting minion remains wounded.
                    let wounded = m.in_torpor || s.persisting;
                    let heal = self.state.heal_per_blood(s.minion);
                    resolve_damage_costly(m.blood, d, wounded, s.costly_hit, s.mend_cost, heal)
                }
            })
            .collect();
        // Track damage landing this round and damage from opposing strikes
        // (environmental damage excluded, LSJ 20010812; prevention hits other
        // damage first).
        for i in 0..2 {
            let d = c.sides[i].pending.total() + std::mem::take(&mut c.sides[i].healed);
            debug_assert!(
                c.sides[i].pending.strike.total() <= d,
                "strike damage over pending"
            );
            let unpreventable = std::mem::take(&mut c.sides[i].pending.unpreventable)
                + std::mem::take(&mut c.sides[i].pending.unpreventable_aggravated);
            let from_strikes = d.min(c.sides[i].pending.strike.total()) + unpreventable;
            let d = d + unpreventable;
            c.sides[i].damaged_round |= d > 0;
            self.state.damage_counters(c.sides[i].minion, d);
            // Damage accumulated from this point of the round.
            if let Some(additional) = c.sides[i].agony.filter(|_| d > 0) {
                c.sides[1 - i].no_press_round = true;
                c.sides[1 - i].no_additional_round |= additional;
            }
            c.sides[i].damage_round = c.sides[i].damage_round.saturating_add(d);
            c.sides[i].combat_damage = c.sides[i].combat_damage.saturating_add(d);
            // Track damage taken since effect played; an ally sent to torpor
            // this way burns (LSJ 20060409).
            if let Some((n, since)) = c.sides[i].torpor_at {
                if c.sides[i].combat_damage - since >= n {
                    c.sides[i].sent_to_torpor = true;
                }
            }
            c.sides[i].pending.strike = Damage::default();
            c.sides[i].pending.unpreventable_strike_hit = (0, 0);
            c.sides[i].strike_treated_normal = 0;
            c.sides[1 - i].inflicted_round += from_strikes;
            c.sides[1 - i].inflicted_combat =
                c.sides[1 - i].inflicted_combat.saturating_add(from_strikes);
            // Accumulate weapon damage over the combat, including retainer
            // uses (LSJ 20080210).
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
            // Track hand-strike damage successfully inflicted this round
            // (rules-qa 116.138).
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
            // Single hand strike damage (including melee-counted hand strikes,
            // LSJ 20090902) successfully inflicted (rules-qa 116.138).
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
        // during a single combat."
        let over = c.sides.each_ref().map(|s| {
            let cap = self.state.printed_mod(
                s.minion,
                cards::Stat::BurnedOverCombatDamage,
                crate::state::PrintedCtx::default(),
            );
            cap > 0 && s.combat_damage as i32 > cap
        });
        // Downed Gargoyle burns instead; its damage is applied below.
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
            s.pending = PendingDamage::default();
            s.cleaved_hit = 0;
            // Sent to torpor by strike: vampire wounded, ally burned, imbued
            // incapacitated.
            let sent = std::mem::take(&mut s.sent_to_torpor);
            // Burned directly by strike (burns even an imbued; spec §5.7.5).
            let burned_by_strike = std::mem::take(&mut s.burned_by_strike);
            // Burned instead of going to torpor.
            let instead = std::mem::take(&mut s.burn_instead_of_torpor);
            // Diablerized instead immediately (ANK 20210424).
            let eaten = std::mem::take(&mut s.diablerized_instead_of_torpor);
            s.torpor_offered = false;
            s.landing_offered = false;
            // For rest of combat, a vampire burned goes to torpor instead.
            let instead_torpor = s.torpor_instead_of_burn && !m.is_ally();
            if instead_torpor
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
        // Burn blood on target and mend the strike's damage.
        for (m, n) in basilisk_burns {
            self.state.burn_blood(m, n);
        }
        let diablerized: Vec<(MinionId, MinionId)> = diablerized
            .into_iter()
            .filter_map(|v| c.side_of_minion(v).map(|i| (c.sides[1 - i].minion, v)))
            .collect();
        // Record who burned whom, reading victim's title before it burns.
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
                // Track minions burned by its strikes (rules-qa 109.6).
                aye.push(c.sides[i].minion);
            }
        }
        // Striker burned by its own symmetrical strike.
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
        // Vampire burned by the opposing weapon's strike.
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
        // Burns and torpors land at once, their riders with them
        // (spec §2.1.3): a Methuselah may be ousted here.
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
                            && self.state.in_play_layers().any(|l| {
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
        // Strike-granted diablerie resolves with simultaneous landing damage
        // if both combatants remain (rules-qa 113.155).
        let liquefy = self.combat.as_mut().and_then(|c| c.diablerie.take());
        let st = &self.state;
        let liquefy = liquefy.filter(|(d, _)| st.minions[d.index()].ready());
        // An ally awaiting a rescue offer remains in play for now.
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
        // Weapon follows the vampire its strike sent to torpor, even if torpor
        // is deferred until combat end.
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
        // A diablerie's own oust is handled by `oust_now`'s game over,
        // `after_deferred_oust`, `settle_acting_ousted`, or
        // `resume_hunted_combat`.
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
        // Re-check the strike's condition as it lands (D13).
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

    pub(super) fn finish_normal_pass(&mut self) {
        let burns: Vec<CardId> = match self.combat.as_mut() {
            Some(c) if !c.normal_pass_pending => {
                c.drain_first = None;
                c.retainer_picks.iter().filter_map(|p| p.1).collect()
            }
            _ => return,
        };
        for w in burns {
            if self.state.cards[w.index()].present() {
                self.burn_card_in_play(w);
            }
        }
    }
}

fn is_equipment_first(k: Option<StrikeKind>) -> bool {
    matches!(
        k,
        Some(
            StrikeKind::BurnEquipment { .. }
                | StrikeKind::RangedBurnEquipment
                | StrikeKind::StealEquipment
        )
    )
}

fn pair_evades(c: &super::CombatCtx, strikes: [Option<StrikeKind>; 2]) -> [bool; 2] {
    std::array::from_fn(|i| {
        (c.held_pass && c.pair_evades[i])
            || strikes[i] == Some(StrikeKind::Dodge)
            || strikes[i].is_some() && c.sides[i].also_dodges
    })
}

fn live_strikes(
    st: &crate::state::GameState,
    c: &super::CombatCtx,
    strikes: [Option<StrikeKind>; 2],
) -> [Option<StrikeKind>; 2] {
    std::array::from_fn(|i| {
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
    })
}

fn strike_is_hand_or_melee(
    st: &crate::state::GameState,
    s: &super::Side,
    strike: Option<StrikeKind>,
) -> bool {
    let hand = matches!(strike, Some(StrikeKind::Hand { .. })) && !s.as_ranged;
    let close_damage = matches!(strike, Some(StrikeKind::Damage { ranged: false, .. }));
    hand || matches!(strike, Some(StrikeKind::Melee { .. }))
        || close_damage && s.strike_source.is_some_and(|w| st.melee_weapon(w))
}

fn first_strike_sides(
    st: &crate::state::GameState,
    c: &super::CombatCtx,
    strikes: [Option<StrikeKind>; 2],
) -> [bool; 2] {
    std::array::from_fn(|i| {
        let ctx = crate::state::PrintedCtx {
            opponent: Some(c.sides[1 - i].minion),
            ..Default::default()
        };
        let gun = c.sides[i]
            .strike_source
            .is_some_and(|w| cards::is_gun(st.cards[w.index()].card));
        let printed_first = st.printed_mod(c.sides[i].minion, cards::Stat::FirstStrike, ctx) > 0
            || st.bearer_always(c.sides[i].minion, cards::Stat::FirstStrike) > 0
            || c.sides[i].first_strike_round
            || c.sides[i].hand_melee_first_round
                && strike_is_hand_or_melee(st, &c.sides[i], strikes[i])
            || c.pair == 0 && c.sides[i].initial_first_strike
            || gun && st.printed_mod(c.sides[i].minion, cards::Stat::GunFirstStrike, ctx) > 0;
        printed_first || (c.sides[i].first_strike && !is_equipment_first(strikes[i]))
    })
}

fn has_normal_resolution_effects(st: &crate::state::GameState, c: &super::CombatCtx) -> bool {
    if !c.live_drains(st).is_empty() {
        return true;
    }
    let close = c.range == Range::Close;
    (0..2).any(|i| {
        let s = &c.sides[i];
        let (m, o) = (s.minion, c.sides[1 - i].minion);
        s.second_strike.is_some()
            || s.environmental > 0
            || close && s.environmental_close > 0
            || s.environmental_round
                .is_some_and(|(k, r)| k > 0 && r == c.round)
            || s.environmental_while
                .iter()
                .any(|&(card, k)| k > 0 && st.cards[card.index()].present())
            || s.resolution_damage
                .is_some_and(|(k, r)| k > 0 && r == c.round)
            || close && s.resolution_damage_close > 0
            || s.discards_each_round > 0
            || st.retainer_damage(m) > 0
            || close
                && st.hosted(m).any(|l| {
                    st.retainer_damage_close(l, m, o) > 0
                        || matches!(
                            l.modifier,
                            cards::Modifier::RetainerBurnsWeaponOrDamagesClose(k) if k > 0
                        )
                })
            || !retainer_uses_now(st, c, i).is_empty()
    })
}
