//! Chores: options a player may forget but never should (owner,
//! 2026-10-08: "some things are only 'options' in the sense a human is
//! allowed to forget them, but it's never good to do so"). When one is
//! offered, a network seat does not decline it: passing is masked, the
//! network still choosing among the rest (which chore first, which
//! vampire). Agent behaviour like the default politics (`zvtes_env::politics`),
//! not an engine mask (rules-qa 17.4 untouched): every option stays legal.
//!
//! - The Edge's pool in the unlock phase ("you may gain 1 pool"; declining
//!   it to keep a Parity Shift playable is the super-rare exception the
//!   owner accepted).
//! - A hunting ground's blood to a ready vampire with room for it (free:
//!   no lock, no cost).
//! - The optional effects the rulings call never worse to use, as the
//!   scripted bots take them: Fever Pitch put on its vampire (rules-qa
//!   53.5), Cursed Abattoir's counter (55.6). Forward Momentum's counter
//!   is no option (the engine adds it; only its order with the unlock is
//!   chosen).
//!
//! - Never moving a nightmare counter onto one's own minion when another option
//!   (an opponent minion or `Pass`) is offered (`crate::own_nightmare`; owner,
//!   2026-10-10: "never a good move", moved from nudges into chores during
//!   `d22` nudge retirement).
//!
//! Self-play (`examples/census.rs`, `p7-politics@1800`, 32 games): the
//! network took the Edge's pool 97% of the time, but declined the hunting
//! grounds 26–33%. Reads only public state.

use std::sync::OnceLock;

use zvtes::cards::{
    self, AbilitySource, Effect, Hook, ModeDef, Modifier, Requirement, StrikeKind, Target,
};
use zvtes::decision::{Choice, DecisionRequest, WindowLabel};
use zvtes::draws::Interrupt;
use zvtes::game::Engine;
use zvtes::ids::SeatId;
use zvtes::library::LIBRARY;
use zvtes::state::CardId;
use zvtes_env::{context, habits};

/// `o` is a chore for `req`'s seat.
pub fn is_chore(e: &Engine, req: &DecisionRequest, o: &Choice) -> bool {
    let st = &e.state;
    if req.window == WindowLabel::ResolutionChoice
        && matches!(
            e.interrupt(),
            Some(
                Interrupt::MayPutOn { .. }
                    | Interrupt::MayAddCounter { .. }
                    | Interrupt::MayStoreAim { .. }
            )
        )
    {
        return *o != Choice::Pass;
    }
    match *o {
        Choice::BurnEdge => true,
        Choice::UseAbility {
            source: source @ AbilitySource::Card(_),
            ability,
            target: Target::Minion(m),
            ..
        } => {
            let room = st
                .capacity_of(m)
                .is_some_and(|c| st.minions[m.index()].blood < c);
            room && source
                .mode(st, ability)
                .effects
                .iter()
                .any(|e| matches!(e, Effect::HuntingGroundBlood(_)))
        }
        _ => false,
    }
}

fn is_disc_tag(t: &str) -> bool {
    t.len() == 3 && t.bytes().all(|b| b.is_ascii_alphabetic())
}

fn is_inf_sup_tags(inf: &[&str], sup: &[&str]) -> bool {
    if inf.is_empty() || inf.len() != sup.len() {
        return false;
    }
    let mut upgraded = false;
    for (&a, &b) in inf.iter().zip(sup) {
        if a == b {
            continue;
        }
        if is_disc_tag(a)
            && is_disc_tag(b)
            && a.bytes().all(|c| c.is_ascii_lowercase())
            && b.bytes().all(|c| c.is_ascii_uppercase())
            && a.eq_ignore_ascii_case(b)
        {
            upgraded = true;
        } else {
            return false;
        }
    }
    upgraded
}

fn strike_strictly_stronger(a: StrikeKind, b: StrikeKind) -> bool {
    use StrikeKind as S;
    match (a, b) {
        (S::Hand { bonus: x }, S::Hand { bonus: y }) => y > x,
        (
            S::Melee {
                bonus: x,
                aggravated: ax,
            },
            S::Melee {
                bonus: y,
                aggravated: ay,
            },
        ) => y >= x && (!ax || ay) && (y > x || ay != ax),
        (
            S::Damage {
                n: x,
                ranged: rx,
                aggravated: ax,
            },
            S::Damage {
                n: y,
                ranged: ry,
                aggravated: ay,
            },
        ) => y >= x && rx == ry && (!ax || ay) && (y > x || ay != ax),
        (S::StealBlood { n: x, ranged: rx }, S::StealBlood { n: y, ranged: ry }) => {
            y > x && rx == ry
        }
        (S::CombatEnds { unlock: false }, S::CombatEnds { unlock: true })
        | (S::Torpor { skip_unlock: false }, S::Torpor { skip_unlock: true }) => true,
        _ => false,
    }
}

