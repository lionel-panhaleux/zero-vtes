//! Diablerie, rescue, out-of-combat damage, and ally/retainer/equipment
//! entry/search.

use super::{found_play, is_equipment, lib_requires, ActionState};
use crate::cards::{self, Effect, Hook, PlayCtx, Scope, Stat, Target};
use crate::decision::{ActionKind, Choice, DecisionRequest, WindowLabel};
use crate::game::{Engine, Flow};
use crate::ids::{MinionId, SeatId};
use crate::library::LIBRARY;
use crate::notes::Cause;
use crate::plays::HookAt;
use crate::referendum::RefKind;
use crate::state::{CardId, CardInPlay, Release};

impl Engine {
    pub(crate) fn diablerie_action(&mut self, diablerist: MinionId, victim: MinionId) {
        let play = self.action.as_ref().and_then(|a| a.card);
        if !self.diablerise_to(diablerist, victim, true) {
            return self.after_resolution();
        }
        if let Some(p) = play.filter(|_| self.state.minions[diablerist.index()].present()) {
            self.diablerie_card_text(diablerist, victim, p);
        }
        self.after_diablerie(diablerist, victim);
    }

    /// Resolve diablerie (rulebook "Diablerie"): burn-replace cancels it
    /// without blood hunt (LSJ 20100228; advanced rules §3.7.8.3); equipment
    /// choice precedes blood drain and burn.
    pub(crate) fn diablerise_to(
        &mut self,
        diablerist: MinionId,
        victim: MinionId,
        to_torpor: bool,
    ) -> bool {
        if self.burn_replaced(victim, to_torpor) {
            return false;
        }
        // If diablerist burned first, burn victim with nothing gained; action
        // still succeeds (LSJ 20011008).
        if !self.state.minions[diablerist.index()].present() {
            self.burn_minion_now(victim);
            return true;
        }
        let barred = self.state.printed_mod(
            victim,
            cards::Stat::NoBloodHuntIfDiablerized,
            crate::state::PrintedCtx::default(),
        ) > 0;
        if let (true, Some(a)) = (barred, self.action.as_mut()) {
            a.no_blood_hunt = true;
        }
        let burn: Vec<CardId> = self
            .state
            .borne(diablerist)
            .filter(|l| l.modifier == cards::Modifier::BurnsAsBearerDiablerizes)
            .map(|l| l.source)
            .collect();
        for c in burn {
            self.burn_card_in_play(c);
        }
        // Cache capacities as read by the diablerist's controller before burn.
        let by = self.state.minions[diablerist.index()].owner;
        self.state.victim_capacity = self.state.capacity_by(victim, by).unwrap_or(0);
        self.state.diablerist_capacity =
            crate::state::Unhashed(self.state.capacity_by(diablerist, by).unwrap_or(0));
        self.burned_by(diablerist, victim);
        // Transfer Sabbat-moveable cards before victim burns or blood hunt.
        if self.state.sect_of(diablerist) == Some(crate::crypt::Sect::Sabbat) {
            for ci in 0..self.state.cards.len() {
                let c = &self.state.cards[ci];
                let moves = c.in_play
                    && c.host == Some(victim)
                    && cards::lookup(c.card).is_some_and(|d| {
                        d.modes[c.mode as usize]
                            .effects
                            .contains(&Effect::MovesToSabbatDiablerist)
                    });
                let moves = moves
                    && c.represented_title()
                        .is_none_or(|t| self.state.may_gain_title(diablerist, t));
                if moves {
                    let id = CardId(ci as u32);
                    self.state.set_host(CardId(ci as u32), diablerist);
                    if let Some(t) = self.state.cards[ci].represented_title() {
                        self.gain_title(diablerist, t, Some(id));
                    }
                }
            }
        }
        if self.diablerie_equipment(diablerist, victim).is_empty() {
            self.diablerie_burns(diablerist, victim);
            return true;
        }
        let seat = self.state.minions[diablerist.index()].owner;
        self.interrupts
            .push(crate::draws::Interrupt::DiablerieEquipment {
                seat,
                diablerist,
                victim,
                diablerie: true,
            });
        true
    }

    /// Finish burn after victim equipment is resolved: diablerie step 3, or
    /// non-diablerie burn granting blood equal to pre-burn capacity.
    pub(crate) fn taken_from_burns(&mut self, taker: MinionId, victim: MinionId, diablerie: bool) {
        if diablerie {
            self.diablerie_burns(taker, victim);
            return;
        }
        let taker_seat = self.state.minions[taker.index()].owner;
        let capacity = self.state.capacity_by(victim, taker_seat).unwrap_or(0);
        self.burn_minion_now(victim);
        if !self.state.minions[victim.index()].in_play && self.state.minions[taker.index()].in_play
        {
            self.state.gain_blood(taker, capacity);
        }
    }

    /// Rulebook "Diablerie" steps 1 and 3: drain blood and burn victim.
    pub(crate) fn diablerie_burns(&mut self, diablerist: MinionId, victim: MinionId) {
        let taken = self.state.minions[victim.index()].blood;
        let older = self.state.younger_than(diablerist, victim);
        // Check usable equipment on diablerist and younger allies before burn
        // (RTR 20010711).
        let borne = |e: &Self, stat| {
            if e.state.equipment_unusable(diablerist) {
                0
            } else {
                e.state.bearer_always(diablerist, stat)
            }
        };
        let seat = self.state.minions[diablerist.index()].owner;
        let taught: Vec<MinionId> =
            if borne(self, cards::Stat::OwnYoungerVampiresMasterOnDiablerie) > 0 {
                self.state
                    .minions_of(seat)
                    .filter(|&m| {
                        let v = &self.state.minions[m.index()];
                        m != diablerist
                            && v.ready()
                            && v.is_vampire()
                            && self.state.younger_than(m, victim)
                    })
                    .collect()
            } else {
                Vec::new()
            };
        let victim_seat = self.state.minions[victim.index()].owner;
        let (turn, clan) = (self.state.turn, self.state.minions[victim.index()].clan());
        self.state.minions[diablerist.index()]
            .diableries
            .0
            .push((turn, clan));
        // Drain blood as a loss (spec §5.5.1) before burning from torpor.
        self.state.victim_blood.0 = taken;
        self.state.lose_blood(victim, taken);
        self.burn_minion_now(victim);
        if let Some(c) = self.combat.as_mut() {
            if let Some(i) = c.side_of_minion(victim) {
                c.sides[i].burned_blood = Some(taken);
            }
        }
        self.state.gain_blood(diablerist, taken);
        if older {
            self.state.minions[diablerist.index()].diablerized_older = true;
            let n = self.state.printed_mod(
                diablerist,
                cards::Stat::BloodAfterOlderDiablerie,
                crate::state::PrintedCtx::default(),
            );
            if n > 0 {
                self.state.gain_blood(diablerist, n as u8);
            }
            let n = self.state.printed_mod(
                diablerist,
                cards::Stat::PoolBurnAfterOlderDiablerie,
                crate::state::PrintedCtx::default(),
            );
            if n > 0 {
                let mut loss = vec![0; self.state.seats.len()];
                loss[victim_seat.index()] = n;
                self.burn_pool_batch(&loss);
            }
        }
        let n = self.state.printed_mod(
            diablerist,
            cards::Stat::UnlockAndBloodOnDiablerie,
            crate::state::PrintedCtx::default(),
        );
        if n > 0 {
            self.effect_unlock(diablerist);
            self.state.gain_blood(diablerist, n as u8);
        }
        // Feed other ready controlled vampires before the blood hunt.
        let n = self.state.printed_mod(
            diablerist,
            cards::Stat::OwnReadyVampiresGainOnDiablerie,
            crate::state::PrintedCtx::default(),
        ) + borne(self, cards::Stat::OwnReadyVampiresGainOnDiablerie);
        if n > 0 {
            let fed: Vec<MinionId> = self
                .state
                .minions_of(seat)
                .filter(|&m| {
                    let v = &self.state.minions[m.index()];
                    m != diablerist && v.ready() && v.is_vampire()
                })
                .collect();
            for m in fed {
                self.state.gain_blood(m, n as u8);
            }
        }
        // Mark diablerie shield and release held diablerie replacements.
        self.state.minions[diablerist.index()].diablerie_shield = true;
        self.release_held(Release::Diablerie);
        // Older victim grants a Discipline (advanced rules 4), prompted before
        // diablerie reaction cards (rules-qa 81.1).
        if older {
            self.interrupts
                .push(crate::draws::Interrupt::DisciplineSearch {
                    seat,
                    minion: diablerist,
                    named: &[],
                    left: 1,
                    entering: false,
                    hand_or_burn: false,
                    no_hand: false,
                    library_only: false,
                    by_card: false,
                });
        }
        for minion in taught {
            if self.state.minions[minion.index()].present() {
                self.interrupts
                    .push(crate::draws::Interrupt::DisciplineSearch {
                        seat,
                        minion,
                        named: &[],
                        left: 1,
                        entering: false,
                        hand_or_burn: false,
                        no_hand: false,
                        library_only: false,
                        by_card: true,
                    });
            }
        }
    }

