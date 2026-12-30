//! Action resolution (`Engine::succeed`), void/fizzle checks, and completion.

use super::{
    found_play, is_equipment, names_ash_referendum, names_referendum, ActionCtx, ActionState,
    Outcome, QueuedCombat, Rider,
};
use crate::cards::families::Granted;
use crate::cards::{self, Effect, Hook, PlayCtx, Stat, Target};
use crate::decision::ActionKind;
use crate::game::{Engine, Flow};
use crate::ids::{MinionId, SeatId};
use crate::library::LIBRARY;
use crate::notes::Cause;
use crate::plays::{By, HookAt};
use crate::referendum::RefKind;
use crate::state::{ActionId, CardId, CardInPlay, Release};

impl Engine {
    /// Live sect/title check (ANK 20210124, advanced rules §5.9.3): fizzles
    /// if lapsed, keeping "plays as" holds, met-once keys, and
    /// vampire-playing allies.
    fn card_traits_lapsed(&self, a: &ActionCtx) -> bool {
        let st = &self.state;
        let m = a.acting;
        let Some(play) = a.card else {
            return false;
        };
        if st.minions[m.index()].is_ally() || play.as_prince {
            return false;
        }
        let mode = &cards::lookup(play.card).expect("definition").modes[play.mode as usize];
        mode.requires.iter().any(|&r| {
            matches!(
                r,
                cards::Requirement::ActorSectIn(_) | cards::Requirement::ActorTitleIn(_)
            ) && !cards::plays_as_sect_or_title(st, m, r, Some((play.card, play.mode)))
                && !cards::met_once_for_card(st, m, play.card, r)
                && (cards::title_dormant_as_camarilla(st, m, mode, r)
                    || !cards::holds(
                        r,
                        st,
                        a.seat,
                        Some(m),
                        Some(&play),
                        Some(a),
                        None,
                        None,
                        false,
                    ))
        })
    }

    /// "Your prey" read as the action resolves (owner
    /// corrected, 124.42): a seat target chosen as the prey becomes the
    /// acting Methuselah's prey now, the first one ousted.
    fn reread_prey_target(&self, a: &mut ActionCtx) {
        if a.slot_steal.is_some() {
            return;
        }
        let prey = self.state.prey(a.seat);
        let is_prey = |spec: Option<cards::TargetSpec>| {
            spec.is_some_and(|s| s.filter.contains(&cards::Requirement::TargetPrey))
        };
        match (a.kind, a.card.as_mut(), a.source, a.ability) {
            (ActionKind::Card, Some(play), _, _) => {
                let mode = &cards::lookup(play.card).expect("definition").modes[play.mode as usize];
                if matches!(play.target, Target::Seat(t) if t != prey)
                    && is_prey(mode.target)
                    && mode.terms != Some(cards::Terms::PreySlot)
                {
                    play.target = Target::Seat(prey);
                }
            }
            (ActionKind::Ability, _, Some(src), Some(ability))
                if matches!(a.target, Target::Seat(t) if t != prey)
                    && is_prey(src.mode(&self.state, ability).target)
                    && src.mode(&self.state, ability).terms != Some(cards::Terms::PreySlot) =>
            {
                a.target = Target::Seat(prey);
            }
            _ => {}
        }
    }

    /// The action's target lost (every target, where it has several) or
    /// its effect prevented by resolution: ANK 20210124's causes 1/ and
    /// 2/ of a fizzle, read before anything is paid.
    fn resolution_void(&self, a: &ActionCtx) -> bool {
        let st = &self.state;
        let acting = a.acting;
        let on_acting = |c: CardId| {
            let card = &st.cards[c.index()];
            card.present() && card.host == Some(acting)
        };
        let torpid = |t: Option<MinionId>| {
            let v = &st.minions[t.expect("target").index()];
            v.present() && v.in_torpor
        };
        match a.kind {
            // Target ousted (cost of a cancel, LSJ 20050607) or granting
            // card gone (RTR 19960221).
            ActionKind::Bleed => {
                st.seats[a.bleed_target.expect("bleed target").index()].ousted
                    || matches!(a.source, Some(cards::AbilitySource::Card(c)) if !on_acting(c))
            }
            // A Red List minion no longer, its mark moot (rulebook "Red
            // List": "a marked Red List minion", read live).
            ActionKind::RedListHunt => a
                .torpor_target
                .is_some_and(|t| !st.minions[t.index()].ready() || !st.is_red_list(t)),
            ActionKind::BecomeAnarch => !st.may_become_anarch(acting),
            // Out of torpor already (ANK 20220218, 20181107).
            ActionKind::LeaveTorpor => !st.minions[acting.index()].in_torpor,
            ActionKind::Rescue => !torpid(a.torpor_target),
            // Target filter read live (ANK 20210124).
            ActionKind::Diablerie => {
                !torpid(a.torpor_target) || a.card.is_some() && self.card_void(a)
            }
            ActionKind::BurnImbued => {
                let v = &st.minions[a.torpor_target.expect("imbued target").index()];
                !(v.present() && v.incapacitated)
            }
            ActionKind::Employ | ActionKind::Recruit => {
                matches!(a.card.expect("action card").target, Target::Minion(t)
                    if t != acting && !st.minions[t.index()].present())
            }
            // No longer holdable or host minion gone (rules-digest D1).
            ActionKind::Equip => {
                let play = a.card.expect("equipment card");
                let onto = cards::lookup(play.card).is_some_and(|d| {
                    d.modes[play.mode as usize]
                        .effects
                        .contains(&Effect::EquipOntoTarget)
                });
                match play.target {
                    Target::Minion(t) if onto && t != acting => !st.minions[t.index()].present(),
                    _ => !st.can_hold(acting, play.card, &[]),
                }
            }
            // A second copy of the name (rulebook "Appendix: Imbued
            // Rules" 3).
            ActionKind::Power => {
                let name = LIBRARY[a.card.expect("power card").card as usize].name;
                st.holds_a(acting, cards::Holding::Named(name))
            }
            // Source left, or named/stored equipment read at resolution.
            ActionKind::EquipFound => {
                let stored = self
                    .granted_effects(a)
                    .iter()
                    .any(|e| matches!(e, Effect::EquipStored(_)));
                let c = &st.cards[a.source.expect("source").card().index()];
                a.ash_pick.is_none() && !stored && !(c.present() && c.bearer() == Some(acting))
            }
            ActionKind::Card => self.card_void(a),
            ActionKind::BurnCard => {
                self.granted_effects(a).contains(&Effect::BurnEdge)
                    && !st.seats[a.seat.index()].has_edge
            }
            ActionKind::StealCard => {
                let src = a.source.expect("source").card();
                let c = &st.cards[src.index()];
                !c.present()
                    || c.host.is_some() && !(st.can_hold(acting, c.card, &[]) && !st.pinned(src))
            }
            ActionKind::Ability => self.ability_void(a),
            _ => false,
        }
    }

    /// Political action's first term has no legal choice left
    /// (LSJ 20100129), read before its cost (owner, ANK 20210124).
    fn political_void(&self) -> bool {
        let a = self.action.as_ref().expect("action context");
        let effects = match a.card {
            Some(play) => {
                cards::lookup(play.card).expect("definition").modes[play.mode as usize].effects
            }
            None => self.granted_effects(a),
        };
        effects.iter().any(|e| match e {
            Effect::CallReferendum(r) => self.terms_unchoosable(a.seat, r),
            _ => false,
        })
    }

    /// Action card's target no longer legal (LSJ 20020725, PIB 20121031),
    /// required effect state gone, or vampire no longer in torpor.
    fn card_void(&self, a: &ActionCtx) -> bool {
        let seat = a.seat;
        let play = a.card.expect("action card");
        let mode = &cards::lookup(play.card).expect("definition").modes[play.mode as usize];
        if a.from_torpor && !self.state.minions[a.acting.index()].in_torpor {
            return true;
        }
        // Target ally immune to required disciplines fizzles the action.
        if let Target::Minion(t) = play.target {
            if self.state.borne(t).any(|l| {
                matches!(l.modifier, cards::Modifier::NoEffectFromActionsRequiring(ds)
                    if ds.iter().any(|d| a.requires_discipline(&self.state, d)))
            }) {
                return true;
            }
        }
        let qualifies = |spec: cards::TargetSpec, m: MinionId| {
            self.state.minions[m.index()].present()
                && spec.filter.iter().all(|&r| {
                    cards::holds_for_minion(r, &self.state, seat, None, Some(a.acting), m, None)
                })
        };
        // "Up to two": one legal target suffices (ANK 20210124).
        let second = matches!(
            mode.terms,
            Some(cards::Terms::OptionalSecondTarget { .. } | cards::Terms::SecondTarget { .. })
        )
        .then_some(play.picks[0])
        .flatten();
        let target_ok = match (mode.target, play.target) {
            (Some(spec), Target::Minion(m)) => {
                qualifies(spec, m) || second.is_some_and(|p| qualifies(spec, p))
            }
            (Some(spec), t) => self.target_still_qualifies(seat, spec, a, t),
            (None, _) => true,
        }
            // Burned Edge no longer controlled (spec §5.8.1).
            && (!mode.effects.contains(&Effect::BurnEdge)
                || self.state.seats[seat.index()].has_edge)
            // Copy to discard gone (spec §3.1.1).
            && mode.effects.iter().all(|e| match e {
                Effect::DiscardNamedFromHand(name) => self.state.seats[seat.index()]
                    .hand
                    .iter()
                    .any(|&c| crate::library::LIBRARY[c as usize].name == *name),
                _ => true,
            })
            // Each ready minion a target (LSJ 20071024; ANK 20210124 1/).
            && mode.effects.iter().all(|e| match (e, play.target) {
                (Effect::DamageEachReadyMinionOfTargetSeat(_), Target::Seat(t)) => self
                    .state
                    .minions_of(t)
                    .any(|m| self.state.minions[m.index()].ready() && self.state.may_direct_at(a.acting, m)),
                _ => true,
            })
            // Named ash heap card gone (D1).
            && (!matches!(mode.terms, Some(cards::Terms::AnyAshPick(_)))
                || play.ash.is_some_and(|(s, c)| {
                    let heap = &self.state.seats[s.index()];
                    if play.ash_crypt {
                        heap.ash_crypt.contains(&c)
                    } else {
                        heap.ash.contains(&c)
                    }
                }))
            // Named ash heap card gone (D1).
            && (mode.terms != Some(cards::Terms::HoldCardOfTarget)
                || play
                    .ash
                    .is_some_and(|(s, c)| self.state.seats[s.index()].ash.contains(&c)))
            // Every pick gone or no longer qualifying (ANK 20210124; rules-qa
            // 117.3); none picked, a legal no-op (D14).
            && match mode.terms {
                Some(cards::Terms::XMinionPicks {
                    filter, one_exempt, ..
                }) => {
                    let spec = cards::TargetSpec {
                        kind: cards::TargetKind::Minion,
                        filter,
                    };
                    let mut picks = play.picks.iter().flatten().peekable();
                    picks.peek().is_none()
                        || picks.any(|&p| {
                            qualifies(spec, p)
                                || one_exempt
                                    && self.state.minions[p.index()].present()
                                    && self.state.minions[p.index()].is_vampire()
                        })
                }
                Some(cards::Terms::MinionPicks { filter, .. }) => {
                    let spec = cards::TargetSpec {
                        kind: cards::TargetKind::Minion,
                        filter,
                    };
                    play.picks.iter().flatten().any(|&p| qualifies(spec, p))
                }
                Some(cards::Terms::ChooseYoungerClan) => play.clan.is_some_and(|k| {
                    !self.state.younger_of_clan(k, a.acting, seat).is_empty()
                }),
                _ => true,
            }
            // Ash heap card gone (RTR 19980928).
            && (mode.terms != Some(cards::Terms::OwnAshMinionCardBurnedSinceLastTurn)
                || play.ash.is_some_and(|(s, c)| {
                    self.state
                        .ash_minion_cards_burned_since_last_turn(s)
                        .contains(&c)
                }))
            // Target ash heap vampire gone (rules-qa 117.3).
            && (mode.terms != Some(cards::Terms::AnyAshUniqueVampireWithBlood)
                || play
                    .ash
                    .is_some_and(|(s, c)| self.state.seats[s.index()].ash_crypt.contains(&c)))
            && (mode.terms != Some(cards::Terms::OwnAshVampire)
                || play
                    .ash
                    .is_some_and(|(s, c)| self.state.seats[s.index()].ash_crypt.contains(&c)))
            && (!mode
                .effects
                .iter()
                .any(|e| matches!(e, Effect::ExchangeHandForAsh(_)))
                || a.exchange.is_some_and(|(ash, held)| {
                    self.state.seats[seat.index()].ash.contains(&ash)
                        && self.state.seats[seat.index()].hand.contains(&held)
                }));
        !target_ok
    }

    /// Granted action's target invalid (spec §3.4.1), granting equipment
    /// lost, or required ash pair, Edge, minion card, or counters gone.
    fn ability_void(&self, a: &ActionCtx) -> bool {
        let (seat, acting) = (a.seat, a.acting);
        let src = a.source.expect("source");
        let reader = src.player(&self.state);
        let spec = src.mode(&self.state, a.ability.expect("ability")).target;
        let qualifies = match (a.target, spec) {
            // Required attachment or source vampire still in play.
            (Target::Minion(t), Some(spec))
                if spec.filter.contains(&cards::Requirement::TargetIsHost) =>
            {
                let host = match src {
                    cards::AbilitySource::Card(c) => self.state.cards[c.index()]
                        .present()
                        .then_some(self.state.cards[c.index()].host)
                        .flatten()
                        .or(a.burned_source_host),
                    cards::AbilitySource::Vampire(v) => Some(v),
                };
                // Read against the acting minion, not `self`.
                self.minion_target_qualifies_by(seat, reader, spec, host, Some(acting), t)
            }
            (Target::Minion(t), Some(spec)) => {
                self.minion_target_qualifies_by(seat, reader, spec, Some(acting), None, t)
            }
            (t, Some(spec)) => self.target_still_qualifies(seat, spec, a, t),
            (_, None) => true,
        };
        // Granted action fizzles if equipment left bearer (RTR 19960221).
        let bearers =
            src.mode(&self.state, a.ability.expect("ability")).actor == cards::Actor::Host;
        let detached = match src {
            cards::AbilitySource::Card(c) => {
                let card = &self.state.cards[c.index()];
                bearers && is_equipment(card.card) && !(card.present() && card.host == Some(acting))
            }
            cards::AbilitySource::Vampire(_) => false,
        };
        let unpaired = self.granted_effects(a).iter().any(|e| {
            matches!(e, Effect::PreyAshPairHunt(_))
                && !a.ash_named.is_some_and(|c| {
                    let ash = &self.state.seats[self.state.prey(seat).index()].ash;
                    ash.iter().filter(|&&x| x == c).count() >= 2
                })
        });
        // Edge control read through resolution (rules-digest D13,
        // advanced rules §1.6.1).
        let edge_lost = src
            .mode(&self.state, a.ability.expect("ability"))
            .requires
            .contains(&cards::Requirement::HasEdge)
            && !self.state.seats[seat.index()].has_edge;
        // Required card, source, or counters gone (rules-qa 117.3).
        let raised = self
            .granted_effects(a)
            .iter()
            .any(|e| matches!(e, Effect::RaiseAshMinionRepresented(_)));
        let unraised = raised
            && (!a.ash_minion_named.is_some_and(|(s, c, crypt)| {
                let heap = &self.state.seats[s.index()];
                if crypt {
                    heap.ash_crypt.contains(&c)
                } else {
                    heap.ash.contains(&c)
                }
            }) || match src {
                cards::AbilitySource::Card(c) => {
                    let mode = src.mode(&self.state, a.ability.expect("ability"));
                    !self.state.cards[c.index()].present()
                        || !mode
                            .requires
                            .iter()
                            .all(|&r| cards::holds_for_card(r, &self.state, c, None))
                }
                cards::AbilitySource::Vampire(_) => false,
            });
        // Named exchange/ash/discipline objects gone fizzle unpaid
        // (ANK 20210124; rules-qa 117.3).
        let granted = self.granted_effects(a);
        let named_gone = granted.iter().any(|e| match *e {
            Effect::ExchangeHandForAsh(_) => !a.exchange.is_some_and(|(ash, held)| {
                self.state.seats[seat.index()].ash.contains(&ash)
                    && self.state.seats[seat.index()].hand.contains(&held)
            }),
            Effect::AllyFromAshLocked(_) => !a
                .ash_named
                .is_some_and(|c| self.state.seats[seat.index()].ash.contains(&c)),
            Effect::GainNamedDiscipline => !a
                .named_discipline
                .is_some_and(|d| self.state.others_superior_disciplines(acting).contains(&d)),
            Effect::EmployFromOwnAsh(of) => !a
                .ash_named
                .zip(a.ash_named_mode)
                .is_some_and(|(c, m)| self.ash_retainer_legal(seat, acting, c, m, of)),
            _ => false,
        });
        !qualifies || detached || unpaired || edge_lost || unraised || named_gone
    }

    /// Action surcharges paid before own cost (ANK 20210124), as far as
    /// each goes: short fizzles after own cost (ANK 20210124);
    /// last-pool ousts are held for the effect (`ActionCtx::oust_held`).
    fn pay_surcharges(&mut self, mut a: ActionCtx) -> (ActionCtx, bool) {
        let seat = a.seat;
        let mut short = false;
        // Toll surcharge paid first (spec §1.7; ANK 20210124).
        let toll = self.action_toll(a.acting, a.printed_ctx(&self.state, None));
        if toll > 0 {
            // Ally pays life, burning on its last (rules-qa 73.5).
            let acting = a.acting;
            if self.state.minions[acting.index()].blood < toll {
                self.pay_short(&mut a, toll);
                short = true;
            } else if self.state.minions[acting.index()].is_ally() {
                if self.paying(|e| e.state.burn_blood_or_life(acting, toll)) {
                    self.lifeless(acting);
                }
            } else {
                self.paying(|e| e.state.lose_blood(acting, toll));
                a.blood_cost += toll;
            }
        }
        // Blood/life surcharge paid with cost; short fizzles (ANK 20210124).
        if let Some(t) = a
            .directed_minion()
            .filter(|&t| self.state.minions[t.index()].owner != seat)
        {
            let borne: i32 = self
                .state
                .borne(t)
                .map(|l| match l.modifier {
                    cards::Modifier::DirectedAtBearerCostsBloodOrLife(k) => i32::from(k),
                    _ => 0,
                })
                .sum();
            let n = self.state.printed_mod(
                t,
                cards::Stat::TargetedCostsBlood,
                crate::state::PrintedCtx::default(),
            ) + borne;
            if n > 0 {
                let acting = a.acting;
                if self.state.minions[acting.index()].blood < n as u8 {
                    self.pay_short(&mut a, n as u8);
                    short = true;
                } else if self.paying(|e| e.state.burn_blood_or_life(acting, n as u8)) {
                    self.lifeless(acting);
                }
            }
        }
        // Live blood/life surcharge; unpayable fizzles (ANK 20210124).
        if let Some(bcan) = self
            .state
            .vampire_making_taxed()
            .filter(|_| a.makes_vampires(&self.state))
        {
            let acting = a.acting;
            if self.state.minions[acting.index()].blood < 1 {
                short = true;
            } else if self.caused(Cause::Cost(crate::notes::Source::Card(bcan)), |e| {
                e.state.burn_blood_or_life(acting, 1)
            }) {
                self.lifeless(acting);
            }
        }
        // Monster blood/life surcharge; one target suffices
        // (LSJ 20080809-2); unpayable fizzles (ANK 20210124).
        if let Some((n, lock)) = a
            .target_minions()
            .find_map(|t| self.state.targeted_monster_surcharge(t, seat))
            .filter(|_| self.state.is_monster(a.acting))
        {
            let acting = a.acting;
            if self.state.minions[acting.index()].blood < n {
                self.caused(Cause::Cost(crate::notes::Source::Card(lock)), |e| {
                    e.pay_short(&mut a, n)
                });
                short = true;
            } else if self.caused(Cause::Cost(crate::notes::Source::Card(lock)), |e| {
                e.state.burn_blood_or_life(acting, n)
            }) {
                self.lifeless(acting);
            }
        }
        // Younger vampire or ally surcharge; unpayable fizzles.
        let acting = a.acting;
        let small = |st: &crate::state::GameState, t: MinionId| {
            Some(st.small_targeters_cost(t, acting)).filter(|&n| n > 0)
        };
        if let Some(n) = a.target_minions().find_map(|t| small(&self.state, t)) {
            if self.state.minions[acting.index()].blood < n {
                self.pay_short(&mut a, n);
                short = true;
            } else if self.paying(|e| e.state.burn_blood_or_life(acting, n)) {
                self.lifeless(acting);
            }
        }
        // Blood-only surcharge, one target enough (LSJ 20080809-2);
        // unpayable fizzles (ANK 20210124).
        if let Some(n) = a
            .target_minions()
            .map(|t| self.state.targeted_surcharge(t, seat))
            .find(|&n| n > 0)
        {
            let acting = a.acting;
            if self.state.minions[acting.index()].is_ally() {
                short = true;
            } else if self.state.minions[acting.index()].blood < n {
                self.pay_short(&mut a, n);
                short = true;
            } else {
                self.paying(|e| e.state.lose_blood(acting, n));
                a.blood_cost += n;
            }
        }
        // Directed-action surcharge; own seat not directed (LSJ 20030214-2).
        if a.directed_seat(&self.state).is_some() {
            if let Some(t) = a.directed_minion() {
                // Per-card and clan surcharges stack (ANK 20180719-3).
                let on_card: i32 = self
                    .state
                    .borne(t)
                    .map(|l| match l.modifier {
                        cards::Modifier::DirectedAtBearerCostsPool { n, who }
                            if who.is(&self.state, t) =>
                        {
                            i32::from(n)
                        }
                        _ => 0,
                    })
                    .sum();
                let n = self.state.printed_mod(
                    t,
                    cards::Stat::DirectedAtCostsPool,
                    crate::state::PrintedCtx::default(),
                ) + on_card;
                if n > 0 {
                    let pool = self.state.seats[seat.index()].pool;
                    short |= pool < n;
                    self.paying(|e| e.state.seats[seat.index()].lose_pool(n.min(pool)));
                    self.note_pool_burned(seat);
                    a.oust_held |= self.state.seats[seat.index()].pool <= 0;
                }
            }
        }
        // Pool surcharge paid with surcharges (ANK 20210124), last
        // pool ousting with the effect (ANK 20220210).
        let n = self.state.printed_mod(
            a.acting,
            cards::Stat::ActionPoolCost,
            a.printed_ctx(&self.state, None),
        );
        if n > 0 {
            let pool = self.state.seats[seat.index()].pool;
            self.paying(|e| e.state.seats[seat.index()].lose_pool(n.min(pool)));
            self.note_pool_burned(seat);
            a.oust_held |= self.state.seats[seat.index()].pool <= 0;
        }
        (a, short)
    }

