//! Combat card effects (`Engine::apply_combat_effect`).

use super::side::{drain_span, revert_side, StrikeSnap};
use super::{add_this_round, destruction_pending, played_tags, Bank, Held, Range, Step};
use crate::cards::{self, Effect, PlayCtx, StrikeKind};
use crate::game::Engine;
use crate::ids::MinionId;
use crate::library::LIBRARY;
use crate::notes::Source;
use crate::state::{Expiry, TimedStat};

impl Engine {
    /// Effects of a combat card resolved during the combat.
    pub(crate) fn apply_combat_effect(&mut self, effect: Effect, play: &PlayCtx) {
        self.apply_combat_effect_from(effect, play, played_tags(play));
    }

    /// `apply_combat_effect`, its source requiring `tags`: an ability's,
    /// the Disciplines its card in play was played with.
    pub(crate) fn apply_combat_effect_from(
        &mut self,
        effect: Effect,
        play: &PlayCtx,
        tags: &'static [&'static str],
    ) {
        // Strike at the True Flesh: a prevention neither an equipment's nor
        // a strike's leaves the hardened damage.
        let equipment = play.card != u16::MAX
            && LIBRARY[play.card as usize]
                .types
                .contains(&crate::library::CardType::Equipment);
        let shelved = match self.combat.as_mut() {
            Some(c) if effect.prevents() && !equipment => c.shelve_hardened(),
            _ => [0; 2],
        };
        // Poker: a prevention by a source requiring the watched Discipline
        // (rules-qa 38.4: the mode played).
        if let Some(c) = self.combat.as_mut().filter(|_| effect.prevents()) {
            for s in &mut c.sides {
                s.preventing_with = s
                    .all_prevented_watch
                    .and_then(|(_, d)| tags.iter().any(|t| t.eq_ignore_ascii_case(d)).then_some(d));
            }
        }
        self.apply_combat_effect_now(effect, play, tags);
        if let Some(c) = self.combat.as_mut() {
            c.unshelve_hardened(shelved);
            for s in &mut c.sides {
                s.preventing_with = None;
            }
        }
        self.offer_maneuver_cancel();
    }

    /// A maneuver the opposing side may cancel (Rigor Mortis [THN]): its
    /// player asked, the maneuvering minion offered.
    pub(super) fn offer_maneuver_cancel(&mut self) {
        let Some(c) = self.combat.as_mut() else {
            return;
        };
        if !std::mem::take(&mut c.maneuver_cancel_due) {
            return;
        }
        let Some((i, ..)) = c.maneuver_undo else {
            return;
        };
        let (by, of, m) = (c.sides[1 - i].seat, c.sides[i].seat, c.sides[i].minion);
        self.interrupts.push(crate::draws::Interrupt::MinionOf {
            seat: by,
            of,
            purpose: crate::draws::MinionPurpose::CancelManeuver(m),
        });
    }

    fn apply_combat_effect_now(
        &mut self,
        effect: Effect,
        play: &PlayCtx,
        tags: &'static [&'static str],
    ) {
        // From a minion out of the combat (Alejandro Aguirre).
        if let Effect::DamageEachCombatantBeforeRange(n) = effect {
            let st = &self.state;
            let c = self.combat.as_mut().expect("combat context");
            for s in &mut c.sides {
                s.pre_range_unpreventable += n;
                // True Faith on Alejandro: his damage aggravated (ANK
                // 20210620).
                s.pre_range_aggravated |= play
                    .actor
                    .is_some_and(|a| st.inflicts_aggravated_on(a, s.minion, true));
            }
            return;
        }
        // Brother's Blood: by a minion out of the combat, on its player's
        // combatant; landed, not prevented (the donor's blood mending it).
        if let Effect::MendOwnCombatant { aggravated } = effect {
            let st = &self.state;
            let c = self.combat.as_mut().expect("combat context");
            let i = c.sides.iter().position(|s| s.seat == play.seat);
            if aggravated && !i.is_some_and(|i| destruction_pending(st, c, i)) {
                return;
            }
            if let Some(s) = c.sides.iter_mut().find(|s| s.seat == play.seat) {
                let p = &mut s.pending;
                if aggravated && p.aggravated > 0 {
                    p.aggravated -= 1;
                    p.gun_aggravated = p.gun_aggravated.min(p.aggravated);
                    s.healed += 1;
                } else if !aggravated && p.normal > 0 {
                    p.normal -= 1;
                    p.gun = p.gun.min(p.normal);
                    s.healed += 1;
                }
            }
            return;
        }
        // Masque of Judas [AUS][OBF], Lessons in the Steel [AUS][FOR]: the
        // opposing minion's controller's hand.
        if let Effect::OpposingControllerDiscardsAtRandomHeld(_)
        | Effect::OpposingControllerDiscardsChosen = effect
        {
            let c = self.combat.as_ref().expect("combat context");
            let actor = play.actor.expect("combat card actor");
            let i = c.side_of_minion(actor).expect("a combatant");
            let theirs = self.state.minions[c.sides[1 - i].minion.index()].owner;
            if let Effect::OpposingControllerDiscardsAtRandomHeld(n) = effect {
                let k = (n as usize).min(self.state.seats[theirs.index()].hand.len());
                self.discard_at_random(theirs, k);
                self.replace_or_hold(theirs, k, true);
            } else {
                self.interrupts
                    .push(crate::draws::Interrupt::DiscardFromHandOf {
                        seat: play.seat,
                        of: Some(theirs),
                        up_to: None,
                    });
            }
            return;
        }
        if let Effect::DamageOpposingOwnCombatantNow(n) = effect {
            let c = self.combat.as_ref().expect("combat context");
            let foes: Vec<MinionId> = (0..2)
                .filter(|&i| c.sides[i].seat == play.seat)
                .map(|i| c.sides[1 - i].minion)
                .collect();
            for m in foes {
                self.damage_out_of_combat(m, n, false);
            }
            return;
        }
        if let Effect::AggravatedAsNormal { lock: Some(h), .. } = effect {
            let actor = play.actor.expect("combat card actor");
            if self.state.holds_unlocked(actor, h) > 0 {
                self.lock_held(actor, h, 1, None);
                if let Some(a) = self.action.as_mut() {
                    a.aggravated_as_normal.push(actor);
                }
            }
        }
        // Armor of Vitality [FOR]: the opposing melee weapon whose strike
        // damage is pending on the actor, burned before the damage resolves.
        if effect == Effect::BurnOpposingMeleeWeaponIfItHit {
            let c = self.combat.as_ref().expect("combat context");
            let actor = play.actor.expect("combat card actor");
            let st = &self.state;
            let weapon = c.side_of_minion(actor).and_then(|i| {
                let o = &c.sides[1 - i];
                o.resolved_with.filter(|&w| {
                    let wc = &st.cards[w.index()];
                    o.melee_struck
                        && c.sides[i].strike_damage.total() > 0
                        && wc.present()
                        && wc.host == Some(o.minion)
                        && cards::melee_strike(wc.card).is_some()
                })
            });
            if let Some(w) = weapon {
                self.burn_card_in_play(w);
            }
            return;
        }
        // Horrid Reality: the first weapon from the top (TOM 19951212-1), the
        // library shuffled; its requirements unmet, burned (RTR 20010711);
        // free, contesting nothing.
        if let Effect::EquipFirstWeaponFound { shuffle_back } = effect {
            let actor = play.actor.expect("combat card actor");
            let seat = play.seat;
            let lib = &mut self.state.seats[seat.index()].library;
            let found = lib.iter().rposition(|&c| cards::is_weapon(c));
            let found = found.map(|k| lib.take(k));
            lib.shuffle(&mut self.rng);
            let Some((card, copy)) = found else {
                return;
            };
            if !self.equip_requirements_met_by(actor, card, true) {
                self.state.seats[seat.index()].to_ash(card, copy);
                return;
            }
            let p = PlayCtx {
                copy: crate::copies::Untracked(copy),
                ..PlayCtx::new(seat, card, 0, Some(actor), cards::Target::Minion(actor), 0)
            };
            self.uncontested_entry = true;
            let id = self.put_equipment(seat, actor, p);
            self.uncontested_entry = false;
            if let (Some(id), Some(c)) = (id, self.combat.as_mut()) {
                c.end_fate.push((id, shuffle_back));
            }
            return;
        }
        // Illusions of the Kindred: "Combat ends" (Outside the Hourglass's
        // pre-range damage still landing, ANK 20180104).
        if let Effect::IllusionaryCombat { full } = effect {
            let c = self.combat.as_mut().expect("combat context");
            let actor = play.actor.expect("combat card actor");
            let i = c.side_of_minion(actor).expect("a combatant");
            c.illusion = Some((play.seat, i, full));
            self.end_combat_now();
            return;
        }
        if let Effect::LockHeldToUnlock(h) = effect {
            let actor = play.actor.expect("combat card actor");
            if self.state.holds_unlocked(actor, h) > 0 {
                self.lock_held(actor, h, 1, None);
                self.effect_unlock(actor);
            }
            return;
        }
        let c = self.combat.as_mut().expect("combat context");
        let actor = play.actor.expect("combat card actor");
        // Effects of a minion out of the combat, on the target in it
        // (Martyr's Resilience).
        match effect {
            Effect::TargetStrikeDamagePlus(n) => {
                if let cards::Target::Minion(m) = play.target {
                    if let Some(t) = c.side_of_minion(m) {
                        c.sides[t].raise_strike(n);
                    }
                }
                return;
            }
            Effect::TargetCombatManeuver => {
                if let cards::Target::Minion(m) = play.target {
                    if let Some(t) = c.side_of_minion(m) {
                        c.sides[t].bank(Bank::CombatManeuvers, &[]);
                    }
                }
                return;
            }
            Effect::PreventNonAggravatedOnTarget(n) => {
                let back = match c.step {
                    Step::Prevent(k) => Some(k),
                    _ => None,
                };
                if let cards::Target::Minion(m) = play.target {
                    if let Some(t) = c.side_of_minion(m) {
                        let before = c.sides[t].pending;
                        c.sides[t].pending.prevent(n, false);
                        c.settle_source(t, before, false, play.seat, back);
                    }
                }
                return;
            }
            Effect::PreventOnTarget(_) | Effect::PreventOnTargetXPlus(_) => {
                let n = match effect {
                    Effect::PreventOnTarget(n) => n,
                    Effect::PreventOnTargetXPlus(k) => play.x + k,
                    _ => unreachable!(),
                };
                let back = match c.step {
                    Step::Prevent(k) => Some(k),
                    _ => None,
                };
                match play.target {
                    cards::Target::Minion(m) => {
                        if let Some(t) = c.side_of_minion(m) {
                            c.prevent_by(t, n, play.seat, back);
                        }
                    }
                    cards::Target::Card(r) => {
                        let mut left = n;
                        for e in c.retainer_pending.iter_mut().filter(|e| e.0 == r) {
                            let p = left.min(e.1);
                            e.1 -= p;
                            left -= p;
                        }
                    }
                    _ => {}
                }
                return;
            }
            // In the combat or not (an actor out of it).
            Effect::ActorBurnsBloodX => {
                self.state.burn_blood(actor, play.x);
                return;
            }
            // Save Face: by a vampire out of the combat, at a combatant.
            Effect::TargetMandatoryContinuePress => {
                let t = play.target.minion();
                if let Some(j) = c.side_of_minion(t) {
                    c.sides[j].mandatory_press += 1;
                }
                return;
            }
            Effect::TargetGainsAfterCombat(n) => {
                let by = play.source();
                c.after_combat_gain
                    .push((play.target.minion(), n, false, by));
                return;
            }
            // Each replaced at once (rules-digest §3.22, rules-qa 124.226).
            Effect::ActorDiscardsXAtRandom => {
                let k = (play.x as usize).min(self.state.seats[play.seat.index()].hand.len());
                self.discard_at_random(play.seat, k);
                self.replace(play.seat, k, None);
                return;
            }
            Effect::ActorBurnsBlood(n) => {
                self.state.burn_blood(actor, n);
                return;
            }
            _ => {}
        }
        // An actor out of the combat plays for its Methuselah's combatant
        // (`Actor::OwnOutOfCombat`).
        let i = c
            .side_of_minion(actor)
            .or_else(|| c.side_of(play.seat))
            .expect("actor in combat");
        match effect {
            Effect::JoinAsSecond => c.sides[i].second = Some(actor),
            // A strike card's; `resolve_ability` names a card in play as
            // the source afterward.
            Effect::Strike(k) => {
                let initial = c.pair == 0;
                // A strike card paid its toll in its cost; a weapon's or a
                // vampire's strike pays as the pair is chosen.
                let card = cards::lookup(play.card).is_some_and(|d| {
                    d.modes.get(play.mode as usize).is_some_and(|m| {
                        m.effects.contains(&Effect::Strike(k))
                            || m.effects.contains(&Effect::CommittedStrike(k))
                    })
                });
                let second = c.sides[1 - i].second;
                let s = &mut c.sides[i];
                s.set_strike(Some(k));
                s.strike_play = Some((play.card, play.mode));
                s.strike_copy = play.copy;
                s.toll_due = !card;
                s.burn_ally_later = false;
                s.torpor_at_unlock = None;
                // A card target: the retainer a ranged strike is aimed at,
                // or the equipment a burn-equipment strike names.
                match (k, play.target) {
                    (
                        StrikeKind::BurnEquipment { .. }
                        | StrikeKind::RangedBurnEquipment
                        | StrikeKind::StealEquipment
                        | StrikeKind::ChosenWeaponDamage { .. }
                        | StrikeKind::ChosenWeaponPoolCost,
                        cards::Target::Card(w),
                    ) => {
                        s.strike_at = None;
                        s.strike_weapon = Some(w);
                    }
                    (_, cards::Target::Card(r)) => s.strike_at = Some(r),
                    // Winged Second, aimed at "as a retainer could be".
                    (_, cards::Target::Minion(m)) if second == Some(m) => {
                        s.strike_at = None;
                        s.strike_at_second = true;
                    }
                    _ => s.strike_at = None,
                }
                s.chosen = true;
                if initial {
                    s.committed = None;
                    s.committed_ability = None;
                } else {
                    s.additional_with = None;
                    s.additional_like = None;
                }
            }
            Effect::FortitudeProofStrike => c.sides[i].fortitude_proof = true,
            Effect::EquipmentProofStrike => c.sides[i].equipment_proof = true,
            Effect::StrikePlusX => c.sides[i].raise_strike(play.x),
            // At the maneuver, a maneuver committing the strike (Slam
            // [POT], Aid from Bats); at strike declaration, the strike.
            Effect::CommittedStrike(k) if c.step == Step::DetermineRange => {
                c.maneuver(i);
                c.sides[i].committed_card = Some(k);
            }
            Effect::CommittedStrike(k) => {
                self.apply_combat_effect_now(Effect::Strike(k), play, tags)
            }
            Effect::AdditionalStrikeOnly { kind, limited } => {
                c.sides[i].additional += 1;
                c.sides[i].additional_only = Some(kind);
                c.sides[i].limited_used |= limited;
            }
            // No strike got, no limit used (owner, 2026-09-26: rules-qa
            // 29.8).
            Effect::AdditionalStrikesX { limited } => {
                c.sides[i].additional += play.x;
                c.sides[i].limited_used |= limited && play.x > 0;
            }
            // At the maneuver, a maneuver committing the weapon's strike
            // (Lam Into [for]); at strike declaration, the strike.
            Effect::CommittedWeaponStrikePlus(n) if c.step == Step::DetermineRange => {
                let w = play.target.card();
                let k = cards::weapon_damage_strike(self.state.cards[w.index()].card)
                    .expect("a weapon's strike")
                    .1;
                c.maneuver(i);
                c.sides[i].committed_card = Some(k);
                c.sides[i].committed_weapon = Some((w, n));
            }
            // The weapon's own strike and its riders, +n damage, from that
            // card (gone by resolution, no effect: spec §4.10.4).
            Effect::WeaponStrikePlus(n) | Effect::CommittedWeaponStrikePlus(n) => {
                self.weapon_strike_plus(actor, play.target.card(), n, true);
            }
            // Orgy of Blood: the burned ally's recruit cost, to each
            // vampire of the player's in play (in torpor too).
            Effect::OrgyOfBlood => {
                let o = c.sides[1 - i].minion;
                let x = if self.state.minions[o.index()].kind.ally_card().is_some() {
                    self.state.ally_cost(o)
                } else {
                    0
                };
                let mine: Vec<MinionId> = self
                    .state
                    .minions_of(play.seat)
                    .filter(|&m| self.state.minions[m.index()].is_vampire())
                    .collect();
                for m in mine {
                    self.state.gain_blood(m, x);
                }
            }
            // Drawing Out the Beast: a frenzy card on the opposing vampire,
            // unless immune (Tranquility Shield).
            Effect::DrawOutBeast { damage } => {
                let o = &mut c.sides[1 - i];
                if !o.frenzy_immune {
                    o.frenzy_strength += 1;
                    o.no_long_maneuver = true;
                    o.no_end_press = true;
                    o.bar_equipment(&mut self.state, true);
                    o.press_damage += u8::from(damage);
                }
            }
            // A frenzy card on the opposing minion, unless immune (Tranquility
            // Shield).
            Effect::OpposingRestraint { equipment } => {
                let o = &mut c.sides[1 - i];
                if !o.frenzy_immune {
                    o.no_close_maneuver = true;
                    o.no_continue_press = true;
                    if equipment {
                        o.bar_equipment(&mut self.state, true);
                    }
                }
            }
            Effect::OpposingCombatCardsCost(n) => {
                let vampire = !self.state.minions[c.sides[1 - i].minion.index()].is_ally();
                let o = &mut c.sides[1 - i];
                if vampire && !o.frenzy_immune {
                    o.combat_card_surcharge += n;
                }
            }
            Effect::FrenzyShield => {
                let s = &mut c.sides[i];
                s.frenzy_immune = true;
                // Dam the Heart's River's frenzy lifted.
                s.strike_card_toll = s.strike_card_toll.saturating_sub(s.strike_toll);
                s.strike_toll = 0;
                s.more_damage_taken = 0;
                s.no_close_maneuver = false;
                s.no_continue_press = false;
                s.frenzy_no_equipment = false;
                if !s.no_equipment {
                    let m = s.minion;
                    self.state.equipment_barred.retain(|&b| b != m);
                }
                let s = &mut c.sides[i];
                s.combat_card_surcharge = 0;
                s.no_long_maneuver = false;
                s.no_end_press = false;
                s.frenzy_strength = 0;
                s.press_damage = 0;
                s.free_strikes_each_round = 0;
                s.press_blood = 0;
            }
            Effect::FleshOfMarble { aggravated } => {
                let s = &mut c.sides[i];
                s.marble = Some(aggravated || s.marble == Some(true));
            }
            Effect::WeatherDamage { escalate } => c.weather.push((c.round, escalate)),
            Effect::PreRangeDamage(n) => c.sides[1 - i].pre_range += n,
            Effect::ShieldFromOpposingStrike(n) => c.sides[i].strike_shield += n,
            Effect::OpposingCelerityMayBurnToPrevent(n) => {
                c.sides[1 - i].celerity_burn_prevent = Some((
                    n,
                    Source::Played {
                        card: play.card,
                        copy: *play.copy,
                    },
                ))
            }
            // Pulled Fangs: not strike damage, offered to prevention before
            // it lands, the end of the round then resumed (rules-qa 74.1);
            // on a vampire sent to torpor this round too (74.13); one
            // burned is no target (`Requirement::OpponentPresent`).
            Effect::DamageOpponentNow(n) => {
                let (from, to) = (c.sides[i].minion, c.sides[1 - i].minion);
                let n = n.saturating_sub(self.state.damage_reduction(to, from));
                if n > 0 {
                    let o = &mut c.sides[1 - i];
                    o.pending.normal += n;
                    o.preventing = true;
                    c.others_prevented = false;
                    c.end_of_round_damage = true;
                    c.step = Step::Prevent(1 - i);
                }
            }
            // At once, where it lands: the flow may move on (an oust).
            Effect::OpponentToTorporOrBurned => {
                let o = &mut c.sides[1 - i];
                if self.state.minions[o.minion.index()].ready() {
                    o.sent_to_torpor = true;
                    if self.apply_damage() {
                        self.ousted_during_play = true;
                    }
                }
            }
            Effect::UndodgeableStrike => c.sides[i].undodgeable_strike = true,
            Effect::RetainerDamageWithStrike { n, aggravated, own } => {
                c.sides[i].retainer_strike_damage = n;
                c.sides[i].retainer_strike_aggravated = aggravated;
                c.sides[i].retainer_strike_own = own;
            }
            Effect::UndodgeableThisRound => c.sides[i].undodgeable_round = true,
            Effect::AggravatedStrike => c.sides[i].aggravated_strike = true,
            Effect::BurnElectronicOnCombatants => c.sides[i].burns_electronic = true,
            Effect::Expiate => c.sides[i].expiate += 1,
            Effect::NeverAggravatedStrike => c.sides[i].never_aggravated = true,
            Effect::UnpreventableIfBlackHand => c.sides[i].unpreventable_if_black_hand = true,
            Effect::FirstStrike => c.sides[i].first_strike = true,
            Effect::FirstStrikeThisRound => c.sides[i].first_strike_round = true,
            Effect::LoadGun(ammo) => {
                if let Some(w) = c.sides[i].strike_source {
                    c.ammo.push((w, ammo));
                }
            }
            Effect::BurnOpponentInsteadOfTorpor => c.sides[1 - i].burn_instead_of_torpor = true,
            Effect::DiablerizeOpponentInsteadOfTorpor => {
                c.sides[1 - i].diablerized_instead_of_torpor = true;
            }
            Effect::TakeOpponentInsteadOfGoingDown { ally_life } => {
                c.sides[1 - i].taken_instead = Some((c.sides[i].seat, ally_life));
            }
            Effect::TorporAfterCombat { quiet_rounds } => {
                c.sides[i].persisting = true;
                if let Some(k) = quiet_rounds {
                    c.quiet_rounds = 0;
                    c.quiet_limit = Some(k);
                }
                self.state.minions[c.sides[i].minion.index()].torpor_after_combat = true;
            }
            // At once: the flow may move on (an oust).
            Effect::OpposingControllerBurnsPool(n) => {
                let seat = self.state.minions[c.sides[1 - i].minion.index()].owner;
                let mut loss = vec![0; self.state.seats.len()];
                loss[seat.index()] = n as i32;
                self.burn_pool_batch(&loss);
                if self.combat_ousts() {
                    self.ousted_during_play = true;
                }
            }
            Effect::PutOnOpponentOnHit { counters, only_one } => {
                c.sides[i].held = Some(Held::from_play(play, actor, counters));
                c.sides[i].held_only_one = only_one;
            }
            Effect::PutOnSelfAsStrikeResolves => {
                c.sides[i].held_self = Some(Held::from_play(play, actor, 0));
            }
            Effect::BurnOpposingAllyOnHit => c.sides[i].burns_ally_on_hit = true,
            Effect::StunOpponentOnHit => c.sides[i].stuns_on_hit = true,
            Effect::PutOnActorAfterCombat => c.after_combat.push(Held::from_play(play, actor, 0)),
            Effect::ActorToTorporAfterCombat => c.torpor_after_combat.push(actor),
            Effect::AimExtraDamage { n, no_press } => {
                c.sides[i].aim = n;
                c.sides[i].aim_no_press = no_press;
            }
            // The retainer named as the aim was played (Target Retainer).
            // The opposing Winged Second, as a retainer could be.
            Effect::AimAtTargetRetainer => match play.target {
                cards::Target::Card(r) => c.sides[i].strike_at = Some(r),
                cards::Target::Minion(m) if c.sides[1 - i].second == Some(m) => {
                    c.sides[i].strike_at_second = true;
                }
                _ => {}
            },
            Effect::RoundPressByDamage(p) => c.sides[i].damage_presses.push(p),
            Effect::CommitInitialStrike(k) => c.sides[i].committed_card = Some(k),
            Effect::OpposingInitialFirstStrike => c.sides[1 - i].initial_first_strike = true,
            Effect::InitialFirstStrikeThisRound => c.sides[i].initial_first_strike = true,
            Effect::OpposingStrengthMinusThisRound(n) => c.sides[1 - i].strength_minus_round += n,
            Effect::UnlockOpponentWithCombatEnds => c.sides[i].unlock_opponent_rider = true,
            // Skin Trap [VIC]: "allies cannot burn blood".
            Effect::OpposingBurnsOrNoStrikeThisRound(n) => {
                let o = c.sides[1 - i].minion;
                let v = &self.state.minions[o.index()];
                if v.is_vampire() && v.blood >= n {
                    self.interrupts
                        .push(crate::draws::Interrupt::BloodOrNoStrike {
                            seat: c.sides[1 - i].seat,
                            minion: o,
                            n,
                        });
                } else {
                    c.sides[1 - i].no_strike_round = Some(c.round);
                }
            }
            // A second copy keeps the first's count, which reaches n first.
            Effect::TorporAtCombatDamage(n) => {
                let s = &mut c.sides[i];
                s.torpor_at.get_or_insert((n, s.combat_damage));
            }
            Effect::HandSizeIfNewRound(n) => c.sides[i].hand_size_next_round += n,
            Effect::StrikeAlsoDodges => c.sides[i].also_dodges = true,
            Effect::NoAdditionalStrikesThisRound { opposing } => {
                c.sides[if opposing { 1 - i } else { i }].no_additional_round = true;
            }
            Effect::StrengthThisRound(n) => c.sides[i].strength_round += n,
            Effect::InitialStrikeStrengthThisRound(n) => c.sides[i].initial_strength_round += n,
            Effect::MayCancelOpposingManeuverEachRound => c.sides[i].cancels_maneuvers += 1,
            Effect::CombatEndsAfterStrike { unless_dodged } => {
                c.sides[i].ends_combat_after = true;
                c.sides[i].ends_unless_dodged = unless_dodged;
            }
            Effect::StrikeDamageZero => c.sides[i].strike_zero = true,
            Effect::StealTargetCardOnHit => {
                // The card is the one taken, not a retainer aimed at.
                c.sides[i].strike_at = None;
                c.sides[i].steal_card_on_hit = Some(play.target.card());
            }
            // Evil Eye [mal]: the canceled strike card's minion strikes not
            // this exchange.
            Effect::OpposingGetsNoStrike => {
                let o = &mut c.sides[1 - i];
                o.set_strike(None);
                o.chosen = true;
            }
            // No strike got, no limit used (rules-qa 29.8).
            Effect::AdditionalHandStrikesEachRoundX => {
                let s = &mut c.sides[i];
                s.additional += play.x;
                s.hand_only_strikes += play.x;
                s.hand_strikes_each_round += play.x;
                s.limited_used |= play.x > 0;
            }
            Effect::ResolutionDamageEachRoundIfClose(n) => c.sides[i].resolution_damage_close += n,
            Effect::OpponentEntersCombatWithTarget => {
                c.sides[i].redirect_rider = Some(play.target.minion());
                // Played by both: the acting Methuselah picks which
                // resolves first, the other lost (PIB 20120225, LSJ
                // 20011215).
                if c.sides[1 - i].redirect_rider.is_some() {
                    self.interrupts
                        .push(crate::draws::Interrupt::RedirectFirst {
                            seat: c.sides[0].seat,
                            strikers: [c.sides[0].minion, c.sides[1].minion],
                        });
                }
            }
            Effect::PoolIfStrikerBurned(n) => {
                let by = play.source();
                c.sides[i].pool_if_burned = Some((n, by));
            }
            Effect::StrengthThisRoundVotes => {
                c.sides[i].strength_round += self.state.votes_held(actor);
            }
            Effect::PreventThisRound(n) => {
                let s = &mut c.sides[i];
                s.round_prevents += n;
                if !tags.is_empty() {
                    s.round_prevents_from.extend((0..n).map(|_| tags));
                }
            }
            Effect::FreeFight => {
                let mut members = vec![actor];
                members.extend(play.picks.iter().flatten().copied());
                for &m in &members {
                    self.state.minions[m.index()].locked = true;
                }
                // [SAN]: "each of these Blood Brothers gets an optional
                // press", the actor's banked by the mode.
                let presses = cards::lookup(play.card).is_some_and(|d| {
                    d.modes[play.mode as usize]
                        .effects
                        .contains(&Effect::PressThisRound)
                });
                if presses {
                    let round = c.round;
                    c.free_fight_presses
                        .extend(members.iter().skip(1).map(|&m| (m, round)));
                }
                c.free_fight.push((play.seat, members, 0));
            }
            Effect::PreventStrikeEachRound(n) => {
                c.sides[i].strike_prevent_each_round += n;
                c.sides[i].round_strike_prevents += n;
            }
            Effect::PreventableOnlyByStrike(only) => c.sides[i].preventable_only_by = Some(only),
            // Fractura's hand-only slot, this round only.
            Effect::AdditionalHandStrikes { n, limited } => {
                let s = &mut c.sides[i];
                s.additional += n;
                s.hand_only_strikes += n;
                s.limited_used |= limited;
            }
            // Ashes to Ashes [for]: a diablerie it averts is unsuccessful,
            // another Amaranth may follow (LSJ 19970224, LSJ 20011214-4).
            Effect::TorporInsteadOfBurn => {
                let m = c.sides[i].minion;
                let s = &mut c.sides[i];
                s.torpor_instead_of_burn = true;
                s.burn_instead_of_torpor = false;
                let mut foiled = std::mem::take(&mut s.diablerized_instead_of_torpor);
                if c.diablerie.is_some_and(|(_, v)| v == m) {
                    c.diablerie = None;
                    foiled = true;
                }
                if foiled {
                    c.sides[1 - i].torpor_offered = false;
                }
            }
            Effect::ActorToTorpor => {
                if self.state.minions[actor.index()].ready() {
                    c.sides[i].sent_to_torpor = true;
                }
            }
            Effect::HandHitsSendDownThisRound { burn_blood } => {
                let s = &mut c.sides[i];
                let n = s
                    .hand_hit_down
                    .filter(|&(r, _)| r == c.round)
                    .map_or(0, |(_, n)| n);
                s.hand_hit_down = Some((c.round, n.max(burn_blood)));
            }
            Effect::PressStepDamageEachRound(n) => c.sides[i].press_env += n,
            Effect::OpposingWeaponStrikeHarmless => c.sides[1 - i].strike_harmless = true,
            // Burned, not discarded; replaced after combat (the card's
            // "do not replace these cards until after combat").
            Effect::BurnChosenFromHandX => {
                if play.x > 0 {
                    self.interrupts
                        .push(crate::draws::Interrupt::DiscardChosen {
                            seat: play.seat,
                            left: play.x,
                            done: 0,
                            of: None,
                            optional: false,
                            hold: true,
                        });
                }
            }
            Effect::StrengthThisCombatPerX(n) => {
                c.sides[i].strength_mods += n.saturating_mul(play.x)
            }
            Effect::PreventEachRound(n) => {
                let s = &mut c.sides[i];
                s.prevent_each_round += n;
                s.round_prevents += n;
                if !tags.is_empty() {
                    s.round_prevents_from.extend((0..n).map(|_| tags));
                    s.each_round_from.extend((0..n).map(|_| tags));
                }
            }
            Effect::PressThisRound => c.sides[i].bank(Bank::Presses, tags),
            Effect::PreventOpposingStrikesThisRound | Effect::PreventStrikeDamage => {
                let s = &mut c.sides[i];
                s.prevent_strike(u8::MAX, true);
                // Rolling with the Punches: the rest of the round's strikes
                // too; Touch of Valeren: that strike only.
                s.strikes_prevented |= effect == Effect::PreventOpposingStrikesThisRound;
            }
            Effect::PreventStrike { n, aggravated } => c.sides[i].prevent_strike(n, aggravated),
            Effect::GuardNextHandOrMeleeStrike(n) => {
                c.sides[i].guard = c.sides[i].guard.saturating_add(n);
            }
            Effect::NullifyOpposingWeapons => c.sides[i].nullifies_weapons = true,
            Effect::OpposingNoDodgeThisRound => c.sides[1 - i].no_dodge_round = Some(c.round),
            Effect::MayBurnToPreventInitialStrikes(n) => {
                c.sides[i].burn_to_prevent = Some((
                    c.round,
                    n,
                    Source::Played {
                        card: play.card,
                        copy: *play.copy,
                    },
                ))
            }
            Effect::OpposingNoCombatEndsThisRound => {
                c.sides[1 - i].no_combat_ends_round = Some(c.round)
            }
            Effect::EnvironmentalDamage { n, close: false } => c.sides[i].environmental += n,
            Effect::EnvironmentalDamage { n, close: true } => c.sides[i].environmental_close += n,
            Effect::EnvironmentalDamageWhileTarget(n) => {
                if let crate::cards::Target::Card(card) = play.target {
                    c.sides[i].environmental_while.push((card, n));
                }
            }
            Effect::RoundStrike(k) => c.sides[i].round_strike = Some(k),
            Effect::StrikeOnceEachRound(k) => {
                let s = &mut c.sides[i];
                s.combat_strike = Some(k);
                s.round_strike = Some(k);
                s.round_strike_once = true;
            }
            Effect::PreventNonAggravatedEachRound(n) => {
                let s = &mut c.sides[i];
                s.normal_prevent_each_round += n;
                s.round_normal_prevents += n;
            }
            Effect::SetRange(r) => {
                if !c.range_set {
                    c.range = r;
                    c.range_set = true;
                }
            }
            // Immunity: the damage is gone, not prevented.
            Effect::ImmuneStrikeNonAggravated => {
                let s = &mut c.sides[i];
                let n = s.strike_damage.normal.min(s.pending.normal);
                s.pending.normal -= n;
                s.pending.gun = s.pending.gun.min(s.pending.normal);
                s.strike_damage.normal = 0;
                s.strike_damage.gun = 0;
            }
            Effect::ImmuneEffectNonAggravated => {
                let s = &mut c.sides[i];
                s.pending.normal = s.strike_damage.normal.min(s.pending.normal);
                s.pending.gun = s.pending.gun.min(s.pending.normal);
            }
            Effect::Maneuver => {
                if c.step == Step::DetermineRange {
                    c.maneuver(i);
                }
            }
            Effect::Press => {
                if c.step == Step::Press {
                    c.press(i);
                }
            }
            Effect::OptionalPress => {
                // "Press, or prevent with 1 optional press": in the press
                // step the card is the press itself.
                if c.step != Step::Press {
                    c.sides[i].bank(Bank::Presses, tags);
                }
            }
            Effect::NextRoundManeuver => c.sides[i].next_round_maneuvers += 1,
            Effect::OptionalManeuver => c.sides[i].bank(Bank::Maneuvers, tags),
            Effect::OptionalCloseManeuver => c.sides[i].bank(Bank::CloseManeuvers, tags),
            Effect::CloseManeuverForBlood(n) => c.sides[i].close_maneuver_blood = n,
            Effect::ManeuverForBlood(n) => c.sides[i].maneuver_blood = n,
            Effect::HandStrikeDamageThisCombat(n) => c.sides[i].hand_damage_bonus += n,
            Effect::AggravatedAsNormal { .. } => c.sides[i].aggravated_as_normal = true,
            Effect::AggravatedPointsAsNormal(n) => c.sides[i].aggravated_as_normal_points += n,
            Effect::NoFrenzyCancelNorEndPress => {
                c.sides[i].no_frenzy_cancel = true;
                c.sides[i].no_end_press = true;
            }
            Effect::HandStrikeBonusPerHeld(h) => {
                c.sides[i].hand_damage_round += self.state.holds_count(actor, h);
            }
            Effect::ExtraDrawPerReplacementThisCombat => {
                let seat = c.sides[i].seat;
                self.state.seats[seat.index()]
                    .timed
                    .add(TimedStat::ExtraDraws, Expiry::Combat, 1);
            }
            Effect::AdditionalStrikesEachRound(n) => c.sides[i].strikes_each_round += n,
            Effect::StrikeSelfDamage {
                n,
                close_only,
                aggravated,
            } => {
                c.sides[i].self_strike_damage = Some((n, close_only, aggravated));
            }
            Effect::ContinuePressThisRound => c.sides[i].bank(Bank::ContinuePresses, tags),
            Effect::EndPressThisRound => c.sides[i].bank(Bank::EndPresses, tags),
            Effect::OpposingNoManeuverThisRound => c.sides[1 - i].no_maneuver_round = Some(c.round),
            Effect::OpposingImprisoned => c.sides[1 - i].imprisoned += 1,
            Effect::ReflectsDamageThisCombat => c.sides[i].reflects = true,
            Effect::OpposingNoInitialStrikeThisRound => {
                c.sides[1 - i].no_initial_strike_round = Some(c.round)
            }
            Effect::OpposingNoStrikeCardsThisCombat => c.sides[1 - i].no_strike_cards_combat = true,
            // Two plays add up (no limit printed), Call the Wild Hunt's
            // too.
            Effect::EnvironmentalDamageThisRound(n) => {
                add_this_round(&mut c.sides[i].environmental_round, n, c.round)
            }
            Effect::PreventHalfStrike => {
                let d = c.sides[i].strike_damage;
                let n = (d.normal + d.aggravated).div_ceil(2);
                c.sides[i].prevent_strike(n, true);
            }
            Effect::HalveOpposingStrikesThisCombat => c.sides[i].halve_strikes = true,
            Effect::CombatManeuver => c.sides[i].bank(Bank::CombatManeuvers, tags),
            Effect::FrenzyImmuneThisCombat => c.sides[i].frenzy_immune = true,
            // Frenzy on the opposing minion (ANK 20220409): not on one
            // immune.
            Effect::OpposingTakesMoreThisCombat(n) if !c.sides[1 - i].frenzy_immune => {
                c.sides[1 - i].more_damage_taken += n
            }
            Effect::OpposingStrikeTollThisCombat(n) if !c.sides[1 - i].frenzy_immune => {
                c.sides[1 - i].strike_toll += n;
                c.sides[1 - i].strike_card_toll += n;
            }
            Effect::OpposingTakesMoreThisCombat(_) | Effect::OpposingStrikeTollThisCombat(_) => {}
            Effect::ResolutionDamageThisRound(n) => {
                add_this_round(&mut c.sides[i].resolution_damage, n, c.round)
            }
            Effect::EnvironmentalDamageThisRoundX => {
                add_this_round(&mut c.sides[i].environmental_round, play.x, c.round)
            }
            Effect::DiscardChosenX(of) => {
                if play.x > 0 {
                    self.interrupts
                        .push(crate::draws::Interrupt::DiscardChosen {
                            seat: play.seat,
                            left: play.x,
                            done: 0,
                            of: Some(of),
                            optional: false,
                            hold: false,
                        });
                }
            }
            Effect::DisciplineStrikeDamageThisCombat { discipline, n } => {
                c.sides[i].discipline_strike_bonus.push((discipline, n))
            }
            Effect::OpposingBurnsBlood(n) => {
                let o = c.sides[1 - i].minion;
                self.state.burn_blood(o, n);
            }
            Effect::OpposingHandStrikerBurns { n, cap } => {
                let o = c.sides[1 - i].minion;
                let small = self
                    .state
                    .capacity_by(o, c.sides[i].seat)
                    .is_some_and(|k| k <= cap);
                if c.sides[1 - i].hand_struck && small {
                    self.state.burn_blood(o, n);
                }
            }
            Effect::HandSizeThisCombat(n) => {
                let seat = c.sides[i].seat;
                self.state.seats[seat.index()].timed.add(
                    TimedStat::HandSize,
                    Expiry::Combat,
                    n as i8,
                );
            }
            // Played at once if one can be (`ash_play_due`).
            Effect::PlayCombatFromAsh => {
                self.state.seats[play.seat.index()].ash_combat_play = true;
                if self.ash_play_due().is_none() {
                    self.state.seats[play.seat.index()].ash_combat_play = false;
                }
            }
            // The heap read as it resolves (D13).
            Effect::PlayCombatFromOpposingAsh => {
                let o = self.state.minions[c.sides[1 - i].minion.index()].owner;
                self.state.seats[play.seat.index()].mirror_play.0 = Some(o);
                if self.ash_play_due().is_none() {
                    self.state.seats[play.seat.index()].mirror_play.0 = None;
                }
            }
            Effect::OpponentOpenHandThisCombat => {
                let seat = c.sides[1 - i].seat;
                self.state.seats[seat.index()].combat_open_hand = true;
            }
            Effect::AdditionalStrikeWithStrength { strength, limited } => {
                c.sides[i].additional += 1;
                c.sides[i].additional_strength += strength;
                if limited {
                    c.sides[i].limited_used = true;
                }
            }
            Effect::AdditionalStrikes { n, limited } => {
                c.sides[i].additional += n;
                if limited {
                    c.sides[i].limited_used = true;
                }
            }
            Effect::AdditionalStrikeWithUsedWeapon => {
                let w = c.sides[i].used_weapon(&self.state);
                c.sides[i].additional += 1;
                c.sides[i].limited_used = true;
                c.sides[i].additional_with = w;
            }
            Effect::SetStrength(n) => c.sides[i].strength_set = Some(n),
            Effect::StrengthThisCombat(n) => c.sides[i].strength_mods += n,
            // Primal Instincts [AUS]: the strike card's whole effect undone,
            // the card spent (RTR 20040501, LSJ 19980319); chosen again.
            Effect::RechooseOwnStrike => {
                if let Some(u) = c.strike_undo[i].take() {
                    let (pre, post) = (&u.pre, u.post.unwrap_or_else(|| StrikeSnap::of(c, i)));
                    revert_side(&mut c.sides[i], &pre.side, &post.side);
                    revert_side(&mut c.sides[1 - i], &pre.opposing, &post.opposing);
                    drain_span(&mut c.after_combat, pre.after_combat, post.after_combat);
                    let (a, b) = (pre.torpor_after_combat, post.torpor_after_combat);
                    drain_span(&mut c.torpor_after_combat, a, b);
                    if c.next_round_range == post.next_round_range {
                        c.next_round_range = pre.next_round_range;
                    }
                    if c.next_round_hand_only == post.next_round_hand_only {
                        c.next_round_hand_only = pre.next_round_hand_only;
                    }
                    c.sides[i].chosen = false;
                    c.fresh_window(Step::ChooseStrike(i));
                }
            }
            Effect::InflictExtraDamage(n) => self.inflict_after_prevention(i, n),
            Effect::ReflectsLandedStrikeDamageThisRound { aggravated } => {
                c.sides[i].reflects_landed = Some(aggravated);
            }
            Effect::StrengthGrowingThisCombat(n) => {
                c.sides[i].strength_mods += n;
                c.sides[i].strength_growth += n;
            }
            Effect::NoEquipmentThisCombat => c.sides[i].bar_equipment(&mut self.state, false),
            Effect::OpposingStrengthMinus(n) => c.sides[1 - i].strength_minus += n,
            Effect::OpposingBarredDisciplines(ds) => {
                c.sides[1 - i].barred_disciplines.extend_from_slice(ds)
            }
            Effect::OpposingWerewolfStrengthMinus(n) => {
                let o = c.sides[1 - i].minion;
                if self.state.ally_of(o, &[crate::library::Label::Werewolf]) {
                    c.sides[1 - i].strength_minus += n;
                }
            }
            Effect::OpposingNoAdditionalStrikes => c.sides[1 - i].no_additional_strikes = true,
            Effect::AggravatedHands => c.sides[i].aggravated_hands = true,
            Effect::AggravatedHandsThisCombat => {
                c.sides[i].aggravated_hands = true;
                c.sides[i].aggravated_hands_combat = true;
            }
            Effect::Prevent(n) => c.prevent(i, n),
            Effect::PreventXPlus(k) => c.prevent(i, play.x + k),
            Effect::PreventNonAggravated(n) => {
                let before = c.sides[i].pending;
                c.sides[i].pending.prevent(n, false);
                let by = c.sides[i].seat;
                c.settle_source(i, before, false, by, Some(i));
            }
            Effect::AggravatedToNormal(n) => {
                let d = &mut c.sides[i].pending;
                let k = n.min(d.aggravated);
                let gun = k.saturating_sub(d.aggravated - d.gun_aggravated);
                d.aggravated -= k;
                d.normal += k;
                d.gun_aggravated -= gun;
                d.gun += gun;
                // The strike's share follows what is left of it.
                let (left, left_gun) = (d.aggravated, d.gun_aggravated);
                let sd = &mut c.sides[i].strike_damage;
                let moved = sd.aggravated.saturating_sub(left);
                let moved_gun = sd.gun_aggravated.saturating_sub(left_gun);
                sd.aggravated -= moved;
                sd.normal += moved;
                sd.gun_aggravated -= moved_gun;
                sd.gun += moved_gun;
            }
            Effect::PreventAggravated(n) => {
                let before = c.sides[i].pending;
                c.sides[i].pending.prevent_aggravated(n);
                let by = c.sides[i].seat;
                c.settle_source(i, before, false, by, Some(i));
            }
            Effect::PreventNonGun(n) => {
                let d = c.sides[i].pending;
                if d.normal > d.gun
                    && d.aggravated > d.gun_aggravated
                    && n < d.total() - d.gun - d.gun_aggravated
                {
                    c.step = Step::Allocate {
                        side: i,
                        n,
                        by: c.sides[i].seat,
                        back: Some(i),
                        with: c.sides[i].preventing_with,
                    };
                } else {
                    let before = c.sides[i].pending;
                    c.sides[i].pending.prevent_non_gun(n);
                    let by = c.sides[i].seat;
                    c.settle_source(i, before, true, by, Some(i));
                }
            }
            Effect::OnlyHandStrikes => c.only_hand_strikes = true,
            Effect::NextRoundClose => {
                c.next_round_range.get_or_insert(Range::Close);
            }
            Effect::NextRoundOnlyHandStrikes => c.next_round_hand_only = true,
            // A default, not a set range: determine range still opens and
            // a maneuver moves it (LSJ 20100709).
            Effect::LongRangeDefaultThisCombat => {
                c.long_by_default = true;
                if !c.range_set {
                    c.range = Range::Long;
                }
            }
            Effect::EndPressEachRoundThisCombat => {
                c.sides[i].bank(Bank::EndPresses, tags);
                c.sides[i].end_press_each_round.push(tags);
            }
            Effect::OpposingDiscardsAtRandomEachRound(n) => c.sides[i].discards_each_round += n,
            Effect::OpposingBarredLabelThisCombat(l) => c.sides[1 - i].barred_labels.push(l),
            Effect::StrikeAggravatedAsNormal => c.sides[i].strike_aggravated_as_normal = true,
            Effect::PreventStrikeAggravated => {
                let s = &mut c.sides[i];
                let n = s.strike_damage.aggravated.min(s.pending.aggravated);
                s.prevent_strike(n, true);
            }
            Effect::ImmuneAggravatedThisRound => c.sides[i].immune_aggravated_round = true,
            Effect::HandMeleeFirstStrikeThisRound => c.sides[i].hand_melee_first_round = true,
            Effect::ReflectsHandDamageThisRound => c.sides[i].reflects_hand_round += 1,
            // Tortured Confession: no other going-to-torpor card after it
            // (LSJ 20010524); the torpor lands (LSJ 20030710).
            Effect::CombatEndsAsDamageLands => {
                for s in &mut c.sides {
                    s.torpor_offered = true;
                }
                c.sides[i].ends_combat_after = true;
            }
            Effect::OpposingRegainsLostAfterCombat => {
                let o = &c.sides[1 - i];
                let by = play.source();
                c.after_combat_gain
                    .push((o.minion, o.combat_lost, true, by));
            }
            Effect::OpposingCardsCostThisRound { strike_cards } => {
                if self.state.minions[c.sides[1 - i].minion.index()].is_vampire() {
                    let w = &mut c.sides[1 - i].wave;
                    *w = Some(w.unwrap_or(false) || strike_cards);
                }
            }
            Effect::OpponentChoosesStrikeFirst => {
                c.strike_order_swapped = true;
                c.fresh_window(Step::ChooseStrike(1 - i));
            }
            Effect::NewRound => c.continued = true,
            Effect::QueueCombatWithOpponent => {
                c.psyche = true;
                c.end_fixed = true;
            }
            // Coordinate Attacks: the actor out of the combat takes its
            // Methuselah's combatant's place as the combat ends.
            Effect::CoordinateAttack { maneuver, bar } => {
                c.coordinate = Some((actor, i, maneuver, bar));
                c.end_fixed = true;
            }
            Effect::CombatantVampiresToTorporAfterCombat => c.torpor_after = true,
            Effect::GainBloodLostByOpponent => {
                let gained = c.sides[1 - i].lost_to_damage;
                let from = c.sides[1 - i].minion;
                self.state.gain_blood(actor, gained);
                self.state.note_taken(actor, from, gained);
            }
            Effect::ContinueFreeAfterCombat(not) => {
                if !self.action.as_ref().is_some_and(|a| not.contains(&a.kind)) {
                    c.sides[i].continue_free = true;
                }
            }
            Effect::BurnAfterCombat(n) => c.sides[i].after_burn_rider = Some(n),
            Effect::OpposingGainsBloodAfterCombat(n) => {
                let by = play.source();
                c.sides[i].after_gain_rider = Some((n, by));
            }
            Effect::BurnSelfAtCombatEndIfResolved => c.sides[i].burn_self_rider = true,
            Effect::ContinueAfterCombat { blood, stealth } => {
                c.sides[i].continue_rider = Some((blood, stealth));
            }
            Effect::DamageAfterCombatIfClose(n) => c.sides[i].after_damage_rider = Some(n),
            Effect::PressDamageIfClose {
                n,
                each_round,
                vampire_only,
            } => c.sides[i].press_damage_rider = Some((n, each_round, vampire_only)),
            Effect::StrikePlusVsAlly(n) => c.sides[i].plus_vs_ally = n,
            Effect::AggravatedNextHandOrMeleeStrike => c.sides[i].aggravate_next_hm = true,
            Effect::AggravatedMeleeThisCombat => c.sides[i].aggravated_melee_combat = true,
            Effect::StrikePlusNormalX => c.sides[i].strike_extra_normal = play.x,
            Effect::LiquefyOnHit(n) => c.sides[i].liquefy_rider = Some(n),
            Effect::DistillOnHit(n) => c.sides[i].distill_rider = Some(n),
            Effect::DiablerizeOnHit => c.sides[i].diablerie_rider = true,
            Effect::StrikeDiablerizesNextRound => {
                c.sides[i].no_strike_round = Some(c.round);
                c.sides[i].diablerie_round = Some(c.round + 1);
                let mut stand_in = crate::state::CardInPlay::entering(
                    play.card,
                    crate::copies::CopyId::NONE,
                    play.seat,
                    Some(actor),
                    play.mode,
                );
                stand_in.effect_only = true;
                if let Some(id) = self.place_now(stand_in, crate::plays::ModeLayers::Push, false) {
                    self.combat
                        .as_mut()
                        .expect("combat context")
                        .stand_ins
                        .push(id);
                }
            }
            // After strike resolution, its prevention as any damage's.
            Effect::GrappleDamage(n) => {
                c.sides[i].hand_landed = false;
                c.sides[1 - i].no_press_round = true;
                let aggravated = self.state.inflicts_aggravated_on(
                    c.sides[i].minion,
                    c.sides[1 - i].minion,
                    true,
                );
                c.sides[1 - i].pending.add(n, aggravated);
                c.sides[1 - i].preventing = true;
                self.after_prevention_or_next();
            }
            Effect::DamageAfterCombat(n) => {
                c.sides[i].after_damage_rider = Some(n);
                c.sides[i].after_damage_any = true;
            }
            Effect::StunAfterCombatIfClose => c.sides[i].after_stun_rider = true,
            Effect::PutOnOpponentAfterCombat {
                blood,
                lock,
                close_only,
                only_one,
            } => {
                c.sides[i].after_put_rider = Some((
                    Held::from_play(play, actor, 0),
                    blood,
                    lock,
                    close_only,
                    only_one,
                ));
            }
            Effect::UnpreventableStrikeDamage => c.sides[i].unpreventable_strike = true,
            Effect::ContinuePressForBloodThisRound(n) => c.sides[i].continue_press_blood = n,
            Effect::UnlockForBloodThisCombat(n) => c.sides[i].unlock_blood = n,
            Effect::OpposingRetainersLoseTextThisCombat => {
                let o = c.sides[1 - i].minion;
                if !self.state.retainers_silenced.0.contains(&o) {
                    self.state.retainers_silenced.0.push(o);
                }
            }
            Effect::OpposingNoCloseNorContinue => c.sides[1 - i].restrained = true,
            Effect::AggravatedAsNormalThisCombat => {
                c.sides[i].aggravated_as_normal = true;
                c.sides[i].aggravated_as_normal_combat = true;
            }
            Effect::NamedCardNoEffect { name, combat } => {
                let round = (!combat).then_some(c.round);
                c.sides[i].immune_to.push((name, round));
            }
            Effect::OpposingNoStrikeRestOfRound => c.sides[i].bars_strikes_on_hit = true,
            Effect::IfDodgedSelfDamageAndOpposingPress(n) => c.sides[i].dodged_rider = n,
            Effect::WeaponDamageThisCombat { n, aggravated } => {
                if let cards::Target::Card(w) = play.target {
                    c.sides[i].weapon_bonus.push((w, n, aggravated));
                }
            }
            Effect::StrikingWeaponThisRound {
                n,
                aggravated,
                hardened,
                burn,
            } => {
                if let Some(w) = c.sides[i].strike_source {
                    c.sides[i].weapon_round.push((w, n, aggravated, hardened));
                    if burn && !c.burn_at_round_end.contains(&w) {
                        c.burn_at_round_end.push(w);
                    }
                }
            }
            Effect::BurnOpposingAllyLaterIfHit => c.sides[i].burn_ally_later = true,
            Effect::OpposingVampireTorporAtUnlockIfHit => {
                c.sides[i].torpor_at_unlock = Some(Held::from_play(play, actor, 0));
            }
            Effect::ActorNoStrikeThisRound => c.sides[i].no_strike_round = Some(c.round),
            Effect::StrikesNoEffect { coin: true } => c.sides[i].mirror = true,
            Effect::StrikesNoEffect { coin: false } => c.sides[i].untouchable_round = true,
            Effect::PreventRetainerDamageThisRound(n) => c.sides[i].retainer_prevents += n,
            Effect::ShieldFromNextHandStrike(n) => c.sides[i].hand_shield += n,
            Effect::FirstStrikeNextRound => c.sides[i].first_strike_next_round = true,
            Effect::AimOnHit(h) => c.sides[i].aim_hits.push(h),
            // An earlier setter keeps it (PIB 20120214).
            Effect::SetNextRoundRange => {
                if c.next_range_open() {
                    self.interrupts
                        .push(crate::draws::Interrupt::MaySetNextRange {
                            seat: play.seat,
                            may: false,
                        });
                }
            }
            Effect::AimStrikePlus(n) => c.sides[i].raise_strike(n),
            Effect::OpposingWeaponsHarmlessThisCombat => c.sides[i].weapon_proof = true,
            Effect::StrikeDamageAtMost(n) => c.sides[i].strike_cap = Some(n),
            // The player's counters, no steal offered (ANK 20200925).
            Effect::CorruptOpposing { more_if } => {
                let s = &c.sides[i];
                let more = more_if
                    .is_some_and(|(d, a)| s.struck_round >= d || s.struck_round_aggravated >= a);
                let o = c.sides[1 - i].minion;
                if self.state.minions[o.index()].present() {
                    self.state.minions[o.index()].add_corruption(play.seat, 1 + u8::from(more));
                }
            }
            Effect::AgonyThisCombat { additional } => {
                let s = &mut c.sides[i];
                s.agony = Some(additional || s.agony == Some(true));
            }
            Effect::PutOnOpponentAtRoundEndIfMore => {
                c.sides[i].round_end_put = Some(Held::from_play(play, actor, 0));
            }
            // Hunting the Quarry [cel]/[tha]: on the opposing minion as the
            // combat ends, its player keeping control.
            Effect::PutOnOpposingKeepControl => {
                let opposing = c.sides[1 - i].minion;
                c.after_combat.push(Held::from_play(play, opposing, 0));
                c.end_fixed = true;
            }
            other => unreachable!("not a combat effect: {other:?}"),
        }
    }
}