    fn diablerie_card_text(&mut self, diablerist: MinionId, victim: MinionId, p: PlayCtx) {
        let effects = cards::lookup(p.card).map_or(&[][..], |d| d.modes[p.mode as usize].effects);
        for e in effects {
            match e {
                Effect::GainVictimDiscipline => {
                    let seat = self.state.minions[diablerist.index()].owner;
                    self.interrupts
                        .push(crate::draws::Interrupt::GainVictimDiscipline {
                            seat,
                            minion: diablerist,
                            victim,
                        });
                }
                Effect::PutOnActor => {
                    let entering =
                        CardInPlay::entering(p.card, *p.copy, p.seat, Some(diablerist), p.mode);
                    if let Some(id) =
                        self.place_now(entering, crate::plays::ModeLayers::Push, false)
                    {
                        self.stamp_played_entry(p.seat, id, p.from);
                    }
                    self.action.as_mut().expect("action").card_entered_play = true;
                }
                _ => {}
            }
        }
    }

    /// Record burned non-Red List vampires on `by`, or prompt for a trophy
    /// for Red List victims before any blood hunt (rulebook "Red List").
    pub(crate) fn burned_by(&mut self, by: MinionId, victim: MinionId) {
        let red_list = self.state.is_red_list(victim);
        if !red_list && self.state.minions[victim.index()].is_vampire() {
            let entry = (self.state.turn, self.state.minions[victim.index()].owner);
            self.state.minions[by.index()].burned_vampires.0.push(entry);
        }
        if red_list && self.state.minions[by.index()].is_vampire() {
            let seat = self.state.minions[by.index()].owner;
            self.interrupts.push(crate::draws::Interrupt::AwardTrophy {
                seat,
                minion: by,
                searched: false,
            });
        }
    }

    fn diablerie_card_votes(&mut self, diablerist: MinionId, card: Option<PlayCtx>) {
        let Some(p) = card else { return };
        let effects = cards::lookup(p.card).map_or(&[][..], |d| d.modes[p.mode as usize].effects);
        let anarchs: Vec<MinionId> = (0..self.state.minions.len())
            .map(|i| MinionId(i as u32))
            .filter(|&m| {
                self.state.minions[m.index()].ready()
                    && self.state.sect_of(m) == Some(crate::crypt::Sect::Anarch)
            })
            .collect();
        let Some(r) = self.referendum.as_mut() else {
            return;
        };
        for e in effects {
            match *e {
                Effect::BloodHuntVotesForDiablerist(n) => r.bonus.push((diablerist, n)),
                Effect::BloodHuntVotesForAnarchs(n) => {
                    r.bonus.extend(anarchs.iter().map(|&m| (m, n)))
                }
                Effect::BloodHuntFavorOnlyClans(clans) => r.favor_only_clans = clans,
                _ => {}
            }
        }
    }

    /// Open `AfterDiablerie` window before the blood hunt.
    pub(crate) fn after_diablerie(&mut self, diablerist: MinionId, victim: MinionId) {
        let a = self.action.as_mut().expect("action context");
        a.state = ActionState::AfterDiablerie(diablerist, victim);
        a.fresh_window();
        self.flow = Flow::Action;
    }

    /// The blood hunt referendum, from the diablerist's controller clockwise
    /// (DESIGN §4.2).
    pub(super) fn end_action_into_blood_hunt(&mut self, diablerist: MinionId, victim: MinionId) {
        // Blood hunt is part of the action (spec §3.7.8.1): after-resolution
        // follows it (rules-qa 88.4).
        self.action.as_mut().expect("action context").diablerist = Some(diablerist);
        let fueled = self
            .state
            .global(cards::Modifier::NoBloodHuntAboveCounters)
            .is_some_and(|c| {
                let by = self.state.cards[c.index()].owner;
                self.state.capacity_by(diablerist, by).unwrap_or(0)
                    > self.state.cards[c.index()].counters
                    && self.state.younger_by(victim, diablerist, by)
                    // Gehenna-immune vampires cannot bypass (LSJ 20100121).
                    && !self.state.gehenna_immune(diablerist)
            });
        // Consume per-diablerie blood-hunt bar so a second one calls its own.
        let victims = std::mem::take(&mut self.action.as_mut().expect("action").no_blood_hunt);
        let gone = !self.state.minions[diablerist.index()].present();
        if self.state.blood_hunt_barred(diablerist) || fueled || victims || gone {
            if !self.resume_hunted_combat() {
                self.after_resolution();
            }
            return;
        }
        if self.release_held_oust() {
            return;
        }
        let seat = self.state.minions[diablerist.index()].owner;
        let card = self.action.as_ref().and_then(|a| a.card);
        self.start_referendum(RefKind::BloodHunt { diablerist }, seat, None);
        self.diablerie_card_votes(diablerist, card);
    }

    /// Unpreventable out-of-combat damage (rulebook "Damage Resolution");
    /// prompts to treat aggravated as normal first (rules-qa 122.96).
    pub(crate) fn damage_out_of_combat(&mut self, m: MinionId, n: u8, aggravated: bool) {
        if aggravated && n > 0 && self.aggravated_as_normal_out_of_combat(m).is_some() {
            self.interrupts
                .push(crate::draws::Interrupt::MayTakeAggravatedAsNormal {
                    seat: self.state.minions[m.index()].owner,
                    minion: m,
                    n,
                    cause: self.cause,
                });
            return;
        }
        self.damage_out_of_combat_at_once(&[m], n, aggravated);
    }

    /// Unpreventable out-of-combat damage to `m` and retainers; controller
    /// orders `life_from_host` retainers when order matters (LSJ 20090617-2).
    pub(crate) fn damage_with_retainers(&mut self, m: MinionId, n: u8) {
        let v = &self.state.minions[m.index()];
        let decides = v.is_vampire() && v.blood >= n && v.blood < 2 * n;
        let ilomba = (0..self.state.cards.len())
            .map(|i| crate::state::CardId(i as u32))
            .find(|&r| self.life_from_host(r) == Some(m));
        if let Some(retainer) = ilomba.filter(|_| decides) {
            let seat = v.owner;
            self.interrupts
                .push(crate::draws::Interrupt::RetainerDamageOrder {
                    seat,
                    minion: m,
                    retainer,
                    n,
                });
            return;
        }
        self.damage_out_of_combat(m, n, false);
        self.damage_retainers_on(&[m], n);
    }

    /// Non-aggravated damage to retainers on `minions` unless immune;
    /// `life_from_host` retainers drain host per point (ANK 20180525).
    pub(crate) fn damage_retainers_on(&mut self, minions: &[MinionId], n: u8) {
        let st = &self.state;
        let hit: Vec<crate::state::CardId> = (0..st.cards.len())
            .map(|i| crate::state::CardId(i as u32))
            .filter(|&id| {
                let c = &st.cards[id.index()];
                c.present()
                    && c.host.is_some_and(|h| minions.contains(&h))
                    && st.is_retainer(id)
                    && !st.retainer_immune_non_aggravated(id)
            })
            .collect();
        for r in hit {
            if self.state.cards[r.index()].present() {
                self.retainer_loses_life(r, n);
            }
        }
    }

