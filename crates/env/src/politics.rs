//! Default politics for the trained network's seats (owner, 2026-10-04:
//! "the bot is too bad at setting the terms"; DESIGN §11.2): some terms by
//! rule (`terms_choice`), the rest and the votes bounded (`mask`); kept
//! (owner, 2026-11-09: no longer to be relaxed). Agent behaviour, not an
//! engine mask (rules-qa 17.4 untouched); reads only public state (the
//! terms are announced).

use crate::bots::does;
use crate::context;
use zvtes::cards::{self, CardFilter, Effect, Modifier, PerMinion, RefEffect, Requirement, Term};
use zvtes::crypt::{Sect, Title};
use zvtes::decision::{Choice, DecisionRequest, WindowLabel};
use zvtes::game::Engine;
use zvtes::ids::{MinionId, SeatId};
use zvtes::referendum::{Pressure, RefKind, RefStep, ReferendumCtx, Source};
use zvtes::state::CardId;

/// How much the caller wants a Methuselah to lose pool: the caller never,
/// the prey most, then the predator, then the others. Gains are the
/// negation.
fn harm(e: &Engine, me: SeatId, s: SeatId) -> i32 {
    let st = &e.state;
    if s == me {
        -10
    } else if s == st.prey(me) {
        3
    } else if s == st.predator(me) {
        2
    } else {
        1
    }
}

/// Whether allocated points burn (true) or give (false) pool, for the
/// referendums whose points this rule allocates.
fn points_burn(effect: RefEffect) -> Option<bool> {
    match effect {
        RefEffect::BurnAllocated
        | RefEffect::BurnAllocatedChosenGains(_)
        | RefEffect::BurnAllocatedChosenDiscardsUpTo(_) => Some(true),
        RefEffect::MoveAllocatedFromChosen => Some(false),
        _ => None,
    }
}

/// Vampires of `clan` a Methuselah controls (Consanguineous Boon's gains).
fn clan_count(e: &Engine, seat: SeatId, clan: &str) -> i32 {
    e.state
        .minions
        .iter()
        .filter(|m| m.present() && m.owner == seat && m.clan() == Some(clan))
        .count() as i32
}

fn owner(e: &Engine, m: MinionId) -> SeatId {
    e.state.minions[m.index()].owner
}

/// Whether `s` holds any public votes (ready vampires) or the Edge.
fn seat_has_votes(e: &Engine, s: SeatId) -> bool {
    let (u, l, edge) = context::seat_votes(e, s);
    u + l + edge > 0
}

/// Whether `caller` lacks a clear public vote lock (caller's public votes +
/// card vote <= sum of other living seats' public votes + Edge).
fn votes_contested(e: &Engine, caller: SeatId) -> bool {
    let (u, l, edge) = context::seat_votes(e, caller);
    let mine = u + l + edge + 1;
    let mut others = 0u32;
    for (i, seat) in e.state.seats.iter().enumerate() {
        let s = SeatId(i as u8);
        if s == caller || seat.ousted {
            continue;
        }
        let (ou, ol, oe) = context::seat_votes(e, s);
        others += ou + ol + oe;
    }
    others >= mine
}

/// Whether passing this referendum would oust another seat giving a non-`me`
/// predator `>= 2 VP` or the table lead.
fn kingmaking_oust(e: &Engine, me: SeatId) -> bool {
    let Some(r) = e.referendum() else {
        return false;
    };
    if r.def.is_none() {
        return false;
    }
    let st = &e.state;
    let max_half_vps = st.seats.iter().map(|s| s.half_vps).max().unwrap_or(0);
    let threatens = |victim: SeatId, burn: i32| -> bool {
        if victim == me || st.seats[victim.index()].ousted || burn < st.seats[victim.index()].pool {
            return false;
        }
        let pred = st.predator(victim);
        if pred == me || st.seats[pred.index()].ousted {
            return false;
        }
        let after = st.seats[pred.index()].half_vps + 2;
        after >= 4 || after > max_half_vps
    };
    (0..st.seats.len()).any(|i| {
        let victim = SeatId(i as u8);
        let burn = pool_burn_on(e, r, victim);
        burn > 0 && threatens(victim, burn)
    })
}

/// Whether `me` should police the referendum (`B4`/`B4.1`, docs/bot-v2.md
/// §7.6): (a) kingmaking oust, or (b) the caller already holds a leader's VP
/// count (`>= 2 VP`, or `>= 1 VP` in 3-player) and gains directly or harms
/// their prey.
fn polices_table(e: &Engine, me: SeatId) -> bool {
    let Some(r) = e.referendum() else {
        return false;
    };
    if r.kind != RefKind::Political {
        return false;
    }
    let st = &e.state;
    let leader_half_vps = if st.living() == 3 { 2 } else { 4 };
    if r.caller != me && st.seats[r.caller.index()].half_vps >= leader_half_vps {
        let prey = st.prey(r.caller);
        let hurts_prey = prey != r.caller
            && !st.seats[prey.index()].ousted
            && (pool_burn_on(e, r, prey) > 0 || stake(e, prey).unwrap_or(0) < 0);
        if stake(e, r.caller).unwrap_or(0) > 0 || hurts_prey {
            return true;
        }
    }
    kingmaking_oust(e, me)
}

/// Coalition-aware terms rule (`B4`/`B4.1`): leaves burn allocations,
/// `MoveAllocatedFromChosen` target & contested pool-bribe allocations, and
/// contested ally `ChooseSeat` on `BurnAllocatedChosenGains` to the policy
/// under `coalition_terms_mask`.
pub fn coalition_terms_choice(e: &Engine, req: &DecisionRequest) -> Option<usize> {
    if req.window != WindowLabel::ReferendumTerms {
        return None;
    }
    let r = e.referendum()?;
    let def = r.def?;
    if r.step == RefStep::Choose {
        return biggest_vampire(e, req);
    }
    let is_pareto_alloc = matches!(
        def.effect,
        RefEffect::BurnAllocated
            | RefEffect::BurnAllocatedChosenGains(_)
            | RefEffect::BurnAllocatedChosenDiscardsUpTo(_)
    ) && req
        .options
        .iter()
        .any(|o| matches!(o, Choice::AllocateTo { .. }));
    let is_pareto_shift_target = def.effect == RefEffect::MoveAllocatedFromChosen
        && matches!(r.current_term(), Some(Term::ChooseSeat(_)))
        && req
            .options
            .iter()
            .any(|o| matches!(o, Choice::ChooseSeat(_)));
    let contested = r.step == RefStep::Terms && votes_contested(e, req.seat);
    let me = req.seat;
    let is_leader = |s: SeatId| s != me && e.state.seats[s.index()].half_vps >= 4;
    let has_bribeable_alloc_voter = contested
        && r.terms
            .pending
            .iter()
            .copied()
            .any(|s| s != me && !is_leader(s) && seat_has_votes(e, s));
    let is_pareto_shift_bribe = has_bribeable_alloc_voter
        && def.effect == RefEffect::MoveAllocatedFromChosen
        && req
            .options
            .iter()
            .any(|o| matches!(o, Choice::AllocateTo { .. }));
    let is_pareto_ally_choose = contested
        && matches!(def.effect, RefEffect::BurnAllocatedChosenGains(_))
        && matches!(r.current_term(), Some(Term::ChooseSeat(_)))
        && req
            .options
            .iter()
            .any(|o| matches!(o, Choice::ChooseSeat(_)));
    if is_pareto_alloc || is_pareto_shift_target || is_pareto_shift_bribe || is_pareto_ally_choose {
        return None;
    }
    terms_choice(e, req)
}