/// Strictly stronger same-variant non-bleed effect (excludes `BleedMod` so
/// inferior bleeds stay open to dodge Archon Investigation).
fn effect_strictly_stronger(inf: &Effect, sup: &Effect) -> bool {
    use Effect as E;
    match (inf, sup) {
        (E::AddStealth(a), E::AddStealth(b))
        | (E::AddIntercept(a), E::AddIntercept(b))
        | (E::ReduceBleed(a), E::ReduceBleed(b))
        | (E::Prevent(a), E::Prevent(b))
        | (E::PreventNonAggravated(a), E::PreventNonAggravated(b))
        | (E::PreventThisRound(a), E::PreventThisRound(b))
        | (E::PreventEachRound(a), E::PreventEachRound(b))
        | (E::PreventNonAggravatedEachRound(a), E::PreventNonAggravatedEachRound(b))
        | (E::PreventOnTarget(a), E::PreventOnTarget(b))
        | (E::AddVotes(a), E::AddVotes(b))
        | (E::StrengthThisRound(a), E::StrengthThisRound(b))
        | (E::StrengthThisCombat(a), E::StrengthThisCombat(b))
        | (E::StrengthThisAction(a), E::StrengthThisAction(b))
        | (E::GainPool(a), E::GainPool(b))
        | (E::MayGainPool(a), E::MayGainPool(b)) => b > a,
        (E::ReduceBleed(_), E::ReduceBleedToZero) => true,
        (E::PreventNonAggravated(a), E::Prevent(b))
        | (E::PreventNonAggravatedOnTarget(a), E::PreventOnTarget(b)) => b >= a,
        (E::AddVotesXLinear { mul: ma, plus: pa }, E::AddVotesXLinear { mul: mb, plus: pb }) => {
            mb >= ma && pb >= pa && (mb > ma || pb > pa)
        }
        (
            E::AdditionalStrikes {
                n: a, limited: la, ..
            },
            E::AdditionalStrikes {
                n: b, limited: lb, ..
            },
        ) => b > a && la == lb,
        (E::Strike(k1), E::Strike(k2))
        | (E::CommittedStrike(k1), E::CommittedStrike(k2))
        | (E::RoundStrike(k1), E::RoundStrike(k2)) => strike_strictly_stronger(*k1, *k2),
        _ => false,
    }
}

/// Strictly free, optional or purely beneficial rider (excludes paid unlocks,
/// bleed bumps, and mandatory presses/maneuvers).
fn effect_is_free_bonus(e: &Effect) -> bool {
    use Effect as E;
    matches!(
        e,
        E::AddStealth(_)
            | E::AddIntercept(_)
            | E::AddVotes(_)
            | E::GainPool(_)
            | E::MayGainPool(_)
            | E::Wake
            | E::UnlockActor
            | E::OptionalPress
            | E::PressThisRound
            | E::ContinuePressThisRound
            | E::EndPressThisRound
            | E::OptionalManeuver
            | E::OptionalCloseManeuver
            | E::StrengthThisRound(_)
            | E::StrengthThisCombat(_)
            | E::StrengthThisAction(_)
            | E::Prevent(_)
            | E::PreventNonAggravated(_)
            | E::PreventThisRound(_)
            | E::PreventEachRound(_)
            | E::PreventNonAggravatedEachRound(_)
            | E::AdditionalStrikes { .. }
            | E::OpposingNoAdditionalStrikes
            | E::OpposingNoManeuverThisRound
            | E::OpposingStrengthMinus(_)
            | E::ReduceBleed(_)
    )
}

fn mode_strictly_dominates(inf: &ModeDef, sup: &ModeDef) -> bool {
    if inf.terms != sup.terms
        || inf.limit != sup.limit
        || (inf.waives_needed && !sup.waives_needed)
        || inf.effects.is_empty()
        || sup.effects.len() < inf.effects.len()
    {
        return false;
    }
    let mut upgraded = false;
    let mut used = vec![false; sup.effects.len()];
    for e_inf in inf.effects {
        if let Some(j) = sup
            .effects
            .iter()
            .enumerate()
            .position(|(j, e_sup)| !used[j] && e_sup == e_inf)
        {
            used[j] = true;
            continue;
        }
        let Some(j) = sup
            .effects
            .iter()
            .enumerate()
            .position(|(j, e_sup)| !used[j] && effect_strictly_stronger(e_inf, e_sup))
        else {
            return false;
        };
        used[j] = true;
        upgraded = true;
    }
    let mut extra_bonus = false;
    for (j, e_sup) in sup.effects.iter().enumerate() {
        if used[j] {
            continue;
        }
        if !effect_is_free_bonus(e_sup) {
            return false;
        }
        extra_bonus = true;
    }
    upgraded || extra_bonus
}

/// Per-card `(inf_mode, sup_mode)` pairs where `sup_mode` strictly dominates
/// `inf_mode` at the same cost, derived purely from `LIBRARY` + `CardDef` AST.
fn dominated_mode_table() -> &'static [Vec<(u8, u8)>] {
    static TABLE: OnceLock<Vec<Vec<(u8, u8)>>> = OnceLock::new();
    TABLE.get_or_init(|| {
        let mut out = vec![Vec::new(); LIBRARY.len()];
        for (cid, card) in LIBRARY.iter().enumerate() {
            let Some(def) = cards::lookup(cid as u16) else {
                continue;
            };
            let has_mode_dep = def.riders.iter().any(|r| {
                r.requires
                    .iter()
                    .any(|q| matches!(q, Requirement::CardMode(_)))
            }) || def.abilities.iter().any(|a| {
                a.requires
                    .iter()
                    .any(|q| matches!(q, Requirement::CardMode(_)))
            });
            if has_mode_dep {
                continue;
            }
            for mi in 0..def.modes.len() {
                for ms in 0..def.modes.len() {
                    if mi == ms {
                        continue;
                    }
                    let lmi = cards::library_mode(cid as u16, mi);
                    let lms = cards::library_mode(cid as u16, ms);
                    let (Some(ti), Some(ts)) = (card.modes.get(lmi), card.modes.get(lms)) else {
                        continue;
                    };
                    if is_inf_sup_tags(ti.tags, ts.tags)
                        && mode_strictly_dominates(&def.modes[mi], &def.modes[ms])
                    {
                        out[cid].push((mi as u8, ms as u8));
                    }
                }
            }
        }
        out
    })
}