    /// Out-of-combat printed `(max_normal, blood_cost)` for treating
    /// aggravated damage as normal (rules-qa 122.96).
    pub(crate) fn aggravated_as_normal_out_of_combat(&self, m: MinionId) -> Option<(u8, u8)> {
        let v = &self.state.minions[m.index()];
        if !v.present()
            || self
                .combat
                .as_ref()
                .is_some_and(|c| c.side_of_minion(m).is_some())
        {
            return None;
        }
        // `PerCombat` abilities apply in combat only (LSJ 19981105).
        cards::vampire_of(v)?
            .abilities
            .iter()
            .filter(|a| a.limit != Some(cards::Limit::PerCombat))
            .find_map(|a| {
                let blood = a
                    .effects
                    .iter()
                    .map(|e| match *e {
                        Effect::HostBurnBlood(b) => b,
                        _ => 0,
                    })
                    .sum::<u8>();
                a.effects.iter().find_map(|e| match *e {
                    Effect::AggravatedToNormal(k) => Some((k, blood)),
                    Effect::AggravatedAsNormal {
                        lock: None,
                        outside_combat: true,
                    } => Some((u8::MAX, blood)),
                    _ => None,
                })
            })
            .filter(|&(k, blood)| k > 0 && v.blood >= blood)
    }

    pub(crate) fn damage_out_of_combat_split(&mut self, m: MinionId, n: u8, normal: u8) {
        self.damage_minions_out_of_combat(&[m], n, true, normal);
    }

    /// Out-of-combat damage to multiple minions; torpor together
    /// (LSJ 20050805).
    pub(crate) fn damage_out_of_combat_at_once(
        &mut self,
        ms: &[MinionId],
        n: u8,
        aggravated: bool,
    ) {
        self.damage_minions_out_of_combat(ms, n, aggravated, 0);
    }

    /// Out-of-combat damage offering counter-based prevention for preventable
    /// non-aggravated hits (`Interrupt::MayPreventOutOfCombat`).
    pub(crate) fn damage_out_of_combat_preventable(
        &mut self,
        m: MinionId,
        n: u8,
        aggravated: bool,
    ) {
        if !aggravated && n > 0 && !self.state.immune_non_aggravated(m) {
            let eff = self.effective_out_of_combat_damage(m, n);
            if eff > 0 {
                if let Some(card) = self.out_of_combat_preventer(m) {
                    self.interrupts
                        .push(crate::draws::Interrupt::MayPreventOutOfCombat {
                            seat: self.state.minions[m.index()].owner,
                            minion: m,
                            card,
                            n: eff,
                            cause: self.cause,
                        });
                    return;
                }
            }
        }
        self.damage_out_of_combat(m, n, aggravated);
    }

    fn out_of_combat_preventer(&self, m: MinionId) -> Option<crate::state::CardId> {
        if !self.state.minions[m.index()].ready() {
            return None;
        }
        self.state.cards.iter().enumerate().find_map(|(i, c)| {
            (c.present() && c.host == Some(m) && c.counters > 0).then_some(())?;
            let def = crate::cards::lookup(c.card)?;
            def.abilities
                .iter()
                .any(|ab| {
                    ab.effects.contains(&Effect::RemoveCounter(1))
                        && ab.effects.contains(&Effect::PreventNonAggravated(1))
                })
                .then_some(crate::state::CardId(i as u32))
        })
    }

    pub(crate) fn apply_out_of_combat_after_prevent(&mut self, m: MinionId, rem: u8) {
        if rem > 0 {
            self.apply_out_of_combat_hits(&[(m, rem)], false, 0);
        }
    }

    fn effective_out_of_combat_damage(&self, m: MinionId, n: u8) -> u8 {
        // Combatants still take `more_damage_taken` out of combat
        // (ANK 20181128).
        let more = self
            .combat
            .as_ref()
            .and_then(|c| c.sides.iter().find(|s| s.minion == m))
            .map_or(0, |s| s.more_damage_taken);
        let n = if n > 0 { n + more } else { 0 };
        let n = n.saturating_sub(self.state.damage_less_each(m));
        self.state.damage_cap(m).map_or(n, |cap| n.min(cap))
    }

    fn damage_minions_out_of_combat(
        &mut self,
        ms: &[MinionId],
        n: u8,
        aggravated: bool,
        as_normal: u8,
    ) {
        let hits: Vec<(MinionId, u8)> = ms
            .iter()
            .copied()
            .filter(|&m| aggravated || !self.state.immune_non_aggravated(m))
            .map(|m| (m, self.effective_out_of_combat_damage(m, n)))
            .collect();
        self.apply_out_of_combat_hits(&hits, aggravated, as_normal);
    }

    fn apply_out_of_combat_hits(
        &mut self,
        hits: &[(MinionId, u8)],
        aggravated: bool,
        as_normal: u8,
    ) {
        let mut wounded = Vec::new();
        for &(m, n) in hits {
            self.state.damage_counters(m, n);
            let mut d = crate::combat::Damage::default();
            let as_normal = if self.state.bearer_always(m, Stat::AggravatedAsNormal) > 0 {
                n
            } else {
                as_normal
            };
            if aggravated {
                d.normal = as_normal.min(n);
                d.aggravated = n - d.normal;
            } else {
                d.normal = n;
            }
            let v = &self.state.minions[m.index()];
            let r = if v.is_ally() {
                crate::combat::resolve_life_damage(v.blood, d)
            } else {
                let heal = self.state.heal_per_blood(m);
                crate::combat::resolve_damage_healing(v.blood, d, v.in_torpor, heal)
            };
            self.state.lose_blood(m, r.blood_burned);
            if r.burned {
                self.lifeless(m);
            } else if r.wounded {
                wounded.push(m);
            }
        }
        if !wounded.is_empty() {
            self.minions_to_torpor(&wounded);
        }
    }

    pub(super) fn rescue_cost_now(&self, acting: MinionId, target: MinionId) -> u8 {
        let (discount, _) = self.state.rescue_discount(acting, target);
        let own = self.state.printed_mod(
            target,
            Stat::RescueCost,
            crate::state::PrintedCtx::default(),
        );
        let surcharge = self.state.torpid_surcharge(Some(acting), target) as i32;
        (2 + own + surcharge - discount as i32).max(0) as u8
    }

    /// Choose rescue blood split at announcement (rules-qa 48.8); offers all
    /// splits if none are currently payable.
    pub(crate) fn rescue_request(&self) -> DecisionRequest {
        let a = self.action.as_ref().expect("action context");
        let st = &self.state;
        let target = a.torpor_target.expect("target");
        let acting = st.minions[a.acting.index()].blood;
        let t = st.minions[target.index()].blood;
        let cost = self.rescue_cost_now(a.acting, target);
        let mut splits: Vec<u8> = (0..=cost)
            .filter(|&k| acting >= k && t >= cost - k)
            .collect();
        if splits.is_empty() {
            splits = (0..=cost).collect();
        }
        let options = splits
            .into_iter()
            .map(|k| Choice::PayRescue { from_acting: k })
            .collect();
        DecisionRequest::new(self.acting_seat(), WindowLabel::RescueCost, options)
    }

    pub(crate) fn rescue_declare(&mut self, from_acting: u8) {
        self.action.as_mut().expect("action context").rescue_split = Some(from_acting);
        self.flow = Flow::Action;
    }

    /// Move source card to `to`, carrying any clan/sect override
    /// (LSJ 20070707).
    pub(crate) fn move_source_card(&mut self, c: CardId, to: MinionId) {
        if !self.state.cards[c.index()].present() {
            return;
        }
        if let Some(from) = self.state.cards[c.index()].host {
            let d = self.state.minions[from.index()].deranged;
            if let Some((clan, sect, id)) = d.filter(|&(.., id)| id == c) {
                self.state.minions[from.index()].deranged = self.state.override_without(from, c);
                self.state.minions[from.index()]
                    .clan_overrides
                    .0
                    .retain(|&(_, k)| k != id);
                self.state.minions[to.index()].deranged = d;
                self.consider(to, sect, id);
                self.clan_override(to, clan, id, false);
            }
        }
        self.state.set_host(c, to);
    }