/// Pareto macro-package mask for coalition-aware referendum terms (`B4`/`B4.1`,
/// docs/bot-v2.md §7.6): keeps 3–5 strategically sound packages including
/// vote-aware pool bribes when votes are contested, avoids burning a bribed
/// `chosen` ally on `Among::Any`, and restricts mandatory `min_seats: 2`
/// splash points on `BurnAllocated` to predator or 0-vote seats.
fn coalition_terms_mask(e: &Engine, req: &DecisionRequest) -> Option<Vec<bool>> {
    if req.window != WindowLabel::ReferendumTerms {
        return None;
    }
    let r = e.referendum()?;
    let def = r.def?;
    let st = &e.state;
    let me = req.seat;
    let is_leader = |s: SeatId| s != me && st.seats[s.index()].half_vps >= 4;
    if def.effect == RefEffect::MoveAllocatedFromChosen
        && matches!(r.current_term(), Some(Term::ChooseSeat(_)))
    {
        let mask: Vec<bool> = req
            .options
            .iter()
            .map(|o| match *o {
                Choice::ChooseSeat(s) => {
                    s != me && (s == st.prey(me) || s == st.predator(me) || is_leader(s))
                }
                _ => true,
            })
            .collect();
        return mask.iter().any(|&m| m).then_some(mask);
    }
    if def.effect == RefEffect::MoveAllocatedFromChosen
        && req
            .options
            .iter()
            .any(|o| matches!(o, Choice::AllocateTo { .. }))
    {
        let least = req
            .options
            .iter()
            .filter_map(|o| match *o {
                Choice::AllocateTo { n, .. } => Some(n),
                _ => None,
            })
            .min()
            .unwrap_or(0);
        let max = req
            .options
            .iter()
            .filter_map(|o| match *o {
                Choice::AllocateTo { n, .. } => Some(n),
                _ => None,
            })
            .max()
            .unwrap_or(least);
        let can_bribe = r.step == RefStep::Terms
            && votes_contested(e, me)
            && r.terms
                .pending
                .iter()
                .copied()
                .any(|s| s != me && !is_leader(s) && seat_has_votes(e, s));
        let mask: Vec<bool> = req
            .options
            .iter()
            .map(|o| match *o {
                Choice::AllocateTo { seat, n } => {
                    if seat == me {
                        n == max || (can_bribe && max >= 2 && n == max - 1)
                    } else if can_bribe && !is_leader(seat) && seat_has_votes(e, seat) {
                        n == least || n == 1
                    } else {
                        n == least
                    }
                }
                _ => true,
            })
            .collect();
        return mask.iter().any(|&m| m).then_some(mask);
    }
    if matches!(def.effect, RefEffect::BurnAllocatedChosenGains(_))
        && matches!(r.current_term(), Some(Term::ChooseSeat(_)))
    {
        let contested = votes_contested(e, me);
        let mask: Vec<bool> = req
            .options
            .iter()
            .map(|o| match *o {
                Choice::ChooseSeat(s) => {
                    s == me || (contested && !is_leader(s) && seat_has_votes(e, s))
                }
                _ => true,
            })
            .collect();
        return mask.iter().any(|&m| m).then_some(mask);
    }
    if matches!(
        def.effect,
        RefEffect::BurnAllocated
            | RefEffect::BurnAllocatedChosenGains(_)
            | RefEffect::BurnAllocatedChosenDiscardsUpTo(_)
    ) && req
        .options
        .iter()
        .any(|o| matches!(o, Choice::AllocateTo { .. }))
    {
        let least = req
            .options
            .iter()
            .filter_map(|o| match *o {
                Choice::AllocateTo { n, .. } => Some(n),
                _ => None,
            })
            .min()
            .unwrap_or(0);
        let max = req
            .options
            .iter()
            .filter_map(|o| match *o {
                Choice::AllocateTo { n, .. } => Some(n),
                _ => None,
            })
            .max()
            .unwrap_or(least);
        let bribed_ally = r.terms.chosen.filter(|&s| s != me);
        let mask: Vec<bool> = req
            .options
            .iter()
            .map(|o| match *o {
                Choice::AllocateTo { seat, n } => {
                    if seat == me || Some(seat) == bribed_ally {
                        n == least
                    } else if seat == st.prey(me) {
                        n == max || n == max.saturating_sub(1) || n == least
                    } else if seat == st.predator(me) || is_leader(seat) {
                        n == max || n == 1 || n == least
                    } else if !seat_has_votes(e, seat) {
                        n == least || n == 1
                    } else {
                        n == least
                    }
                }
                _ => true,
            })
            .collect();
        return mask.iter().any(|&m| m).then_some(mask);
    }
    terms_mask(e, req)
}

/// The caller's terms choice, by rule, for the terms this rule sets;
/// `None` elsewhere (the network chooses, within `mask`).
pub fn terms_choice(e: &Engine, req: &DecisionRequest) -> Option<usize> {
    if req.window != WindowLabel::ReferendumTerms {
        return None;
    }
    let r = e.referendum()?;
    let def = r.def?;
    let me = req.seat;
    // Ancient Influence, Reins of Power: one's biggest ready vampire (one's
    // own gain, or the prey's burn).
    if r.step == RefStep::Choose {
        return biggest_vampire(e, req);
    }
    let w = |s: SeatId| -> Option<i32> {
        Some(if points_burn(def.effect)? {
            harm(e, me, s)
        } else {
            -harm(e, me, s)
        })
    };
    let score = |o: &Choice| -> Option<i32> {
        match *o {
            // Points not given to this seat go to the best of those after
            // it: the remainder is the same for every option, so
            // n × (w − best later).
            Choice::AllocateTo { seat, n } => {
                let mut later: Option<i32> = None;
                for &s in r.terms.pending.iter().skip(1) {
                    let x = w(s)?;
                    later = Some(later.map_or(x, |l| l.max(x)));
                }
                Some(n as i32 * (w(seat)? - later.unwrap_or(0)))
            }
            Choice::ChooseSeat(s) => match (r.current_term()?, def.effect) {
                // The chosen Methuselah gains (Camarilla's Iron Fist) or
                // takes the location (Disputed Territory).
                (
                    Term::ChooseSeat(_),
                    RefEffect::BurnAllocatedChosenGains(_) | RefEffect::ChosenTakesChosenCard,
                ) => Some(-harm(e, me, s)),
                // The chosen Methuselah loses the pool (Parity Shift).
                (Term::ChooseSeat(_), RefEffect::MoveAllocatedFromChosen) => Some(harm(e, me, s)),
                _ => None,
            },
            // A beneficial attachment or title: one of the caller's own
            // vampires, the biggest first.
            Choice::ChooseMinion(m)
                if matches!(def.effect, RefEffect::PutOnChosen { .. })
                    && !is_hostile_attachment(e, r) =>
            {
                Some(if owner(e, m) == me {
                    1000 + e.state.capacity_of(m).unwrap_or(0) as i32
                } else {
                    -100 * harm(e, me, owner(e, m))
                })
            }
            Choice::Pass
                if matches!(def.effect, RefEffect::PutOnChosen { .. })
                    && !is_hostile_attachment(e, r) =>
            {
                Some(0)
            }
            // The clan with the most of the caller's vampires, the fewest
            // of the others'.
            Choice::ChooseClan(c) if def.effect == RefEffect::GainPerClanVampire => {
                let others: i32 = e
                    .state
                    .clockwise_from(me)
                    .into_iter()
                    .filter(|&s| s != me)
                    .map(|s| clan_count(e, s, c))
                    .sum();
                Some(10 * clan_count(e, me, c) - others)
            }
            _ => None,
        }
    };
    let scores: Vec<i32> = req.options.iter().map(score).collect::<Option<Vec<_>>>()?;
    // The first best: among equals, the order the engine offers.
    let best = *scores.iter().max()?;
    scores.iter().position(|&s| s == best)
}