/// True when `o` is a same-cost inferior `Choice::Play` co-offered beside a
/// strictly dominating superior mode for the same `(card, actor, target)`.
pub fn is_dominated_play(e: &Engine, req: &DecisionRequest, o: &Choice) -> bool {
    let Choice::Play {
        card,
        mode,
        actor,
        target,
    } = *o
    else {
        return false;
    };
    let cid = e.playable_card(req.seat, card) as usize;
    let pairs = &dominated_mode_table()[cid];
    if pairs.is_empty() {
        return false;
    }
    pairs.iter().any(|&(inf, sup)| {
        inf == mode
            && req.options.iter().any(|other| {
                *other
                    == Choice::Play {
                        card,
                        mode: sup,
                        actor,
                        target,
                    }
            })
    })
}

/// Pure `BloodToTarget` ability targeting an already full-blood controlled
/// vampire (adds 0 blood).
pub fn is_full_blood_ability(e: &Engine, seat: SeatId, o: &Choice) -> bool {
    let Choice::UseAbility {
        source,
        ability,
        target: Target::Minion(m),
        ..
    } = *o
    else {
        return false;
    };
    let st = &e.state;
    let mn = &st.minions[m.index()];
    if mn.owner != seat || !st.capacity_of(m).is_some_and(|cap| mn.blood >= cap) {
        return false;
    }
    let effects = source.mode(st, ability).effects;
    effects
        .iter()
        .any(|ef| matches!(ef, Effect::BloodToTarget(_) | Effect::BloodToTargetFull))
        && effects.iter().all(|ef| {
            matches!(
                ef,
                Effect::BloodToTarget(_)
                    | Effect::BloodToTargetFull
                    | Effect::LockSelf
                    | Effect::LockActor
                    | Effect::LockHost
                    | Effect::BurnSelf
            )
        })
}

fn effect_may_gain_pool(ef: &Effect) -> bool {
    matches!(
        ef,
        Effect::GainPool(_)
            | Effect::MayGainPool(_)
            | Effect::PreyPoolToController(_)
            | Effect::GainPoolIfReadyClan { .. }
            | Effect::HostBloodToPool(_)
            | Effect::TargetBloodToPool(_)
            | Effect::OwnReadyVampiresBloodToPool
            | Effect::TargetCardCounterToPool
            | Effect::CounterToPool
            | Effect::CountersToPool
            | Effect::GainPoolByOwnPool { .. }
            | Effect::OldestReadyOfClanControllersGainPool { .. }
            | Effect::AtCountersBurnAndGain { .. }
    )
}

fn has_pool_gain_unlock_option(e: &Engine, req: &DecisionRequest) -> bool {
    let st = &e.state;
    req.options.iter().any(|o| match *o {
        Choice::ResolveRider { card } => {
            let cid = CardId(card);
            cards::lookup(st.cards[cid.index()].card).is_some_and(|d| {
                d.riders.iter().any(|r| {
                    r.hook == Hook::UnlockPhase && r.effects.iter().any(effect_may_gain_pool)
                })
            })
        }
        Choice::ResolvePrinted { minion } => cards::vampire_of(&st.minions[minion.index()])
            .is_some_and(|v| {
                v.riders.iter().any(|r| {
                    r.hook == Hook::UnlockPhase && r.effects.iter().any(effect_may_gain_pool)
                })
            }),
        Choice::UseAbility {
            source, ability, ..
        } => source
            .mode(st, ability)
            .effects
            .iter()
            .any(effect_may_gain_pool),
        Choice::Play { card, mode, .. } => {
            let cid = e.playable_card(req.seat, card);
            cards::lookup(cid)
                .and_then(|d| d.modes.get(mode as usize))
                .is_some_and(|md| md.effects.iter().any(effect_may_gain_pool))
        }
        _ => false,
    })
}

fn pending_mandatory_unlock_pool(e: &Engine, req: &DecisionRequest) -> i32 {
    if req.window != WindowLabel::UnlockAbilities || e.state.active != req.seat {
        return 0;
    }
    let st = &e.state;
    let mut drain = context::end_of_unlock_mandatory_pool(st, req.seat);
    for o in &req.options {
        match *o {
            Choice::ResolveRider { card } => {
                drain += context::card_mandatory_unlock_pool(
                    st,
                    req.seat,
                    CardId(card),
                    Hook::UnlockPhase,
                );
            }
            Choice::ResolvePrinted { minion } => {
                drain +=
                    context::printed_mandatory_unlock_pool(st, req.seat, minion, Hook::UnlockPhase);
            }
            _ => {}
        }
    }
    drain as i32
}

/// Voluntary immediate or same-phase mandatory lethal pool burn
/// (`UnlockInfernal` or optional `BurnPool` / `PayToCancel` / `PayContest` /
/// `TakeFrom`).
pub fn is_voluntary_lethal_pool(e: &Engine, req: &DecisionRequest, o: &Choice) -> bool {
    let pool = e.state.seats[req.seat.index()].pool;
    match *o {
        Choice::UnlockInfernal { .. } => {
            if pool <= 1 {
                return true;
            }
            if has_pool_gain_unlock_option(e, req) {
                return false;
            }
            let edge = i32::from(req.options.contains(&Choice::BurnEdge));
            let rem = pending_mandatory_unlock_pool(e, req);
            rem > 0 && pool + edge - 1 <= rem
        }
        Choice::BurnPool => {
            let cost = i32::from(context::burn_pool_info(e).0);
            cost > 0 && cost >= pool
        }
        Choice::PayToCancel => {
            let cost = i32::from(context::pay_to_cancel_info(e).0);
            cost > 0 && cost >= pool
        }
        Choice::PayContest(item) => {
            let cost = context::contest_min_pool(e, item);
            cost > 0 && cost >= pool
        }
        Choice::TakeFrom { card, .. } => {
            let cost = e.take_from_pool_cost(req.seat, card);
            cost > 0 && cost >= pool
        }
        _ => false,
    }
}