    fn pay_short(&mut self, a: &mut ActionCtx, blood: u8) {
        let acting = a.acting;
        let due = blood.min(self.state.minions[acting.index()].blood);
        if self.state.minions[acting.index()].is_ally() {
            if self.paying(|e| e.state.burn_blood_or_life(acting, due)) {
                self.lifeless(acting);
            }
        } else {
            self.paying(|e| e.state.lose_blood(acting, due));
            a.blood_cost += due;
        }
    }

    /// Action fizzles on unpayable cost, paying as far as each goes
    /// (ANK 20210124): blood, then pool, holding last-pool oust (owner).
    pub(super) fn fizzle_short(&mut self, mut a: ActionCtx, blood: u8, pool: i32) {
        self.pay_short(&mut a, blood);
        let seat = a.seat;
        self.mark_resolved(a.acting, a.kind);
        let pool = pool.min(self.state.seats[seat.index()].pool);
        if pool > 0 {
            self.paying(|e| e.state.seats[seat.index()].lose_pool(pool));
            if self.state.seats[seat.index()].pool == 0 {
                a.outcome = Some(Outcome::Fizzled);
                self.action = Some(a);
                if self.acting_pool_out(seat) {
                    return;
                }
                a = self.action.take().expect("action");
            }
        }
        self.fizzle(a)
    }

    fn fizzle(&mut self, mut a: ActionCtx) {
        a.outcome = Some(Outcome::Fizzled);
        self.action = Some(a);
        self.after_resolution();
    }

    /// The action reached resolution, whatever its outcome: open the
    /// after-resolution window (ANK 20220331); an ended action takes no
    /// more cards there (RTR 20180719), a failed one does (ANK 20221205).
    pub(crate) fn after_resolution(&mut self) {
        if self.release_held_oust() {
            return;
        }
        // Game ends at once once only one Methuselah remains (ANK 20220210).
        if self.state.living() <= 1 {
            self.flow = Flow::GameOver;
            return;
        }
        // Queued combat lost on failure (LSJ 20090826); runs on success
        // (ANK 20250613), fizzles included (LSJ 20090826).
        let successful = self
            .action
            .as_ref()
            .is_some_and(|a| matches!(a.outcome, Some(Outcome::Successful | Outcome::Fizzled)));
        if successful {
            let a = self.action.as_ref().expect("action context");
            let (m, hire) = (
                a.acting,
                matches!(a.kind, ActionKind::Recruit | ActionKind::Employ),
            );
            self.state.minions[m.index()].succeeded_this_turn = true;
            if hire {
                self.state.minions[m.index()].hired_this_turn = crate::state::Unhashed(true);
            }
            // Equipped card from any equip path (TOM 19960130).
            let st = &self.state;
            let mut equipped = Vec::new();
            let equip_action = a.is_equip_action(st);
            if equip_action {
                match (a.card, a.target) {
                    (Some(p), _)
                        if LIBRARY[p.card as usize]
                            .types
                            .contains(&crate::library::CardType::Equipment) =>
                    {
                        equipped.push(p.card)
                    }
                    (_, Target::Card(c)) if a.kind == ActionKind::EquipFrom => {
                        equipped.push(st.cards[c.index()].card)
                    }
                    _ => {}
                }
                for c in a.gotten_equipment(st) {
                    let card = st.cards[c.index()].card;
                    if !equipped.contains(&card) {
                        equipped.push(card);
                    }
                }
            }
            self.state.minions[m.index()]
                .equipped_this_turn
                .0
                .extend(equipped);
            if equip_action {
                self.state.minions[m.index()].equip_action_this_turn = crate::state::Unhashed(true);
            }
        }
        // Continuation runs on blocked actions (ANK 20250614), not
        // those ended early (LSJ 20090826).
        let blocked_lure = self.action.as_ref().is_some_and(|a| {
            a.queued_combat.is_some_and(|q| q.after_resolution)
                && a.outcome == Some(Outcome::Blocked)
                && !a.ended_early
        });
        if successful || blocked_lure {
            if self.yield_scenes
                && self.scene_ended
                && self
                    .action
                    .as_ref()
                    .is_some_and(|a| a.queued_combat.is_some())
            {
                self.defer_scene(crate::game::SceneResume::AfterResolutionCombat);
                return;
            }
            if let Some(q) = self.begin_queued_combat() {
                self.action
                    .as_mut()
                    .expect("action context")
                    .queued_at_resolution = Some(q);
                return;
            }
        }
        self.after_resolution_tail(successful);
    }

    pub(crate) fn resume_after_resolution_combat(&mut self) {
        let successful = self
            .action
            .as_ref()
            .is_some_and(|a| matches!(a.outcome, Some(Outcome::Successful | Outcome::Fizzled)));
        if let Some(q) = self.begin_queued_combat() {
            self.action
                .as_mut()
                .expect("action context")
                .queued_at_resolution = Some(q);
            return;
        }
        self.after_resolution_tail(successful);
    }

    fn after_resolution_tail(&mut self, successful: bool) {
        if let Some(a) = self
            .action
            .as_ref()
            .filter(|a| a.outcome == Some(Outcome::Successful))
        {
            if let Some(l) = a.bond.filter(|&l| {
                let v = &self.state.minions[l.index()];
                v.ready() && !v.locked && self.state.minions[a.acting.index()].ready()
            }) {
                let (seat, acting) = (self.state.minions[l.index()].owner, a.acting);
                self.action.as_mut().expect("action context").bond = None;
                self.interrupts
                    .push(crate::draws::Interrupt::MayLockToFight {
                        seat,
                        minion: l,
                        acting,
                    });
            }
        }
        // Extra allies/retainers from hand sequentially (LSJ 20070707).
        if let Some(a) = self
            .action
            .as_mut()
            .filter(|a| a.outcome == Some(Outcome::Successful) && a.extra_hires > 0)
        {
            let left = std::mem::take(&mut a.extra_hires);
            let (seat, minion) = (a.seat, a.acting);
            self.interrupts.push(crate::draws::Interrupt::ExtraHires {
                seat,
                minion,
                left,
                hired: 0,
            });
        }
        if let Some(a) = self.action.as_mut() {
            a.queued_combat = None;
            // Target minion chosen after resolution (ANK 20180515).
            let corrupt = std::mem::take(&mut a.corrupt_if_successful);
            if successful && corrupt > 0 {
                let (seat, at) = (a.seat, a.directed_seats(&self.state));
                for _ in 0..corrupt {
                    self.interrupts.push(crate::draws::Interrupt::MinionOf {
                        seat,
                        of: seat,
                        purpose: crate::draws::MinionPurpose::CorruptAmong(at),
                    });
                }
            }
            // Pool gain after resolution, including post-combat.
            let n = std::mem::take(&mut a.pool_if_successful);
            let (seat, source) = (a.seat, a.cause_source());
            let draws = std::mem::take(&mut a.draws_if_passed);
            let passed = a.referendum_passed;
            if successful && n > 0 && !self.state.seats[seat.index()].ousted {
                let gain = Cause::Effect(source);
                self.caused(gain, |e| e.state.gain_pool(seat, n as i32));
            }
            // Queue behind pending referendum resolution interrupts so
            // discard-down never cuts ahead of them.
            for (s, by) in draws.into_iter().filter(|_| passed) {
                if !self.state.seats[s.index()].ousted {
                    self.caused(Cause::Effect(by), |e| {
                        if e.interrupts.is_empty() && !e.draws_interrupt(s) {
                            e.draw_top(s);
                        } else {
                            e.interrupts.push(crate::draws::Interrupt::DrawRise {
                                seat: s,
                                left: 1,
                                may_top: false,
                            });
                        }
                    });
                }
            }
        }
        self.bleed_ends_riders();
        // Successful-action riders fire on fizzles too.
        if let Some(a) = self.action.as_ref() {
            let m = a.acting;
            let v = &self.state.minions[m.index()];
            if (a.unlock_on_success || a.unlock_if_successful.is_some_and(|c| v.clan() == Some(c)))
                && matches!(a.outcome, Some(Outcome::Successful | Outcome::Fizzled))
                && v.present()
                && !a.no_unlock
            {
                self.unlock_minion(m);
            }
        }
        if let Some(a) = self.action.as_mut() {
            let due = std::mem::take(&mut a.lock_if_successful);
            if matches!(a.outcome, Some(Outcome::Successful | Outcome::Fizzled)) {
                for m in due {
                    if self.state.minions[m.index()].ready() {
                        self.state.minions[m.index()].locked = true;
                    }
                }
            }
        }
        // Fires after resolution and every combat (LSJ 20031112).
        if let Some(a) = self.action.as_mut() {
            let due = std::mem::take(&mut a.memory);
            if matches!(a.outcome, Some(Outcome::Successful | Outcome::Fizzled)) {
                for (seat, minion) in due {
                    self.interrupts
                        .push(crate::draws::Interrupt::PlayedCardToHand { seat, minion });
                }
            }
        }
        // Fires after resolution and every combat (LSJ 20060426).
        if let Some(a) = self.action.as_mut() {
            let due = std::mem::take(&mut a.discard_if_successful);
            if matches!(a.outcome, Some(Outcome::Successful | Outcome::Fizzled)) {
                for (seat, n) in due {
                    if !self.state.seats[seat.index()].ousted {
                        self.interrupts
                            .push(crate::draws::Interrupt::DiscardChosen {
                                seat,
                                left: n,
                                done: 0,
                                of: None,
                                optional: true,
                                hold: false,
                            });
                    }
                }
            }
        }
        // Ready/unlocked check at window open; ordered with effects
        // (RTR 19970630, ANK 20180206).
        let st = &self.state;
        if st.printed_in_play(cards::Stat::DamagesSuccessfulDirectedActors) {
            let a = self.action.as_ref().expect("action context");
            if matches!(a.outcome, Some(Outcome::Successful | Outcome::Fizzled)) {
                let seats = a.directed_seats(st);
                let n: i32 = (0..st.minions.len())
                    .map(|i| MinionId(i as u32))
                    .filter(|&m| {
                        st.minions[m.index()].present()
                            && seats.contains(st.minions[m.index()].owner)
                    })
                    .map(|m| {
                        st.printed_mod(
                            m,
                            cards::Stat::DamagesSuccessfulDirectedActors,
                            crate::state::PrintedCtx::default(),
                        )
                    })
                    .sum();
                let a = self.action.as_mut().expect("action context");
                a.damage_after.normal += n.max(0) as u8;
            }
        }
        // Fizzle counts as a success (rules-digest §3.2).
        let st = &self.state;
        let a = self.action.as_ref().expect("action context");
        if matches!(a.outcome, Some(Outcome::Successful | Outcome::Fizzled))
            && st.minions[a.acting.index()].is_vampire()
        {
            let seats = a.directed_seats(st);
            let n: u8 = st
                .in_play_layers()
                .filter_map(|l| match l.modifier {
                    cards::Modifier::DamagesSuccessfulDirectedVampires(n)
                        if seats.contains(st.card_controller(l.source)) =>
                    {
                        Some(n)
                    }
                    _ => None,
                })
                .sum();
            let a = self.action.as_mut().expect("action context");
            a.damage_after.normal += n;
        }
        // Zero-bleed succeeds (spec §3.7.1); unlock offered once
        // unless already offered.
        let st = &self.state;
        let a = self.action.as_ref().expect("action context");
        if matches!(a.outcome, Some(Outcome::Successful | Outcome::Fizzled))
            && st.minions[a.acting.index()].present()
        {
            let m = a.acting;
            let burn: u8 = if a.kind == ActionKind::Bleed {
                st.borne(m)
                    .map(|l| match l.modifier {
                        cards::Modifier::HostBurnsBloodAfterSuccessfulBleed(n) => n,
                        _ => 0,
                    })
                    .sum()
            } else {
                0
            };
            let lasting = st.minions[m.index()]
                .timed
                .iter()
                .find_map(|&(l, ..)| match l {
                    cards::Lasting::MayUnlockForBloodAfterSuccess { blood, sect }
                        if st.sect_of(m) == Some(sect) =>
                    {
                        Some(blood)
                    }
                    _ => None,
                });
            let a = self.action.as_mut().expect("action context");
            a.burn_after += burn;
            if let Some(n) = lasting {
                if !a.after_resolution_unlocks.iter().any(|&(u, _)| u == m) {
                    a.after_resolution_unlocks.push((m, n));
                    a.lasting_unlock = Some(m);
                }
            }
        }
        let st = &self.state;
        let a = self.action.as_mut().expect("action context");
        a.state = ActionState::AfterResolution;
        a.order.retain(|s| !st.seats[s.index()].ousted);
        a.fresh_window();
        self.flow = Flow::Action;
    }

    /// A combat begun in the after-resolution window is over: the window
    /// opens again, every Methuselah may play anew.
    pub(crate) fn back_to_after_resolution(&mut self) {
        if self.state.living() <= 1 {
            self.flow = Flow::GameOver;
            return;
        }
        let st = &self.state;
        let a = self.action.as_mut().expect("action context");
        a.order.retain(|s| !st.seats[s.index()].ousted);
        a.fresh_window();
        self.flow = Flow::Action;
    }

    /// The action fails and its acting minion enters combat with `m` once
    /// the play or use resolving now is over (`action_advance`): failed,
    /// not blocked (LSJ 20070219).
    pub(crate) fn fail_into_combat(&mut self, m: MinionId) {
        if let Some(a) = self.action.as_mut() {
            a.failed = true;
            a.fail_combat = Some(m);
        }
    }

    /// True if queued combat can start (both ready and unbarred).
    pub(crate) fn queued_combat_follows(&self) -> bool {
        let ready = |m: MinionId| {
            self.state.minions[m.index()].ready() && !self.state.barred_from_new_combat(m)
        };
        self.action.as_ref().is_some_and(|a| {
            !a.failed
                && a.queued_combat
                    .is_some_and(|q| !q.after_resolution && ready(q.pair.0) && ready(q.pair.1))
        })
    }

    /// Starts queued combat if both minions remain ready
    /// (advanced rules 4.9.3) and unbarred.
    pub(crate) fn begin_queued_combat(&mut self) -> Option<QueuedCombat> {
        let q = self.action.as_mut().and_then(|a| a.queued_combat.take())?;
        let (x, y) = q.pair;
        let ready = |m: MinionId| {
            self.state.minions[m.index()].ready() && !self.state.barred_from_new_combat(m)
        };
        if !ready(x) || !ready(y) {
            return None;
        }
        self.action
            .as_mut()
            .expect("action context")
            .drop_continuations();
        self.start_combat(x, y);
        self.state.block_combatant.0 = None;
        if let Some(c) = self.combat.as_mut() {
            c.blocker = None;
        }
        self.combat.as_mut().expect("combat").queued = true;
        Some(q)
    }

    /// Pre-window bleed-end riders, blocked included.
    fn bleed_ends_riders(&mut self) {
        let Some(a) = self.action.as_ref() else {
            return;
        };
        if a.kind != ActionKind::Bleed || a.state == ActionState::AfterResolution || a.continue_free
        {
            return;
        }
        let (seat, acting, successful) = (a.seat, a.acting, a.bleed_successful);
        let at = HookAt {
            acting: Some((seat, acting)),
            ..HookAt::of(seat)
        };
        for (id, r) in self.fired_riders(Hook::OwnBleedEnds, &at) {
            for e in r.effects {
                match *e {
                    Effect::BleedOutcomeCounters => {
                        let a = self.action.as_mut().expect("action context");
                        a.momentum.push((id, successful));
                    }
                    other => unreachable!("not a bleed-ends rider effect: {other:?}"),
                }
            }
        }
    }

    /// Pays political card cost early (LSJ 20080201); false if
    /// unpayable (left to fizzle at resolution).
    pub(crate) fn pay_political_cost_now(&mut self) -> bool {
        let a = self.action.as_ref().expect("action context");
        if a.cost_paid_early {
            return true;
        }
        let Some(play) = a.card else {
            return true;
        };
        let (cost, once, used) = self.card_blood_due(a, play);
        let acting = a.acting;
        let paid = Cause::Cost(a.cause_source());
        if self.state.minions[acting.index()].blood < cost {
            return false;
        }
        self.caused(paid, |e| e.state.lose_blood(acting, cost));
        if let Some(i) = self
            .state
            .keep_spent_blood(acting, play.card, play.mode, cost)
        {
            self.interrupts.push(i);
        }
        self.spend_once_cost_off(&play, once);
        self.spend_counters(&used);
        let a = self.action.as_mut().expect("action context");
        a.cost_paid_early = true;
        a.blood_cost += cost;
        true
    }

    /// Post-pre-referendum combat: ready check (LSJ 20090325-1), 2
    /// Sabbat damage (RTR 19970630); not ready ends (LSJ 20080821,
    /// 20060902), else referendum (LSJ 20080201).
    pub(crate) fn after_yawp_combat(
        &mut self,
        sabbat: MinionId,
        court: CardId,
        ready_at_end: bool,
    ) {
        let acting = self.action.as_ref().expect("action context").acting;
        if ready_at_end && self.state.minions[sabbat.index()].present() {
            self.caused(Cause::Effect(crate::notes::Source::Card(court)), |e| {
                e.damage_out_of_combat(sabbat, 2, false)
            });
        }
        let Some(a) = self.action.as_mut() else {
            return;
        };
        // Resolves ended with cost paid (LSJ 20060902, 20080201), no
        // more plays (RTR 20180719), queued combat lost (LSJ 20090826),
        // end-of-action damage kept (LSJ 20060902).
        if !ready_at_end || !self.state.minions[acting.index()].ready() {
            a.ended_early = true;
            a.queued_combat = None;
            self.resolved_as(Outcome::Fizzled);
            return;
        }
        self.resume_after_queued_combat();
    }

    /// A queued combat over: the action's step goes on where it was, or
    /// its resolution, the combat begun after its effects or block combat.
    pub(crate) fn resume_after_queued_combat(&mut self) {
        let a = self.action.as_mut().expect("action context");
        if a.queued_at_resolution.take().is_some() {
            if a.outcome.is_some() {
                self.after_resolution();
            } else {
                self.finish_after_combat();
            }
            return;
        }
        a.fresh_window();
        self.flow = Flow::Action;
    }

    /// Runs queued combat first, then opens after-resolution window
    /// (ANK 20250613, ANK 20250716).
    pub(crate) fn after_combat(&mut self) {
        let a = self.action.as_mut().expect("action context");
        // Failed action loses queued combat (LSJ 20090826).
        if a.failed {
            a.queued_combat = None;
        }
        if !a.queued_combat.is_some_and(|q| q.after_resolution) && a.queued_combat.is_some() {
            if self.yield_scenes {
                self.defer_scene(crate::game::SceneResume::QueuedCombat);
                return;
            }
            self.resume_queued_combat();
            return;
        }
        self.finish_after_combat();
    }

    pub(crate) fn resume_queued_combat(&mut self) {
        if let Some(q) = self.begin_queued_combat() {
            self.action
                .as_mut()
                .expect("action context")
                .queued_at_resolution = Some(q);
            return;
        }
        self.finish_after_combat();
    }

    /// Chained combats ended: settles outcome and opens window (or
    /// continuation check).
    fn finish_after_combat(&mut self) {
        let a = self.action.as_mut().expect("action context");
        // Blocked action with card in play cannot continue (LSJ 20070808-1).
        if a.card_entered_play && !a.resolved && !a.blocked_by.is_empty() {
            a.continued = false;
            a.continue_free = false;
            a.continuation = None;
        }
        if a.resolved {
            a.drop_continuations();
            self.after_resolution();
        } else if a.failed && a.blocked_by.is_empty() {
            // Failed-into-combat action offers no continuation
            // (LSJ 20070219, rules-qa 132.3).
            a.drop_continuations();
            self.resolved_as(Outcome::Failed);
        } else if a.queued_combat.is_some_and(|q| q.after_resolution) {
            // Continuation waits for block-continuation check (ANK
            // 20250614, PIB 20121015), deferring plays (ANK 20250716).
            if std::mem::take(&mut a.continue_free) {
                a.state = ActionState::Open;
                a.fresh_window();
                self.flow = Flow::Action;
                return;
            }
            if a.continuation.is_some() {
                let st = &self.state;
                a.outcome = Some(Outcome::Blocked);
                a.state = ActionState::AfterResolution;
                a.order.retain(|s| !st.seats[s.index()].ousted);
                a.fresh_window();
                self.flow = Flow::Action;
                return;
            }
            a.outcome = Some(Outcome::Blocked);
            self.after_resolution();
        } else {
            a.outcome = Some(Outcome::Blocked);
            self.after_resolution();
        }
    }

    /// Action ended at resolution: sets outcome, NRA mark, and window.
    pub(super) fn resolved_as(&mut self, outcome: Outcome) {
        let a = self.action.as_mut().expect("action context");
        a.outcome = Some(outcome);
        let (acting, kind) = (a.acting, a.kind);
        self.mark_resolved(acting, kind);
        self.after_resolution();
    }