/// The option choosing the biggest vampire (capacity; the first of
/// equals), if any.
pub(crate) fn biggest_vampire(e: &Engine, req: &DecisionRequest) -> Option<usize> {
    let cap = |o: &Choice| match *o {
        Choice::ChooseMinion(m) => e.state.capacity_of(m).map(i32::from),
        _ => None,
    };
    let best = req.options.iter().filter_map(cap).max()?;
    req.options.iter().position(|o| cap(o) == Some(best))
}

/// The biggest capacity among the ready vampires `s` controls (0: none).
fn biggest_ready(e: &Engine, s: SeatId) -> i32 {
    let st = &e.state;
    st.minions_of(s)
        .filter(|&m| st.minions[m.index()].is_vampire() && st.minions[m.index()].ready())
        .filter_map(|m| st.capacity_of(m))
        .max()
        .map_or(0, i32::from)
}

/// The terms a network caller may choose where the rule bounds them
/// without choosing (`None` elsewhere).
fn terms_mask(e: &Engine, req: &DecisionRequest) -> Option<Vec<bool>> {
    if req.window != WindowLabel::ReferendumTerms {
        return None;
    }
    let r = e.referendum()?;
    if r.step != RefStep::Terms {
        return None;
    }
    let def = r.def?;
    let st = &e.state;
    let me = req.seat;
    let neighbour = |s: SeatId| s != me && (s == st.prey(me) || s == st.predator(me));
    let least = req
        .options
        .iter()
        .filter_map(|o| match *o {
            Choice::AllocateTo { n, .. } | Choice::AllocateToCard { n, .. } => Some(n),
            _ => None,
        })
        .min()
        .unwrap_or(0);
    let mask: Vec<bool> = match def.effect {
        RefEffect::Banish
        | RefEffect::Expel
        | RefEffect::RemoveChosen
        | RefEffect::BurnChosenMinion
        | RefEffect::DamageChosen(_)
        | RefEffect::ChosenDamagedByItsVotes
        | RefEffect::ChosenLosesTitle
        | RefEffect::BurnEdgeToUntitle(_)
        | RefEffect::PoolOrBurnChosen { .. }
        | RefEffect::BloodHuntChosen
        | RefEffect::BurnBloodPerPick
        | RefEffect::CallerContestsChosenTitle
        | RefEffect::PutOnChosen { .. }
            if !matches!(def.effect, RefEffect::PutOnChosen { .. })
                || is_hostile_attachment(e, r) =>
        {
            let near = req.options.iter().any(|o| match *o {
                Choice::ChooseMinion(m) => neighbour(owner(e, m)),
                _ => false,
            });
            req.options
                .iter()
                .map(|o| match *o {
                    Choice::ChooseMinion(m) => {
                        let s = owner(e, m);
                        s != me && (neighbour(s) || !near)
                    }
                    _ => true,
                })
                .collect()
        }
        RefEffect::ChosenBurnsPoolCardBurned(_)
        | RefEffect::BurnChosenCardsControllersBurn(_)
        | RefEffect::BurnChosenCard
        | RefEffect::BurnChosen { .. }
        | RefEffect::BurnChosenPlusIfTitled { .. }
        | RefEffect::BurnChosenPlusIfBig { .. }
        | RefEffect::ChosenBurnOthersGain(_)
        | RefEffect::ChosenBurnsPool(_)
        | RefEffect::BurnEachPlusChosen { .. }
        | RefEffect::ChosenSeatLocksAllSkipUnlock
        | RefEffect::LastingAgainstEachChosenSeat
        | RefEffect::CounterAgainstEachChosenSeat { .. } => req
            .options
            .iter()
            .map(|o| match *o {
                Choice::ChooseSeat(s) => s != me,
                Choice::ChooseCard(c) => st.card_controller(CardId(c)) != me,
                _ => true,
            })
            .collect(),
        RefEffect::BurnAllocatedChosenDiscardsUpTo(_)
            if matches!(r.current_term(), Some(Term::ChooseSeat(_))) =>
        {
            req.options
                .iter()
                .map(|o| match *o {
                    Choice::ChooseSeat(s) => s != me,
                    _ => true,
                })
                .collect()
        }
        RefEffect::MoveDistributedFromFirst if !r.terms.minions.is_empty() => req
            .options
            .iter()
            .map(|o| match *o {
                Choice::ChooseMinion(m) => owner(e, m) == me,
                _ => true,
            })
            .collect(),
        RefEffect::PutInPlay if is_hostile_put_in_play(e) => req
            .options
            .iter()
            .map(|o| match *o {
                Choice::ChooseSeat(s) => s != me,
                _ => true,
            })
            .collect(),
        RefEffect::ChosenTakesChosenCard => req
            .options
            .iter()
            .map(|o| match *o {
                Choice::ChooseCard(c) => st.card_controller(CardId(c)) != me,
                _ => true,
            })
            .collect(),
        RefEffect::ChosenVampireTakesChosenCard => req
            .options
            .iter()
            .map(|o| match *o {
                Choice::ChooseCard(c) => st.card_controller(CardId(c)) != me,
                Choice::ChooseMinion(m) => owner(e, m) == me,
                _ => true,
            })
            .collect(),
        RefEffect::ChosenPrinceLosesCityToChosen => {
            if r.terms.minions.is_empty() {
                req.options
                    .iter()
                    .map(|o| match *o {
                        Choice::ChooseMinion(m) => owner(e, m) == me,
                        _ => true,
                    })
                    .collect()
            } else {
                let near = req.options.iter().any(|o| match *o {
                    Choice::ChooseMinion(m) => neighbour(owner(e, m)),
                    _ => false,
                });
                req.options
                    .iter()
                    .map(|o| match *o {
                        Choice::ChooseMinion(m) => {
                            let s = owner(e, m);
                            s != me && (neighbour(s) || !near)
                        }
                        _ => true,
                    })
                    .collect()
            }
        }
        RefEffect::LockChosenBurnAllocated => req
            .options
            .iter()
            .map(|o| match *o {
                Choice::AllocateTo { seat, n } => n == least || seat == st.prey(me),
                Choice::AllocateToCard { card, n } => {
                    let theirs = st.card_controller(CardId(card)) != me;
                    let location = CardFilter::Location.matches(st.cards[card as usize].card);
                    n == least || (theirs && location && n <= 1)
                }
                _ => true,
            })
            .collect(),
        _ => return None,
    };
    mask.iter().any(|&m| m).then_some(mask)
}