/// Same-turn same-slot `+1/-1` influence oscillation without a
/// `CounterPerOwnTransfer` trigger on that slot.
pub fn is_influence_oscillation(e: &Engine, req: &DecisionRequest, o: &Choice) -> bool {
    if req.window != WindowLabel::InfluenceTransfers {
        return false;
    }
    let (slot, reverse) = match *o {
        Choice::Transfer { slot } => (slot, Choice::Withdraw { slot }),
        Choice::Withdraw { slot } => (slot, Choice::Transfer { slot }),
        _ => return false,
    };
    let st = &e.state;
    let has_trigger = st.in_play_layers().any(|l| {
        l.modifier == Modifier::CounterPerOwnTransfer
            && st.card_controller(l.source) == req.seat
            && st.chosen_slot(l.source) == Some(slot as usize)
    });
    if has_trigger {
        return false;
    }
    e.history
        .iter()
        .any(|ev| ev.turn == st.turn && ev.seat == req.seat && ev.choice == reverse)
}

/// The options left once chores are not declined and strictly-dominated plays
/// are withheld whenever another option is offered (`None`: no opinion).
pub fn mask(e: &Engine, req: &DecisionRequest) -> Option<Vec<bool>> {
    let has_chore = req.options.iter().any(|o| is_chore(e, req, o));
    let drop_opt = |o: &Choice| {
        (has_chore && *o == Choice::Pass)
            || crate::own_nightmare(e, req.seat, o) == Some(true)
            || is_dominated_play(e, req, o)
            || habits::is_futile_torpor_rescue(e, req.seat, o)
            || is_full_blood_ability(e, req.seat, o)
            || is_voluntary_lethal_pool(e, req, o)
            || is_influence_oscillation(e, req, o)
    };
    if !req.options.iter().any(drop_opt) {
        return None;
    }
    let mask: Vec<bool> = req.options.iter().map(|o| !drop_opt(o)).collect();
    (mask.iter().any(|&b| b) && mask.iter().any(|&b| !b)).then_some(mask)
}

#[cfg(test)]
mod tests {
    use super::*;
    use zvtes::agent::{Agent, RandomLegal};
    use zvtes::decks::Deck;
    use zvtes::game::Step;

    /// On random games: `mask` withholds only `Pass` for chores and all
    /// strictly-dominated guardrails, meets both chores, and reads only the
    /// legal view.
    #[test]
    fn chores_withhold_only_passing() {
        let (mut edge, mut ground) = (0, 0);
        for seed in 0..60u64 {
            let decks: Vec<Deck> = (0..4)
                .map(|s| Deck::precon(((seed * 3 + s * 5) % 14) as usize))
                .collect();
            let mut e = Engine::with_decks(seed, &decks);
            e.time_limit = 60;
            let mut agents: Vec<RandomLegal> =
                (0..4).map(|s| RandomLegal::new(seed * 10 + s)).collect();
            while let Step::Decision(req) = e.run() {
                if let Some(m) = mask(&e, &req) {
                    let has_chore = req.options.iter().any(|o| is_chore(&e, &req, o));
                    for (o, &kept) in req.options.iter().zip(&m) {
                        let drop_own = crate::own_nightmare(&e, req.seat, o) == Some(true);
                        let drop_dom = is_dominated_play(&e, &req, o);
                        let drop_pf = habits::is_futile_torpor_rescue(&e, req.seat, o);
                        let drop_fb = is_full_blood_ability(&e, req.seat, o);
                        let drop_lp = is_voluntary_lethal_pool(&e, &req, o);
                        let drop_osc = is_influence_oscillation(&e, &req, o);
                        let want = !(has_chore && *o == Choice::Pass)
                            && !drop_own
                            && !drop_dom
                            && !drop_pf
                            && !drop_fb
                            && !drop_lp
                            && !drop_osc;
                        assert_eq!(kept, want);
                    }
                    edge += req.options.contains(&Choice::BurnEdge) as u32;
                    ground += req
                        .options
                        .iter()
                        .any(|o| is_chore(&e, &req, o) && *o != Choice::BurnEdge)
                        as u32;
                    let mut view = e.clone();
                    view.state = e.state.legal_view(req.seat);
                    assert_eq!(mask(&view, &req), Some(m));
                }
                let i = agents[req.seat.index()].decide(&e, &req);
                e.choose(i);
            }
        }
        assert!(
            edge > 0 && ground > 0,
            "edge {edge}, hunting grounds {ground}"
        );
    }