    pub(crate) fn rescue_apply(&mut self, from_acting: u8) {
        let a = self.action.as_ref().expect("action context");
        let (acting, target) = (a.acting, a.torpor_target.expect("target"));
        let (cost, gain) = (a.rescue_cost, a.rescue_gain);
        let paid = Cause::Cost(a.cause_source());
        self.caused(paid, |e| {
            e.state.lose_blood(acting, from_acting);
            e.state.lose_blood(target, cost - from_acting);
        });
        self.action.as_mut().expect("action context").blood_cost += cost;
        self.rescued(acting, target, gain);
        self.after_resolution();
    }

    /// Older rescuer clears clots as read by clots' controller (PIB 20150122).
    pub(crate) fn rescue_clots(&mut self, acting: MinionId, target: MinionId) {
        let by = self.state.minions[target.index()]
            .clots_by
            .unwrap_or(self.state.minions[acting.index()].owner);
        if self.state.younger_by(target, acting, by) {
            self.state.minions[target.index()].clots = 0;
        }
    }

    /// Move `target` to ready region preserving lock state; fire rescue riders.
    pub(crate) fn rescued(&mut self, acting: MinionId, target: MinionId, gain: u8) {
        self.leave_torpor(target);
        self.state.gain_blood(target, gain);
        let yours = self.state.minions[target.index()].owner;
        let on = |c: &CardInPlay| c.bearer() == Some(acting);
        for (id, r) in self.fired_riders(Hook::HostRescuesYours, &HookAt::on(&on)) {
            if self.state.card_controller(id) == yours {
                for &e in r.effects {
                    self.apply_rider_effect(id, e, Hook::HostRescuesYours);
                }
            }
        }
    }

    /// Recruit an ally into `seat`'s ready region (rulebook "Ally cards";
    /// "Recruit Ally": cannot act this turn).
    pub(crate) fn recruit_ally(
        &mut self,
        seat: SeatId,
        card: u16,
        copy: crate::copies::CopyId,
        mode: u8,
        x: u8,
        from: Option<CardId>,
    ) -> MinionId {
        let body = cards::lookup(card)
            .and_then(|d| {
                d.modes[mode as usize].effects.iter().find_map(|e| match e {
                    Effect::Version(b) => Some(*b),
                    _ => None,
                })
            })
            .or(LIBRARY[card as usize].body)
            .expect("an ally's type line");
        let mut body = body;
        if LIBRARY[card as usize]
            .labels
            .contains(&crate::library::Label::Zombie)
        {
            body.life += self.state.zombie_life_bonus(seat);
        }
        body.life += self.state.entrant_life_bonus(LIBRARY[card as usize].labels);
        let life = body.life;
        let m = MinionId(self.state.minions.len() as u32);
        // Fix X at recruitment for X-cost allies (ANK 20170716).
        let id = self.enter_play(CardInPlay {
            body: Some(m),
            fixed_x: x,
            ..CardInPlay::entering(card, copy, seat, None, mode)
        });
        self.stamp_played_entry(seat, id, from);
        self.state.minions.push(crate::state::Minion {
            recruited: true,
            ..crate::state::Minion::new(
                seat,
                crate::state::MinionKind::Ally { card, id, body },
                life,
            )
        });
        let ctx = PlayCtx::new(seat, card, mode, Some(m), Target::Minion(m), x);
        self.apply_entry_effects(&ctx, id, false);
        if !self.state.minions[m.index()].in_play {
            return m;
        }
        self.enter_card_contest(m);
        self.entered_play_riders(m);
        m
    }

    /// Apply `LocksEnteringFromNeighbours` riders when `m` enters play outside
    /// the unlock phase.
    pub(crate) fn entered_play_riders(&mut self, m: MinionId) {
        if self.phase() == crate::game::Phase::Unlock {
            return;
        }
        let st = &self.state;
        let owner = st.minions[m.index()].owner;
        let bearers: Vec<(Option<MinionId>, SeatId)> = st
            .in_play_layers()
            .filter(|l| l.modifier == cards::Modifier::LocksEnteringFromNeighbours)
            .filter(|l| {
                let c = st.card_controller(l.source);
                c != owner && (st.prey(c) == owner || st.predator(c) == owner)
            })
            .map(|l| {
                let c = &st.cards[l.source.index()];
                (c.bearer(), c.owner)
            })
            .collect();
        if bearers.is_empty() {
            return;
        }
        self.state.minions[m.index()].locked = true;
        for (b, by) in bearers {
            let younger = self.state.minions[m.index()].is_vampire()
                && b.is_some_and(|b| self.state.younger_by(m, b, by));
            if younger {
                self.state.burn_blood(m, 1);
            }
        }
    }

    /// Put master `card` on `m` directly without playing it (spec §1.8.2),
    /// applying mode 0 effects.
    pub(crate) fn put_on_minion(
        &mut self,
        seat: SeatId,
        card: u16,
        copy: crate::copies::CopyId,
        m: MinionId,
    ) {
        let def = cards::lookup(card).expect("a defined card");
        let ctx = PlayCtx {
            copy: crate::copies::Untracked(copy),
            ..PlayCtx::new(seat, card, 0, None, Target::Minion(m), 0)
        };
        let mut in_play = None;
        for &e in def.modes[0].effects {
            self.apply_card_effect(e, &ctx, &mut in_play);
        }
        // Its Discipline chosen now, as when played (LSJ 20071001-1).
        if let Some(card) =
            in_play.filter(|_| def.modes[0].terms == Some(cards::Terms::AnyDiscipline))
        {
            self.interrupts.insert(
                0,
                crate::draws::Interrupt::PlacedDiscipline {
                    seat,
                    card,
                    among: &[],
                },
            );
        }
    }

    /// Put a retainer into play (rulebook "Employ Retainer"); `outside_action`
    /// skips employ-action entry effects and unlocks.
    pub(crate) fn put_retainer(
        &mut self,
        seat: SeatId,
        acting: MinionId,
        play: PlayCtx,
        outside_action: bool,
    ) -> crate::state::CardId {
        let def = cards::lookup(play.card).expect("definition");
        if !outside_action
            && self.state.printed_mod(
                acting,
                cards::Stat::UnlockAfterEmploy,
                crate::state::PrintedCtx::default(),
            ) > 0
        {
            self.state.unlock_at_end_of_turn(acting);
        }
        let life = def.modes[play.mode as usize]
            .effects
            .iter()
            .find_map(|e| match e {
                Effect::EmployRetainer { life } => Some(*life),
                _ => None,
            })
            .expect("a retainer's life");
        // Starting life bonus is fixed at entry (advanced rules §5.5.2;
        // TOM 19960130).
        let bonus = if LIBRARY[play.card as usize]
            .labels
            .contains(&crate::library::Label::Zombie)
        {
            self.state.zombie_life_bonus(seat)
        } else {
            0
        } + self
            .state
            .entrant_life_bonus(LIBRARY[play.card as usize].labels);
        // Targeted employ attaches to target; otherwise to actor
        // (LSJ 20090824).
        let host = match (def.modes[play.mode as usize].target, play.target) {
            (Some(_), Target::Minion(t)) if !outside_action => t,
            _ => acting,
        };
        let id = self.enter_play(CardInPlay {
            counters: life + bonus,
            extra_life: crate::state::Sparse(bonus),
            ..CardInPlay::entering(play.card, *play.copy, seat, Some(host), play.mode)
        });
        self.stamp_played_entry(seat, id, play.from);
        let ctx = PlayCtx {
            target: Target::Minion(host),
            ..play
        };
        self.apply_entry_effects(&ctx, id, outside_action);
        self.enter_library_contest(id);
        id
    }