/// Direct effect stake on `me` before post-pass riders (`base_stake`).
fn base_stake(e: &Engine, r: &ReferendumCtx, me: SeatId) -> Option<i32> {
    let st = &e.state;
    if let Some(d) = r.blood_hunt_on() {
        return Some(if owner(e, d) == me {
            -(st.capacity_of(d).unwrap_or(4).max(2) as i32)
        } else {
            0
        });
    }
    let def = r.def?;
    let alloc: i32 = r
        .terms
        .alloc
        .iter()
        .filter(|(s, _)| *s == me)
        .map(|(_, n)| *n as i32)
        .sum();
    let total: i32 = r.terms.alloc.iter().map(|(_, n)| *n as i32).sum();
    let chosen = r.terms.chosen == Some(me);
    let in_seats = r.terms.seats.contains(&me);
    let mine = r
        .terms
        .minions
        .iter()
        .filter(|&&m| owner(e, m) == me)
        .count() as i32;
    let count_controlled_cards = |filters: &[CardFilter]| -> i32 {
        st.cards
            .iter()
            .enumerate()
            .filter(|&(i, c)| {
                c.present()
                    && !c.effect_only
                    && c.body.is_none()
                    && !cards::became(c.card, c.mode)
                    && st.card_controller(CardId(i as u32)) == me
                    && filters
                        .iter()
                        .any(|&f| st.card_in_play_matches(CardId(i as u32), f))
            })
            .count() as i32
    };
    match def.effect {
        RefEffect::BurnAllocated | RefEffect::BurnAllocatedChosenDiscardsUpTo(_) => Some(-alloc),
        RefEffect::BurnAllocatedChosenGains(n) => Some(-alloc + if chosen { n as i32 } else { 0 }),
        RefEffect::MoveAllocatedFromChosen => Some(alloc - if chosen { total } else { 0 }),
        RefEffect::BurnPerMinion { of, n, base } => {
            let count = st
                .minions_of(me)
                .filter(|&m| {
                    let v = &st.minions[m.index()];
                    match of {
                        PerMinion::Any => true,
                        PerMinion::Locked => v.locked,
                        PerMinion::VampireInTorpor => v.is_vampire() && v.in_torpor,
                        PerMinion::VampireOfClan(c) => v.is_vampire() && v.clan() == Some(c),
                    }
                })
                .count() as i32;
            Some(-(base as i32 + n as i32 * count))
        }
        RefEffect::BurnVampiresBleedAtLeast(n) => {
            let count = st
                .minions_of(me)
                .filter(|&m| st.minions[m.index()].is_vampire() && st.current_bleed(m) >= n)
                .count() as i32;
            Some(-3 * count)
        }
        RefEffect::BurnChosen {
            base,
            young_bonus,
            young_cap,
        } => {
            if !in_seats {
                return Some(0);
            }
            let bonus = if st.minions_of(me).any(|m| {
                st.minions[m.index()].ready()
                    && st.capacity_by(m, r.caller).is_some_and(|c| c <= young_cap)
            }) {
                young_bonus as i32
            } else {
                0
            };
            Some(-(base as i32 + bonus))
        }
        RefEffect::BurnChosenPlusIfTitled { base, bonus } => {
            if !in_seats {
                return Some(0);
            }
            let extra = if st.minions_of(me).any(|m| {
                let v = &st.minions[m.index()];
                v.is_vampire() && v.ready() && st.title_of(m) != Title::None
            }) {
                bonus as i32
            } else {
                0
            };
            Some(-(base as i32 + extra))
        }
        RefEffect::BurnChosenPlusIfBig { base, bonus, cap } => {
            if !in_seats {
                return Some(0);
            }
            let extra = if st.minions_of(me).any(|m| {
                let v = &st.minions[m.index()];
                v.is_vampire() && v.ready() && st.capacity_by(m, r.caller).is_some_and(|c| c >= cap)
            }) {
                bonus as i32
            } else {
                0
            };
            Some(-(base as i32 + extra))
        }
        RefEffect::ChosenBurnOthersGain(n) => Some(if in_seats { -(n as i32) } else { n as i32 }),
        RefEffect::GainPerReadyClan => {
            let mut clans: Vec<&str> = st
                .minions_of(me)
                .filter(|&m| {
                    let v = &st.minions[m.index()];
                    v.ready() && v.is_vampire()
                })
                .filter_map(|m| st.minions[m.index()].clan())
                .collect();
            clans.sort_unstable();
            clans.dedup();
            Some(clans.len() as i32)
        }
        RefEffect::AnarchSalon => Some(i32::from(
            st.minions_of(me)
                .any(|m| st.sect_of(m) == Some(Sect::Anarch)),
        )),
        RefEffect::CallerGainsPool(n) => Some(if r.caller == me { n as i32 } else { 0 }),
        RefEffect::PoolPerReadySect(sects) => Some(
            st.minions_of(me)
                .filter(|&m| {
                    let v = &st.minions[m.index()];
                    v.is_vampire()
                        && v.ready()
                        && st.sect_of(m).is_some_and(|sec| sects.contains(&sec))
                })
                .count() as i32,
        ),
        RefEffect::CallerPoolPerReadyClanVotersBlood(clan) => Some(if r.caller == me {
            st.minions_of(me)
                .filter(|&m| {
                    let v = &st.minions[m.index()];
                    v.ready() && v.is_vampire() && v.clan() == Some(clan)
                })
                .count() as i32
        } else {
            0
        }),
        RefEffect::StealPoolFromEach { n, from } => {
            if r.caller == me {
                let gain: i32 = st
                    .clockwise_from(r.caller)
                    .into_iter()
                    .filter(|&s| s != r.caller && cards::seat_filter_holds(from, st, r.caller, s))
                    .map(|s| (n as i32).min(st.seats[s.index()].pool.max(0)))
                    .sum();
                Some(gain)
            } else if cards::seat_filter_holds(from, st, r.caller, me) {
                Some(-((n as i32).min(st.seats[me.index()].pool.max(0))))
            } else {
                Some(0)
            }
        }
        RefEffect::GainThenBurnPerControlled { gain: g, cards: of } => {
            Some(g as i32 - count_controlled_cards(of))
        }
        RefEffect::ChosenBurnsPool(n) => Some(if chosen { -(n as i32) } else { 0 }),
        RefEffect::ChosenBurnsPoolCardBurned(n) => {
            let burned = r
                .terms
                .cards
                .iter()
                .filter(|&&c| st.cards[c.index()].present() && st.card_controller(c) == me)
                .count() as i32;
            Some((if chosen { -(n as i32) } else { 0 }) - burned)
        }
        RefEffect::BurnEachPlusChosen { each, more } => {
            Some(-(each as i32 + if chosen { more as i32 } else { 0 }))
        }
        RefEffect::BurnPerPreyAshVampires => {
            let count = st.seats[st.prey(me).index()]
                .ash_crypt
                .iter()
                .filter(|&&c| !zvtes::crypt::CRYPT[c as usize].imbued)
                .count() as i32;
            Some(-count)
        }
        RefEffect::BurnChosenCardsControllersBurn(n) => {
            let burned = r
                .terms
                .cards
                .iter()
                .filter(|&&c| st.cards[c.index()].present() && st.card_controller(c) == me)
                .count() as i32;
            Some(if burned > 0 { -(n as i32) - burned } else { 0 })
        }
        RefEffect::BurnChosenCard => {
            let burned = r
                .terms
                .cards
                .iter()
                .filter(|&&c| st.cards[c.index()].present() && st.card_controller(c) == me)
                .count() as i32;
            Some(-burned)
        }
        RefEffect::Banish | RefEffect::Expel | RefEffect::RemoveChosen => Some(-mine),
        RefEffect::BurnChosenMinion => Some(-4 * mine),
        RefEffect::DamageChosen(n) => Some(-(n as i32 * mine)),
        RefEffect::ChosenLosesTitle => Some(-2 * mine),
        RefEffect::BurnEdgeToUntitle(n) => {
            Some(if st.seats[r.caller.index()].has_edge && mine > 0 {
                -(2 + n as i32)
            } else {
                0
            })
        }
        RefEffect::ChosenPrinceLosesCityToChosen => {
            let mut val = 0;
            if let Some(&first) = r.terms.minions.first() {
                if owner(e, first) == me {
                    val += 2;
                }
            }
            if let Some(&second) = r.terms.minions.get(1) {
                if owner(e, second) == me {
                    val -= 2;
                }
            }
            Some(val)
        }
        RefEffect::PoolOrBurnChosen { from } => {
            let loss: i32 = r
                .terms
                .minions
                .iter()
                .filter(|&&m| owner(e, m) == me)
                .map(|&m| {
                    let cap = st.capacity_of(m).unwrap_or(0);
                    from.saturating_sub(cap).max(1) as i32
                })
                .sum();
            Some(-loss)
        }
        RefEffect::ChosenSeatLocksAllSkipUnlock => Some(if chosen { -3 } else { 0 }),
        RefEffect::ChosenGainsEdge => Some(i32::from(chosen)),
        // Each one's biggest ready vampire chosen (the default politics).
        RefEffect::GainChosenCapacityBurn(n) => Some(biggest_ready(e, me) - n as i32),
        RefEffect::GainBurnPredatorsChosenCapacity(n) => {
            Some(n as i32 - biggest_ready(e, st.predator(me)))
        }
        RefEffect::GainPerVampireCapacityAtLeast { cap, n } => Some(
            n as i32
                * st.minions_of(me)
                    .filter(|&m| {
                        st.minions[m.index()].is_vampire()
                            && st.capacity_of(m).is_some_and(|c| c >= cap)
                    })
                    .count() as i32,
        ),
        RefEffect::GainPerMinion(n) => Some(n as i32 * st.minions_of(me).count() as i32),
        RefEffect::BurnAlliesUnlessKept => Some(
            -(st.minions_of(me)
                .filter(|&m| st.minions[m.index()].is_ally())
                .count() as i32),
        ),
        RefEffect::BurnWeaponsUnlessKept => Some(
            -(st.cards
                .iter()
                .filter(|c| {
                    c.present()
                        && cards::is_weapon(c.card)
                        && c.bearer()
                            .is_some_and(|m| st.minions[m.index()].owner == me)
                })
                .count() as i32),
        ),
        RefEffect::BurnLocationsUnlessKept => {
            Some(-count_controlled_cards(&[CardFilter::Location]))
        }
        // Opponent titles opposed in `seat_favor` (`is_opponent_title`;
        // owner, 2026-10-04).
        RefEffect::PutOnChosen { .. } if is_hostile_attachment(e, r) => Some(-2 * mine),
        RefEffect::PutOnChosen { .. } if !r.terms.minions.is_empty() => {
            Some(if mine > 0 { 2 * mine } else { 0 })
        }
        RefEffect::PutOnCaller { .. } => Some(if put_on_caller_seat(e, r, def.effect) == me {
            2
        } else {
            0
        }),
        RefEffect::CallerTitle(_) | RefEffect::CallerContestsChosenTitle => {
            Some(if r.caller == me { 2 } else { 0 })
        }
        RefEffect::GainPerClanVampire => Some(clan_count(e, me, r.terms.clan?)),
        RefEffect::ChosenTakesChosenCard => {
            let lost = r.terms.cards.iter().any(|&c| st.card_controller(c) == me);
            Some(match (chosen, lost) {
                (true, false) => 1,
                (false, true) => -1,
                _ => 0,
            })
        }
        RefEffect::ChosenVampireTakesChosenCard => {
            let got = mine > 0;
            let lost = r.terms.cards.iter().any(|&c| st.card_controller(c) == me);
            Some(match (got, lost) {
                (true, false) => 1,
                (false, true) => -1,
                _ => 0,
            })
        }
        // Points on one's pool or cards (one's Anarchs locked: the caller's
        // cost, and the caller votes for).
        RefEffect::LockChosenBurnAllocated => {
            let cards = r
                .terms
                .card_alloc
                .iter()
                .filter(|&&(c, n)| n > 0 && st.card_controller(c) == me)
                .count() as i32;
            Some(-alloc - cards)
        }
        _ => None,
    }
}