    #[test]
    fn chores_withhold_own_nightmare_when_opponent_offered() {
        use zvtes::copies::CopyId;
        use zvtes::ids::SeatId;
        use zvtes::state::{find_card, find_library, CardId, CardInPlay};

        let mut e = Engine::bare(2);
        let m0 = e.add_minion(SeatId(0), find_card("Arika"), 5, false);
        let m1 = e.add_minion(SeatId(1), find_card("Anneke"), 5, false);
        let mut card = CardInPlay::entering(
            find_library("Week of Nightmares"),
            CopyId::NONE,
            SeatId(0),
            None,
            0,
        );
        card.counters = 1;
        let won = CardId(e.state.cards.len() as u32);
        e.state.cards.push(card);
        let opts = vec![
            Choice::UseAbility {
                source: AbilitySource::Card(won),
                ability: 1,
                actor: None,
                target: Target::Minion(m0),
            },
            Choice::UseAbility {
                source: AbilitySource::Card(won),
                ability: 1,
                actor: None,
                target: Target::Minion(m1),
            },
            Choice::Pass,
        ];
        let req = DecisionRequest {
            seat: SeatId(0),
            window: WindowLabel::MinionPhase,
            options: opts,
        };
        assert_eq!(mask(&e, &req), Some(vec![false, true, true]));
        let own_or_pass = DecisionRequest {
            seat: SeatId(0),
            window: WindowLabel::MinionPhase,
            options: vec![req.options[0], Choice::Pass],
        };
        assert_eq!(mask(&e, &own_or_pass), Some(vec![false, true]));
        let own_only = DecisionRequest {
            seat: SeatId(0),
            window: WindowLabel::MinionPhase,
            options: vec![req.options[0]],
        };
        assert_eq!(mask(&e, &own_only), None);
    }

    #[test]
    fn chores_withhold_strictly_dominated_inferior_plays_and_keep_exclusions() {
        use zvtes::ids::SeatId;
        use zvtes::state::{find_card, find_library};

        let mut e = Engine::bare(2);
        let m = e.add_minion(SeatId(0), find_card("Arika"), 6, false);

        // Strictly-dominated non-bleed same-cost upgrades withheld together.
        for name in [
            "Lost in Crowds",
            "Bewitching Oration",
            "Hidden Strength",
            "Hunger of Marduk",
            "Enhanced Senses",
            "Aid from Bats",
        ] {
            e.state.seats[0].hand = vec![find_library(name)].into();
            let req = DecisionRequest {
                seat: SeatId(0),
                window: WindowLabel::ActionBlock,
                options: vec![
                    Choice::Play {
                        card: 0,
                        mode: 0,
                        actor: Some(m),
                        target: Target::None,
                    },
                    Choice::Play {
                        card: 0,
                        mode: 1,
                        actor: Some(m),
                        target: Target::None,
                    },
                    Choice::Pass,
                ],
            };
            assert_eq!(mask(&e, &req), Some(vec![false, true, true]), "{name}");
            // Inferior offered alone (no superior co-offered) stays open.
            let inf_only = DecisionRequest {
                options: vec![req.options[0], Choice::Pass],
                ..req.clone()
            };
            assert_eq!(mask(&e, &inf_only), None, "{name} inf-only");
            // legal_view parity.
            let mut view = e.clone();
            view.state = e.state.legal_view(SeatId(0));
            assert_eq!(
                mask(&view, &req),
                Some(vec![false, true, true]),
                "{name} view"
            );
        }

        // Exclusions: BleedMod (Archon), paid-cost riders, distinct modes.
        for (name, m0, m1) in [
            ("Conditioning", 0u8, 1u8),
            ("Gifts From Hereafter", 0, 1),
            ("Revelation of the Serpent", 0, 2),
            ("Govern the Unaligned", 0, 1),
        ] {
            e.state.seats[0].hand = vec![find_library(name)].into();
            let req = DecisionRequest {
                seat: SeatId(0),
                window: WindowLabel::ActionBlock,
                options: vec![
                    Choice::Play {
                        card: 0,
                        mode: m0,
                        actor: Some(m),
                        target: Target::None,
                    },
                    Choice::Play {
                        card: 0,
                        mode: m1,
                        actor: Some(m),
                        target: Target::None,
                    },
                    Choice::Pass,
                ],
            };
            assert_eq!(mask(&e, &req), None, "excluded {name}");
        }
    }

    #[test]
    fn chores_withhold_futile_zero_blood_hunts_to_torpor_rescue_with_exclusions() {
        use zvtes::cards::{Layer, Modifier, Scope};
        use zvtes::copies::CopyId;
        use zvtes::decision::ActionKind;
        use zvtes::ids::SeatId;
        use zvtes::state::{find_card, find_library, CardId, CardInPlay};

        let mut e = Engine::bare(2);
        let rescuer = e.add_minion(SeatId(0), find_card("Arika"), 6, false);
        let victim = e.add_minion(SeatId(0), find_card("Anson"), 0, true);
        let pf = CardId(e.state.cards.len() as u32);
        e.state.cards.push(CardInPlay::entering(
            find_library("Pulled Fangs"),
            CopyId::NONE,
            SeatId(1),
            Some(victim),
            0,
        ));
        e.state.layers.push(Layer {
            scope: Scope::InPlay,
            modifier: Modifier::HostHuntsToTorpor { lock: false },
            source: pf,
        });
        let rescue_opt = Choice::TakeAction {
            minion: rescuer,
            action: ActionKind::Rescue,
            target: Some(victim),
        };
        let req = DecisionRequest {
            seat: SeatId(0),
            window: WindowLabel::MinionPhase,
            options: vec![rescue_opt, Choice::Pass],
        };
        assert_eq!(mask(&e, &req), Some(vec![false, true]));
        let mut view = e.clone();
        view.state = e.state.legal_view(SeatId(0));
        assert_eq!(mask(&view, &req), Some(vec![false, true]));

        // Sole option never masked out.
        let sole = DecisionRequest {
            options: vec![rescue_opt],
            ..req.clone()
        };
        assert_eq!(mask(&e, &sole), None);

        // Locked victim stays open (leave_torpor preserves lock).
        e.state.minions[victim.index()].locked = true;
        assert_eq!(mask(&e, &req), None);
        e.state.minions[victim.index()].locked = false;

        // >= 1 blood stays open.
        e.state.minions[victim.index()].blood = 1;
        assert_eq!(mask(&e, &req), None);
        e.state.minions[victim.index()].blood = 0;

        // Out-of-turn stays open.
        e.state.active = SeatId(1);
        assert_eq!(mask(&e, &req), None);
        e.state.active = SeatId(0);

        // Saulot's Healing Touch gain-1 rescue stays open.
        let sht = CardId(e.state.cards.len() as u32);
        e.state.cards.push(CardInPlay::entering(
            find_library("Saulot's Healing Touch"),
            CopyId::NONE,
            SeatId(0),
            Some(rescuer),
            0,
        ));
        e.state.layers.push(Layer {
            scope: Scope::InPlay,
            modifier: Modifier::RescueDiscount {
                not_clan: Some("Tremere"),
                n: 2,
                gain: 1,
            },
            source: sht,
        });
        assert_eq!(mask(&e, &req), None);
    }