    /// Boost retainer `id`'s damage by `+n` and life by `+life`.
    pub(super) fn boost_retainer(&mut self, id: crate::state::CardId, n: u8, life: u8) {
        let extra = self.state.layers.iter().find_map(|l| match l.modifier {
            cards::Modifier::RetainerDamage(_) if l.source == id => {
                Some(cards::Modifier::RetainerDamage(n))
            }
            cards::Modifier::RetainerDamageWhen { who, .. } if l.source == id => {
                Some(cards::Modifier::RetainerDamageWhen { n, who })
            }
            cards::Modifier::RetainerDamageClose { when, .. } if l.source == id => {
                Some(cards::Modifier::RetainerDamageClose { n, when })
            }
            _ => None,
        });
        if let Some(modifier) = extra {
            self.state.layers.push(cards::Layer {
                scope: Scope::InPlay,
                modifier,
                source: id,
            });
        }
        self.state.cards[id.index()].counters += life;
        self.state.cards[id.index()].extra_life.0 += life;
    }

    fn apply_entry_effects(&mut self, ctx: &PlayCtx, id: CardId, outside_action: bool) {
        let Some(def) = cards::lookup(ctx.card) else {
            return;
        };
        let mut in_play = Some(id);
        for e in def.modes[ctx.mode as usize].effects {
            match *e {
                Effect::DeclareAction(_)
                | Effect::AddStealth(_)
                | Effect::EmployRetainer { .. }
                | Effect::IfBlocks(_)
                | Effect::Version(_) => {}
                Effect::UnlockActor | Effect::UnlockActorAtDiscard if outside_action => {}
                Effect::UnlockActor => {
                    self.unlock_minion(ctx.actor.expect("actor"));
                }
                Effect::ActsWhenRecruited => {
                    self.state.minions[ctx.actor.expect("the entering ally").index()].recruited =
                        false;
                }
                Effect::UnlockRecruiterOnFirst
                | Effect::RemembersRecruiter
                | Effect::RecruiterUnlocksAtEndOfTurn
                | Effect::MayRepeatThisTurn => {}
                Effect::CannotGainLife => {
                    self.state.minions[ctx.actor.expect("the entering ally").index()]
                        .no_life_gain = true;
                }
                Effect::EntryDisciplineMasterFromHandOrBurn => {
                    self.interrupts
                        .push(crate::draws::Interrupt::DisciplineSearch {
                            seat: ctx.seat,
                            minion: ctx.actor.expect("the entering ally"),
                            named: &[],
                            left: 1,
                            entering: false,
                            hand_or_burn: true,
                            no_hand: false,
                            library_only: false,
                            by_card: true,
                        });
                }
                Effect::EntryRemoveFromAshOrBurn => {
                    self.interrupts
                        .push(crate::draws::Interrupt::EntryRemoveOrBurn {
                            seat: ctx.seat,
                            ally: ctx.actor.expect("the entering ally"),
                            left: 1,
                            taken: 0,
                            any: false,
                        });
                }
                // Not replaced: not played (advanced rules §1.9.8).
                Effect::EntryStoreFromHand(of) => {
                    let ally = ctx.actor.expect("the entering ally");
                    let card = (0..self.state.cards.len())
                        .map(|i| CardId(i as u32))
                        .find(|c| self.state.cards[c.index()].body == Some(ally));
                    if let Some(card) = card {
                        self.interrupts.push(crate::draws::Interrupt::StoreOwnHand {
                            seat: ctx.seat,
                            card,
                            left: 1,
                            of,
                            replace: false,
                            earmarked: false,
                            optional: true,
                            payer: None,
                        });
                    }
                }
                Effect::UsesStoredCard => {}
                Effect::EntryRemoveForLife => {
                    self.interrupts
                        .push(crate::draws::Interrupt::EntryRemoveForLife {
                            seat: ctx.seat,
                            ally: ctx.actor.expect("the entering ally"),
                        });
                }
                Effect::EntryStoreEquipmentUpTo(n) => {
                    let ally = ctx.actor.expect("the entering ally");
                    let card = (0..self.state.cards.len())
                        .map(|i| CardId(i as u32))
                        .find(|c| self.state.cards[c.index()].body == Some(ally));
                    if let Some(card) = card {
                        self.interrupts.push(crate::draws::Interrupt::StoreUpTo {
                            seat: ctx.seat,
                            card,
                            left: n,
                            from_ash: false,
                        });
                    }
                }
                Effect::EntryRemoveAshCardsOrBurn(n) => {
                    self.interrupts
                        .push(crate::draws::Interrupt::EntryRemoveOrBurn {
                            seat: ctx.seat,
                            ally: ctx.actor.expect("the entering ally"),
                            left: n,
                            taken: 0,
                            any: true,
                        });
                }
                // Enters with 0 counters: removed from the game at once
                // (LSJ 20071015).
                Effect::EntryCountersXPlus(n) => {
                    let k = ctx.x + n;
                    self.state.cards[id.index()].counters = k;
                    if k == 0 {
                        let ally = ctx.actor.expect("the entering ally");
                        self.remove_from_game(ally);
                    }
                }
                Effect::EntryBurnAllyOrRetainer => {
                    self.interrupts.push(crate::draws::Interrupt::EntryBurn {
                        seat: ctx.seat,
                        ally: ctx.actor.expect("the entering ally"),
                    });
                }
                e => self.apply_card_effect(e, ctx, &mut in_play),
            }
        }
    }

    /// Track once-per-game cards, including when put in play by another card
    /// (ANK 20221103; LSJ 20060209).
    pub(crate) fn note_once_played(&mut self, card: u16) {
        if lib_requires(card, cards::Requirement::NotPlayedThisGame)
            && !self.state.once_played.contains(&card)
        {
            self.state.once_played.push(card);
        }
    }

    pub(crate) fn once_played_out(&self, card: u16) -> bool {
        lib_requires(card, cards::Requirement::NotPlayedThisGame)
            && self.state.once_played.contains(&card)
    }

    /// Place equipment on `acting` (or target if `EquipOntoTarget`) and
    /// contest.
    pub(crate) fn put_equipment(
        &mut self,
        seat: SeatId,
        acting: MinionId,
        play: PlayCtx,
    ) -> Option<CardId> {
        let def = cards::lookup(play.card).expect("definition");
        self.note_once_played(play.card);
        // `EquipOntoTarget` uses play target; searches equip acting
        // (LSJ 20090824).
        let onto = def.modes[play.mode as usize]
            .effects
            .contains(&Effect::EquipOntoTarget);
        let host = match play.target {
            Target::Minion(t) if onto => t,
            _ => acting,
        };
        let ctx = PlayCtx {
            target: Target::Minion(host),
            ..play
        };
        let id = self.enter_play(CardInPlay::entering(
            play.card,
            *play.copy,
            seat,
            Some(host),
            play.mode,
        ));
        self.stamp_played_entry(seat, id, play.from);
        // Cards taken from another's ash heap keep their original owner.
        if let Some((from, _)) = self.action.as_ref().and_then(|a| a.ash_pick) {
            self.state.cards[id.index()].owner = from;
        }
        self.state.cards[id.index()].fixed_x = play.x;
        if onto {
            self.state.cards[id.index()].by = Some(acting);
        }
        let mut in_play = Some(id);
        for e in def.modes[play.mode as usize]
            .effects
            .iter()
            .filter(|e| !matches!(e, Effect::DeclareAction(_) | Effect::AddStealth(_)))
        {
            // Use play target if present, else prompt to choose now
            // (LSJ 20090506).
            if *e == Effect::ChooseTarget && !onto {
                match play.target {
                    Target::Minion(t) if t != acting => {
                        self.state.cards[id.index()].chosen = vec![t]
                    }
                    _ => self
                        .interrupts
                        .push(crate::draws::Interrupt::ChooseForCard {
                            seat,
                            card: id,
                            clan: None,
                            second: false,
                            of: Some(self.state.prey(seat)),
                        }),
                }
                continue;
            }
            self.apply_card_effect(*e, &ctx, &mut in_play);
        }
        // Run `SearchStore` before contesting; `finish_store_search` contests
        // (ANK 20221028).
        let search = def.modes[play.mode as usize]
            .effects
            .iter()
            .find_map(|e| match *e {
                Effect::SearchStore { n, filter, from } => Some((n, filter, from)),
                _ => None,
            });
        match (in_play, search) {
            (Some(card), Some((left, filter, from))) => {
                self.interrupts.push(crate::draws::Interrupt::StoreSearch {
                    seat,
                    card,
                    left,
                    filter,
                    from,
                })
            }
            (Some(id), None) => self.enter_library_contest(id),
            (None, _) => {}
        }
        in_play
    }