/// What the referendum's terms and post-pass pool-burn riders do directly to
/// `me`: negative a loss, positive a gain, 0 untouched.
fn stake(e: &Engine, me: SeatId) -> Option<i32> {
    let r = e.referendum()?;
    let base = base_stake(e, r, me);
    let rider_burn = passed_rider_pool_burn_on(e, r, me);
    match base {
        Some(v) => Some(v - rider_burn),
        None if rider_burn > 0 => Some(-rider_burn),
        None => None,
    }
}

/// Whether a `PutInPlay` political card applies a negative seat modifier
/// (e.g. `HandSizeForChosen(-1)`).
fn is_hostile_put_in_play(e: &Engine) -> bool {
    let Some(def) = e
        .action()
        .and_then(|a| a.card.as_ref())
        .map(|p| p.ash.map_or(p.card, |(_, c)| c))
        .and_then(cards::lookup)
    else {
        return false;
    };
    def.modes
        .iter()
        .flat_map(|m| m.effects)
        .any(|eff| matches!(eff, Effect::Layer(Modifier::HandSizeForChosen(n)) if *n < 0))
}

/// Whether a `PutOnChosen` referendum attaches a hostile penalty (untitle,
/// Red List, directed toll, block/title ban, or hostile rush ability).
fn is_hostile_attachment(e: &Engine, r: &ReferendumCtx) -> bool {
    if r.def.is_some_and(|d| {
        matches!(
            d.effect,
            RefEffect::PutOnChosen {
                loses_title: true,
                ..
            }
        )
    }) {
        return true;
    }
    let Some(def) = e
        .action()
        .and_then(|a| a.card.as_ref())
        .map(|p| p.ash.map_or(p.card, |(_, c)| c))
        .and_then(cards::lookup)
    else {
        return false;
    };
    let hostile_mod = def.modes.iter().flat_map(|m| m.effects).any(|eff| {
        matches!(
            eff,
            Effect::Layer(
                Modifier::Anathema
                    | Modifier::HostDirectedToll(_)
                    | Modifier::HostCannotBlockOlder
                    | Modifier::HostNoNonAnarchTitle
                    | Modifier::HostRedList
            )
        )
    });
    let hostile_rush = def.abilities.iter().any(|ab| {
        ab.target.is_some_and(|t| {
            t.filter.contains(&Requirement::TargetIsHost)
                && t.filter.contains(&Requirement::NotControlled)
        }) && ab.effects.contains(&Effect::EnterCombatWithTarget)
    });
    hostile_mod || hostile_rush
}