    #[test]
    fn chores_withhold_full_blood_pure_blood_to_target_ability() {
        use zvtes::copies::CopyId;
        use zvtes::ids::SeatId;
        use zvtes::state::{find_card, find_library, CardId, CardInPlay};

        let mut e = Engine::bare(2);
        let full = e.add_minion(SeatId(0), find_card("Anson"), 8, false);
        let hungry = e.add_minion(SeatId(0), find_card("Arika"), 5, false);
        let coven = CardId(e.state.cards.len() as u32);
        e.state.cards.push(CardInPlay::entering(
            find_library("Coven, The"),
            CopyId::NONE,
            SeatId(0),
            None,
            0,
        ));
        let on_full = Choice::UseAbility {
            source: AbilitySource::Card(coven),
            ability: 0,
            actor: None,
            target: Target::Minion(full),
        };
        let on_hungry = Choice::UseAbility {
            source: AbilitySource::Card(coven),
            ability: 0,
            actor: None,
            target: Target::Minion(hungry),
        };
        let req = DecisionRequest {
            seat: SeatId(0),
            window: WindowLabel::UnlockAbilities,
            options: vec![on_full, on_hungry, Choice::Pass],
        };
        assert_eq!(mask(&e, &req), Some(vec![false, true, true]));
        let mut view = e.clone();
        view.state = e.state.legal_view(SeatId(0));
        assert_eq!(mask(&view, &req), Some(vec![false, true, true]));

        let all_full = DecisionRequest {
            options: vec![on_full, Choice::Pass],
            ..req.clone()
        };
        assert_eq!(mask(&e, &all_full), Some(vec![false, true]));
        // Hungry target alone stays open.
        let hungry_only = DecisionRequest {
            options: vec![on_hungry, Choice::Pass],
            ..req
        };
        assert_eq!(mask(&e, &hungry_only), None);
    }