    /// Equip from hand; `SwapsEquipmentFromPrey` checks prey's hand instead
    /// (PIB 20150105-2; owner 2026-11-02, LSJ 20080702-4).
    pub(crate) fn equip_from_hand(
        &mut self,
        seat: SeatId,
        minion: MinionId,
        play: PlayCtx,
    ) -> Option<CardId> {
        let swaps = self.state.printed_mod(
            minion,
            cards::Stat::SwapsEquipmentFromPrey,
            crate::state::PrintedCtx::default(),
        ) > 0;
        if swaps {
            self.peek(seat, self.state.prey(seat));
            if !self.prey_equipment(seat, minion).is_empty() {
                self.interrupts
                    .push(crate::draws::Interrupt::SwapEquipFromPrey { seat, minion, play });
                return None;
            }
        }
        let id = self.put_equipment(seat, minion, play);
        // Trigger `MaySecondCopyFromHandOrAsh` on any hand equip
        // (LSJ 20100421).
        if cards::lookup(play.card).is_some_and(|d| {
            d.modes[play.mode as usize]
                .effects
                .contains(&Effect::MaySecondCopyFromHandOrAsh)
        }) {
            self.interrupts
                .push(crate::draws::Interrupt::SecondCopyOnto {
                    seat,
                    minion,
                    card: play.card,
                });
        }
        id
    }

    pub(crate) fn prey_equipment(&self, seat: SeatId, on: MinionId) -> Vec<u16> {
        let prey = self.state.prey(seat);
        let st = &self.state;
        use crate::library::Label;
        // A second vehicle, its limit no requirement.
        let vehicle = st.cards.iter().any(|c| {
            c.present()
                && c.host == Some(on)
                && LIBRARY[c.card as usize].labels.contains(&Label::Vehicle)
        });
        let mut names: Vec<u16> = self.state.seats[prey.index()]
            .hand
            .iter()
            .copied()
            .filter(|&c| {
                let lib = &LIBRARY[c as usize];
                lib.types.contains(&crate::library::CardType::Equipment)
                    && !(vehicle && lib.labels.contains(&Label::Vehicle))
            })
            .collect();
        names.sort_unstable();
        names.dedup();
        names
    }

    /// Prompt for `Terms::XConvictions` on non-played equipment
    /// (RTR 20111202).
    pub(crate) fn ask_x_convictions(&mut self, seat: SeatId, minion: MinionId, id: Option<CardId>) {
        let Some(id) = id else { return };
        let (card, mode) = (
            self.state.cards[id.index()].card,
            self.state.cards[id.index()].mode,
        );
        let x = cards::lookup(card).is_some_and(|d| {
            matches!(
                d.modes[mode as usize].terms,
                Some(cards::Terms::XConvictions)
            )
        });
        if x {
            self.interrupts.push(crate::draws::Interrupt::XConvictions {
                seat,
                minion,
                card: id,
            });
        }
    }

    /// Check stored equipment at `i` for `acting` at its highest met version
    /// (assumes equipment versions share cost; otherwise check per version).
    pub(crate) fn stored_equip(
        &self,
        seat: SeatId,
        acting: MinionId,
        src: CardId,
        i: u8,
    ) -> Option<PlayCtx> {
        let c = &self.state.cards[src.index()];
        let card = c
            .stored
            .to_cards()
            .get(i as usize)
            .copied()
            .filter(|_| c.present())?;
        let ctx = PlayCtx {
            mode: self.equip_version(acting, card),
            ..found_play(seat, acting, card, c.stored.copy(i as usize))
        };
        (self.equip_requirements_met(acting, card) && self.payable_with_potential(&ctx, true))
            .then_some(ctx)
    }

    /// Whether `m` meets requirements to equip `card` (spec §1.13).
    pub(crate) fn equip_requirements_met(&self, m: MinionId, card: u16) -> bool {
        self.equip_requirements_met_by(m, card, false)
    }

    /// Like `equip_requirements_met`; `uncontested` skips unique check.
    pub(crate) fn equip_requirements_met_by(
        &self,
        m: MinionId,
        card: u16,
        uncontested: bool,
    ) -> bool {
        let st = &self.state;
        let lib = &LIBRARY[card as usize];
        is_equipment(card)
            && (uncontested || !st.controls_unique_copy(st.minions[m.index()].owner, card))
            && (lib.clans.is_empty()
                || st.clan_or_creed(m).is_some_and(|c| lib.clans.contains(&c)))
            && lib.path.is_none_or(|p| st.follows(m, p))
            && !lib.modes.is_empty()
            && cards::has_disciplines(st, m, card, 0)
            // Actor sect/title/vampire requirements apply on found/stored
            // equips (ANK 20180817).
            && cards::lookup(card).is_none_or(|d| {
                let owner = st.minions[m.index()].owner;
                d.modes[0].requires.iter().all(|&r| {
                    !matches!(
                        r,
                        cards::Requirement::ActorTitleIn(_)
                            | cards::Requirement::ActorSectIn(_)
                            | cards::Requirement::ActorVampire
                    ) || cards::holds(r, st, owner, Some(m), None, None, None, None, false)
                })
            })
            && st.can_hold(m, card, &[])
            && !self.once_played_out(card)
    }

    /// Build library-search options: distinct payable equipment (PIB 20121028)
    /// or matching `to_hand` cards.
    pub(crate) fn search_request(
        &self,
        minion: MinionId,
        equip: &[cards::CardFilter],
        to_hand: Option<cards::CardFilter>,
        free: bool,
        hand: bool,
    ) -> DecisionRequest {
        let st = &self.state;
        let seat = self.acting_seat();
        // By card, not by position: the order of the library is hidden.
        let found = crate::state::distinct(&st.seats[seat.index()].library, |c| {
            if let Some(filter) = to_hand {
                return filter.matches(c);
            }
            // Payable with the reductions it could take once chosen
            // (TOM 19960130).
            equip.iter().all(|f| match *f {
                cards::CardFilter::PoolCostAtMost(n) => {
                    crate::library::LIBRARY[c as usize].pool_cost != crate::library::Cost::X
                        && st.effective_card_cost(seat, Some(minion), c, 0).0 <= n as i32
                }
                _ => f.matches(c),
            }) && self.equip_requirements_met(minion, c)
                && (free
                    || self.payable_with_potential(
                        &found_play(seat, minion, c, crate::copies::CopyId::NONE),
                        false,
                    ))
        });
        let mut options = vec![Choice::Pass];
        options.extend(found.into_iter().map(Choice::FindCard));
        if hand {
            let held = crate::state::distinct(&st.seats[seat.index()].hand, |c| {
                self.equip_requirements_met(minion, c)
                    && self.payable_with_potential(
                        &found_play(seat, minion, c, crate::copies::CopyId::NONE),
                        false,
                    )
            });
            options.extend(
                held.into_iter()
                    .map(|card| Choice::EmployFromHand { card, mode: 0 }),
            );
        }
        DecisionRequest::new(seat, WindowLabel::LibrarySearch, options)
    }