/// Seat receiving a `PutOnCaller` card (honoring `instead_on` redirects).
fn put_on_caller_seat(e: &Engine, r: &ReferendumCtx, effect: RefEffect) -> SeatId {
    r.calling
        .map_or(r.caller, |c| owner(e, effect.caller_recipient(&e.state, c)))
}

/// Every Methuselah opposes an opponent's title grant (owner, 2026-10-04).
fn is_opponent_title(e: &Engine, r: &ReferendumCtx, s: SeatId) -> bool {
    let Some(def) = r.def else { return false };
    match def.effect {
        RefEffect::CallerTitle(_) | RefEffect::CallerContestsChosenTitle => r.caller != s,
        RefEffect::PutOnCaller { .. } => {
            r.card_title.is_some() && put_on_caller_seat(e, r, def.effect) != s
        }
        RefEffect::PutOnChosen { .. } => {
            !is_hostile_attachment(e, r)
                && !r.terms.minions.is_empty()
                && !r.terms.minions.iter().any(|&m| owner(e, m) == s)
        }
        RefEffect::ChosenPrinceLosesCityToChosen => {
            r.title_given(&e.state).is_some()
                && r.terms.minions.first().is_some_and(|&m| owner(e, m) != s)
        }
        _ => false,
    }
}

fn lethal_self_burn(e: &Engine, r: &ReferendumCtx, s: SeatId) -> bool {
    let st = &e.state;
    if st.seats[s.index()].ousted {
        return false;
    }
    let burn = pool_burn_on(e, r, s);
    burn > 0 && burn >= st.seats[s.index()].pool
}

fn seat_favor(e: &Engine, r: &ReferendumCtx, s: SeatId, police: bool) -> Option<bool> {
    if lethal_self_burn(e, r, s) {
        return Some(false);
    }
    if r.kind == RefKind::Political && r.caller == s {
        return Some(true);
    }
    if is_opponent_title(e, r, s) {
        return Some(false);
    }
    let st = &e.state;
    let my_opt = stake(e, s);
    let my = my_opt.unwrap_or(0);
    // Keep B4/B4.1 policing ahead of table-aware neighbor support.
    if police && ((my <= 0 && polices_table(e, s)) || (my <= 1 && kingmaking_oust(e, s))) {
        return Some(false);
    }
    let my = my_opt?;
    let prey = st.prey(s);
    let pred = st.predator(s);
    let prey_st = if prey != s && !st.seats[prey.index()].ousted {
        stake(e, prey).unwrap_or(0)
    } else {
        0
    };
    let pred_st = if pred != s && pred != prey && !st.seats[pred.index()].ousted {
        stake(e, pred).unwrap_or(0)
    } else {
        0
    };
    // Never force a non-caller to vote for its own hurt; leave strictly worse
    // prey-harm trade-offs open to the policy.
    if my < 0 {
        return if prey_st < my { None } else { Some(false) };
    }
    let snowballing_prey_3p = st.living() == 3
        && r.kind == RefKind::Political
        && r.caller == prey
        && st.seats[prey.index()].half_vps >= 2;
    let favor = if my > 0 && prey_st > 0 {
        let net = 4 * my - 3 * prey_st - pred_st;
        if my > prey_st && net >= 4 {
            Some(true)
        } else if net <= -3 {
            Some(false)
        } else {
            None
        }
    } else {
        let net = 4 * my - 3 * prey_st - pred_st;
        if my == 0
            && prey_st != 0
            && pred_st != 0
            && (prey_st > 0) != (pred_st > 0)
            && net.abs() <= 2
        {
            None
        } else if net > 0 {
            Some(true)
        } else if net < 0 {
            Some(false)
        } else {
            None
        }
    };
    if snowballing_prey_3p && favor == Some(true) {
        None
    } else {
        favor
    }
}

/// Net pool change (`gain - loss`) on `seat` from `r.def` alone (before
/// post-pass riders; gains apply before losses in `referendum.rs`).
fn base_pool_delta(e: &Engine, r: &ReferendumCtx, seat: SeatId) -> i32 {
    let Some(def) = r.def else { return 0 };
    let st = &e.state;
    let alloc: i32 = r
        .terms
        .alloc
        .iter()
        .filter(|(s, _)| *s == seat)
        .map(|(_, n)| *n as i32)
        .sum();
    match def.effect {
        RefEffect::BurnAllocated
        | RefEffect::BurnAllocatedChosenDiscardsUpTo(_)
        | RefEffect::LockChosenBurnAllocated => -alloc,
        RefEffect::BurnAllocatedChosenGains(n) => {
            (if r.terms.chosen == Some(seat) {
                n as i32
            } else {
                0
            }) - alloc
        }
        RefEffect::MoveAllocatedFromChosen => {
            let total: i32 = r.terms.alloc.iter().map(|(_, n)| *n as i32).sum();
            alloc
                - if r.terms.chosen == Some(seat) {
                    total
                } else {
                    0
                }
        }
        RefEffect::ChosenBurnsPoolCardBurned(n) => {
            if r.terms.chosen == Some(seat) {
                -(n as i32)
            } else {
                0
            }
        }
        RefEffect::BurnPerMinion { .. }
        | RefEffect::BurnChosen { .. }
        | RefEffect::BurnChosenPlusIfTitled { .. }
        | RefEffect::BurnChosenPlusIfBig { .. }
        | RefEffect::ChosenBurnOthersGain(_)
        | RefEffect::GainPerReadyClan
        | RefEffect::AnarchSalon
        | RefEffect::CallerGainsPool(_)
        | RefEffect::PoolPerReadySect(_)
        | RefEffect::CallerPoolPerReadyClanVotersBlood(_)
        | RefEffect::StealPoolFromEach { .. }
        | RefEffect::GainThenBurnPerControlled { .. }
        | RefEffect::ChosenBurnsPool(_)
        | RefEffect::BurnEachPlusChosen { .. }
        | RefEffect::BurnPerPreyAshVampires
        | RefEffect::GainChosenCapacityBurn(_)
        | RefEffect::GainBurnPredatorsChosenCapacity(_)
        | RefEffect::GainPerVampireCapacityAtLeast { .. }
        | RefEffect::GainPerMinion(_)
        | RefEffect::GainPerClanVampire => base_stake(e, r, seat).unwrap_or(0),
        RefEffect::BurnChosenCardsControllersBurn(n) => {
            if r.terms
                .cards
                .iter()
                .any(|&c| st.cards[c.index()].present() && st.card_controller(c) == seat)
            {
                -(n as i32)
            } else {
                0
            }
        }
        RefEffect::BurnEdgeToUntitle(n)
            if st.seats[r.caller.index()].has_edge
                && r.terms
                    .minions
                    .first()
                    .is_some_and(|&m| st.minions[m.index()].in_play && owner(e, m) == seat) =>
        {
            -(n as i32)
        }
        _ => 0,
    }
}