    #[test]
    fn chores_withhold_voluntary_lethal_unlock_infernal_and_pool_burns() {
        use zvtes::cards::{Layer, Modifier, Scope};
        use zvtes::copies::CopyId;
        use zvtes::game::Contest;
        use zvtes::ids::SeatId;
        use zvtes::state::{find_card, find_library, CardId, CardInPlay};

        let mut e = Engine::bare(2);
        let inf = e.add_minion(SeatId(0), find_card("Cybele"), 10, false);
        e.state.minions[inf.index()].locked = true;
        e.state.seats[0].pool = 1;
        let unlock = Choice::UnlockInfernal { minion: inf };
        let req_imm = DecisionRequest {
            seat: SeatId(0),
            window: WindowLabel::UnlockAbilities,
            options: vec![unlock, Choice::Pass],
        };
        assert_eq!(mask(&e, &req_imm), Some(vec![false, true]));

        // Pool=2 with a pending 1-pool mandatory unlock rider: same-phase
        // lethal.
        e.state.seats[0].pool = 2;
        let revolt = CardId(e.state.cards.len() as u32);
        e.state.cards.push(CardInPlay::entering(
            find_library("Anarch Revolt"),
            CopyId::NONE,
            SeatId(1),
            None,
            0,
        ));
        let req_same = DecisionRequest {
            seat: SeatId(0),
            window: WindowLabel::UnlockAbilities,
            options: vec![
                Choice::ResolveRider { card: revolt.0 },
                unlock,
                Choice::Pass,
            ],
        };
        assert_eq!(mask(&e, &req_same), Some(vec![true, false, true]));
        // With BurnEdge available, Edge +1 pool covers both -> stays open.
        let req_edge = DecisionRequest {
            options: vec![
                Choice::ResolveRider { card: revolt.0 },
                Choice::BurnEdge,
                unlock,
                Choice::Pass,
            ],
            ..req_same.clone()
        };
        assert_eq!(mask(&e, &req_edge), Some(vec![true, true, true, false]));
        // With a pool-gaining unlock ability offered, unlock stays open.
        let vessel = CardId(e.state.cards.len() as u32);
        e.state.cards.push(CardInPlay::entering(
            find_library("Vessel"),
            CopyId::NONE,
            SeatId(0),
            Some(inf),
            0,
        ));
        let req_vessel = DecisionRequest {
            options: vec![
                Choice::ResolveRider { card: revolt.0 },
                Choice::UseAbility {
                    source: AbilitySource::Card(vessel),
                    ability: 0,
                    actor: None,
                    target: Target::None,
                },
                unlock,
                Choice::Pass,
            ],
            ..req_same.clone()
        };
        assert_eq!(mask(&e, &req_vessel), None);
        // Optional BurnPoolPerGehennaOrSelf rider does NOT count as mandatory.
        let mut e_wt = Engine::bare(2);
        let inf_wt = e_wt.add_minion(SeatId(0), find_card("Cybele"), 10, false);
        e_wt.state.minions[inf_wt.index()].locked = true;
        let wt = CardId(e_wt.state.cards.len() as u32);
        e_wt.state.cards.push(CardInPlay::entering(
            find_library("Watchtower: Four Ride Forth"),
            CopyId::NONE,
            SeatId(0),
            None,
            0,
        ));
        e_wt.state.seats[0].pool = 2;
        let req_wt = DecisionRequest {
            seat: SeatId(0),
            window: WindowLabel::UnlockAbilities,
            options: vec![
                Choice::ResolveRider { card: wt.0 },
                Choice::UnlockInfernal { minion: inf_wt },
                Choice::Pass,
            ],
        };
        assert_eq!(mask(&e_wt, &req_wt), None);
        // At pool=3, 3 - 1 > 1 -> stays open.
        e.state.seats[0].pool = 3;
        assert_eq!(mask(&e, &req_same), None);

        // Discard-phase TorporPoolBurn does NOT block UnlockInfernal at pool=2.
        let mut e_db = Engine::bare(2);
        let inf2 = e_db.add_minion(SeatId(0), find_card("Cybele"), 10, false);
        e_db.state.minions[inf2.index()].locked = true;
        e_db.add_minion(SeatId(0), find_card("Anson"), 0, true);
        let db = CardId(e_db.state.cards.len() as u32);
        e_db.state.cards.push(CardInPlay::entering(
            find_library("Dragonbound"),
            CopyId::NONE,
            SeatId(1),
            None,
            0,
        ));
        e_db.state.layers.push(Layer {
            scope: Scope::InPlay,
            modifier: Modifier::TorporPoolBurn,
            source: db,
        });
        e_db.state.seats[0].pool = 2;
        let req_db = DecisionRequest {
            seat: SeatId(0),
            window: WindowLabel::UnlockAbilities,
            options: vec![Choice::UnlockInfernal { minion: inf2 }, Choice::Pass],
        };
        assert_eq!(mask(&e_db, &req_db), None);

        // Optional immediate lethal PayContest beside YieldContest.
        let mut e_c = Engine::bare(2);
        let loc = CardId(e_c.state.cards.len() as u32);
        e_c.state.cards.push(CardInPlay::entering(
            find_library("Dreams of the Sphinx"),
            CopyId::NONE,
            SeatId(0),
            None,
            0,
        ));
        let item = Contest::Library(loc);
        e_c.state.seats[0].pool = 1;
        let req_c = DecisionRequest {
            seat: SeatId(0),
            window: WindowLabel::UnlockAbilities,
            options: vec![Choice::PayContest(item), Choice::YieldContest(item)],
        };
        assert_eq!(mask(&e_c, &req_c), Some(vec![false, true]));
        e_c.state.seats[0].pool = 2;
        assert_eq!(mask(&e_c, &req_c), None);

        // Optional immediate lethal BurnPool under RiderTerms (ally vs pool).
        let mut e_ss = Engine::bare(2);
        e_ss.add_minion(SeatId(0), find_card("Anson"), 6, false);
        e_ss.add_minion(SeatId(1), find_card("Arika"), 6, false);
        let ally = e_ss.add_ally_version(SeatId(0), find_library("Spectral Servitor"), 1);
        let ally_card = CardId(
            e_ss.state
                .cards
                .iter()
                .position(|c| c.body == Some(ally))
                .expect("ally card") as u32,
        );
        e_ss.state.seats[0].pool = 1;
        // Advance into next turn's unlock phase where the rider triggers.
        let mut found_terms = false;
        for _ in 0..80 {
            let zvtes::game::Step::Decision(req) = e_ss.run() else {
                break;
            };
            if req.window == WindowLabel::RiderTerms
                && req.options.contains(&Choice::BurnPool)
                && req
                    .options
                    .contains(&Choice::BurnInPlay { card: ally_card.0 })
            {
                assert_eq!(mask(&e_ss, &req), Some(vec![false, true]));
                e_ss.state.seats[0].pool = 2;
                assert_eq!(mask(&e_ss, &req), None);
                found_terms = true;
                break;
            }
            let idx = req
                .options
                .iter()
                .position(|c| *c == Choice::ResolveRider { card: ally_card.0 })
                .or_else(|| req.options.iter().position(|c| *c == Choice::Pass))
                .unwrap_or(0);
            e_ss.choose(idx);
        }
        assert!(found_terms, "reached BurnSelfUnlessPool RiderTerms");

        // Optional immediate lethal PayToCancel (pool == 2 vs 2-pool cancel).
        let mut e_pc = Engine::bare(2);
        e_pc.state.seats[0].pool = 10;
        e_pc.state.seats[1].pool = 2;
        e_pc.state.seats[0].hand = vec![find_library("Personal Involvement")].into();
        let mut saw_cancel = false;
        for _ in 0..40 {
            let zvtes::game::Step::Decision(req) = e_pc.run() else {
                break;
            };
            if req.seat == SeatId(1) && req.options.contains(&Choice::PayToCancel) {
                assert_eq!(mask(&e_pc, &req), Some(vec![true, false]));
                e_pc.state.seats[1].pool = 3;
                assert_eq!(mask(&e_pc, &req), None);
                saw_cancel = true;
                break;
            }
            let idx = req
                .options
                .iter()
                .position(|c| matches!(c, Choice::Play { card: 0, .. }))
                .or_else(|| req.options.iter().position(|c| *c == Choice::Pass))
                .unwrap_or(0);
            e_pc.choose(idx);
        }
        assert!(saw_cancel, "reached PayToCancel as-played window");

        // Optional lethal TakeFrom under AllySearch vs post-discount survival.
        let mut e_tf = Engine::bare(2);
        let arika = e_tf.add_minion(SeatId(0), find_card("Arika"), 6, false);
        e_tf.add_minion(SeatId(1), find_card("Anson"), 6, false);
        let ally_lib = find_library("Political Ally");
        e_tf.state.seats[0].library.push(ally_lib);
        for _ in 0..7 {
            e_tf.state.seats[0].library.push(find_library("Bonding"));
        }
        e_tf.state.seats[0].pool = 2;
        e_tf.state.seats[0].hand = vec![find_library("Summoning, The")].into();
        let mut saw_tf = false;
        for _ in 0..40 {
            let zvtes::game::Step::Decision(req) = e_tf.run() else {
                break;
            };
            if req.window == WindowLabel::LibrarySearch
                && req
                    .options
                    .iter()
                    .any(|c| matches!(c, Choice::TakeFrom { card, .. } if *card == ally_lib))
            {
                let ti = req
                    .options
                    .iter()
                    .position(|c| matches!(c, Choice::TakeFrom { card, .. } if *card == ally_lib))
                    .unwrap();
                let m_no_disc = mask(&e_tf, &req).expect("lethal TakeFrom masked");
                assert!(!m_no_disc[ti]);
                // Adding a CostSource(LockPool(1)) makes it 0 pool -> unmasked.
                let pb = CardId(e_tf.state.cards.len() as u32);
                e_tf.state.cards.push(CardInPlay::entering(
                    find_library("Powerbase: Tshwane"),
                    CopyId::NONE,
                    SeatId(0),
                    None,
                    0,
                ));
                e_tf.state.layers.push(Layer {
                    scope: Scope::InPlay,
                    modifier: Modifier::CostSource(zvtes::cards::CostSource::LockPool(1)),
                    source: pb,
                });
                assert_eq!(mask(&e_tf, &req), None);
                saw_tf = true;
                break;
            }
            let idx = req
                .options
                .iter()
                .position(|c| {
                    matches!(c, Choice::Play { card: 0, mode: 1, actor: Some(a), .. } if *a == arika)
                })
                .or_else(|| req.options.iter().position(|c| *c == Choice::Pass))
                .unwrap_or(0);
            e_tf.choose(idx);
        }
        assert!(saw_tf, "reached AllySearch TakeFrom window");
    }