    pub(crate) fn search_apply(
        &mut self,
        minion: MinionId,
        to_hand: Option<(cards::CardFilter, bool)>,
        free: bool,
        hand: bool,
        choice: &Choice,
    ) {
        let seat = self.acting_seat();
        match *choice {
            // From the hand: the library not searched, not shuffled.
            Choice::EmployFromHand { card, .. } if hand => {
                let s = &mut self.state.seats[seat.index()];
                let k = s
                    .hand
                    .iter()
                    .position(|&c| c == card)
                    .expect("found card in the hand");
                let (_, copy) = s.hand.take(k);
                self.equip_found_with_terms(found_play(seat, minion, card, copy));
                return;
            }
            Choice::FindCard(card) if to_hand.is_some() => {
                if to_hand.is_some_and(|(_, shown)| shown) {
                    self.reveal(seat, card, false);
                }
                let s = &mut self.state.seats[seat.index()];
                let k = s
                    .library
                    .iter()
                    .rposition(|&c| c == card)
                    .expect("found card in the library");
                let (_, copy) = s.library.take(k);
                s.hand.put(card, copy);
            }
            // Shuffle library, then choose version and cost reductions
            // (TOM 19960130).
            Choice::FindCard(card) => {
                let library = &mut self.state.seats[seat.index()].library;
                let k = library
                    .iter()
                    .rposition(|&c| c == card)
                    .expect("found card in the library");
                let (_, copy) = library.take(k);
                self.shuffle_library(seat);
                let ctx = found_play(seat, minion, card, copy);
                if free {
                    let versions = self.equip_versions(minion, card);
                    let then = crate::plays::CostThen::EquipFree;
                    self.found_version(ctx, versions, then, Some(Flow::Action));
                } else {
                    self.equip_found_with_terms(ctx);
                }
                return;
            }
            Choice::Pass => {}
            other => unreachable!("illegal search choice {other:?}"),
        }
        self.shuffle_library(seat);
        self.after_resolution();
    }

    /// Convert held vampire on `id` into an enslaved Gargoyle of its capacity
    /// and its creator's sect.
    pub(super) fn recruit_gargoyle(&mut self, id: crate::state::CardId, master: MinionId) {
        let seat = self.state.card_controller(id);
        let c = &mut self.state.cards[id.index()];
        if !c.in_play {
            return;
        }
        let Some((v, vcopy, vowner)) = c.held_vampire.take() else {
            return;
        };
        let (card, by) = (c.card, c.by);
        self.state.seats[vowner.index()]
            .removed_crypt
            .put(v, vcopy.0);
        let cap = crate::crypt::CRYPT[v as usize].capacity.clamp(1, 11);
        let born = &crate::state::RECRUITED_GARGOYLES[cap as usize - 1];
        let sect = by
            .and_then(|b| self.state.sect_of(b))
            .or_else(|| self.state.sect_of(master))
            .unwrap_or(crate::crypt::Sect::Independent);
        let m = MinionId(self.state.minions.len() as u32);
        self.state.minions.push(crate::state::Minion {
            slave_of: self.state.minions[master.index()].clan(),
            ..crate::state::Minion::new(
                seat,
                crate::state::MinionKind::Created {
                    card,
                    id,
                    clan: Some("Gargoyle"),
                    sect,
                    born,
                },
                0,
            )
        });
        self.state.cards[id.index()].body = Some(m);
        self.entered_play_riders(m);
    }

    /// Put named master Discipline in play as a 1-cap fledgling tethered to
    /// `sire` (LSJ 20100221), discarding and replacing the rest of hand.
    pub(super) fn fledgling_from_named_master(
        &mut self,
        seat: SeatId,
        sire: MinionId,
        card: Option<u16>,
    ) {
        let Some(card) = card else {
            return;
        };
        let z = &mut self.state.seats[seat.index()];
        let taken = if let Some(i) = z.hand.iter().position(|&c| c == card) {
            Some(z.hand.take(i))
        } else {
            z.ash.iter().position(|&c| c == card).map(|i| z.ash.take(i))
        };
        let Some((card, copy)) = taken else {
            return;
        };
        let clan = self.state.minions[sire.index()].clan();
        let sect = self
            .state
            .sect_of(sire)
            .unwrap_or(crate::crypt::Sect::Independent);
        let (m, _) = self.created_vampire_from_card(seat, card, copy, clan, sect);
        self.state.minions[m.index()].tethered_to = Some(sire);
        self.entered_play_riders(m);
        let z = &mut self.state.seats[seat.index()];
        let n = z.hand.len();
        while let Some((c, copy)) = z.hand.take_top() {
            z.to_ash(c, copy);
        }
        self.replace(seat, n, None);
    }

    /// Create a 0-blood 1-capacity vampire from a master Discipline card
    /// (none if no `DisciplineLevel`, LSJ 20100422).
    pub(crate) fn created_vampire_from_card(
        &mut self,
        seat: SeatId,
        card: u16,
        copy: crate::copies::CopyId,
        clan: Option<&'static str>,
        sect: crate::crypt::Sect,
    ) -> (MinionId, CardId) {
        let tag = cards::lookup(card)
            .and_then(|d| {
                d.modes[0].effects.iter().find_map(|e| match e {
                    Effect::Layer(cards::Modifier::DisciplineLevel(t)) => Some(*t),
                    _ => None,
                })
            })
            .unwrap_or("");
        let born = crate::state::fledgling(tag);
        let id = self.enter_play(crate::state::CardInPlay::entering(
            card, copy, seat, None, 0,
        ));
        let m = MinionId(self.state.minions.len() as u32);
        self.state.minions.push(crate::state::Minion::new(
            seat,
            crate::state::MinionKind::Created {
                card,
                id,
                clan,
                sect,
                born,
            },
            0,
        ));
        self.state.cards[id.index()].body = Some(m);
        (m, id)
    }

    /// Extra X pool cost for archetype `card` (copies on own minions).
    fn archetype_copies(&self, seat: SeatId, card: u16) -> i32 {
        let st = &self.state;
        st.cards
            .iter()
            .filter(|c| {
                c.present()
                    && LIBRARY[c.card as usize].name == LIBRARY[card as usize].name
                    && c.host.is_some_and(|h| st.minions[h.index()].owner == seat)
            })
            .count() as i32
    }

    pub(crate) fn archetype_search_request(&self, minion: MinionId) -> DecisionRequest {
        let st = &self.state;
        let seat = self.acting_seat();
        let found = crate::state::distinct(&st.seats[seat.index()].library, |c| {
            let lib = &LIBRARY[c as usize];
            lib.types.contains(&crate::library::CardType::Master)
                && lib.labels.contains(&crate::library::Label::Archetype)
                && cards::lookup(c).is_some_and(|d| {
                    d.modes[0]
                        .target
                        .is_none_or(|spec| self.minion_target_qualifies(seat, spec, None, minion))
                })
                && st.seats[seat.index()].pool
                    >= cards::pool_cost(st, seat, c, Target::Minion(minion))
                        + self.archetype_copies(seat, c)
        });
        let mut options = vec![Choice::Pass];
        options.extend(found.into_iter().map(Choice::FindCard));
        DecisionRequest::new(seat, WindowLabel::LibrarySearch, options)
    }

    pub(crate) fn archetype_search_apply(&mut self, minion: MinionId, choice: &Choice) {
        let seat = self.acting_seat();
        if let Choice::FindCard(card) = *choice {
            let library = &mut self.state.seats[seat.index()].library;
            let k = library
                .iter()
                .rposition(|&c| c == card)
                .expect("found card in the library");
            let (card, copy) = library.take(k);
            let pool = cards::pool_cost(&self.state, seat, card, Target::Minion(minion))
                + self.archetype_copies(seat, card);
            let found = Cause::Cost(crate::notes::Source::Played { card, copy });
            self.caused(found, |e| e.state.seats[seat.index()].lose_pool(pool));
            let c = crate::state::CardInPlay::entering(card, copy, seat, Some(minion), 0);
            self.place_now(c, crate::plays::ModeLayers::Push, false);
            self.others_master_draws_for(seat, card);
            self.shuffle_library(seat);
            if pool > 0 && self.state.seats[seat.index()].pool <= 0 && self.acting_pool_out(seat) {
                return;
            }
        } else {
            self.shuffle_library(seat);
        }
        self.after_resolution();
    }