/// Pool burned on `seat` by AST `Hook::PoliticalReferendumPassed` riders and
/// `ActionCtx::caller_pool_if_passed` once a political referendum passes
/// (skips controllers ousted by base effects: ANK 20220808).
fn passed_rider_pool_burn_on(e: &Engine, r: &ReferendumCtx, seat: SeatId) -> i32 {
    if r.kind != RefKind::Political {
        return 0;
    }
    let st = &e.state;
    if st.seats[seat.index()].ousted || st.seats[seat.index()].oust_pending {
        return 0;
    }
    let mut burn = 0i32;
    for (idx, v) in st.minions.iter().enumerate() {
        if !v.present() {
            continue;
        }
        let s = v.owner;
        let owner_seat = &st.seats[s.index()];
        if owner_seat.ousted
            || owner_seat.oust_pending
            || owner_seat.pool + base_pool_delta(e, r, s) <= 0
        {
            continue;
        }
        let Some(def) = cards::vampire_of(v) else {
            continue;
        };
        let m = MinionId(idx as u32);
        for rd in def.riders {
            if rd.hook != cards::Hook::PoliticalReferendumPassed {
                continue;
            }
            let holds = rd.requires.iter().all(|&req| {
                cards::holds_for_host(req, st, m)
                    && cards::holds(req, st, s, Some(m), None, e.action(), None, None, false)
            });
            if !holds {
                continue;
            }
            for eff in rd.effects {
                if let Effect::PreyBurnsPool(n) = *eff {
                    if st.prey(s) == seat {
                        burn += n as i32;
                    }
                }
            }
        }
    }
    if let Some(a) = e.action() {
        if st.minions[a.acting.index()].owner == seat {
            burn += a
                .caller_pool_if_passed
                .iter()
                .map(|&(n, _)| n as i32)
                .sum::<i32>();
        }
    }
    burn
}

/// Net pool burned or transferred away from `seat` if `r` passes.
fn pool_burn_on(e: &Engine, r: &ReferendumCtx, seat: SeatId) -> i32 {
    let delta = base_pool_delta(e, r, seat);
    let rider_burn = passed_rider_pool_burn_on(e, r, seat);
    (rider_burn - delta).max(0)
}

/// Max pool `me` may burn in Business Pressure's round and the minimum pool it
/// must keep afterward: `(budget, min_pool_after)`.
fn pressure_budget(
    e: &Engine,
    r: &ReferendumCtx,
    me: SeatId,
    favor: bool,
    police: bool,
) -> (i32, i32) {
    let st = &e.state;
    let pool = st.seats[me.index()].pool;
    let effect = r.def.map(|d| d.effect);
    let pure_pool = matches!(
        effect,
        Some(
            RefEffect::BurnAllocated
                | RefEffect::BurnAllocatedChosenGains(_)
                | RefEffect::BurnAllocatedChosenDiscardsUpTo(_)
                | RefEffect::MoveAllocatedFromChosen
                | RefEffect::BurnPerMinion { .. }
                | RefEffect::BurnChosen { .. }
                | RefEffect::BurnChosenPlusIfTitled { .. }
                | RefEffect::BurnChosenPlusIfBig { .. }
                | RefEffect::ChosenBurnOthersGain(_)
                | RefEffect::GainPerReadyClan
                | RefEffect::AnarchSalon
                | RefEffect::CallerGainsPool(_)
                | RefEffect::PoolPerReadySect(_)
                | RefEffect::CallerPoolPerReadyClanVotersBlood(_)
                | RefEffect::StealPoolFromEach { .. }
                | RefEffect::GainThenBurnPerControlled { .. }
                | RefEffect::ChosenBurnsPool(_)
                | RefEffect::BurnEachPlusChosen { .. }
                | RefEffect::BurnPerPreyAshVampires
                | RefEffect::GainChosenCapacityBurn(_)
                | RefEffect::GainBurnPredatorsChosenCapacity(_)
                | RefEffect::GainPerVampireCapacityAtLeast { .. }
                | RefEffect::GainPerMinion(_)
                | RefEffect::GainPerClanVampire
        )
    );
    if !favor {
        let burn = pool_burn_on(e, r, me);
        if burn > 0 && burn >= pool {
            return (i32::MAX, 1);
        }
        let s = stake(e, me).unwrap_or(0);
        if pure_pool {
            if s < 0 {
                return ((-s - 1).max(0), 1);
            }
            if police && polices_table(e, me) {
                return (3, 5);
            }
            return (0, 5);
        }
        if police && s == 0 && polices_table(e, me) {
            return (3, 5);
        }
        let budget = if matches!(
            effect,
            Some(RefEffect::Banish | RefEffect::Expel | RefEffect::RemoveChosen)
        ) {
            3
        } else {
            2
        };
        return (budget, 5);
    }
    let prey = st.prey(me);
    let prey_burn = if r.caller == me && prey != me && !st.seats[prey.index()].ousted {
        pool_burn_on(e, r, prey)
    } else {
        0
    };
    if prey_burn > 0 && prey_burn >= st.seats[prey.index()].pool {
        return (5, 2);
    }
    if pure_pool {
        let gain = stake(e, me).unwrap_or(0) + prey_burn;
        return ((gain - 1).clamp(0, 4), 4);
    }
    (if r.caller == me { 3 } else { 2 }, 4)
}

/// Public uncast votes for `s`: `(free, edge)`.
fn uncast_votes(e: &Engine, r: &ReferendumCtx, s: SeatId) -> (u32, u32) {
    let (unlocked, locked, edge) = context::seat_votes(e, s);
    let card_vote = u32::from(
        s == r.caller
            && r.kind == RefKind::Political
            && !r.card_voted.contains(&s)
            && e.action().is_some_and(|a| a.card.is_some()),
    );
    (unlocked + locked + card_vote, edge)
}

/// Mask for `PoolForVotesRound` (Business Pressure): burning pool is not free
/// and ousting grants no votes (LSJ 20081105), so pass when forced, at 1 pool,
/// neutral, already ahead on public votes, or over budget / pool floor.
fn pressure_mask(
    e: &Engine,
    req: &DecisionRequest,
    r: &ReferendumCtx,
    p: &Pressure,
    police: bool,
) -> Vec<bool> {
    let pass_only = || req.options.iter().map(|o| *o == Choice::Pass).collect();
    let st = &e.state;
    let me = req.seat;
    let pool = st.seats[me.index()].pool;
    if r.auto_pass || r.forced_fail || pool <= 1 {
        return pass_only();
    }
    let Some(favor) = seat_favor(e, r, me, police) else {
        return pass_only();
    };
    let (mut ally_free, _) = uncast_votes(e, r, me);
    let mut opp_uncast = 0u32;
    for (i, seat) in st.seats.iter().enumerate() {
        let s = SeatId(i as u8);
        if s == me || seat.ousted {
            continue;
        }
        match seat_favor(e, r, s, police) {
            Some(f) if f == favor => ally_free += uncast_votes(e, r, s).0,
            Some(_) => {
                let (free, edge) = uncast_votes(e, r, s);
                opp_uncast += free + edge;
            }
            None => {}
        }
    }
    let (yes, no) = r.tally(st);
    let need = if favor {
        (no + opp_uncast + 1).saturating_sub(yes + ally_free)
    } else {
        (yes + opp_uncast).saturating_sub(no + ally_free)
    };
    if need == 0 {
        return pass_only();
    }
    let pools_needed = need.div_ceil(u32::from(p.rate(me)).max(1)) as i32;
    let already_burned = r
        .records
        .iter()
        .filter(|rec| rec.source == Source::Pool(me))
        .count() as i32;
    let (budget, min_pool_after) = pressure_budget(e, r, me, favor, police);
    if already_burned.saturating_add(pools_needed) > budget || pool - pools_needed < min_pool_after
    {
        return pass_only();
    }
    req.options
        .iter()
        .map(|o| match *o {
            Choice::CastCardVote { favor: f } => f == favor,
            _ => true,
        })
        .collect()
}