    #[test]
    fn chores_withhold_same_slot_influence_oscillation_unless_triggered() {
        use zvtes::cards::{Layer, Modifier, Scope};
        use zvtes::copies::{CopyId, Untracked};
        use zvtes::game::Event;
        use zvtes::ids::SeatId;
        use zvtes::state::{find_card, find_library, CardId, CardInPlay, UncontrolledSlot};

        let mut e = Engine::bare(2);
        e.state.turn = 3;
        let anson = find_card("Anson");
        e.state.seats[0].uncontrolled = vec![
            UncontrolledSlot {
                card: anson,
                copy: Untracked(CopyId::NONE),
                counters: 2,
                banished: None,
            },
            UncontrolledSlot {
                card: find_card("Arika"),
                copy: Untracked(CopyId::NONE),
                counters: 2,
                banished: None,
            },
        ];
        e.history.push_back(Event {
            seat: SeatId(0),
            turn: 3,
            choice: Choice::Transfer { slot: 0 },
            card: None,
        });
        let req = DecisionRequest {
            seat: SeatId(0),
            window: WindowLabel::InfluenceTransfers,
            options: vec![
                Choice::Transfer { slot: 0 },
                Choice::Withdraw { slot: 0 },
                Choice::Withdraw { slot: 1 },
                Choice::Pass,
            ],
        };
        assert_eq!(mask(&e, &req), Some(vec![true, false, true, true]));
        // Different turn does not block.
        e.history.back_mut().unwrap().turn = 2;
        assert_eq!(mask(&e, &req), None);
        // Reverse: Withdraw on slot 0 this turn blocks Transfer on slot 0.
        e.history.back_mut().unwrap().turn = 3;
        e.history.back_mut().unwrap().choice = Choice::Withdraw { slot: 0 };
        assert_eq!(mask(&e, &req), Some(vec![false, true, true, true]));
        // CounterPerOwnTransfer on slot 0 lifts the guardrail.
        let mut tomb = CardInPlay::entering(
            find_library("Tomb of Rameses III"),
            CopyId::NONE,
            SeatId(0),
            None,
            0,
        );
        tomb.chosen_crypt = Some(anson);
        let tomb_id = CardId(e.state.cards.len() as u32);
        e.state.cards.push(tomb);
        e.state.layers.push(Layer {
            scope: Scope::InPlay,
            modifier: Modifier::CounterPerOwnTransfer,
            source: tomb_id,
        });
        assert_eq!(mask(&e, &req), None);
    }
}