    /// Search library for payable cards matching `filters`, ignoring
    /// requirements (ANK 20200810) except own unique copies (spec §1.13).
    pub(crate) fn in_play_search_request(
        &self,
        filters: &'static [cards::CardFilter],
    ) -> DecisionRequest {
        let st = &self.state;
        let seat = self.acting_seat();
        let found = crate::state::distinct(&st.seats[seat.index()].library, |c| {
            filters.iter().any(|f| f.matches(c))
                && st.seats[seat.index()].pool >= cards::pool_cost(st, seat, c, Target::None)
                && !(LIBRARY[c as usize]
                    .labels
                    .contains(&crate::library::Label::Unique)
                    && st
                        .copies_in_play(c)
                        .iter()
                        .any(|&id| st.card_controller(id) == seat))
        });
        let mut options = vec![Choice::Pass];
        options.extend(found.into_iter().map(Choice::FindCard));
        DecisionRequest::new(seat, WindowLabel::LibrarySearch, options)
    }

    pub(crate) fn in_play_search_apply(&mut self, choice: &Choice) {
        let seat = self.acting_seat();
        if let Choice::FindCard(card) = *choice {
            let library = &mut self.state.seats[seat.index()].library;
            let k = library
                .iter()
                .rposition(|&c| c == card)
                .expect("found card in the library");
            let (card, copy) = library.take(k);
            let pool = cards::pool_cost(&self.state, seat, card, Target::None);
            let found = Cause::Cost(crate::notes::Source::Played { card, copy });
            self.caused(found, |e| e.state.seats[seat.index()].lose_pool(pool));
            let c = crate::state::CardInPlay::entering(card, copy, seat, None, 0);
            if let Some(id) = self.place_now(c, crate::plays::ModeLayers::Push, false) {
                self.enter_library_contest(id);
            }
            self.others_master_draws_for(seat, card);
            self.shuffle_library(seat);
            if pool > 0 && self.state.seats[seat.index()].pool <= 0 && self.acting_pool_out(seat) {
                return;
            }
        } else {
            self.shuffle_library(seat);
        }
        self.after_resolution();
    }

    pub(crate) fn equip_found_candidates(
        &self,
        seat: SeatId,
        card: u16,
        copy: crate::copies::CopyId,
    ) -> Vec<MinionId> {
        self.state
            .minions_of(seat)
            .filter(|&m| {
                self.state.minions[m.index()].ready()
                    && self.equip_requirements_met(m, card)
                    && self.payable_with_potential(&found_play(seat, m, card, copy), true)
            })
            .collect()
    }

    /// Bitmask of equip modes of `card` whose Disciplines `m` meets (falls
    /// back to basic mode 0; LSJ 20080803).
    pub(crate) fn equip_versions(&self, m: MinionId, card: u16) -> u16 {
        let met = cards::lookup(card).map_or(0, |def| {
            (0..def.modes.len())
                .filter(|&mi| {
                    (mi == 0 || cards::library_mode(card, mi) != cards::library_mode(card, mi - 1))
                        && def.modes[mi]
                            .effects
                            .contains(&Effect::DeclareAction(ActionKind::Equip))
                        && cards::has_disciplines(&self.state, m, card, mi)
                })
                .fold(0u16, |bits, mi| bits | 1 << mi)
        });
        met.max(1)
    }

    fn equip_version(&self, m: MinionId, card: u16) -> u8 {
        (15 - self.equip_versions(m, card).leading_zeros()) as u8
    }

    /// Prompt version and cost reductions for found equipment (TOM 19960130).
    pub(crate) fn equip_found_with_terms(&mut self, ctx: PlayCtx) {
        let versions = self.equip_versions(ctx.actor.expect("equipping minion"), ctx.card);
        // `EquipFound` never resumes `Flow::Action`, but `phase()` reads it
        // for the current phase.
        let resume = Some(Flow::Action);
        self.found_version(ctx, versions, crate::plays::CostThen::EquipFound, resume);
    }

    pub(crate) fn equip_found(&mut self, ctx: PlayCtx) {
        let found = crate::notes::Source::Played {
            card: ctx.card,
            copy: *ctx.copy,
        };
        self.caused(Cause::Cost(found), |e| e.equip_found_now(ctx))
    }

    fn equip_found_now(&mut self, ctx: PlayCtx) {
        let (seat, card) = (ctx.seat, ctx.card);
        let minion = ctx.actor.expect("equipping minion");
        let mut pool = cards::pool_cost(&self.state, seat, card, Target::Minion(minion));
        let mut blood = cards::blood_cost(&self.state, card, 0);
        if ctx.half_cost {
            (pool, blood) = (pool / 2, blood / 2);
        }
        let discount = self.state.equip_discount(minion, card);
        crate::plays::reduce(&mut pool, &mut blood, discount);
        // Apply `ash_cost_adjust` (+pool from own ash, -cost from other's).
        match self.action.as_ref().map_or(0, |a| a.ash_cost_adjust) {
            k if k > 0 => pool += k as i32,
            k if k < 0 => crate::plays::reduce(&mut pool, &mut blood, k.unsigned_abs()),
            _ => {}
        }
        // Apply announced card cost reducer (spec §1.8.2).
        let reduced = self.reducer_off(&ctx, &mut pool, &mut blood);
        let (pool, blood) = self.pay_named_discounts(&ctx, pool, blood);
        // Ash-pick unpayable costs return the card and fizzle short (ANK
        // 20210124); non-ash equips pay pool even if that ousts (RTR
        // 19941109).
        if let Some((from, _)) = self.action.as_ref().and_then(|a| a.ash_pick) {
            if self.state.seats[seat.index()].pool < pool
                || self.state.minions[minion.index()].blood < blood
            {
                self.state.seats[from.index()].to_ash(card, *ctx.copy);
                let a = self.action.take().expect("action");
                return self.fizzle_short(a, blood, pool);
            }
        }
        if reduced {
            self.spend_reducer(&ctx);
        }
        let s = &mut self.state.seats[seat.index()];
        s.set_pool((s.pool - pool).max(0));
        self.state.burn_blood(minion, blood);
        let id = self.put_equipment(seat, minion, ctx);
        self.ask_x_convictions(seat, minion, id);
        if !(pool > 0 && self.state.seats[seat.index()].pool == 0 && self.acting_pool_out(seat)) {
            self.after_resolution();
        }
    }

    pub(crate) fn exchange_request(&self, ash: Option<u16>) -> DecisionRequest {
        let seat = self.acting_seat();
        let s = &self.state.seats[seat.index()];
        let a = self.action.as_ref().expect("action");
        let filter = a
            .card
            .and_then(|p| cards::lookup(p.card).map(|d| d.modes[p.mode as usize].effects))
            .unwrap_or_else(|| self.granted_effects(a))
            .iter()
            .find_map(|e| match *e {
                Effect::ExchangeHandForAsh(f) => Some(f),
                _ => None,
            })
            .unwrap_or(cards::CardFilter::Any);
        let options = match ash {
            None => crate::state::distinct(&s.ash, |c| filter.matches(c))
                .into_iter()
                .map(Choice::FindCard)
                .collect(),
            Some(_) => self.discard_choices(seat),
        };
        DecisionRequest::new(seat, WindowLabel::ActionExchange, options)
    }

    pub(super) fn exchange_named(&mut self, seat: SeatId, (ash, held): (u16, u16)) {
        let s = &mut self.state.seats[seat.index()];
        let from_ash = s.ash.iter().position(|&c| c == ash);
        let from_hand = s.hand.iter().position(|&c| c == held);
        if let (Some(i), Some(j)) = (from_ash, from_hand) {
            let (_, ash_copy) = s.ash.take(i);
            let (_, copy) = s.hand.take(j);
            s.to_ash(held, copy);
            s.hand.put(ash, ash_copy);
        }
    }

    pub(crate) fn exchange_apply(&mut self, ash: Option<u16>, choice: &Choice) {
        let seat = self.acting_seat();
        match (ash, *choice) {
            (None, Choice::FindCard(card)) => self.flow = Flow::Exchange { ash: Some(card) },
            (Some(card), Choice::Discard(i)) => {
                let held = self.state.seats[seat.index()].hand[i as usize];
                self.action.as_mut().expect("action").exchange = Some((card, held));
                self.flow = Flow::Action;
            }
            (_, other) => unreachable!("illegal exchange choice {other:?}"),
        }
    }
}