    /// The action reached resolution: the rulebook's once-a-turn bleed and
    /// political action (NRA, spec §3.5.2).
    pub(super) fn mark_resolved(&mut self, acting: MinionId, kind: ActionKind) {
        let m = &mut self.state.minions[acting.index()];
        match kind {
            ActionKind::Bleed => m.mark_bled(),
            ActionKind::Political => m.political_this_turn = true,
            _ => {}
        }
    }

    pub(super) fn granted_effects(&self, a: &ActionCtx) -> &'static [Effect] {
        match (a.source, a.ability) {
            (Some(src), Some(ab)) => src.mode(&self.state, ab).effects,
            _ => &[],
        }
    }

    pub(super) fn succeed(&mut self) {
        // Lock failed blockers before resolution.
        let failed = self
            .action
            .as_ref()
            .expect("action context")
            .failed_blockers
            .clone();
        for m in failed {
            if self.state.minions[m.index()].present() {
                self.state.minions[m.index()].locked = true;
            }
        }
        self.failed_blockers_burn();
        self.awakening_burns(None);
        let mut a = self.action.take().expect("action context");
        let seat = a.seat;
        self.profiles[seat.index()].record_action_stealth(a.stealth(&self.state));
        if a.kind == ActionKind::Bleed {
            self.profiles[seat.index()].record_bleed_declared(a.bleed_amount(&self.state));
        }
        a.outcome = Some(Outcome::Successful);
        self.reread_prey_target(&mut a);
        // Once-per-turn unlock spent even when unlocked (LSJ 20051211).
        let once = |stat| {
            self.state
                .printed_mod(a.acting, stat, crate::state::PrintedCtx::default())
                > 0
        };
        let unlocks = (a.requires_discipline(&self.state, "ani")
            && once(cards::Stat::UnlockAfterAniAction))
            || (!a.is_hunt() && once(cards::Stat::UnlockAfterNonHuntSuccess));
        let key = crate::state::once_unlock_key(a.acting);
        if unlocks && !self.state.turn_uses.contains(&key) {
            self.state.turn_uses.push(key);
            a.unlock_at_end = true;
        }
        // Named referendum replaces card; fizzles if not still in hand
        // (ANK 20220704), played once paid.
        if let Some(lobby) = a.card.filter(names_referendum) {
            a.lobby = Some(lobby);
            let gone = match (lobby.named, lobby.named_ability) {
                (Some((card, mode)), _) => {
                    let x = a.named_x.unwrap_or(0);
                    a.card = Some(PlayCtx::new(
                        seat,
                        card,
                        mode,
                        Some(a.acting),
                        Target::None,
                        x,
                    ));
                    !self.state.seats[seat.index()].hand.contains(&card)
                }
                (None, Some((src, ability))) => {
                    (a.card, a.source, a.ability) = (None, Some(src), Some(ability));
                    !match src {
                        cards::AbilitySource::Card(c) => self.state.cards[c.index()].present(),
                        cards::AbilitySource::Vampire(m) => self.state.minions[m.index()].present(),
                    }
                }
                // Scrubbed in `rollout_clone`.
                (None, None) => true,
            };
            if gone {
                self.mark_resolved(a.acting, a.kind);
                return self.fizzle(a);
            }
        }
        // Directed-action bar checked at resolution (LSJ 20081120,
        // 20090518; rules-digest D13).
        if self.card_traits_lapsed(&a)
            || (a.directed_seat(&self.state).is_some() && self.state.no_directed_actions(a.acting))
        {
            self.mark_resolved(a.acting, a.kind);
            return self.fizzle(a);
        }

        // Unblocked hunt fizzles at full capacity (TOM 19951212-3;
        // advanced rules §3.7.2).
        let m = a.acting;
        if a.is_hunt()
            && self.state.minions[m.index()].present()
            && self
                .state
                .hosts(m, cards::Modifier::HostBurnedIfHuntsAtCapacity)
            && self
                .state
                .capacity_of(m)
                .is_some_and(|c| self.state.minions[m.index()].blood >= c)
        {
            self.mark_resolved(m, a.kind);
            self.action = Some(a);
            self.burn_minion(m);
            self.after_resolution();
            return;
        }
        // Its target lost or its effect prevented, the action is not paid
        // (ANK 20210124; rules-qa 117.3); these two go on to what their
        // cards still do.
        let void = match a.kind {
            ActionKind::Political => {
                self.action = Some(a);
                let void = self.political_void();
                a = self.action.take().expect("action context");
                void
            }
            _ => self.resolution_void(&a),
        };
        let mut short = false;
        if void {
            if !matches!(a.kind, ActionKind::Card | ActionKind::Ability) {
                self.mark_resolved(a.acting, a.kind);
                return self.fizzle(a);
            }
        } else {
            (a, short) = self.pay_surcharges(a);
        }
        // A surcharge was short: an action with no cost of its own
        // fizzles here (a found equipment's is not known yet); the others
        // read `short` as they pay theirs.
        if short
            && match a.kind {
                ActionKind::Bleed => a.source.is_none() && a.card.is_none(),
                ActionKind::Hunt
                | ActionKind::BurnImbued
                | ActionKind::Diablerie
                | ActionKind::Power
                | ActionKind::EquipFound
                | ActionKind::EquipFrom
                | ActionKind::StealCard => true,
                ActionKind::RedListHunt
                | ActionKind::BecomeAnarch
                | ActionKind::LeaveTorpor
                | ActionKind::Rescue
                | ActionKind::Employ
                | ActionKind::Recruit
                | ActionKind::Equip
                | ActionKind::Card
                | ActionKind::BurnCard
                | ActionKind::Ability
                | ActionKind::Political => false,
            }
        {
            return self.fizzle_short(a, 0, 0);
        }
        match a.kind {
            ActionKind::Bleed => {
                let prey = a.bleed_target.expect("bleed target");
                if let Some(src) = a.source {
                    let (_, cost) = self.granted_cost(&a);
                    if short || self.state.minions[a.acting.index()].blood < cost {
                        return self.fizzle_short(a, cost, 0);
                    }
                    self.paying(|e| e.state.lose_blood(a.acting, cost));
                    a.blood_cost += cost;
                    if self
                        .granted_effects(&a)
                        .contains(&Effect::BurnSourceOnResolution)
                    {
                        self.burn_card_in_play(src.card());
                    }
                }
                // Bleed card cost paid at resolution; unpayable fizzles
                // (spec §1.7.1, ANK 20210124).
                if let Some(play) = a.card {
                    let (blood, once, used) = self.card_blood_due(&a, play);
                    if short || self.state.minions[a.acting.index()].blood < blood {
                        return self.fizzle_short(a, blood, 0);
                    }
                    self.spend_once_cost_off(&play, once);
                    self.spend_counters(&used);
                    self.paying(|e| e.state.lose_blood(a.acting, blood));
                    if let Some(i) = self
                        .state
                        .keep_spent_blood(a.acting, play.card, play.mode, blood)
                    {
                        self.interrupts.push(i);
                    }
                    a.blood_cost += blood;
                }
                self.state.minions[a.acting.index()].mark_bled();
                // Consume positive-bleed bonus cards before bleeding.
                if a.bleed_amount(&self.state) > 0 {
                    a.bleed_mods += self.about_to_bleed_riders(a.acting, prey);
                }
                let amount = a.bleed_amount(&self.state);
                a.bled = amount;
                a.bleed_resolved = true;
                // Alternate bleed payer burns pool (card burns if none).
                let payer = a.bleed_payer.map_or(prey, |(p, _)| p);
                if let Some((_, Some(boon))) = a.bleed_payer {
                    if amount == 0 && self.state.cards[boon.index()].present() {
                        self.burn_card_in_play(boon);
                    }
                }
                // Caps pool loss without altering bleed (LSJ 20030211).
                let card_cap = a.card_effects().iter().find_map(|e| match e {
                    Effect::BleedPoolCap(n) => Some(*n),
                    _ => None,
                });
                let burned = self
                    .state
                    .bleed_burn_cap(payer)
                    .into_iter()
                    .chain(card_cap)
                    .chain(a.bleed_no_pool.then_some(0))
                    .fold(amount, u8::min);
                let lost = burned.min(self.state.seats[payer.index()].pool.max(0) as u8);
                // Record actual pool lost by prey (LSJ 19970224) for
                // after-resolution.
                if payer == prey {
                    a.bleed_target_pool_lost = lost;
                }
                self.state.seats[payer.index()].lose_pool(burned as i32);
                // Action pool gain runs regardless of bleed amount, before
                // Edge (LSJ 20100206-2).
                let gain: u8 = a
                    .card_effects()
                    .iter()
                    .map(|e| match e {
                        Effect::GainPool(n) => *n,
                        _ => 0,
                    })
                    .sum();
                if gain > 0 {
                    let cause = Cause::Effect(a.cause_source());
                    self.caused(cause, |e| e.state.gain_pool(seat, gain as i32));
                }
                if let Some(p) = a.card {
                    let gain: u8 = cards::lookup(p.card).map_or(0, |d| {
                        d.modes[p.mode as usize]
                            .effects
                            .iter()
                            .map(|e| match e {
                                Effect::ActorGainsBlood(n) => *n,
                                _ => 0,
                            })
                            .sum()
                    });
                    if gain > 0 {
                        let acting = a.acting;
                        let kine = Cause::Effect(crate::notes::Source::Minion(acting));
                        self.caused(kine, |e| e.state.gain_blood(acting, gain));
                    }
                }
                // Locks original prey's minion even if deflected or 0.
                if a.card_effects().contains(&Effect::LockMinionOfPrey) {
                    let of = self.state.prey(seat);
                    if of != seat {
                        self.interrupts.push(crate::draws::Interrupt::MinionOf {
                            seat,
                            of,
                            purpose: crate::draws::MinionPurpose::LockReady,
                        });
                    }
                }
                // Records actual-prey pool burn directly on `a` (not a
                // deflected target).
                if amount > 0 && prey == self.state.prey(seat) && prey != seat {
                    a.prey_burned = true;
                }
                for c in &mut self.state.commands {
                    if c.members.contains(&a.acting) {
                        c.done = true;
                    }
                }
                // Successful by the bleed's amount, not the pool lost
                // (spec §3.7.1): a capped bleed still fires them.
                if amount > 0 {
                    self.own_bleed_riders(seat, a.acting, prey, lost);
                }
                // Bleed for 1+ takes the Edge (rulebook "Bleed").
                if amount > 0 {
                    a.bleed_successful = true;
                    if self.state.printed_mod(
                        a.acting,
                        Stat::UnlockAfterSuccessfulBleed,
                        crate::state::PrintedCtx::default(),
                    ) > 0
                    {
                        a.unlock_at_end = true;
                    }
                    self.profiles[seat.index()].add(crate::profile::Count::PoolBled, amount as u16);
                    let turn = self.state.turn;
                    self.state.minions[a.acting.index()]
                        .bleeds
                        .push((turn, prey, amount));
                    // Successful-bleed card effects precede Edge
                    // (LSJ 20100206-2).
                    if let Some(play) = a.card {
                        let cause = Cause::Effect(a.cause_source());
                        self.caused(cause, |e| e.bleed_successful_effects(&play, prey, amount));
                    }
                    // Edge burn/steal replacements ordered by actor,
                    // burn first (advanced rules §2.4).
                    let vitiated = self.state.in_play_layers().any(|l| {
                        l.modifier == cards::Modifier::TakesPredatorBleedEdge
                            && self.state.card_controller(l.source) == prey
                            && self.state.predator(prey) == seat
                    });
                    if a.no_edge {
                        self.lose_edge_all();
                    } else if vitiated {
                        self.gain_edge(prey);
                    } else {
                        self.gain_edge(seat);
                    }
                    if self.state.seats[prey.index()].pool > 0 {
                        self.bled_riders(prey, a.acting);
                    }
                    // Successful-bleed burn skips 0 bleeds
                    // (LSJ 20030701-1).
                    let spent: Vec<crate::state::CardId> = self
                        .state
                        .controlled_layers(seat)
                        .filter(|l| matches!(l.modifier, cards::Modifier::BleedBurnCap(_)))
                        .map(|l| l.source)
                        .collect();
                    for c in spent {
                        if self.state.cards[c.index()].present() {
                            self.burn_card_in_play(c);
                        }
                    }
                    if let Some(play) = a.card {
                        let draw = cards::lookup(play.card).and_then(|d| {
                            d.modes[play.mode as usize]
                                .effects
                                .iter()
                                .find_map(|e| match e {
                                    Effect::CryptForBloodIfBleedSuccessful(n) => Some(*n),
                                    _ => None,
                                })
                        });
                        if let Some(n) = draw {
                            a.crypt_for_blood = Some((a.acting, n));
                        }
                        let unlock = cards::lookup(play.card).and_then(|d| {
                            d.modes[play.mode as usize]
                                .effects
                                .iter()
                                .find_map(|e| match *e {
                                    Effect::DiscardUnlockIfBleedSuccessful { clan, blood } => {
                                        Some((clan, blood))
                                    }
                                    _ => None,
                                })
                        });
                        let m = &mut self.state.minions[a.acting.index()];
                        if let Some((clan, blood)) =
                            unlock.filter(|&(clan, _)| m.clan() == Some(clan))
                        {
                            m.discard_unlock = Some((
                                clan,
                                blood,
                                crate::copies::Untracked(Some((play.card, *play.copy))),
                            ));
                        }
                    }
                }
                // Below 0 kept until the oust: a Life Boon must make it good
                // (RTR 19970630).
                let held = a.oust_held && self.state.seats[seat.index()].pool <= 0;
                if !held {
                    a.oust_held = false;
                }
                if held && payer != seat && self.state.seats[payer.index()].pool <= 0 {
                    // Its last pool paid, its prey bled out: both ousted at
                    // once, no 6 pool (PIB 20130626, vekn-50461 #m12).
                    a.oust_held = false;
                    self.action = Some(a);
                    if self.acting_pool_out_with(seat, &[payer]) {
                        return;
                    }
                    a = self.action.take().expect("action");
                } else if self.state.seats[payer.index()].pool <= 0 && payer == self.state.active {
                    // Active seat bled out mid-action passes turn cleanly.
                    a.oust_held = false;
                    self.action = Some(a);
                    if self.oust_and_pass(payer) {
                        return;
                    }
                    a = self.action.take().expect("action");
                } else if self.state.seats[payer.index()].pool <= 0 {
                    self.oust(payer);
                }
                if a.card_effects().contains(&Effect::TargetLocksReadyUnlocked)
                    && !self.state.seats[prey.index()].ousted
                {
                    self.interrupts.push(crate::draws::Interrupt::MinionOf {
                        seat: prey,
                        of: prey,
                        purpose: crate::draws::MinionPurpose::LockReadyUnlocked,
                    });
                }
                if a.card_effects().contains(&Effect::UnlockActor)
                    && !a.no_unlock
                    && self.state.minions[a.acting.index()].present()
                {
                    self.unlock_minion(a.acting);
                }
                // Combat starts now, before after-resolution effects
                // (ANK 20200221).
                let acting = a.acting;
                if let Some(r) = a.resolution_combat.filter(|&r| {
                    self.state.minions[r.index()].ready()
                        && self.state.minions[acting.index()].ready()
                }) {
                    self.action = Some(a);
                    self.start_combat_at_resolution(acting, r);
                    return;
                }
            }
            ActionKind::Hunt => {
                self.state.minions[a.acting.index()].must_hunt = false;
                let hunt = self.state.hunt_amount(a.acting, 1);
                (a.hunt_successful, a.hunt_blood) = self.hunt_gain_blood(a.acting, hunt);
                if a.hunt_successful {
                    self.successful_hunt_riders(a.acting);
                }
            }
            // Rulebook "Red List": 1 blood at resolution (unpayable, it
            // fizzles), then combat with the marked minion if both are
            // still ready.
            ActionKind::RedListHunt => {
                let acting = a.acting;
                if short || self.state.minions[acting.index()].blood < 1 {
                    return self.fizzle_short(a, 1, 0);
                }
                self.paying(|e| e.state.lose_blood(acting, 1));
                a.blood_cost += 1;
                if let Some(t) = a.torpor_target {
                    if self.state.minions[acting.index()].ready()
                        && !self.state.sworn_apart(acting, t)
                    {
                        self.action = Some(a);
                        self.start_combat_at_resolution(acting, t);
                        return;
                    }
                }
            }
            ActionKind::BecomeAnarch => {
                let acting = a.acting;
                let cost = self.state.become_anarch_cost(acting);
                if short || self.state.minions[acting.index()].blood < cost {
                    return self.fizzle_short(a, cost, 0);
                }
                self.paying(|e| e.state.lose_blood(acting, cost));
                a.blood_cost += cost;
                self.make_anarch(acting);
            }
            ActionKind::LeaveTorpor => {
                let acting = a.acting;
                let cost = self.state.leave_torpor_cost(acting);
                if short || self.state.minions[acting.index()].blood < cost {
                    return self.fizzle_short(a, cost, 0);
                }
                self.paying(|e| e.state.lose_blood(acting, cost));
                a.blood_cost += cost;
                self.leave_torpor(acting);
            }
            ActionKind::Rescue => {
                let acting = self.state.minions[a.acting.index()].blood;
                let target = a.torpor_target.expect("target");
                let t = self.state.minions[target.index()].blood;
                // Older rescuer burns attached clots (PIB 20150122).
                self.rescue_clots(a.acting, target);
                a.rescue_cost = self.rescue_cost_now(a.acting, target);
                a.rescue_gain = self.state.rescue_discount(a.acting, target).1;
                // The split chosen as it was announced stands: a share its
                // payer can no longer meet fizzles it, each paying its own
                // as far as it goes (owner, rules-qa 48.8).
                let declared = a.rescue_split.unwrap_or(a.rescue_cost);
                let from_acting = declared.min(a.rescue_cost);
                let from_target = a.rescue_cost - from_acting;
                if short || acting < from_acting || t < from_target {
                    self.paying(|e| e.state.lose_blood(target, from_target.min(t)));
                    return self.fizzle_short(a, from_acting, 0);
                }
                self.action = Some(a);
                self.rescue_apply(from_acting);
                return;
            }
            // Its equipment taken, the imbued burned; then each ready imbued
            // may burn a conviction for 1 unpreventable damage to the actor
            // (rulebook "Appendix: Imbued Rules" 5).
            ActionKind::BurnImbued => {
                let victim = a.torpor_target.expect("imbued target");
                let acting = a.acting;
                self.interrupts
                    .push(crate::draws::Interrupt::DiablerieEquipment {
                        seat,
                        diablerist: acting,
                        victim,
                        diablerie: false,
                    });
                for i in 0..self.state.minions.len() {
                    let m = MinionId(i as u32);
                    let v = &self.state.minions[i];
                    if m != victim && v.is_imbued() && v.ready() {
                        self.interrupts.push(crate::draws::Interrupt::AvengeImbued {
                            seat: v.owner,
                            imbued: m,
                            acting,
                        });
                    }
                }
            }
            ActionKind::Diablerie => {
                let victim = a.torpor_target.expect("diablerie target");
                let diablerist = a.acting;
                self.action = Some(a);
                let then = crate::control::BurnThen::DiablerieAction { diablerist };
                if self.ask_burn(victim, then) {
                    self.flow = Flow::Action;
                } else {
                    self.diablerie_action(diablerist, victim);
                }
                return;
            }
            ActionKind::Employ | ActionKind::Recruit => {
                // Paid at resolution (spec §1.7.1); unpayable, it fizzles
                // (ANK 20210124).
                let play = a.card.expect("action card");
                let acting = a.acting;
                let mut pool =
                    cards::pool_cost(&self.state, seat, play.card, Target::Minion(acting));
                let mut blood = (cards::blood_cost(&self.state, play.card, play.x)
                    + self.card_surcharge(acting, play.card, play.mode, play.x))
                .saturating_sub(crate::plays::mode_blood_off(&play));
                self.state
                    .printed_cost_off(acting, play.card, play.mode)
                    .apply(&mut pool, &mut blood);
                let once = self.once_off_amount(&play, blood);
                blood -= once;
                // Recruit-action discount applies to the action only, not
                // out-of-action recruits (LSJ 20090115-1).
                if a.kind == ActionKind::Recruit {
                    let d = self.state.recruit_discount(acting, play.card, play.mode);
                    crate::plays::reduce(&mut pool, &mut blood, d);
                }
                let (pool, blood, used) = self.reduced_cost_with(&a, pool, blood);
                let blood = self.blood_if_any(acting, play.card, play.mode, blood);
                if short
                    || self.state.seats[seat.index()].pool < pool
                    || self.state.minions[acting.index()].blood < blood
                {
                    return self.fizzle_short(a, blood, pool);
                }
                // Once-only discount spent only if payable (LSJ 20091021-2).
                self.spend_once_cost_off(&play, once);
                self.spend_counters(&used);
                self.paying(|e| {
                    e.state.seats[seat.index()].lose_pool(pool);
                    e.state.lose_blood(acting, blood);
                });
                if let Some(i) = self
                    .state
                    .keep_spent_blood(acting, play.card, play.mode, blood)
                {
                    self.interrupts.push(i);
                }
                a.blood_cost += blood;
                match a.kind {
                    ActionKind::Recruit => {
                        let ally = self.recruit_ally(
                            seat, play.card, *play.copy, play.mode, play.x, play.from,
                        );
                        // Blocker's entrant counts as recruiter's
                        // (LSJ 20030701-2).
                        if let Some(b) = a.entrant_to {
                            let to = self.state.minions[b.index()].owner;
                            self.state.minions[ally.index()].owner = to;
                        }
                        // Attach from ash heap only; lock after resolution.
                        for &(h, life, lock) in &a.put_on_recruited {
                            let ash = &self.state.seats[h.seat.index()].ash;
                            if ash.contains(&h.card) {
                                self.place_held(h, ally);
                                self.state.minions[ally.index()].blood += life;
                                if lock {
                                    self.state.minions[ally.index()].locked = true;
                                }
                            }
                        }
                        if let Some((n, life)) = a.animal_boost {
                            let v = &mut self.state.minions[ally.index()];
                            if let crate::state::MinionKind::Ally { body, .. } = &mut v.kind {
                                body.strength += n;
                                body.life += life;
                                v.blood += life;
                            }
                        }
                        let first = self.state.minions[acting.index()].recruits_this_turn == 0;
                        let unlocks = cards::lookup(play.card).is_some_and(|d| {
                            d.modes[play.mode as usize]
                                .effects
                                .contains(&Effect::UnlockRecruiterOnFirst)
                        });
                        if first && unlocks && !a.no_unlock {
                            self.unlock_minion(acting);
                        }
                        self.state.minions[acting.index()].recruits_this_turn += 1;
                        if cards::lookup(play.card).is_some_and(|d| {
                            d.modes[play.mode as usize]
                                .effects
                                .contains(&Effect::RemembersRecruiter)
                        }) {
                            if let crate::state::MinionKind::Ally { id, .. } =
                                self.state.minions[ally.index()].kind
                            {
                                self.state.cards[id.index()].by = Some(acting);
                            }
                        }
                        if cards::lookup(play.card).is_some_and(|d| {
                            d.modes[play.mode as usize]
                                .effects
                                .contains(&Effect::RecruiterUnlocksAtEndOfTurn)
                        }) {
                            self.state.unlock_at_end_of_turn(acting);
                        }
                        if cards::lookup(play.card).is_some_and(|d| {
                            d.modes[play.mode as usize]
                                .effects
                                .contains(&Effect::MayRepeatThisTurn)
                        }) {
                            self.state.minions[acting.index()].repeats.push(play.card);
                        }
                    }
                    _ => {
                        // Placed on blocker ignoring requirements
                        // (TOM 19960226-1).
                        let host = a.entrant_to.unwrap_or(acting);
                        let id = self.put_retainer(seat, host, play, false);
                        if let Some((n, life)) = a.animal_boost {
                            self.boost_retainer(id, n, life);
                        }
                    }
                }
                // An ally paying its last life "as a vampire": the action
                // resolved fully, then it burns (LSJ 20080512).
                if blood > 0
                    && self.state.minions[acting.index()].is_ally()
                    && self.state.minions[acting.index()].blood == 0
                {
                    self.lifeless(acting);
                }
                a.card_entered_play = true;
                self.recruits_or_employs_riders(acting);
                if pool > 0 && self.state.seats[seat.index()].pool == 0 {
                    self.action = Some(a);
                    if self.acting_pool_out(seat) {
                        return;
                    }
                    a = self.action.take().expect("action");
                }
            }
            ActionKind::Equip => {
                // Paid now (spec §1.7.1); unpayable fizzles (ANK 20210124).
                let play = a.card.expect("equipment card");
                let acting = a.acting;
                let mut pool =
                    cards::pool_cost(&self.state, seat, play.card, Target::Minion(acting));
                let mut blood = cards::blood_cost(&self.state, play.card, play.x)
                    + self.card_surcharge(acting, play.card, play.mode, play.x);
                let discount = self.state.equip_discount(acting, play.card);
                crate::plays::reduce(&mut pool, &mut blood, discount);
                self.state
                    .printed_cost_off(acting, play.card, play.mode)
                    .apply(&mut pool, &mut blood);
                let once = self.once_off_amount(&play, blood);
                blood -= once;
                let reduced = self.reducer_off(&play, &mut pool, &mut blood);
                let (mut pool, mut blood, used) = self.reduced_cost_with(&a, pool, blood);
                // Surcharge added before payment-type replacement.
                blood = self.blood_if_any(acting, play.card, play.mode, blood);
                let paid_by = self.blood_payment(a.blood_payer, &mut pool, &mut blood);
                // Burn announced X convictions now (RTR 20111202).
                let convictions = cards::conviction_cost(play.card, play.mode, play.x);
                let held = self
                    .state
                    .convictions(acting)
                    .len()
                    .min(convictions as usize);
                if short
                    || self.state.seats[seat.index()].pool < pool
                    || self.state.minions[acting.index()].blood < blood
                    || held < convictions as usize
                {
                    if held > 0 {
                        self.interrupts
                            .push(crate::draws::Interrupt::BurnConvictions {
                                seat,
                                minion: acting,
                                n: held as u8,
                            });
                    }
                    return self.fizzle_short(a, blood, pool);
                }
                self.spend_once_cost_off(&play, once);
                if reduced {
                    self.spend_reducer(&play);
                }
                self.spend_counters(&used);
                self.paying(|e| {
                    if let Some(r) = paid_by {
                        e.state.lose_blood(r, 1);
                    }
                    e.state.seats[seat.index()].lose_pool(pool);
                    e.state.lose_blood(acting, blood);
                });
                a.blood_cost += blood;
                if convictions > 0 {
                    self.interrupts
                        .push(crate::draws::Interrupt::BurnConvictions {
                            seat,
                            minion: acting,
                            n: convictions,
                        });
                }
                let weapon = if play.from.is_none() {
                    self.equip_from_hand(seat, acting, play)
                } else {
                    self.put_equipment(seat, acting, play)
                };
                // Attach weapon mod from ash heap only (LSJ 20030520-2).
                if let (Some(w), Some(h)) = (weapon, a.put_on_equipped) {
                    if self.state.seats[h.seat.index()].ash.contains(&h.card) {
                        self.place_held_at(h, acting, Some(w));
                    }
                }
                a.card_entered_play = true;
                if pool > 0 && self.state.seats[seat.index()].pool == 0 {
                    self.action = Some(a);
                    if self.acting_pool_out(seat) {
                        return;
                    }
                    a = self.action.take().expect("action");
                }
            }
            // The power on the imbued, who unlocks; a second copy of the
            // name fizzles (rulebook "Appendix: Imbued Rules" 3).
            ActionKind::Power => {
                let play = a.card.expect("power card");
                let acting = a.acting;
                self.put_equipment(seat, acting, play);
                a.card_entered_play = true;
                self.effect_unlock(acting);
            }
            ActionKind::EquipFound if a.ash_pick.is_some() => {
                let (from, card) = a.ash_pick.expect("named");
                let acting = a.acting;
                let ash = &self.state.seats[from.index()].ash;
                let at = ash.iter().position(|&c| c == card);
                if let Some(k) = at.filter(|_| self.equip_requirements_met(acting, card)) {
                    let (card, copy) = self.state.seats[from.index()].ash.take(k);
                    a.ash_cost_adjust = if from == seat { 1 } else { -1 };
                    let ctx = found_play(seat, acting, card, copy);
                    self.action = Some(a);
                    self.equip_found_with_terms(ctx);
                    return;
                }
            }
            ActionKind::EquipFound
                if a.source.zip(a.ability).is_some_and(|(s, ab)| {
                    s.mode(&self.state, ab)
                        .effects
                        .iter()
                        .any(|e| matches!(e, Effect::EquipStored(_)))
                }) =>
            {
                let src = a.source.expect("source").card();
                let (s, ab) = a.source.zip(a.ability).expect("the granted equip");
                let i = s
                    .mode(&self.state, ab)
                    .effects
                    .iter()
                    .find_map(|e| match e {
                        Effect::EquipStored(i) => Some(*i),
                        _ => None,
                    })
                    .expect("its stored slot");
                if let Some(ctx) = self.stored_equip(seat, a.acting, src, i) {
                    self.state.cards[src.index()].stored.take(i as usize);
                    self.action = Some(a);
                    self.equip_found_with_terms(ctx);
                    return;
                }
            }
            ActionKind::EquipFound => {
                // Equip first from top, else burn (TOM 19950407, RTR
                // 19941109; PIB 20121028); paid even if it ousts.
                let acting = a.acting;
                let (label, on_any_own) = a
                    .source
                    .zip(a.ability)
                    .and_then(|(s, ab)| {
                        s.mode(&self.state, ab)
                            .effects
                            .iter()
                            .find_map(|e| match *e {
                                Effect::EquipFirstFound { label, on_any_own } => {
                                    Some((label, on_any_own))
                                }
                                _ => None,
                            })
                    })
                    .unwrap_or((None, false));
                // Payable counting the reductions it may take, offered
                // once found (TOM 19960130).
                let library = &self.state.seats[seat.index()].library;
                let found = library.iter().rposition(|&c| {
                    is_equipment(c)
                        && label
                            .is_none_or(|l| crate::library::LIBRARY[c as usize].labels.contains(&l))
                });
                let found = found.map(|k| self.state.seats[seat.index()].library.take(k));
                self.shuffle_library(seat);
                if let (Some((card, copy)), true) = (found, on_any_own) {
                    let candidates = self.equip_found_candidates(seat, card, copy);
                    if !candidates.is_empty() {
                        self.action = Some(a);
                        self.flow = Flow::Action;
                        self.interrupts.push(crate::draws::Interrupt::MinionOf {
                            seat,
                            of: seat,
                            purpose: crate::draws::MinionPurpose::EquipFoundOn { card, copy },
                        });
                        return;
                    }
                    self.state.seats[seat.index()].to_ash(card, copy);
                } else if let Some((card, copy)) = found {
                    let ctx = found_play(seat, acting, card, copy);
                    if self.equip_requirements_met(acting, card)
                        && self.payable_with_potential(&ctx, true)
                    {
                        self.action = Some(a);
                        self.equip_found_with_terms(ctx);
                        return;
                    }
                    self.state.seats[seat.index()].to_ash(card, copy);
                }
            }
            ActionKind::EquipFrom => {
                // The equipment still on the minion it was announced from
                // moves to the acting minion; one it could no longer hold
                // stays where it is.
                let acting = a.acting;
                for &id in &a.taken {
                    let c = &self.state.cards[id.index()];
                    if c.present()
                        && c.host == a.giver
                        && self.state.can_hold(acting, c.card, &[])
                        && !self.state.pinned(id)
                    {
                        let (card, mode) = (c.card, c.mode);
                        self.state.set_host(id, acting);
                        self.state.cards[id.index()].entered_action = self.state.action_serial;
                        // Enters locked when equipped (LSJ 20100119).
                        if cards::lookup(card).is_some_and(|d| {
                            d.modes[mode as usize]
                                .effects
                                .contains(&Effect::EntersLocked)
                        }) {
                            self.state.cards[id.index()].locked = true;
                        }
                    }
                }
            }
            ActionKind::Card => {
                // Its cost, X read now (spec §1.7.1); unpayable, it fizzles
                // (ANK 20210124).
                let play = a.card.expect("action card");
                let def = cards::lookup(play.card).expect("definition");
                let mode = &def.modes[play.mode as usize];
                let target_ok = !void;
                let (x, pool, cost, once, used) = self.action_card_cost(&a, play);
                // Its conviction, named as announced: still on the acting
                // imbued (RTR 20111202; rules-qa 48.8's declared payment).
                let conviction =
                    (cards::conviction_cost(play.card, play.mode, x) > 0).then_some(a.conviction);
                let unpaid = conviction.is_some_and(|c| {
                    !c.is_some_and(|c| {
                        let c = &self.state.cards[c.index()];
                        c.present() && c.host == Some(a.acting)
                    })
                });
                if target_ok
                    && (short
                        || self.state.minions[a.acting.index()].blood < cost
                        || self.state.seats[seat.index()].pool < pool
                        || unpaid)
                {
                    if let (Some(Some(c)), false) = (conviction, unpaid) {
                        self.burn_card_in_play(c);
                    }
                    return self.fizzle_short(a, cost, pool);
                }
                if target_ok {
                    if let Some(Some(c)) = conviction {
                        self.burn_card_in_play(c);
                    }
                    self.spend_once_cost_off(&play, once);
                    self.spend_counters(&used);
                    let acting = a.acting;
                    self.paying(|e| {
                        e.state.lose_blood(acting, cost);
                        a.blood_cost += cost;
                        e.state.seats[seat.index()].lose_pool(pool);
                    });
                    if let Some(i) = self
                        .state
                        .keep_spent_blood(acting, play.card, play.mode, cost)
                    {
                        self.interrupts.push(i);
                    }
                    // Last pool ousts with effect (ANK 20220210).
                    a.oust_held |= pool > 0 && self.state.seats[seat.index()].pool == 0;
                }
                if let Some(&Effect::SearchEquip(equip)) = mode
                    .effects
                    .iter()
                    .find(|e| matches!(e, Effect::SearchEquip(_)))
                {
                    // Chosen upon success (spec §1.14.1, §3.4).
                    let acting = a.acting;
                    self.action = Some(a);
                    self.flow = Flow::LibrarySearch {
                        minion: acting,
                        equip,
                        to_hand: None,
                        free: false,
                        archetype: false,
                        hand: false,
                        in_play: &[],
                    };
                    return;
                }
                let ctx = PlayCtx { x, ..play };
                let mut in_play = None;
                if !target_ok {
                    a.outcome = Some(Outcome::Fizzled);
                }
                // Declaration effects already read; post-combat layers
                // wait until after combat.
                let later = mode.effects.iter().any(|e| {
                    matches!(
                        e,
                        Effect::PutOnActorIfOpposingNotReadyAfterCombat
                            | Effect::OpposingMayEndBeforeRangeTakingCard
                            | Effect::PutOnActorIfHuntSuccessful
                    )
                });
                self.card_burns = Some(Vec::new());
                for e in mode.effects.iter().filter(|_| target_ok).filter(|e| {
                    !(later && matches!(e, Effect::Layer(_)))
                        && !matches!(
                            e,
                            Effect::DeclareAction(_)
                                | Effect::AddStealth(_)
                                | Effect::StealthForClan { .. }
                                | Effect::StealthForSect { .. }
                                | Effect::StealthIfOwnTarget(_)
                                | Effect::StealthForTitled(_)
                                | Effect::IfBlocks(_)
                                | Effect::MayCancelCombatIfBlocked { .. }
                                | Effect::EnterCombatWithTarget
                                | Effect::EnterCombatWithRandomPreyMonster
                                | Effect::InResultingCombat(_)
                                | Effect::TargetActsInCombat
                                | Effect::Frenzy
                                | Effect::StillYours
                                | Effect::TitledCannotBlock
                                | Effect::TargetCannotBlock
                                | Effect::UnlockActor
                                | Effect::HuntAction
                                | Effect::HuntAt(_)
                                | Effect::BloodHuntIfHuntSuccessful
                                | Effect::CoagulateFromPicks { .. }
                                | Effect::UnlockAtEndIfReady
                                | Effect::BleedPoolCap(_)
                                | Effect::BurnPoolAtEndIfNotReady(_)
                                | Effect::TauntCombat(_)
                                | Effect::AshCardOfToHand(_)
                                | Effect::AshCardOfToLibraryTop(_)
                                | Effect::CorruptTargetMayStealAtCapacity
                                | Effect::PutOnActorIfHuntSuccessful
                                | Effect::UnlockActorIfHuntSuccessful
                                | Effect::ExchangeHandForAsh(_)
                                | Effect::UnlockForBloodIfSuccessful(_)
                                | Effect::SearchToHand { .. }
                                | Effect::AshEquipmentToActor
                        )
                }) {
                    if *e == Effect::EquipNamed {
                        let weapon = self.equip_named_from_hand(
                            &ctx,
                            a.named_equip_reduction,
                            a.named_equip_blood_reduction,
                            &a.named_equip_counters,
                        );
                        // Attach from ash heap only (LSJ 20030520-2).
                        if let (Some(w), Some(h)) = (weapon, a.put_on_equipped) {
                            if self.state.seats[h.seat.index()].ash.contains(&h.card) {
                                self.place_held_at(h, a.acting, Some(w));
                            }
                        }
                    } else {
                        let eff = self.boost_action_burn(*e, ctx.target, a.action_burn_plus);
                        self.apply_card_effect(eff, &ctx, &mut in_play);
                    }
                }
                if target_ok
                    && mode
                        .effects
                        .contains(&Effect::CorruptTargetMayStealAtCapacity)
                {
                    self.corrupt_may_steal(seat, ctx.target.minion());
                }
                // Named equipment paid to 0 pool ends without
                // resolving an oust.
                let seat_now = &self.state.seats[seat.index()];
                if seat_now.pool <= 0 && !seat_now.ousted {
                    self.action = Some(a);
                    if self.acting_pool_out(seat) {
                        return;
                    }
                    a = self.action.take().expect("action");
                }
                let burns = self.card_burns.take().unwrap_or_default();
                if a.directed_seat(&self.state).is_some() {
                    a.burned_owners.extend(burns);
                }
                if target_ok
                    && mode
                        .effects
                        .iter()
                        .any(|e| matches!(e, Effect::AshCardOfToHand(_)))
                {
                    self.ash_named_to_hand(a.seat, a.ash_named);
                }
                if let (true, Some(named)) = (target_ok, a.exchange) {
                    self.exchange_named(a.seat, named);
                }
                if let (true, Some(n)) = (
                    target_ok,
                    mode.effects.iter().find_map(|e| match e {
                        Effect::UnlockForBloodIfSuccessful(n) => Some(*n),
                        _ => None,
                    }),
                ) {
                    a.after_resolution_unlocks.push((a.acting, n));
                }
                if target_ok
                    && mode
                        .effects
                        .iter()
                        .any(|e| matches!(e, Effect::AshCardOfToLibraryTop(_)))
                {
                    let s = &mut self.state.seats[a.seat.index()];
                    if let Some(i) = a.ash_named.and_then(|n| s.ash.iter().position(|&x| x == n)) {
                        let (card, copy) = s.ash.take(i);
                        s.library.put(card, copy);
                    }
                }
                // Card enters play before any action combat starts.
                a.card_entered_play = in_play.is_some();
                if let Some(id) = in_play {
                    self.stamp_played_entry(seat, id, ctx.from);
                    self.enter_library_contest(id);
                }
                if target_ok && mode.effects.contains(&Effect::UnlockAtEndIfReady) {
                    a.unlock_at_end = true;
                }
                // Chosen vampires move 1 blood before combat, or
                // action cancels.
                let mut coagulated = None;
                if let Some(prevent) = mode.effects.iter().find_map(|e| match e {
                    Effect::CoagulateFromPicks { prevent } => Some(*prevent),
                    _ => None,
                }) {
                    let picks: Vec<MinionId> = ctx.picks.iter().flatten().copied().collect();
                    let x = picks.len() as u8;
                    if target_ok
                        && picks.iter().all(|m| {
                            let v = &self.state.minions[m.index()];
                            v.ready() && v.blood > 0
                        })
                    {
                        for m in &picks {
                            self.state.burn_blood(*m, 1);
                        }
                        self.state.action_capacity = Some((a.acting, x));
                        let b = self.state.minions[a.acting.index()].blood + x;
                        self.state.set_blood(a.acting, b);
                        a.strength_bonus += x;
                        coagulated = Some(if prevent { x } else { 0 });
                    } else {
                        a.canceled = true;
                    }
                }
                let target_ok = target_ok && !a.canceled;
                // Hunt for 1+n with bonuses (spec §3.1.1), skipped
                // if target lost (rules-qa 117.3).
                if let (true, Some(n)) = (
                    target_ok,
                    mode.effects.iter().find_map(|e| match e {
                        Effect::HuntAt(n) => Some(*n),
                        _ => None,
                    }),
                ) {
                    let acting = a.acting;
                    let n = self.state.hunt_amount(acting, 1 + n);
                    (a.hunt_successful, a.hunt_blood) = self.hunt_gain_blood(acting, n);
                    if a.hunt_successful {
                        self.action = Some(a);
                        self.successful_hunt_riders(acting);
                        a = self.action.take().expect("action context");
                    }
                }
                // Attaches on successful hunt; second copy ignored
                // (spec §1.1.3).
                if a.hunt_successful
                    && mode.effects.contains(&Effect::PutOnActorIfHuntSuccessful)
                    && self.state.minions[a.acting.index()].present()
                {
                    let placed = self.place_now(
                        CardInPlay {
                            by: Some(a.acting),
                            ..CardInPlay::entering(
                                ctx.card,
                                *ctx.copy,
                                seat,
                                Some(a.acting),
                                ctx.mode,
                            )
                        },
                        crate::plays::ModeLayers::Push,
                        true,
                    );
                    if let Some(id) = placed {
                        self.stamp_played_entry(seat, id, ctx.from);
                    }
                    a.card_entered_play |= placed.is_some();
                }
                if a.hunt_successful
                    && mode.effects.contains(&Effect::UnlockActorIfHuntSuccessful)
                    && self.state.minions[a.acting.index()].present()
                {
                    self.unlock_minion(a.acting);
                }
                // Actor or active seat ousted by effects ends the action.
                if self.state.seats[seat.index()].ousted {
                    a.oust_held = false;
                    self.action = Some(a);
                    self.acting_seat_ousted();
                    return;
                }
                if self.state.seats[self.state.active.index()].ousted {
                    self.action = Some(a);
                    if !self.release_held_oust() {
                        if self.ousting.is_some() {
                            self.flow = Flow::Action;
                        } else if self.state.living() > 1 {
                            self.next_turn();
                        }
                    }
                    return;
                }
                // Sequential combats if both ready, prey first
                // (LSJ 20070319).
                if let Some(n) = mode.effects.iter().find_map(|e| match e {
                    Effect::TauntCombat(n) => Some(*n),
                    _ => None,
                }) {
                    if let (true, Target::Minion(p), Some(q)) =
                        (target_ok, ctx.target, ctx.picks[0])
                    {
                        let ready = |m: MinionId| self.state.minions[m.index()].ready();
                        if ready(p) && ready(q) && self.state.may_rush(p, q) {
                            self.action = Some(a);
                            if self.start_combat_at_resolution(p, q) {
                                self.combat.as_mut().expect("combat").one_ready_gains =
                                    Some((n, ctx.source()));
                            }
                            return;
                        }
                    }
                }
                // "Enter combat with a minion": the combat is the
                // resolution, the action successful after it (spec §3.7.5).
                if target_ok && mode.effects.contains(&Effect::EnterCombatWithTarget) {
                    let t = ctx.target.minion();
                    if self.state.minions[a.acting.index()].ready()
                        && !self.state.sworn_apart(a.acting, t)
                        && !self.state.barred_from_new_combat(t)
                    {
                        let acting = a.acting;
                        let tags = crate::combat::played_tags(&ctx);
                        let riders: Vec<Rider> = mode
                            .effects
                            .iter()
                            .filter_map(|e| match e {
                                Effect::InResultingCombat(r) => Some((acting, *r, tags)),
                                _ => None,
                            })
                            .collect();
                        self.action = Some(a);
                        if self.release_held_oust() {
                            return;
                        }
                        if mode.effects.contains(&Effect::TargetActsInCombat) {
                            // Locked at combat start (ANK 20200702),
                            // treated as acting during combat.
                            self.state.minions[t.index()].locked = true;
                            self.start_combat_at_resolution(t, acting);
                        } else {
                            self.start_combat_at_resolution(acting, t);
                        }
                        if let (Some(x), Some(c)) =
                            (coagulated.filter(|&x| x > 0), self.combat.as_mut())
                        {
                            if let Some(i) = c.side_of_minion(acting) {
                                c.sides[i].combat_prevents += x;
                            }
                        }
                        let c = self.combat.as_mut().expect("combat");
                        for e in mode.effects {
                            match *e {
                                Effect::OpposingBurnsPoolIfOneReadyAfterCombat(n) => {
                                    let card = crate::notes::Source::Played {
                                        card: ctx.card,
                                        copy: *ctx.copy,
                                    };
                                    c.one_ready_burn = Some((n, card));
                                }
                                Effect::PutOnActorIfOpposingNotReadyAfterCombat => {
                                    c.put_if_opposing_down =
                                        Some(crate::combat::Held::from_play(&ctx, acting, 0));
                                }
                                Effect::OpposingMayEndBeforeRangeTakingCard => {
                                    if let Some(i) = c.side_of_minion(t) {
                                        c.sides[i].end_option =
                                            Some(crate::combat::Held::from_play(&ctx, t, 0));
                                    }
                                }
                                _ => {}
                            }
                        }
                        self.combat_riders(&riders);
                        return;
                    }
                }
                // Random prey's monster combat if imbued still ready.
                if target_ok
                    && mode
                        .effects
                        .contains(&Effect::EnterCombatWithRandomPreyMonster)
                {
                    let Target::Seat(prey) = ctx.target else {
                        unreachable!("a random prey monster without its seat");
                    };
                    let monsters: Vec<MinionId> = self
                        .state
                        .minions_of(prey)
                        // Torpid ones too (D28).
                        .filter(|&m| {
                            self.state.minions[m.index()].present() && self.state.is_monster(m)
                        })
                        .collect();
                    if !monsters.is_empty() && self.state.minions[a.acting.index()].ready() {
                        let t = monsters[self.rng.effect().below(monsters.len())];
                        let acting = a.acting;
                        self.action = Some(a);
                        self.start_combat_at_resolution(acting, t);
                        return;
                    }
                }
                // Own ash heap equipment at half cost with reductions
                // (spec §1.7.3; spec §1.8.2).
                if target_ok && mode.effects.contains(&Effect::AshEquipmentToActor) {
                    if let Some(found) = self.ash_equipment_to_actor(&ctx) {
                        self.action = Some(a);
                        self.equip_found_with_terms(found);
                        return;
                    }
                }
                if let (true, Some((filter, shown))) = (
                    target_ok,
                    mode.effects.iter().find_map(|e| match *e {
                        Effect::SearchToHand { filter, shown } => Some((filter, shown)),
                        _ => None,
                    }),
                ) {
                    let acting = a.acting;
                    self.action = Some(a);
                    self.flow = Flow::LibrarySearch {
                        minion: acting,
                        equip: &[],
                        to_hand: Some((filter, shown)),
                        free: false,
                        archetype: false,
                        hand: false,
                        in_play: &[],
                    };
                    return;
                }
                if a.card_hunt {
                    self.state.minions[a.acting.index()].must_hunt = false;
                }
                if target_ok
                    && mode.effects.contains(&Effect::UnlockActor)
                    && !a.no_unlock
                    && self.state.minions[a.acting.index()].present()
                {
                    self.unlock_minion(a.acting);
                }
                // Post-hunt Blood Hunt, at capacity too (LSJ 20090411),
                // in resolution (LSJ 20100112), no
                // diablerie (LSJ 20090724).
                if mode.effects.contains(&Effect::BloodHuntIfHuntSuccessful)
                    && a.hunt_successful
                    && self.state.minions[a.acting.index()].present()
                    && !self.state.blood_hunt_barred(a.acting)
                {
                    let acting = a.acting;
                    self.action = Some(a);
                    if self.release_held_oust() {
                        return;
                    }
                    self.start_referendum(RefKind::BloodHunt { diablerist: acting }, seat, None);
                    return;
                }
            }
            ActionKind::BurnCard => {
                // Granted action cost paid now; unpayable fizzles
                // (ANK 20210124).
                let (cost, blood) = self.granted_cost(&a);
                let src = a.source.expect("source").card();
                let edge = self.granted_effects(&a).contains(&Effect::BurnEdge);
                if short
                    || self.state.seats[seat.index()].pool < cost as i32
                    || self.state.minions[a.acting.index()].blood < blood
                {
                    return self.fizzle_short(a, blood, cost as i32);
                }
                let acting = a.acting;
                self.paying(|e| {
                    e.state.lose_blood(acting, blood);
                    e.state.seats[seat.index()].lose_pool(cost as i32);
                });
                if edge {
                    self.lose_edge(seat);
                }
                a.blood_cost += blood;
                // Ally pays life, burning on its last (rules-qa 73.5).
                if blood > 0
                    && self.state.minions[acting.index()].is_ally()
                    && self.state.minions[acting.index()].blood == 0
                {
                    self.lifeless(acting);
                }
                let host = self.state.cards[src.index()].host;
                let effects = self.granted_effects(&a);
                // Host blood loss read before card burns.
                let host_loss: u8 = effects
                    .iter()
                    .map(|e| match e {
                        Effect::BurnedCardHostLosesBloodOrLife(n) => *n,
                        _ => 0,
                    })
                    .sum();
                if let Some(h) =
                    host.filter(|h| host_loss > 0 && self.state.minions[h.index()].present())
                {
                    if self.state.burn_blood_or_life(h, host_loss) {
                        self.lifeless(h);
                    }
                }
                // Burned by second such action by any seat
                // (ANK 20170202-2).
                let at = effects.iter().find_map(|e| match e {
                    Effect::BurnSelfAtCounters(n) => Some(*n),
                    _ => None,
                });
                if effects.contains(&Effect::ShuffleSourceIntoLibrary) {
                    self.shuffle_into_library(src);
                } else if let Some(n) = at {
                    let add: u8 = effects
                        .iter()
                        .map(|e| match e {
                            Effect::AddCounter(k) => *k,
                            _ => 0,
                        })
                        .sum();
                    let c = &mut self.state.cards[src.index()];
                    c.counters += add;
                    if c.counters >= n {
                        self.burn_card_in_play(src);
                    }
                } else {
                    // Offer another seat's location-burn effect
                    // (LSJ 20001121).
                    self.burn_location_by(src, a.seat);
                }
                if effects.contains(&Effect::UnlockActor)
                    && !a.no_unlock
                    && self.state.minions[a.acting.index()].present()
                {
                    self.unlock_minion(a.acting);
                }
                // Burn-source effects and lasting strength (D33).
                for e in effects {
                    match *e {
                        Effect::ActorLasting(l, until)
                            if self.state.minions[a.acting.index()].present() =>
                        {
                            self.state.minions[a.acting.index()]
                                .timed
                                .push((l, until, seat))
                        }
                        Effect::ActingVampireTakesDamage(n)
                            if self.state.minions[a.acting.index()].is_vampire() =>
                        {
                            self.damage_out_of_combat(a.acting, n, false)
                        }
                        Effect::ActingMinionTakesDamage(n)
                            if self.state.minions[a.acting.index()].present() =>
                        {
                            self.damage_out_of_combat(a.acting, n, false)
                        }
                        _ => {}
                    }
                }
                for e in effects {
                    if let (Effect::LockHostSkipNextUnlock(who), Some(h)) = (e, host) {
                        if self.state.minions[h.index()].present() && who.is(&self.state, h) {
                            let v = &mut self.state.minions[h.index()];
                            v.locked = true;
                            v.skip_unlock = true;
                        }
                    }
                }
                if self.state.seats[seat.index()].pool == 0 {
                    self.action = Some(a);
                    if self.acting_pool_out(seat) {
                        return;
                    }
                    a = self.action.take().expect("action");
                }
            }
            ActionKind::StealCard => {
                let src = a.source.expect("source").card();
                if self.state.cards[src.index()].host.is_some() {
                    self.state.set_host(src, a.acting);
                } else {
                    self.give_card_control(src, seat);
                }
            }
            ActionKind::Ability => {
                let effects = self.granted_effects(&a);
                if void {
                    // Fizzle counts as success, still fetching ash card
                    // (owner, 2026-10-17; spec §3.1.1).
                    for e in effects {
                        if let Effect::AshCardToHandOnSuccess(of) = *e {
                            a.ash_to_hand_on_name = true;
                            self.interrupts
                                .push(crate::draws::Interrupt::NameOwnAshCard {
                                    seat,
                                    of,
                                    upto: false,
                                });
                        }
                        // Success gain applies on fizzle
                        // (LSJ 20090826; spec §3.1.1).
                        if *e == Effect::ActingGainsConviction {
                            self.interrupts
                                .push(crate::draws::Interrupt::GainConviction {
                                    seat,
                                    minion: a.acting,
                                    library: false,
                                });
                        }
                    }
                    return self.fizzle(a);
                }
                let counters = match a.source {
                    Some(cards::AbilitySource::Card(c)) => self.state.cards[c.index()].counters,
                    _ => 0,
                };
                let (blood, pool) = effects.iter().fold((0u8, 0u8), |(b, p), e| match e {
                    Effect::PayBlood(n) | Effect::PayLife(n) => (b + n, p),
                    Effect::PayBloodPerCounter => (b + counters, p),
                    Effect::PayPool(n) => (b, p + n),
                    _ => (b, p),
                });
                let acting = a.acting;
                // The conviction named: still on the acting imbued, or the
                // action fizzles (rules-qa 48.8's declared payment).
                let conviction = effects
                    .contains(&Effect::PayConviction)
                    .then_some(a.conviction);
                let unpaid = conviction.is_some_and(|c| {
                    !c.is_some_and(|c| {
                        let c = &self.state.cards[c.index()];
                        c.present() && c.host == Some(acting)
                    })
                });
                // Action discard cost read at resolution (rules-digest
                // D20; spec §3.1.1), short if fewer (ANK 20210124).
                let terms = match (a.source, a.ability) {
                    (Some(src), Some(ab)) => src.mode(&self.state, ab).terms,
                    _ => None,
                };
                let discard = match terms {
                    Some(cards::Terms::Discard { n, of }) => {
                        Some((n, of, self.state.hand_picks(seat, of).len()))
                    }
                    _ => None,
                };
                let discard_now = |e: &mut Self| {
                    if let Some((n, of, have)) = discard {
                        let left = n.min(have.min(u8::MAX as usize) as u8);
                        if left > 0 {
                            e.interrupts.push(crate::draws::Interrupt::DiscardChosen {
                                seat,
                                left,
                                done: 0,
                                of: Some(of),
                                optional: false,
                                hold: false,
                            });
                        }
                    }
                };
                let employs_from_ash = effects
                    .iter()
                    .any(|e| matches!(e, Effect::EmployFromOwnAsh(_)));
                let (due_blood, due_pool) = if employs_from_ash {
                    if let Some((c, m)) = a.ash_named.zip(a.ash_named_mode) {
                        let (rp, rb) = self.employ_cost(seat, acting, c, m);
                        let rb = self.blood_if_any(acting, c, m, rb.saturating_add(blood));
                        (rb, i32::from(pool) + rp)
                    } else {
                        (blood, i32::from(pool))
                    }
                } else {
                    (blood, i32::from(pool))
                };
                let ash_retainer_short = employs_from_ash
                    && a.ash_named.zip(a.ash_named_mode).is_some_and(|(c, m)| {
                        let (rp, rb) = self.employ_cost(seat, acting, c, m);
                        let rctx = PlayCtx {
                            grant_surcharge: blood,
                            ..PlayCtx::new(seat, c, m, Some(acting), Target::None, 0)
                        };
                        let (rp, rb) = self.with_potential(&rctx, rp, rb.saturating_add(blood), 0);
                        self.state.seats[seat.index()].pool < i32::from(pool) + rp
                            || self.state.minions[acting.index()].blood < rb
                    });
                if short
                    || ash_retainer_short
                    || (!employs_from_ash && self.state.minions[acting.index()].blood < blood)
                    || self.state.seats[seat.index()].pool < pool as i32
                    || unpaid
                    || discard.is_some_and(|(n, _, have)| have < n as usize)
                {
                    if let (Some(Some(c)), false) = (conviction, unpaid) {
                        self.burn_card_in_play(c);
                    }
                    discard_now(self);
                    return self.fizzle_short(a, due_blood, due_pool);
                }
                discard_now(self);
                if let Some(Some(c)) = conviction {
                    self.burn_card_in_play(c);
                }
                // `EmployFromOwnAsh` folds `blood` into the retainer's cost so
                // optional retainer reductions apply (spec §1.7.3).
                let upfront_blood = if employs_from_ash { 0 } else { blood };
                self.paying(|e| e.state.lose_blood(acting, upfront_blood));
                a.blood_cost += upfront_blood;
                // An ally paying its last life burns: the action still
                // resolves, a combat it would enter ends at once (LSJ
                // 20080512).
                if upfront_blood > 0
                    && self.state.minions[acting.index()].is_ally()
                    && self.state.minions[acting.index()].blood == 0
                {
                    self.lifeless(acting);
                }
                self.paying(|e| e.state.seats[seat.index()].lose_pool(pool as i32));
                // Last pool ousts with effect (ANK 20220210).
                a.oust_held |= pool > 0 && self.state.seats[seat.index()].pool == 0;
                let src = a.source.expect("source");
                let (target, exchange) = (a.target, a.exchange);
                let card = match src {
                    cards::AbilitySource::Card(c) => self.state.cards[c.index()].card,
                    cards::AbilitySource::Vampire(_) => u16::MAX,
                };
                let ability = a.ability.expect("ability");
                let mut ctx = PlayCtx::new(seat, card, ability, Some(acting), target, 0);
                ctx.ash = a.ash_vampire_named.map(|c| (seat, c));
                let named_discipline = a.named_discipline;
                self.action = Some(a);
                for e in effects {
                    let how = e.granted();
                    match how
                        .unwrap_or_else(|| unreachable!("not a granted action's effect: {e:?}"))
                    {
                        Granted::Passed => {}
                        Granted::Shared
                            if matches!(
                                e,
                                Effect::BloodToUncontrolledTarget(_)
                                    | Effect::LockHeldForUncontrolledBloodX(_)
                            ) && !self.uncontrolled_target_left(&ctx) => {}
                        // Already-locked target is a no-op
                        // (PIB 20121031; rules-qa 17.4).
                        Granted::Shared => {
                            let plus = self.action.as_ref().map_or(0, |a| a.action_burn_plus);
                            let eff = self.boost_action_burn(*e, ctx.target, plus);
                            self.apply_shared_effect(eff, &ctx, By::Ability(src));
                        }
                        Granted::Play => self.apply_card_effect(*e, &ctx, &mut None),
                        Granted::Own => match *e {
                            Effect::AddCounter(n) => {
                                let c = src.card();
                                if self.state.cards[c.index()].present() {
                                    self.state.cards[c.index()].counters += n;
                                }
                            }
                            Effect::GreatBeastAtEleven => {
                                let c = src.card();
                                self.great_beast_at_eleven(c);
                            }
                            Effect::RemoveAllSourceCounters => {
                                let c = src.card();
                                if self.state.cards[c.index()].present() {
                                    self.state.cards[c.index()].counters = 0;
                                }
                            }
                            Effect::CountersToPool => {
                                let c = src.card();
                                if self.state.cards[c.index()].present() {
                                    let n =
                                        std::mem::take(&mut self.state.cards[c.index()].counters);
                                    self.state.gain_pool(seat, n as i32);
                                    if n > 0 {
                                        self.note_emptied(c, seat);
                                        self.burn_if_emptied(c);
                                    }
                                }
                            }
                            Effect::SearchToHand { filter, shown } => {
                                self.flow = Flow::LibrarySearch {
                                    minion: acting,
                                    equip: &[],
                                    to_hand: Some((filter, shown)),
                                    free: false,
                                    archetype: false,
                                    hand: false,
                                    in_play: &[],
                                };
                                return;
                            }
                            Effect::ExchangeHandForAsh(_) => {
                                // `None` when scrubbed in `rollout_clone`.
                                if let Some(named) = exchange {
                                    self.exchange_named(seat, named);
                                }
                            }
                            // Named ally still in ash heap (`ability_void`
                            // fizzles unpaid if gone, ANK 20210124).
                            Effect::AllyFromAshLocked(_) => {
                                let named = self.action.as_ref().and_then(|a| a.ash_named);
                                if let Some(card) =
                                    named.filter(|c| self.state.seats[seat.index()].ash.contains(c))
                                {
                                    self.raise_ash_ally(seat, card, true);
                                }
                            }
                            // Named retainer from ash heap; optional cost
                            // reductions prompt in CostTerms (spec §1.7.3).
                            Effect::EmployFromOwnAsh(of) => {
                                let named = self.action.as_ref().and_then(|a| a.ash_named);
                                let acting = self.action.as_ref().map(|a| a.acting);
                                if let (Some(card), Some(m)) = (named, acting) {
                                    if self.employ_from_ash(seat, m, card, of, blood) {
                                        return;
                                    }
                                }
                            }
                            Effect::RaiseAshMinionRepresented(of) => {
                                let named = self.action.as_ref().and_then(|a| a.ash_minion_named);
                                if let Some((from, card, crypt)) = named {
                                    let heap = &mut self.state.seats[from.index()];
                                    let pile = if crypt {
                                        &mut heap.ash_crypt
                                    } else {
                                        &mut heap.ash
                                    };
                                    if let Some(i) = pile.iter().position(|&c| c == card) {
                                        let (card, copy) = pile.take(i);
                                        heap.unmark_burned(copy);
                                        heap.burned_allies.0.retain(|&c| c != copy);
                                        self.raise_represented(
                                            seat,
                                            card,
                                            crypt,
                                            from,
                                            crate::copies::Untracked(copy),
                                            of,
                                        );
                                    }
                                }
                            }
                            Effect::AshVampireToUncontrolled => {
                                let named = self.action.as_ref().and_then(|a| a.ash_vampire_named);
                                let s = &mut self.state.seats[seat.index()];
                                if let Some(i) = named
                                    .and_then(|card| s.ash_crypt.iter().position(|&c| c == card))
                                {
                                    let (card, copy) = s.ash_crypt.take(i);
                                    s.uncontrolled.push(crate::state::UncontrolledSlot {
                                        card,
                                        copy: crate::copies::Untracked(copy),
                                        counters: 0,
                                        banished: None,
                                    });
                                }
                            }
                            Effect::EnterCombatWithTarget => {
                                let t = target.minion();
                                if self.state.minions[acting.index()].ready() {
                                    let tags = self.in_play_tags(src);
                                    let riders: Vec<Rider> = effects
                                        .iter()
                                        .filter_map(|e| match e {
                                            Effect::InResultingCombat(r) => {
                                                Some((acting, *r, tags))
                                            }
                                            _ => None,
                                        })
                                        .collect();
                                    if self.start_combat_at_resolution(acting, t) {
                                        self.combat_riders(&riders);
                                    }
                                    return;
                                }
                            }
                            // Ally's card maps to its minion lock.
                            Effect::LockTargetCard => {
                                let c = target.card();
                                if self.state.cards[c.index()].present() {
                                    self.lock_card(c);
                                }
                            }
                            Effect::StealTargetCard => {
                                let c = target.card();
                                if !self.state.contests_itself(c, seat) {
                                    self.state.take_card(c, acting);
                                }
                            }
                            // Equipment and chosen holder rechecked
                            // at resolution (rules-digest D1).
                            Effect::TargetCardToChosen(kind) => {
                                let c = target.card();
                                let holder = self.action.as_ref().and_then(|a| a.holder);
                                let st = &self.state;
                                if let Some(h) = holder.filter(|&h| {
                                    let v = &st.minions[h.index()];
                                    kind.admits(v)
                                        && v.owner == seat
                                        && st.can_hold(h, st.cards[c.index()].card, &[])
                                }) {
                                    self.move_card_onto(c, h);
                                }
                            }
                            // Source counter and destination room
                            // rechecked at resolution (D1).
                            Effect::MoveTargetCounterToChosen(filter) => {
                                let c = target.card();
                                let to = self.action.as_ref().and_then(|a| a.counter_to);
                                if let Some(to) = to.filter(|&to| {
                                    self.counter_destinations(seat, filter).contains(&to)
                                }) {
                                    if self.state.cards[c.index()].counters > 0 {
                                        self.state.cards[c.index()].counters -= 1;
                                        self.state.cards[to.index()].counters += 1;
                                        self.note_emptied(c, seat);
                                        self.burn_if_emptied(c);
                                    }
                                }
                            }
                            Effect::TargetYieldsTitle => {
                                let t = target.minion();
                                self.yield_title(t);
                            }
                            Effect::MoveSourceToTarget => {
                                self.move_source_card(src.card(), target.minion())
                            }
                            Effect::MoveSourceToActor => {
                                if self.state.minions[acting.index()].present() {
                                    self.move_source_card(src.card(), acting)
                                }
                            }
                            // Younger vampire yields immediately.
                            Effect::GainLiaison => {
                                let t = crate::crypt::Title::Independent {
                                    name: "Liaison",
                                    votes: 4,
                                };
                                let holder = (0..self.state.minions.len())
                                    .map(|i| MinionId(i as u32))
                                    .find(|&h| {
                                        h != acting
                                            && self.state.minions[h.index()].in_play
                                            && self.state.claimed_title(h) == t
                                    });
                                let gains = match holder {
                                    Some(h)
                                        if self.state.younger_by(
                                            h,
                                            acting,
                                            self.state.minions[acting.index()].owner,
                                        ) =>
                                    {
                                        self.state.minions[h.index()].granted_title = None;
                                        true
                                    }
                                    Some(_) => false,
                                    None => true,
                                };
                                if gains && self.state.minions[acting.index()].in_play {
                                    self.gain_title(acting, t, None);
                                    self.release_held(Release::Liaison);
                                }
                            }
                            // Gain 1 life even above starting life
                            // (ANK 20171109).
                            Effect::AddHostBlood(n) => {
                                let b = self.state.minions[acting.index()].blood + n;
                                self.state.set_blood(acting, b);
                            }
                            // Any copy of named card (LSJ 20050228) if
                            // source still held (RTR 19960221).
                            Effect::AshCardToHandNamed => {
                                let named = self.action.as_ref().and_then(|a| a.ash_named);
                                let c = src.card();
                                let on = self.state.cards[c.index()].present()
                                    && self.state.cards[c.index()].host == Some(acting);
                                let s = &mut self.state.seats[seat.index()];
                                if let (true, Some(i)) =
                                    (on, named.and_then(|n| s.ash.iter().position(|&x| x == n)))
                                {
                                    let (card, copy) = s.ash.take(i);
                                    s.hand.put(card, copy);
                                }
                            }
                            // Discard down settles at action end.
                            Effect::AshCardOfToHand(_) => {
                                let named = self.action.as_ref().and_then(|a| a.ash_named);
                                self.ash_named_to_hand(seat, named);
                            }
                            Effect::AshCardToHandOnSuccess(of) => {
                                if let Some(a) = self.action.as_mut() {
                                    a.ash_to_hand_on_name = true;
                                }
                                self.interrupts
                                    .push(crate::draws::Interrupt::NameOwnAshCard {
                                        seat,
                                        of,
                                        upto: false,
                                    });
                            }
                            Effect::RemoveUncontrolledForBlood(n) => {
                                let named = self.action.as_ref().and_then(|a| a.uncontrolled_named);
                                let slots = &self.state.seats[seat.index()].uncontrolled;
                                if let (Some((i, card)), Target::Uncontrolled(t)) = (named, target)
                                {
                                    let (i, t) = (i as usize, t as usize);
                                    if i < slots.len() && t < slots.len() && slots[i].card == card {
                                        let gone = self.burn_slot(seat, i);
                                        let s = &mut self.state.seats[seat.index()];
                                        s.removed_crypt.put(gone.card, *gone.copy);
                                        let t = if t > i { t - 1 } else { t };
                                        self.state.add_uncontrolled_blood(seat, t, n);
                                    }
                                }
                            }
                            Effect::DrawThenDiscardDown(n) => {
                                for _ in 0..n {
                                    let s = &mut self.state.seats[seat.index()];
                                    if let Some((c, copy)) = s.library.take_top() {
                                        s.hand.put(c, copy);
                                        self.offer_redraw(seat, c);
                                    }
                                }
                            }
                            Effect::DrawUpToThenDiscardDown(max) => {
                                self.interrupts
                                    .push(crate::draws::Interrupt::DrawUpTo { seat, max });
                            }
                            Effect::PreyAshPairHunt(bonus) => {
                                let prey = self.state.prey(seat);
                                let named = self.action.as_ref().and_then(|a| a.ash_named);
                                let ps = &mut self.state.seats[prey.index()];
                                let pair = named
                                    .filter(|&c| ps.ash.iter().filter(|&&x| x == c).count() >= 2);
                                let card = pair.expect("the pair read before the cost");
                                for _ in 0..2 {
                                    let i = ps.ash.iter().position(|&x| x == card).expect("copy");
                                    let (_, copy) = ps.ash.take(i);
                                    ps.removed.put(card, copy);
                                }
                                let n = self.state.hunt_amount(acting, 1 + bonus);
                                let successful = self.hunt_gain(acting, n);
                                if let Some(a) = self.action.as_mut() {
                                    a.hunt_successful = successful;
                                }
                                if successful {
                                    self.successful_hunt_riders(acting);
                                }
                            }
                            // Target burned and ally removed
                            // (spec §1.7), or counter-linked and removed.
                            Effect::LinkCounterToTargetSeat => {
                                let by = self.state.cards[src.card().index()].by;
                                if let (Some(by), Target::Seat(t)) = (by, target) {
                                    self.state.seats[t.index()].links.0.push(by);
                                }
                            }
                            Effect::RemoveHostFromGame => {
                                let h = self.state.cards[src.card().index()].bearer();
                                if let Some(h) = h.filter(|h| self.state.minions[h.index()].in_play)
                                {
                                    self.remove_from_game(h);
                                }
                            }
                            Effect::RemoveActorToBurnTarget => {
                                match target {
                                    Target::Minion(t) => self.burn_minion(t),
                                    Target::Card(c) => self.burn_card_in_play(c),
                                    _ => {}
                                }
                                if self.state.minions[acting.index()].in_play {
                                    self.remove_from_game(acting);
                                }
                            }
                            Effect::PaidConvictionToTarget => {
                                let paid = self.action.as_ref().and_then(|a| a.conviction);
                                if let (Some(c), Target::Minion(t)) = (paid, target) {
                                    let card = self.state.cards[c.index()].card;
                                    let ash = &self.state.seats[seat.index()].ash;
                                    let k = ash.iter().rposition(|&x| x == card);
                                    let v = &self.state.minions[t.index()];
                                    if let Some(k) = k.filter(|_| v.present() && v.is_imbued()) {
                                        let (_, copy) = self.state.seats[seat.index()].ash.take(k);
                                        self.gain_conviction(t, card, copy, seat);
                                    }
                                }
                            }
                            Effect::ActingGainsConviction => {
                                self.interrupts
                                    .push(crate::draws::Interrupt::GainConviction {
                                        seat,
                                        minion: acting,
                                        library: false,
                                    });
                            }
                            Effect::ReorderTop { n, unlock } => {
                                if unlock {
                                    self.effect_unlock(acting);
                                }
                                let total =
                                    (n as usize).min(self.state.seats[seat.index()].library.len());
                                if total > 1 {
                                    self.interrupts.push(crate::draws::Interrupt::Reorder {
                                        seat,
                                        total: total as u8,
                                        placed: 0,
                                    });
                                }
                            }
                            Effect::HeldVampireBecomesGargoyle => {
                                self.recruit_gargoyle(src.card(), acting);
                            }
                            Effect::FledglingFromNamedMaster => {
                                let named = self.action.as_ref().and_then(|a| a.named_master);
                                self.fledgling_from_named_master(seat, acting, named);
                            }
                            Effect::SearchDisciplineMasterOntoActor(named) => {
                                self.interrupts
                                    .push(crate::draws::Interrupt::DisciplineSearch {
                                        seat,
                                        minion: acting,
                                        named,
                                        left: 1,
                                        entering: false,
                                        hand_or_burn: false,
                                        no_hand: false,
                                        library_only: false,
                                        by_card: true,
                                    });
                            }
                            Effect::SearchPutInPlayPaid(filters) => {
                                self.flow = Flow::LibrarySearch {
                                    minion: acting,
                                    equip: &[],
                                    to_hand: None,
                                    free: false,
                                    archetype: false,
                                    hand: false,
                                    in_play: filters,
                                };
                                return;
                            }
                            Effect::SearchArchetypeOntoActor => {
                                self.state.gain_blood(acting, 1);
                                self.flow = Flow::LibrarySearch {
                                    minion: acting,
                                    equip: &[],
                                    to_hand: None,
                                    free: false,
                                    archetype: true,
                                    hand: false,
                                    in_play: &[],
                                };
                                return;
                            }
                            Effect::SearchEquipForTarget => {
                                self.flow = Flow::LibrarySearch {
                                    minion: target.minion(),
                                    equip: &[],
                                    to_hand: None,
                                    free: false,
                                    archetype: false,
                                    hand: true,
                                    in_play: &[],
                                };
                                return;
                            }
                            Effect::SearchEquip(equip) | Effect::SearchEquipFree(equip) => {
                                self.flow = Flow::LibrarySearch {
                                    minion: acting,
                                    equip,
                                    to_hand: None,
                                    free: matches!(e, Effect::SearchEquipFree(_)),
                                    archetype: false,
                                    hand: false,
                                    in_play: &[],
                                };
                                return;
                            }
                            Effect::BurnCorruptionFromTarget => {
                                let t = target.minion();
                                let v = &self.state.minions[t.index()];
                                if let [(owner, _)] = v.corruption[..] {
                                    self.state.burn_corruption(t, owner, 1, seat);
                                } else {
                                    self.interrupts.push(
                                        crate::draws::Interrupt::CorruptionOwner {
                                            seat,
                                            minion: t,
                                        },
                                    );
                                }
                            }
                            Effect::ExchangeRandomHandForNamedAsh => {
                                let named = self.action.as_ref().and_then(|a| a.ash_named);
                                if let (Target::Seat(of), Some(card)) = (target, named) {
                                    let s = &mut self.state.seats[of.index()];
                                    let at = s.ash.iter().rposition(|&c| c == card);
                                    if let (Some(at), false) = (at, s.hand.is_empty()) {
                                        let i = self.rng.effect().below(s.hand.len());
                                        let (h, hc) = s.hand.take(i);
                                        let (a, ac) = s.ash.take(at);
                                        s.to_ash(h, hc);
                                        s.hand.put(a, ac);
                                    }
                                }
                            }
                            Effect::StealTargetRetainerLife => {
                                if let Target::Card(c) = target {
                                    let n = self.state.cards[c.index()].counters;
                                    if self.state.cards[c.index()].present() && n > 0 {
                                        // Replacement burns blood
                                        // before converting life
                                        // (ANK 20180525).
                                        self.retainer_loses_life(c, n);
                                        self.state.gain_blood(acting, n);
                                    }
                                }
                            }
                            Effect::ActorCounter(k) => self.state.add_minion_counter(acting, k),
                            Effect::NamedAshCardsToLibraryShuffled(_) => {
                                let names = self
                                    .action
                                    .as_ref()
                                    .map(|a| a.ash_names.clone())
                                    .unwrap_or_default();
                                let s = &mut self.state.seats[seat.index()];
                                for n in names {
                                    if let Some(i) = s.ash.iter().position(|&x| x == n) {
                                        let (card, copy) = s.ash.take(i);
                                        s.library.put(card, copy);
                                    }
                                }
                                self.shuffle_library(seat);
                            }
                            Effect::ActorBecomesNamedClan => {
                                if let Some(clan) = self.action.as_ref().and_then(|a| a.clan_named)
                                {
                                    self.state.minions[acting.index()].clan_change = Some(clan);
                                }
                            }
                            Effect::TargetCounter(k) => {
                                self.state.add_minion_counter(target.minion(), k)
                            }
                            Effect::BurnActorSeduction => {
                                self.state.minions[acting.index()]
                                    .sub_counter(cards::MinionCounter::Seduction, 1);
                            }
                            Effect::GraftOnTarget => {
                                let v = &mut self.state.minions[target.minion().index()];
                                v.grafts = v.grafts.saturating_add(1);
                            }
                            Effect::StealTargetTitle => {
                                let t = target.minion();
                                self.steal_title(acting, t);
                            }
                            Effect::StealBloodFromTarget(n) => {
                                let t = target.minion();
                                // Hunt bonus adds stolen blood
                                // (RTR 20030519).
                                let hunt = self.action.as_ref().is_some_and(|a| a.card_hunt);
                                let n = if hunt {
                                    self.state.hunt_amount(acting, n)
                                } else {
                                    n
                                };
                                let taken = n.min(self.state.minions[t.index()].blood);
                                self.state.lose_blood(t, taken);
                                // Excess or blocked hunt blood goes to
                                // bank (LSJ 20010809-1).
                                let gains = !hunt || self.state.hunt_gains(acting);
                                if gains {
                                    self.state.gain_blood(acting, taken);
                                    self.state.note_taken(acting, t, taken);
                                }
                                self.stealer_damaged(Some(acting), t, taken);
                                // Hunt stealing 0 blood fails
                                // (LSJ 20050720-2).
                                if hunt && gains && taken > 0 {
                                    self.action.as_mut().expect("action").hunt_successful = true;
                                    self.state.spend_once_hunt(acting);
                                    self.successful_hunt_riders(acting);
                                }
                                // Ally life stolen as blood burns at 0.
                                let v = &self.state.minions[t.index()];
                                if v.present() && v.is_ally() && v.blood == 0 {
                                    self.lifeless(t);
                                }
                            }
                            Effect::StealBloodUpTo(n) => {
                                let t = target.minion();
                                let max = n.min(self.state.minions[t.index()].blood);
                                if max <= 1 {
                                    self.state.lose_blood(t, max);
                                    self.state.gain_blood(acting, max);
                                    self.state.note_taken(acting, t, max);
                                } else {
                                    self.interrupts.push(crate::draws::Interrupt::StealUpTo {
                                        seat,
                                        from: t,
                                        to: acting,
                                        max,
                                    });
                                }
                            }
                            Effect::TargetBurnsBloodUpTo(n) => {
                                let t = target.minion();
                                let max = n.min(self.state.minions[t.index()].blood);
                                if max <= 1 {
                                    self.state.lose_blood(t, max);
                                } else {
                                    self.interrupts
                                        .push(crate::draws::Interrupt::BurnBloodUpTo {
                                            seat,
                                            from: t,
                                            max,
                                        });
                                }
                            }
                            Effect::CorruptTargetMayStealAtCapacity => {
                                self.corrupt_may_steal(seat, target.minion())
                            }
                            Effect::TakeControlOfTargetUntilNextTurn => {
                                let t = target.minion();
                                if self.state.minions[t.index()].present() {
                                    self.take_control(
                                        t,
                                        seat,
                                        crate::control::ControlTerm::UntilNextTurn,
                                    );
                                }
                            }
                            Effect::PreySlotToOwnSlot => {
                                let pair = self.action.as_ref().and_then(|a| a.slot_pair);
                                if let (Some(((f, fc), (t, tc))), Target::Seat(of)) = (pair, target)
                                {
                                    let st = &self.state;
                                    let from = st.seats[of.index()].uncontrolled.get(f as usize);
                                    let to = st.seats[seat.index()].uncontrolled.get(t as usize);
                                    if from.is_some_and(|u| u.card == fc && u.counters > 0)
                                        && to.is_some_and(|u| u.card == tc)
                                    {
                                        self.state.seats[of.index()].uncontrolled[f as usize]
                                            .counters -= 1;
                                        self.state.add_uncontrolled_blood(seat, t as usize, 1);
                                    }
                                }
                            }
                            Effect::ActorBloodToSourceCard(n) => {
                                let from = ctx.actor.expect("the acting minion");
                                let k = n
                                    .min(self.state.minions[from.index()].blood)
                                    .min(self.state.counter_room(src.card()));
                                if self.state.cards[src.card().index()].present() {
                                    self.state.lose_blood(from, k);
                                    self.state.cards[src.card().index()].counters += k;
                                }
                            }
                            Effect::ActorBloodToSourceCardUpTo {
                                least,
                                max,
                                burn_at,
                            } => {
                                let from = ctx.actor.expect("the acting vampire");
                                self.interrupts
                                    .push(crate::draws::Interrupt::BloodToCardUpTo {
                                        seat,
                                        from,
                                        card: src.card(),
                                        least,
                                        max,
                                        burn_at,
                                    });
                            }
                            // Live X (rules-digest D20); if unpayable,
                            // pays what possible and fizzles
                            // (ANK 20210124).
                            Effect::BurnNamedSlotForItsBlood => {
                                let named = self.action.as_ref().and_then(|a| a.slot_steal);
                                if let (Some((i, card, _)), Target::Seat(of), Some(by)) =
                                    (named, ctx.target, ctx.actor)
                                {
                                    let x = self.state.seats[of.index()]
                                        .uncontrolled
                                        .get(i as usize)
                                        .filter(|u| u.card == card)
                                        .map(|u| u.counters);
                                    let blood = self.state.minions[by.index()].blood;
                                    match x {
                                        Some(x) if blood >= x => {
                                            self.paying(|e| e.state.burn_blood(by, x));
                                            self.state.seats[of.index()].uncontrolled[i as usize]
                                                .counters = 0;
                                            self.state.gain_pool(of, x as i32);
                                            self.burn_uncontrolled(of, i as usize);
                                        }
                                        Some(_) => {
                                            self.paying(|e| e.state.burn_blood(by, blood));
                                            if let Some(a) = self.action.as_mut() {
                                                a.outcome = Some(Outcome::Fizzled);
                                            }
                                        }
                                        None => {}
                                    }
                                }
                            }
                            Effect::StealFromTargetSeatSlot(_)
                            | Effect::BurnFromTargetSeatSlot(_) => {
                                let named = self.action.as_ref().and_then(|a| a.slot_steal);
                                if let (Some((i, card, x)), Target::Seat(of)) = (named, ctx.target)
                                {
                                    let to = ctx.actor.expect("the acting vampire");
                                    let region = &mut self.state.seats[of.index()].uncontrolled;
                                    if let Some(u) =
                                        region.get_mut(i as usize).filter(|u| u.card == card)
                                    {
                                        let k = x.min(u.counters);
                                        u.counters -= k;
                                        if matches!(e, Effect::StealFromTargetSeatSlot(_)) {
                                            self.state.gain_blood(to, k);
                                        }
                                    }
                                }
                            }
                            Effect::LookAtTargetLibraryTopBurnOne(n) => {
                                if let Target::Seat(of) = ctx.target {
                                    self.look_library_top(seat, of, n);
                                    self.interrupts.push(
                                        crate::draws::Interrupt::BurnFromLibraryTop {
                                            seat,
                                            of,
                                            n,
                                            filter: cards::CardFilter::Any,
                                            optional: true,
                                        },
                                    );
                                }
                            }
                            Effect::CryptNamedToUncontrolled(name) => {
                                self.crypt_named_to_uncontrolled(seat, name)
                            }
                            Effect::TargetSeatTakesSourceAlly => {
                                if let (Target::Seat(to), cards::AbilitySource::Card(c)) =
                                    (target, src)
                                {
                                    if self.state.cards[c.index()].present() {
                                        self.give_card_control(c, to);
                                    }
                                }
                            }
                            Effect::UnlockAndControlTargetUntilEndOfTurn => {
                                let t = target.minion();
                                if self.state.minions[t.index()].present() {
                                    self.effect_unlock(t);
                                    self.take_control(
                                        t,
                                        seat,
                                        crate::control::ControlTerm::UntilEndOfTurn,
                                    );
                                }
                            }
                            Effect::DamageSeatSectVampires { sect, n } => {
                                if let Target::Seat(t) = target {
                                    let hit: Vec<MinionId> = self
                                        .state
                                        .minions_of(t)
                                        .filter(|&m| {
                                            let v = &self.state.minions[m.index()];
                                            v.present()
                                                && v.is_vampire()
                                                && self.state.sect_of(m) == Some(sect)
                                        })
                                        .collect();
                                    for m in hit {
                                        self.damage_out_of_combat(m, n, false);
                                    }
                                }
                            }
                            Effect::TargetGetsTitle(title) => {
                                let t = target.minion();
                                if self.state.may_gain_title(t, title) {
                                    self.state.minions[t.index()].granted_title = Some(title);
                                }
                            }
                            Effect::GainEdge => self.gain_edge(seat),
                            Effect::ActorFreedFromSlavery => {
                                let v = &mut self.state.minions[acting.index()];
                                v.freed_slave = true;
                                v.slave_of = None;
                                v.sect_override = Some(crate::crypt::Sect::Independent);
                            }
                            Effect::HostBloodToUncontrolledTarget(n) => {
                                if let Target::Uncontrolled(i) = target {
                                    let give = n.min(self.state.minions[acting.index()].blood);
                                    self.state.lose_blood(acting, give);
                                    self.state.add_uncontrolled_blood(seat, i as usize, give);
                                }
                            }
                            // Source superior discipline still on another
                            // ready vampire (`ability_void` fizzles unpaid).
                            Effect::GainNamedDiscipline => {
                                if let Some(d) = named_discipline.filter(|d| {
                                    self.state.others_superior_disciplines(acting).contains(d)
                                }) {
                                    self.state.minions[acting.index()].gained_levels.push(d);
                                }
                            }
                            Effect::PeekHand => {
                                if let Target::Seat(t) = target {
                                    self.peek(seat, t);
                                }
                            }
                            Effect::CountersXToActorBlood => {
                                let x = self.action.as_ref().and_then(|a| a.action_x).unwrap_or(0);
                                let to = ctx.actor.expect("the acting vampire");
                                let c = &mut self.state.cards[src.card().index()];
                                if c.present() {
                                    let k = x.min(c.counters);
                                    c.counters -= k;
                                    self.state.gain_blood(to, k);
                                }
                            }
                            // Named ash retainer onto ready target,
                            // inferior, free (LSJ 20080116).
                            Effect::AshRetainerOntoTarget(n) => {
                                let named = self.action.as_ref().and_then(|a| a.ash_named);
                                if let (Some(card), Target::Minion(t)) = (named, target) {
                                    let ready = self.state.minions[t.index()].ready();
                                    let ash = &mut self.state.seats[seat.index()].ash;
                                    if let (true, Some(i)) =
                                        (ready, ash.iter().position(|&c| c == card))
                                    {
                                        let (_, copy) = ash.take(i);
                                        let play = PlayCtx {
                                            copy: crate::copies::Untracked(copy),
                                            ..PlayCtx::new(seat, card, 0, Some(t), Target::None, 0)
                                        };
                                        let id = self.put_retainer(seat, t, play, true);
                                        self.state.cards[id.index()].pathos =
                                            crate::state::Sparse(n);
                                    }
                                }
                            }
                            Effect::BurnSource => {
                                let c = src.card();
                                if self.state.cards[c.index()].present() {
                                    self.burn_card_in_play(c);
                                }
                            }
                            other => {
                                unreachable!("a granted action's effect without its arm: {other:?}")
                            }
                        },
                    }
                }
                self.after_resolution();
                return;
            }
            ActionKind::Political => {
                // Named ash-heap referendum still present (D1) or
                // fizzles; removes card and calls it.
                let named_ash = match a.card.filter(names_ash_referendum) {
                    Some(play) => {
                        let (heap, card) = play.ash.expect("the ash heap card named");
                        let mode = cards::lookup(card)
                            .filter(|_| self.state.seats[heap.index()].ash.contains(&card))
                            .and_then(|d| {
                                d.modes.iter().position(|m| {
                                    m.effects
                                        .iter()
                                        .any(|e| matches!(e, Effect::CallReferendum(_)))
                                })
                            })
                            .map(|mi| mi as u8);
                        let Some(mi) = mode else {
                            self.mark_resolved(a.acting, a.kind);
                            return self.fizzle(a);
                        };
                        Some((heap, card, mi))
                    }
                    None => None,
                };
                // Referendum called if actor ready (spec §3.7.5.1); NRA
                // at resolution (spec §3.5.2). Granted pays own pool
                // (spec §1.5; spec §1.7; ANK 20210124).
                let (mode, (cost, once, used)) = match (a.card, a.source) {
                    // Named card pays its own cost, not the action's
                    // (LSJ 20091021).
                    (Some(play), _) if a.lobby.is_some() => {
                        let def = cards::lookup(play.card).expect("definition");
                        (
                            &def.modes[play.mode as usize],
                            (self.card_blood(a.acting, play, play.x), 0, Vec::new()),
                        )
                    }
                    (Some(play), _) => {
                        let def = cards::lookup(play.card).expect("definition");
                        (
                            &def.modes[play.mode as usize],
                            self.card_blood_due(&a, play),
                        )
                    }
                    (None, Some(src)) => {
                        let ability = a.ability.expect("granted action's ability");
                        let (_, cost, used) = self.reduced_cost_with(&a, 0, 0);
                        (src.mode(&self.state, ability), (cost, 0, used))
                    }
                    // Scrubbed in `rollout_clone`.
                    (None, None) if a.lobby.is_some() => return self.fizzle(a),
                    (None, None) => unreachable!("political action without a source"),
                };
                let acting = a.acting;
                self.state.minions[acting.index()].political_this_turn = true;
                let printed = match a.card {
                    None => self.granted_cost(&a).0,
                    Some(play) => {
                        cards::pool_cost(&self.state, seat, play.card, play.target).max(0) as u8
                    }
                };
                let due = if a.cost_paid_early { 0 } else { cost };
                // Unpayable at resolution fizzles (ANK 20210124).
                if short
                    || self.state.seats[seat.index()].pool < printed as i32
                    || self.state.minions[acting.index()].blood < due
                {
                    return self.fizzle_short(a, due, printed as i32);
                }
                // Named card played from hand, replaced, uncancelable
                // (LSJ 20090113-3).
                if a.lobby.is_some() {
                    if let Some(play) = a.card.as_mut() {
                        let hand = &mut self.state.seats[seat.index()].hand;
                        let i = hand.iter().position(|&c| c == play.card).expect("in hand");
                        play.copy = crate::copies::Untracked(hand.take(i).1);
                        a.named_played = true;
                        let play = *play;
                        self.note_play_limits(seat, play.card, play.mode);
                        self.replace(seat, 1, None);
                    }
                }
                if !a.cost_paid_early {
                    self.paying(|e| e.state.lose_blood(acting, cost));
                    a.blood_cost += cost;
                    if let Some(play) = a.card {
                        self.spend_once_cost_off(&play, once);
                    }
                    self.spend_counters(&used);
                }
                if printed > 0 {
                    self.paying(|e| e.state.seats[seat.index()].lose_pool(printed as i32));
                    if self.state.seats[seat.index()].pool == 0 {
                        self.action = Some(a);
                        if self.acting_pool_out(seat) {
                            return;
                        }
                        a = self.action.take().expect("action");
                    }
                }
                let mode = match named_ash {
                    Some((heap, card, mi)) => {
                        let s = &mut self.state.seats[heap.index()];
                        if let Some((c, copy)) = s.ash.take_card(card) {
                            s.removed.put(c, copy);
                        }
                        &cards::lookup(card).expect("definition").modes[mi as usize]
                    }
                    None => mode,
                };
                let referendum = mode
                    .effects
                    .iter()
                    .find_map(|e| match e {
                        Effect::CallReferendum(r) => Some(*r),
                        _ => None,
                    })
                    .expect("political action card calls a referendum");
                let ready = self.state.minions[a.acting.index()].ready();
                // Referendum rules only; other effects never run.
                let mut grant = false;
                for e in mode.effects {
                    match *e {
                        Effect::BarSectVotesInReferendum(s) => a.barred_vote_sect = Some(s),
                        Effect::NoActionModifiersRestOfAction => a.no_modifiers = true,
                        Effect::GrantForReferendum => grant = true,
                        _ => {}
                    }
                }
                let play = a.card;
                self.action = Some(a);
                if self.release_held_oust() {
                    return;
                }
                if ready {
                    if let Some(play) = play.filter(|_| grant) {
                        self.grant_for_referendum(&play);
                    }
                    self.start_referendum(RefKind::Political, seat, Some(referendum));
                } else {
                    self.after_resolution();
                }
                return;
            }
        }
        self.action = Some(a);
        self.after_resolution();
    }

    pub(crate) fn recruits_or_employs_riders(&mut self, m: MinionId) {
        let seat = self.state.minions[m.index()].owner;
        for r in self.printed_riders(m, Hook::HostRecruitsOrEmploys, None) {
            for &e in r.effects {
                match e {
                    Effect::MayUnlock { once_each_turn } => {
                        if !(once_each_turn
                            && self
                                .state
                                .turn_uses
                                .contains(&crate::state::once_unlock_key(m)))
                        {
                            self.interrupts.push(crate::draws::Interrupt::MayUnlock {
                                seat,
                                minion: m,
                                once_each_turn,
                                blood: 0,
                            });
                        }
                    }
                    other => unreachable!("not a recruit rider effect: {other:?}"),
                }
            }
        }
    }

    /// Hunt gain of `n` blood to `m`: holds back 1 blood for move
    /// pick (`MinionPurpose::HuntBloodTo`), still gained at capacity
    /// (rules-qa 89.1), none moved if diseased (LSJ 20010809-1).
    pub(crate) fn hunt_gain(&mut self, m: MinionId, n: u8) -> bool {
        let (successful, gained) = self.hunt_gain_blood(m, n);
        if let Some(a) = self.action.as_mut() {
            a.hunt_blood = gained;
        }
        successful
    }

    /// Like `hunt_gain`, returning blood kept on `m` (`ActionCtx::hunt_blood`).
    pub(crate) fn hunt_gain_blood(&mut self, m: MinionId, n: u8) -> (bool, u8) {
        // Hunt gaining 0 blood fails (LSJ 20050720-2).
        if n == 0 {
            return (false, 0);
        }
        let st = &self.state;
        let owner = st.minions[m.index()].owner;
        let held = if !st.hunt_gains(m) {
            0
        } else {
            (st.printed_mod(m, Stat::HuntBloodElsewhere, Default::default())
                .max(0) as u8)
                .min(n)
        };
        let held = if held > 0
            && st
                .minions_of(owner)
                .any(|o| o != m && st.minions[o.index()].is_vampire())
        {
            held
        } else {
            0
        };
        let to_pool = if self.state.hunt_gains(m) {
            (self
                .state
                .printed_mod(m, Stat::HuntBloodToPool, Default::default())
                .max(0) as u8)
                .min(n - held)
        } else {
            0
        };
        let before = self.state.minions[m.index()].blood;
        let successful = self.state.hunt_blood(m, n - held - to_pool);
        let gained = self.state.minions[m.index()].blood.saturating_sub(before);
        for _ in 0..to_pool {
            self.interrupts
                .push(crate::draws::Interrupt::MayHuntBloodToPool {
                    seat: owner,
                    minion: m,
                });
        }
        if held > 0 {
            self.interrupts.push(crate::draws::Interrupt::MinionOf {
                seat: owner,
                of: owner,
                purpose: crate::draws::MinionPurpose::HuntBloodTo { hunter: m, n: held },
            });
        }
        (successful, gained)
    }

    /// Riders and turn tracking for a successful vampire hunt.
    pub(crate) fn successful_hunt_riders(&mut self, m: MinionId) {
        self.state.minions[m.index()].hunted_turn = Some(self.state.turn);
        self.state.minions[m.index()].hunted_action =
            crate::state::Unhashed(self.state.action_serial);
        let fill = self.state.in_play_layers().any(|l| {
            matches!(l.modifier, cards::Modifier::SectHuntToCapacity(s)
                if self.state.sect_of(m) == Some(s))
        });
        if fill {
            let cap = self.state.capacity_of(m).unwrap_or(0);
            let v = &self.state.minions[m.index()];
            if v.blood < cap {
                self.state.gain_blood(m, cap - v.blood);
            }
        }
        self.release_held(Release::SuccessfulHunt);
        let on = |c: &CardInPlay| c.host == Some(m) && cards::became(c.card, c.mode);
        let mut burns = Vec::new();
        for (id, r) in self.fired_riders(Hook::SuccessfulHunt, &HookAt::on(&on)) {
            for e in r.effects {
                match *e {
                    Effect::BurnSelf => burns.push(id),
                    other => unreachable!("not a hunt rider effect: {other:?}"),
                }
            }
        }
        for id in burns {
            self.burn_card_in_play(id);
        }
        for r in self.printed_riders(m, Hook::SuccessfulHunt, None) {
            for e in r.effects {
                match *e {
                    Effect::SkipNextUnlock => self.state.minions[m.index()].skip_unlock = true,
                    other => unreachable!("not a hunt rider effect: {other:?}"),
                }
            }
        }
        if !self.state.minions[m.index()].is_vampire() {
            return;
        }
        let turn = self.state.turn;
        for w in (0..self.state.minions.len()).map(|i| MinionId(i as u32)) {
            if !self.state.minions[w.index()].present() {
                continue;
            }
            for r in self.printed_riders(w, Hook::VampireHuntsSuccessfully, None) {
                for e in r.effects {
                    match *e {
                        Effect::MarkHunterForHost => {
                            let marks = &mut self.state.hunt_marks.0;
                            marks.retain(|&(_, _, t)| t == turn);
                            marks.push((w, m, turn));
                        }
                        other => unreachable!("not a hunt rider effect: {other:?}"),
                    }
                }
            }
        }
        let mut moved = Vec::new();
        for (id, r) in self.fired_riders(Hook::VampireHuntsSuccessfully, &HookAt::ANY) {
            for e in r.effects {
                match *e {
                    Effect::HunterBloodToCounters { n, burn_at } => moved.push((id, n, burn_at)),
                    other => unreachable!("not a hunt rider effect: {other:?}"),
                }
            }
        }
        for (id, n, burn_at) in moved {
            if !self.state.cards[id.index()].present() {
                continue;
            }
            let k = n.min(self.state.minions[m.index()].blood);
            self.state.lose_blood(m, k);
            let c = &mut self.state.cards[id.index()];
            c.counters += k;
            if c.counters >= burn_at {
                self.burn_card_in_play(id);
            }
        }
    }

    /// Burns newest matching card on `acting` after 3+ bleed or
    /// directed action at non-mortal (LSJ 20090603, ANK 20240809).
    fn burn_one_on_success(&mut self) {
        let st = &self.state;
        let Some(a) = self.action.as_ref() else {
            return;
        };
        if a.outcome != Some(Outcome::Successful) {
            return;
        }
        let at_minion =
            a.directed_seat(st).is_some() && a.directed_minion().is_some_and(|t| !st.is_mortal(t));
        if a.bled <= 2 && !at_minion {
            return;
        }
        let m = a.acting;
        self.burn_newest_on(m, |x| match x {
            cards::Modifier::BurnOneOnSuccess(s) => Some(s),
            _ => None,
        });
    }

    /// Damages thief out of combat when stealing `n` life from `t`.
    pub(crate) fn stealer_damaged(&mut self, by: Option<MinionId>, t: MinionId, n: u8) {
        let Some(m) = by.filter(|&m| {
            n > 0
                && self.state.minions[m.index()].is_vampire()
                && self.state.minions[t.index()].is_ally()
                && self.state.bears(t, cards::Modifier::StealersTakeDamage)
        }) else {
            return;
        };
        if self.state.minions[m.index()].present() {
            self.damage_out_of_combat(m, n, false);
        }
    }

    /// Burns one `BurnOneOnBurning` card on actor after out-of-combat
    /// burn; combat striker burns are handled in damage resolution.
    fn burn_one_on_burning(&mut self) {
        let st = &self.state;
        let Some(a) = self.action.as_ref() else {
            return;
        };
        let card_burned = a.kind == ActionKind::BurnCard
            && a.outcome == Some(Outcome::Successful)
            && a.source.is_some_and(|s| {
                let c = st.cards[s.card().index()].card;
                cards::is_equipment_in_play(c)
                    || LIBRARY[c as usize]
                        .labels
                        .contains(&crate::library::Label::Location)
            });
        if a.burned_owners.is_empty() && !card_burned {
            return;
        }
        let m = a.acting;
        self.burn_one_burning(m);
    }

    pub(crate) fn burn_one_burning(&mut self, m: MinionId) {
        self.burn_newest_on(m, |x| match x {
            cards::Modifier::BurnOneOnBurning(s) => Some(s),
            _ => None,
        });
    }

    fn burn_newest_on(
        &mut self,
        m: MinionId,
        pick: impl Fn(cards::Modifier) -> Option<crate::crypt::Sect>,
    ) {
        let st = &self.state;
        let due = st.layers.iter().rev().find_map(|l| {
            let sect = pick(l.modifier)?;
            (st.layer_active(l)
                && st.cards[l.source.index()].in_play
                && st.cards[l.source.index()].host == Some(m)
                && st.sect_of(m) == Some(sect))
            .then_some(l.source)
        });
        if let Some(id) = due {
            self.burn_card_in_play(id);
        }
    }

    /// Bookkeeping at the end of an action, successful or not: action-scoped
    /// layers pop, deferred replacements are drawn, the action card is
    /// discarded if it did not enter play, NRA identity is recorded.
    fn finish_action(&mut self) {
        self.state.acting = None;
        let burned = std::mem::take(&mut self.state.corruption_burned);
        if !burned.is_empty() {
            let on = |c: &CardInPlay| c.present();
            let mut loss = vec![0i32; self.state.seats.len()];
            for (id, r) in self.fired_riders(Hook::CorruptionBurnedInAction, &HookAt::on(&on)) {
                let controller = self.state.card_controller(id);
                if !burned.contains(&controller) {
                    continue;
                }
                for e in r.effects {
                    match *e {
                        Effect::PreyBurnsPool(n) => {
                            loss[self.state.prey(controller).index()] += n as i32
                        }
                        other => unreachable!("not an action-end rider effect: {other:?}"),
                    }
                }
            }
            if loss.iter().any(|&n| n > 0) {
                self.burn_pool_batch(&loss);
            }
        }
        // Action-scoped capacity ends here, draining excess.
        self.state.action_capacity = None;
        self.state.lent_disciplines.clear();
        let a = self.action.as_ref().expect("action context");
        let equipped = match self.state.equipped_named.take() {
            Some(named) => Some(named),
            None if a.kind == ActionKind::Equip => a.card.map(|p| (p.card, p.mode)),
            None => None,
        };
        let own_terms = |marker: Effect| {
            equipped.is_some_and(|(card, mode)| {
                cards::lookup(card)
                    .is_some_and(|d| d.modes[mode as usize].effects.contains(&marker))
            })
        };
        if a.is_equip_action(&self.state)
            && a.outcome == Some(Outcome::Successful)
            && own_terms(Effect::EquipActionUnlocksAtDiscard)
        {
            self.state.minions[a.acting.index()].pending_discard_unlock =
                Some(crate::state::PendingDiscardUnlock::Always);
        }
        let a = self.action.as_ref().expect("action context");
        let own_terms = own_terms(Effect::EquipActionUnlocksEndOfTurn);
        if a.is_equip_action(&self.state)
            && a.outcome == Some(Outcome::Successful)
            && (own_terms
                || self
                    .state
                    .global(cards::Modifier::EquipUnlocksEndOfTurn)
                    .is_some())
        {
            let m = a.acting;
            self.state.unlock_at_end_of_turn(m);
        }
        self.flush_action_end_cards();
        let momentum = std::mem::take(&mut self.action.as_mut().expect("action context").momentum);
        for (id, gain) in momentum {
            let c = &mut self.state.cards[id.index()];
            if gain {
                c.counters += 1;
            } else {
                c.counters = c.counters.saturating_sub(1);
            }
        }
        let a = self.action.as_ref().expect("action context");
        let lock: Vec<MinionId> = a
            .lock_if_no_block
            .iter()
            .copied()
            .filter(|m| !a.blocked_by.contains(m))
            .collect();
        for m in lock {
            if self.state.minions[m.index()].present() {
                self.state.minions[m.index()].locked = true;
            }
        }
        let a = self.action.as_ref().expect("action context");
        let put: Vec<crate::combat::Held> = a
            .put_if_no_block
            .iter()
            .copied()
            .filter(|h| !a.blocked_by.contains(&h.minion))
            .collect();
        for h in put {
            let name = LIBRARY[h.card as usize].name;
            if self.state.minions[h.minion.index()].present()
                && !self.state.holds_a(h.minion, cards::Holding::Named(name))
            {
                self.place_held(h, h.minion);
            }
        }
        // Optional attach after successful bleed, one per vampire
        // (owner, 2026-10-08; rules-qa 53.5).
        let a = self.action.as_ref().expect("action context");
        let put: Vec<crate::combat::Held> = if a.bleed_successful {
            a.put_if_bleed_successful.clone()
        } else {
            Vec::new()
        };
        for h in put {
            if self.may_put_held(h) {
                self.interrupts.push(crate::draws::Interrupt::MayPutOn {
                    seat: h.seat,
                    held: h,
                    action_card: false,
                });
            }
        }
        // Played card not in ash heap yet for ash-copy check
        // (fizzle succeeds, LSJ 20090826).
        let back = self.action.as_ref().and_then(|a| {
            let successful = matches!(a.outcome, Some(Outcome::Successful | Outcome::Fizzled));
            a.copy_back.filter(|_| successful).map(|c| (a.seat, c))
        });
        if let Some((seat, card)) = back {
            let s = &mut self.state.seats[seat.index()];
            if let Some(i) = s.ash.iter().rposition(|&c| c == card) {
                let (_, copy) = s.ash.take(i);
                s.hand.put(card, copy);
            }
        }
        self.place_action_card();
        let a = self.action.as_ref().expect("action context");
        let acting = a.acting;
        let before = self.state.minions[acting.index()].acted.len();
        if let Some(play) = a.card {
            // Canceled before resolution, the same action may be taken
            // again — not one blocked and continued before (ANK 20211015);
            // free stored use is not a normal play (ANK 20180627-1).
            let used = play
                .from
                .is_some_and(|f| crate::plays::store_used_free(&self.state, f));
            if !used && (!a.canceled || !a.blocked_by.is_empty()) {
                self.state.minions[acting.index()]
                    .acted
                    .push(ActionId::Card(play.card));
            }
        }
        if let (Some(src), Some(ab)) = (a.source, a.ability) {
            if !a.canceled || !a.blocked_by.is_empty() {
                let id = src.action_id(&self.state, ab);
                self.state.minions[acting.index()].acted.push(id);
            }
        }
        if !a.mandatory {
            self.state.optional_action = true;
        }
        let seatwide = a.nra_seatwide;
        // Ended-early rulebook actions cannot repeat by kind and target.
        if a.ended_early && !a.canceled && a.card.is_none() && a.source.is_none() {
            let id = ActionId::Rulebook(a.kind, a.torpor_target.or(a.giver));
            self.state.minions[acting.index()].acted.push(id);
        }
        // Seatwide lock covers torpid vampires too (rules-digest D28).
        if seatwide {
            let ids = self.state.minions[acting.index()].acted[before..].to_vec();
            let seat = self.state.minions[acting.index()].owner;
            let own: Vec<MinionId> = self
                .state
                .minions_of(seat)
                .filter(|&m| m != acting && self.state.minions[m.index()].is_vampire())
                .collect();
            for m in own {
                for &id in &ids {
                    if !self.state.minions[m.index()].acted.contains(&id) {
                        self.state.minions[m.index()].acted.push(id);
                    }
                }
            }
        }
        // End-of-action damage fires once action reached resolution
        // (ANK 20220331).
        if a.outcome.is_some() {
            self.after_resolution_harms();
        }
        let a = self.action.as_ref().expect("action context");
        let successful = matches!(a.outcome, Some(Outcome::Successful | Outcome::Fizzled));
        let directed = a.directed_seat(&self.state).is_some();
        if let Some(clan) = self.state.minions[acting.index()]
            .clan()
            .filter(|_| successful)
        {
            let hook = Hook::ClanActionSuccessful(clan);
            for (id, r) in self.fired_riders(hook, &HookAt::ANY) {
                for &e in r.effects {
                    self.apply_rider_effect(id, e, hook);
                }
            }
        }
        if successful {
            let on = |c: &CardInPlay| c.bearer() == Some(acting);
            let hooks: &[Hook] = if directed {
                &[
                    Hook::HostActionSuccessful,
                    Hook::HostDirectedActionSuccessful,
                ]
            } else {
                &[Hook::HostActionSuccessful]
            };
            for &hook in hooks {
                for (id, r) in self.fired_riders(hook, &HookAt::on(&on)) {
                    for &e in r.effects {
                        self.apply_rider_effect(id, e, hook);
                    }
                }
            }
        }
        self.release_action_scope();
    }

    /// Flush action-end state and deferred burns/returns when an action ends
    /// normally or is cut short by an oust.
    pub(crate) fn flush_action_end_cards(&mut self) {
        self.state.acting = None;
        self.state.action_capacity = None;
        self.state.lent_disciplines.clear();
        self.state.peeks.clear();
        self.state.equipped_named = None;
        let Some(a) = self.action.as_mut() else {
            return;
        };
        let grants = std::mem::take(&mut a.referendum_grants);
        let ends = std::mem::take(&mut a.burn_at_end);
        let mut doomed = std::mem::take(&mut a.burn_minions_at_end);
        if let Some(m) = a.statue.take() {
            doomed.push(m);
        }
        let back = std::mem::take(&mut a.return_at_end);
        let removed = std::mem::take(&mut a.remove_at_end);
        for id in grants {
            if self.state.cards[id.index()].in_play {
                self.burn_card_in_play(id);
            }
        }
        for &id in &ends {
            if self.state.cards[id.index()].present() {
                self.burn_card_in_play(id);
            }
        }
        for m in doomed {
            if self.state.minions[m.index()].present() {
                self.burn_minion(m);
            }
        }
        for m in removed {
            if self.state.minions[m.index()].in_play {
                self.remove_from_game(m);
            }
        }
        // Active seat orders return vs burn at end (LSJ 20100211-2).
        let chooser = if self.state.seats[self.state.active.index()].ousted {
            self.state
                .turn_cut
                .0
                .unwrap_or_else(|| self.state.next_in_turn(self.state.active))
        } else {
            self.state.active
        };
        for id in back {
            if self.state.living() > 1 && ends.contains(&id) && self.state.cards[id.index()].in_play
            {
                self.interrupts
                    .push(crate::draws::Interrupt::ReturnBeforeBurn {
                        seat: chooser,
                        card: id,
                    });
            } else {
                self.return_out_of_play(id);
            }
        }
    }

    /// Returns out-of-play card to bearer, or burns if bearer left.
    pub(crate) fn return_out_of_play(&mut self, id: CardId) {
        let c = &self.state.cards[id.index()];
        if !c.in_play || !c.out_of_play {
            return;
        }
        let back = c
            .host
            .is_some_and(|h| self.state.minions[h.index()].present());
        self.state.cards[id.index()].out_of_play = false;
        if !back {
            self.burn_card_in_play(id);
        }
    }

    /// Acting minion's once-per-action after-resolution harms (damage,
    /// zero-bleed burn, blood burn).
    pub(super) fn after_resolution_harms(&mut self) {
        let a = self.action.as_mut().expect("action context");
        let (m, damage) = (a.acting, std::mem::take(&mut a.damage_after));
        let burn = a.zero_bleed_burn();
        a.burn_after_zero_bleed = 0;
        let damned = std::mem::take(&mut a.burn_after);
        for (n, aggravated) in [(damage.normal, false), (damage.aggravated, true)] {
            if n > 0 && self.state.minions[m.index()].present() {
                self.damage_out_of_combat_preventable(m, n, aggravated);
            }
        }
        if burn > 0
            && self.state.minions[m.index()].present()
            && self.state.burn_blood_or_life(m, burn)
        {
            self.lifeless(m);
        }
        if damned > 0 && self.state.minions[m.index()].present() {
            self.state.burn_blood(m, damned);
        }
    }

    /// Moves out-of-play action card to ash heap (unless in play,
    /// returned, or redirected) as action or game ends.
    pub(crate) fn place_action_card(&mut self) {
        let Some(a) = self.action.as_ref() else {
            return;
        };
        let seat = a.seat;
        if let Some(lobby) = a.lobby {
            // Separate destinations for action card and named referendum.
            let named = a.card.filter(|_| a.named_played);
            if let Some(play) = named {
                if !a.card_entered_play && !a.card_returned {
                    let s = &mut self.state.seats[seat.index()];
                    if cards::removed_once_played(play.card, play.mode) {
                        s.removed.put(play.card, *play.copy);
                    } else {
                        s.ash.put(play.card, *play.copy);
                    }
                }
            }
            let owner = self.played_card_owner(seat, lobby.from);
            let removing = self.played_from_removing_store(lobby.from);
            let s = &mut self.state.seats[owner.index()];
            if a.card_to_hand {
                s.hand.put(lobby.card, *lobby.copy);
            } else if a.card_to_library_top {
                s.library.put(lobby.card, *lobby.copy);
            } else if a.card_to_library {
                s.library.put(lobby.card, *lobby.copy);
                self.shuffle_library(owner);
            } else if removing {
                s.removed.put(lobby.card, *lobby.copy);
            } else {
                s.ash.put(lobby.card, *lobby.copy);
            }
            return;
        }
        if let Some(play) = a.card {
            // Uses own `card_entered_play` flag, not same-named
            // cards in play.
            let owner = self.played_card_owner(seat, play.from);
            if cards::removed_once_played(play.card, play.mode)
                || a.outcome == Some(Outcome::Successful)
                    && cards::lookup(play.card).is_some_and(|d| {
                        d.modes[play.mode as usize]
                            .effects
                            .contains(&Effect::RemoveThisCardOnResolution)
                    })
            {
                self.state.seats[owner.index()]
                    .removed
                    .put(play.card, *play.copy);
            } else if !a.card_entered_play && !a.card_returned && a.card_to_hand {
                self.state.seats[owner.index()]
                    .hand
                    .put(play.card, *play.copy);
            } else if !a.card_entered_play && !a.card_returned && a.card_to_library_top {
                self.state.seats[owner.index()]
                    .library
                    .put(play.card, *play.copy);
            } else if !a.card_entered_play && !a.card_returned && a.card_to_library {
                let lib = &mut self.state.seats[owner.index()].library;
                lib.put(play.card, *play.copy);
                self.shuffle_library(owner);
            } else if !a.card_entered_play
                && !a.card_returned
                && self.played_from_removing_store(play.from)
            {
                self.state.seats[owner.index()]
                    .removed
                    .put(play.card, *play.copy);
            } else if !a.card_entered_play
                && !a.card_returned
                && a.store_card_in
                    .is_some_and(|c| self.state.cards[c.index()].present())
            {
                let c = a.store_card_in.expect("a card in play");
                self.state.cards[c.index()]
                    .stored
                    .put(play.card, *play.copy);
            } else if !a.card_entered_play && !a.card_returned {
                match a
                    .store_card_on
                    .filter(|&m| self.state.minions[m.index()].present())
                {
                    Some(m) => self.state.minions[m.index()]
                        .stored
                        .0
                        .put(play.card, *play.copy),
                    None => self.state.seats[owner.index()]
                        .ash
                        .put(play.card, *play.copy),
                }
            }
        }
    }

    /// True if called political card (not a substituted named card)
    /// is bound for the ash heap.
    pub(crate) fn political_card_to_ash(&self, a: &ActionCtx) -> bool {
        a.lobby.is_none()
            && self.card_bound_for_ash(a).is_some_and(|c| {
                LIBRARY[c as usize]
                    .types
                    .contains(&crate::library::CardType::PoliticalAction)
            })
    }

    /// Cost of blocked action's hand weapon equipped outside action
    /// (printed reductions only, ANK 20230824; named equip actions too, LSJ
    /// 20040907), if payable and legal.
    pub(crate) fn action_weapon_cost(&self, a: &ActionCtx) -> Option<(i32, u8)> {
        let play = a.card?;
        let st = &self.state;
        let acting = a.acting;
        if !a.printed_ctx(st, None).equip_weapon {
            return None;
        }
        let (card, mode, x) = if a.kind == ActionKind::Equip {
            if a.card_entered_play || self.card_bound_for_ash(a) != Some(play.card) {
                return None;
            }
            (play.card, play.mode, play.x)
        } else {
            let (card, mode) = play.named?;
            if a.idle_weapon.is_some() || !st.seats[a.seat.index()].hand.contains(&card) {
                return None;
            }
            (card, mode, 0)
        };
        if !self.equip_requirements_met(acting, card) {
            return None;
        }
        let mut pool = cards::pool_cost(st, a.seat, card, Target::Minion(acting));
        let mut blood = cards::blood_cost(st, card, x);
        st.printed_cost_off(acting, card, mode)
            .apply(&mut pool, &mut blood);
        (st.seats[a.seat.index()].pool >= pool && st.minions[acting.index()].blood >= blood)
            .then_some((pool, blood))
    }

    /// True if action card is bound for its player's ash heap.
    pub(crate) fn action_card_to_ash(&self, a: &ActionCtx) -> bool {
        self.card_bound_for_ash(a).is_some_and(|c| {
            a.lobby.is_some()
                || LIBRARY[c as usize]
                    .types
                    .contains(&crate::library::CardType::Action)
        })
    }

    /// Card bound for ash heap at action end (prefers outer card over
    /// named substitution).
    pub(crate) fn card_bound_for_ash(&self, a: &ActionCtx) -> Option<u16> {
        let elsewhere = a.card_to_hand || a.card_to_library || a.card_to_library_top;
        if let Some(lobby) = a.lobby {
            return (!elsewhere && !self.played_from_removing_store(lobby.from))
                .then_some(lobby.card);
        }
        a.card
            .filter(|play| {
                !a.card_entered_play
                    && !a.card_returned
                    && !elsewhere
                    && !self.played_from_removing_store(play.from)
                    && !cards::removed_once_played(play.card, play.mode)
            })
            .map(|play| play.card)
    }

    /// Cards eligible to move to library top: ash-bound action card or
    /// cards played this action now in player's ash heap.
    pub(super) fn ash_to_top_cards(&self, a: &ActionCtx) -> Vec<u16> {
        let Some(any_played) = a.ash_to_top else {
            return Vec::new();
        };
        let mut out: Vec<u16> = self.card_bound_for_ash(a).into_iter().collect();
        if any_played {
            let ash = &self.state.seats[a.seat.index()].ash;
            out.extend(
                a.played_copies
                    .iter()
                    .filter(|&&(s, card, copy)| {
                        s == a.seat
                            && ash.pairs().any(|(c, k)| {
                                c == card && (copy == crate::copies::CopyId::NONE || k == copy)
                            })
                    })
                    .map(|&(_, card, _)| card),
            );
        }
        out.sort_unstable();
        out.dedup();
        out
    }

    /// Moves ash-bound action card or ash copy of a card played this
    /// action to library top.
    pub(super) fn ash_card_to_library_top(&mut self, card: u16) {
        let a = self.action.as_ref().expect("action context");
        let seat = a.seat;
        if self.card_bound_for_ash(a) == Some(card) {
            self.action.as_mut().expect("action").card_to_library_top = true;
            return;
        }
        let copies: Vec<crate::copies::CopyId> = a
            .played_copies
            .iter()
            .filter(|&&(s, c, _)| s == seat && c == card)
            .map(|&(.., k)| k)
            .collect();
        let s = &mut self.state.seats[seat.index()];
        let k = (0..s.ash.len())
            .rev()
            .find(|&k| {
                s.ash.copy(k) != crate::copies::CopyId::NONE && copies.contains(&s.ash.copy(k))
            })
            .or_else(|| s.ash.iter().rposition(|&c| c == card));
        if let Some(k) = k {
            let (c, copy) = s.ash.take(k);
            s.library.put(c, copy);
        }
    }

    /// Returns temporary steals from prior actions; steals from this
    /// action wait one more (owner, rules-qa 124.218).
    pub(crate) fn next_action_ended(&mut self) {
        for i in 0..self.state.minions.len() {
            let v = &mut self.state.minions[i];
            if !v.in_play {
                continue;
            }
            if let Some(t) = v.temp.as_mut() {
                match t.until {
                    crate::state::TempUntil::ActionEnd(1) => {
                        let back = t.from;
                        self.return_temporary(i, back);
                    }
                    crate::state::TempUntil::ActionEnd(2) => {
                        t.until = crate::state::TempUntil::ActionEnd(1);
                    }
                    _ => {}
                }
            }
        }
    }

    /// Burns bearers below counter capacity at action/combat end
    /// (LSJ 19970228; re-checked after replaced burn, LSJ 20001122).
    pub(crate) fn burn_poisoned(&mut self) {
        let st = &self.state;
        let burn: Vec<(CardId, MinionId)> = st
            .in_play_layers()
            .filter(|l| l.modifier == cards::Modifier::HostBurnedAtCountersOverCapacity)
            .filter_map(|l| {
                let c = &st.cards[l.source.index()];
                let m = c.bearer()?;
                let over = st.minions[m.index()].present()
                    && st.capacity_of(m).is_some_and(|k| c.counters > k);
                over.then_some((l.source, m))
            })
            .collect();
        for (c, m) in burn {
            if self.state.minions[m.index()].present() {
                let cause = Cause::Effect(crate::notes::Source::Card(c));
                self.caused(cause, |e| e.burn_minion(m));
            }
        }
    }

    pub(crate) fn end_action(&mut self) {
        // Intercepted non-blocker penalty deferred to action end for
        // continuations (ANK 20230319).
        if let Some(a) = self.action.as_mut() {
            let due = std::mem::take(&mut a.pool_if_no_block);
            if !a.canceled {
                let losses: Vec<(SeatId, crate::notes::Source)> = due
                    .iter()
                    .filter(|&&(m, since, ..)| {
                        !a.blocked_by[since.min(a.blocked_by.len())..].contains(&m)
                    })
                    .map(|&(_, _, s, card)| (s, card))
                    .collect();
                let mut sources: Vec<crate::notes::Source> = Vec::new();
                for &(_, card) in &losses {
                    if !sources.contains(&card) {
                        sources.push(card);
                    }
                }
                for card in sources {
                    let mut loss = vec![0; self.state.seats.len()];
                    for &(s, _) in losses.iter().filter(|&&(_, c)| c == card) {
                        loss[s.index()] += 1;
                    }
                    self.caused(Cause::Effect(card), |e| e.burn_pool_batch(&loss));
                }
                if self.action.is_none() {
                    return;
                }
            }
        }
        self.burn_poisoned();
        for c in self.failed_block_burns() {
            self.burn_card_in_play(c);
        }
        let gone = self
            .action
            .as_mut()
            .map_or(Vec::new(), |a| std::mem::take(&mut a.remove_at_end));
        for m in gone {
            if self.state.minions[m.index()].in_play {
                self.remove_from_game(m);
            }
        }
        // Blocked/failed bleed penalty (LSJ 19990427).
        if let Some(a) = self.action.as_ref() {
            if a.kind == ActionKind::Bleed
                && matches!(a.outcome, Some(Outcome::Blocked | Outcome::Failed))
            {
                self.state.seats[a.seat.index()].failed_bleed_turn =
                    crate::state::SparseOption(Some(self.state.turn));
            }
        }
        // Diablerie fires every copy on diablerist (LSJ 20050222).
        if let Some(d) = self.action.as_ref().and_then(|a| a.diablerist) {
            let burn: Vec<CardId> = self
                .state
                .in_play_layers()
                .filter(|l| l.modifier == cards::Modifier::BurnsAfterBearerDiablerizes)
                .map(|l| l.source)
                .filter(|&c| {
                    self.state.cards[c.index()].present()
                        && self.state.cards[c.index()].host == Some(d)
                })
                .collect();
            for c in burn {
                self.burn_card_in_play(c);
            }
        }
        // Ends prior temporary steals after after-resolution (LSJ
        // 20030219, 20010119; owner, rules-qa 124.218).
        self.next_action_ended();
        if let Some(a) = self.action.as_mut() {
            let due = std::mem::take(&mut a.lock_if_passed);
            if a.referendum_passed {
                for m in due {
                    if self.state.minions[m.index()].ready() {
                        self.state.minions[m.index()].locked = true;
                    }
                }
            }
        }
        if let Some(a) = self.action.as_ref() {
            let st = &self.state;
            let gracis = st.printed_mod(
                a.acting,
                cards::Stat::LockFailedYoungerBlockers,
                crate::state::PrintedCtx::default(),
            ) > 0
                || (!a.canceled
                    && st.printed_mod(
                        a.acting,
                        cards::Stat::LockFailedYoungerBlockersAfterResolution,
                        a.printed_ctx(st, None),
                    ) > 0);
            let lock: Vec<MinionId> = if gracis {
                a.failed_attempts
                    .iter()
                    .map(|&(m, _)| m)
                    .filter(|&m| st.minions[m.index()].present() && st.younger_than(m, a.acting))
                    .collect()
            } else {
                Vec::new()
            };
            let spider = st.printed_mod(
                a.acting,
                cards::Stat::BurnsIfBlockerReady,
                crate::state::PrintedCtx::default(),
            );
            let burn = (spider > 0
                && a.blocker.is_some_and(|b| st.minions[b.index()].ready())
                && st.minions[a.acting.index()].present())
            .then_some((a.acting, spider as u8));
            for m in lock {
                self.state.minions[m.index()].locked = true;
            }
            if let Some((m, n)) = burn {
                let by = Cause::Effect(crate::notes::Source::Minion(m));
                self.caused(by, |e| e.state.burn_blood(m, n));
            }
        }
        self.unsuccessful_attempt_burns();
        self.ally_blocker_burns();
        self.finish_action();
        self.burn_one_on_success();
        self.burn_one_on_burning();
        for (id, r) in self.fired_riders(cards::Hook::ActionEnds, &crate::plays::HookAt::ANY) {
            for &e in r.effects {
                self.apply_rider_effect(id, e, cards::Hook::ActionEnds);
            }
        }
        if let Some(a) = self.action.as_ref().filter(|a| a.unlock_at_end) {
            let m = a.acting;
            if self.state.minions[m.index()].ready() {
                self.unlock_minion(m);
            }
        }
        if let Some(a) = self
            .action
            .as_ref()
            .filter(|a| a.is_hunt() && matches!(a.outcome, Some(Outcome::Successful)))
        {
            let m = a.acting;
            let v = &self.state.minions[m.index()];
            let may = v.ready()
                && v.locked
                && v.hunted_turn == Some(self.state.turn)
                && v.hunted_action.0 == self.state.action_serial
                && !self
                    .state
                    .turn_uses
                    .contains(&crate::state::once_unlock_key(m))
                && self.state.printed_mod(
                    m,
                    Stat::MayUnlockAfterSuccessfulHunt,
                    crate::state::PrintedCtx::default(),
                ) > 0;
            if may {
                self.interrupts.push(crate::draws::Interrupt::MayUnlock {
                    seat: v.owner,
                    minion: m,
                    once_each_turn: true,
                    blood: 0,
                });
            }
        }
        let blockers: Vec<MinionId> = self.action.as_ref().map_or(Vec::new(), |a| {
            a.unlock_at_end_if_blocked
                .iter()
                .copied()
                .filter(|m| a.blocked_by.contains(m))
                .collect()
        });
        for m in blockers {
            if self.state.minions[m.index()].ready() {
                self.unlock_minion(m);
            }
        }
        if let Some(a) = self.action.as_ref() {
            let n = a.card_effects().iter().find_map(|e| match e {
                Effect::BurnPoolAtEndIfNotReady(n) => Some(*n),
                _ => None,
            });
            if let Some(n) = n.filter(|_| !self.state.minions[a.acting.index()].ready()) {
                let mut loss = vec![0; self.state.seats.len()];
                loss[a.seat.index()] = n as i32;
                let by = Cause::Effect(a.cause_source());
                self.caused(by, |e| e.burn_pool_batch(&loss));
            }
        }
        // Successful action removes card; fizzle counts (LSJ 20090826).
        if let Some(a) = self.action.as_ref() {
            let m = a.acting;
            let successful = matches!(a.outcome, Some(Outcome::Successful | Outcome::Fizzled));
            if successful && self.state.minions[m.index()].present() && self.servitor(m) {
                self.remove_from_game(m);
            }
        }
        self.last_outcome = self.action.as_ref().and_then(|a| a.outcome);
        self.drop_action();
        if self.state.living() > 1 {
            // Between-actions impulse rotation (ANK 20210608; spec §2.1.3).
            self.open_between_actions();
        } else {
            self.flow = Flow::GameOver;
        }
    }

    /// True if `m` removes itself after success or without an infernal.
    pub(crate) fn servitor(&self, m: MinionId) -> bool {
        let st = &self.state;
        st.minions[m.index()].kind.ally_card().is_some_and(|card| {
            cards::lookup(card).is_some_and(|d| {
                d.modes.iter().any(|md| {
                    md.effects
                        .contains(&Effect::RemovedAfterSuccessOrWithoutInfernal)
                })
            })
        })
    }

    /// Removes allies requiring a controlled infernal vampire.
    pub(crate) fn settle_servitors(&mut self) {
        let st = &self.state;
        let gone: Vec<MinionId> = (0..st.minions.len())
            .map(|i| MinionId(i as u32))
            .filter(|&m| {
                let v = &st.minions[m.index()];
                v.present()
                    && v.is_ally()
                    && self.servitor(m)
                    && !st
                        .minions_of(v.owner)
                        .any(|o| st.minions[o.index()].is_vampire() && st.is_infernal(o))
            })
            .collect();
        for m in gone {
            self.remove_from_game(m);
        }
    }

    /// Records prey pool burn during an action.
    pub(crate) fn note_pool_burned(&mut self, seat: SeatId) {
        let prey = self.action.as_ref().map(|a| self.state.prey(a.seat));
        if let (Some(a), Some(p)) = (self.action.as_mut(), prey) {
            if p == seat && a.seat != seat {
                a.prey_burned = true;
            }
        }
    }

    /// Adds `ActionCtx::action_burn_plus` to target blood-burn/damage.
    fn boost_action_burn(&self, e: Effect, target: Target, plus: u8) -> Effect {
        match e {
            Effect::TargetBurnsBlood(n) => Effect::TargetBurnsBlood(n.saturating_add(plus)),
            Effect::TargetBurnLife(n)
                if matches!(
                    target,
                    Target::Minion(m) if self.state.minions[m.index()].is_vampire()
                ) =>
            {
                Effect::TargetBurnLife(n.saturating_add(plus))
            }
            Effect::DamageTarget(n) => Effect::DamageTarget(n.saturating_add(plus)),
            Effect::UnpreventableDamageTarget(n) => {
                Effect::UnpreventableDamageTarget(n.saturating_add(plus))
            }
            Effect::AggravatedDamageTarget(n) => {
                Effect::AggravatedDamageTarget(n.saturating_add(plus))
            }
            other => other,
        }
    }
}