/// Polarity `me` already committed to via non-canceled Methuselah votes in `r`
/// (`None` if unvoted or already split).
fn committed_favor(r: &ReferendumCtx, me: SeatId) -> Option<bool> {
    let (mut saw_for, mut saw_against) = (false, false);
    for rec in &r.records {
        if !rec.canceled && rec.by_methuselah() && rec.seat == me {
            if rec.favor {
                saw_for = true;
            } else {
                saw_against = true;
            }
        }
    }
    match (saw_for, saw_against) {
        (true, false) => Some(true),
        (false, true) => Some(false),
        _ => None,
    }
}

/// Uncast public votes and Prisci ballots `s` can still cast against `r`.
fn uncast_against(e: &Engine, r: &ReferendumCtx, s: SeatId) -> (u32, u32) {
    let st = &e.state;
    let seat = &st.seats[s.index()];
    if seat.ousted {
        return (0, 0);
    }
    let doubles = st.minions_of(s).any(|m| {
        st.printed_mod(
            m,
            zvtes::cards::Stat::DoublesControllersVotes,
            zvtes::state::PrintedCtx::default(),
        ) > 0
    });
    let mut votes = 0u32;
    let mut ballots = 0u32;
    for m in st.minions_of(s) {
        if !st.minions[m.index()].ready() {
            continue;
        }
        let spent = r.records.iter().any(|rec| rec.source == Source::Vampire(m))
            || r.abstaining.contains(&m);
        if spent {
            continue;
        }
        let k = if doubles || r.doubled.contains(&m) {
            2
        } else {
            1
        };
        votes += u32::from(r.votes_cast(st, m, false)) * k;
        ballots += u32::from(r.ballots_cast(st, m, false));
    }
    let edge_spent = r.records.iter().any(|rec| rec.source == Source::Edge(s));
    if seat.has_edge && !edge_spent {
        votes += u32::from(r.edge_votes(st, s));
    }
    if let Some((gs, n, _)) = e.granted_votes(r) {
        if gs == s && !r.records.iter().any(|rec| rec.source == Source::Granted(s)) {
            votes += u32::from(n);
        }
    }
    let card_called = e.action().is_some_and(|a| {
        a.card.is_some_and(|p| {
            cards::lookup(p.card)
                .and_then(|d| d.modes.get(p.mode as usize))
                .and_then(|m| m.terms)
                != Some(cards::Terms::OthersAshReferendum)
        })
    });
    if s == r.caller && r.kind == RefKind::Political && !r.card_voted.contains(&s) && card_called {
        votes += 1;
    }
    (votes, ballots)
}

/// Whether `r` already passes even if every non-allied living seat casts all
/// public uncast votes and Prisci ballots against it.
fn already_passing(e: &Engine, r: &ReferendumCtx, me: SeatId, police: bool) -> bool {
    if r.auto_pass {
        return true;
    }
    if r.forced_fail {
        return false;
    }
    let st = &e.state;
    let ((yes, no), (bf, ba)) = r.tally_with_ballots(st);
    let mut opp_votes = 0u32;
    let mut opp_ballots = 0u32;
    for (i, seat) in st.seats.iter().enumerate() {
        let s = SeatId(i as u8);
        if s == me || seat.ousted {
            continue;
        }
        if seat_favor(e, r, s, police) == Some(true) {
            continue;
        }
        let (v, b) = uncast_against(e, r, s);
        opp_votes += v;
        opp_ballots += b;
    }
    let prisci = |f: u32, a: u32| match f.cmp(&a) {
        std::cmp::Ordering::Greater => 3i32,
        std::cmp::Ordering::Less => -3,
        std::cmp::Ordering::Equal => 0,
    };
    let prisci_swing = (prisci(bf, ba) - prisci(bf, ba + opp_ballots)).max(0) as u32;
    yes > no + opp_votes + prisci_swing
}

/// The options a network seat may take while votes are cast: `None` when
/// the rule has no opinion outside `PoolForVotesRound`.
fn vote_mask(e: &Engine, req: &DecisionRequest, police: bool) -> Option<Vec<bool>> {
    if !matches!(
        req.window,
        WindowLabel::ReferendumPolling | WindowLabel::BloodHuntPolling
    ) {
        return None;
    }
    let r = e.referendum()?;
    if let Some(p) = &r.pressure {
        return Some(pressure_mask(e, req, r, p, police));
    }
    let me = req.seat;
    let (favor, mut force_free) = match seat_favor(e, r, me, police) {
        Some(f) => (f, true),
        None => (committed_favor(r, me)?, false),
    };
    if force_free
        && (r.forced_fail
            || r.auto_pass
            || (favor && me != r.caller && already_passing(e, r, me, police)))
    {
        force_free = false;
    }
    let free = |o: &Choice| matches!(*o, Choice::CastVotes { favor: f, .. } | Choice::CastCardVote { favor: f } | Choice::CastGrantedVotes { favor: f } if f == favor);
    let has_free = force_free && req.options.iter().any(free);
    let mask: Vec<bool> = req
        .options
        .iter()
        .map(|o| match *o {
            Choice::CastVotes { favor: f, .. }
            | Choice::CastCardVote { favor: f }
            | Choice::CastGrantedVotes { favor: f }
            | Choice::CastEdge { favor: f }
            | Choice::BurnForVote { favor: f, .. } => f == favor,
            Choice::Play { card, mode, .. } => {
                let d = does(e.playable_card(me, card), mode);
                // A card adding votes only on the wrong side.
                !(if favor {
                    d.votes_against && !d.votes_for
                } else {
                    d.votes_for && !d.votes_against
                })
            }
            Choice::Pass => !has_free,
            _ => true,
        })
        .collect();
    if force_free {
        mask.iter().any(|&m| m).then_some(mask)
    } else {
        (mask.iter().any(|&m| m) && mask.iter().any(|&m| !m)).then_some(mask)
    }
}

/// The options a network seat may take in a referendum's terms or votes:
/// `None` when the rule has no opinion (any other decision).
pub fn mask(e: &Engine, req: &DecisionRequest) -> Option<Vec<bool>> {
    terms_mask(e, req).or_else(|| vote_mask(e, req, false))
}

/// Coalition-aware mask (`B4`): Pareto terms packages plus VP-leader policing.
pub fn coalition_mask(e: &Engine, req: &DecisionRequest) -> Option<Vec<bool>> {
    coalition_terms_mask(e, req).or_else(|| vote_mask(e, req, true))
}
