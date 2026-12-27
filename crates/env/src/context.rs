//! Per-seat context (`SEAT_CTX`, DESIGN §5): for each seat, in relative
//! order from the viewer, where it stands (live board, lunge, star, votes,
//! discipline ceiling) and what it has shown over the whole game
//! (`zvtes::profile`). Public information only.

use zvtes::cards::{self, Effect, Hook, Modifier, Requirement, RiderScope, Stat};
use zvtes::crypt::Title;
use zvtes::decision::ActionKind;
use zvtes::game::Engine;
use zvtes::ids::{MinionId, SeatId};
use zvtes::library::{Label, LIBRARY};
use zvtes::state::{CardId, GameState, PrintedCtx};

/// The relative seats encoded (tables have 4 or 5).
pub const SLOTS: usize = 5;

/// A seat's position, `position`'s order.
pub const POSITION: [&str; 15] = [
    "pool",
    "ousted",
    "vps",
    "ready",
    "unlocked",
    "ready_blood",
    "torpor",
    "hand",
    "library",
    "edge",
    "lunge",
    "lunged",
    "prey_margin",
    "ready_capacity",
    "ready_equipment",
];

/// Ready-vampire Disciplines tracked in `seat_features` (`SEAT_CTX` ceiling
/// slots; newer pool Disciplines follow in `LATE_DISCIPLINES`).
pub const DISCIPLINES: [&str; 25] = [
    "obf", "pre", "dom", "pot", "cel", "for", "tha", "qui", "aus", "pro", "obl", "ani", "chi",
    "dem", "abo", "nec", "obe", "vic", "obt", "san", "spi", "dai", "ser", "vis", "myt",
];

/// Disciplines added after `DISCIPLINES` (`thn`, `mel`, `val`, `tem`).
pub const LATE_DISCIPLINES: [&str; 4] = ["thn", "mel", "val", "tem"];

/// A seat's minions: ready (in play, uncontested, out of torpor), unlocked
/// among them, the blood on the ready ones, those in torpor (an
/// incapacitated imbued with them, as the observation reads it).
pub fn minions(st: &GameState, s: SeatId) -> [f32; 4] {
    let (mut ready, mut unlocked, mut blood, mut torpor) = (0.0, 0.0, 0.0, 0.0);
    for m in st.minions.iter().filter(|m| m.owner == s && m.present()) {
        if m.in_torpor || m.incapacitated {
            torpor += 1.0;
        } else {
            ready += 1.0;
            blood += m.blood as f32;
            if !m.locked {
                unlocked += 1.0;
            }
        }
    }
    [ready, unlocked, blood, torpor]
}

/// Seat `s`'s ready minions (`minions`'s), by id.
fn ready(st: &GameState, s: SeatId) -> impl Iterator<Item = zvtes::ids::MinionId> + '_ {
    st.minions_of(s).filter(|m| {
        let m = &st.minions[m.index()];
        !m.in_torpor && !m.incapacitated
    })
}

/// Seat `s`'s position (`POSITION`), scaled to about [0, 1]: the lunge is
/// its prey's pool within a bleed of one from each of its ready minions,
/// lunged its own pool within its predator's.
pub fn position(st: &GameState, s: SeatId) -> [f32; POSITION.len()] {
    let seat = &st.seats[s.index()];
    let (prey, pred) = (st.prey(s), st.predator(s));
    let own = minions(st, s);
    let of_pred = minions(st, pred);
    let prey_pool = st.seats[prey.index()].pool as f32;
    let capacity: f32 = ready(st, s)
        .map(|m| st.capacity_of(m).unwrap_or(0) as f32)
        .sum();
    let equipment: f32 = ready(st, s).map(|m| st.equipment_on(m).len() as f32).sum();
    [
        seat.pool as f32 / 30.0,
        seat.ousted as u8 as f32,
        seat.half_vps as f32 / 10.0,
        own[0] / 5.0,
        own[1] / 5.0,
        own[2] / 20.0,
        own[3] / 5.0,
        seat.hand.len() as f32 / 10.0,
        seat.library.len() as f32 / 60.0,
        seat.has_edge as u8 as f32,
        (!seat.ousted && prey != s && own[0] >= prey_pool) as u8 as f32,
        (!seat.ousted && pred != s && of_pred[0] >= seat.pool as f32) as u8 as f32,
        (prey_pool - own[0]) / 30.0,
        capacity / 30.0,
        equipment / 5.0,
    ]
}

/// Public uncast vote counts `(ready_unlocked, ready_locked, edge)` for seat
/// `s`. During a referendum, excludes vampires that have cast or are
/// abstaining and an Edge already burned so `caller_vote_margin` never
/// double-counts votes already in `r.tally(st)`.
pub(crate) fn seat_votes(e: &Engine, s: SeatId) -> (u32, u32, u32) {
    let st = &e.state;
    let seat = &st.seats[s.index()];
    if seat.ousted {
        return (0, 0, 0);
    }
    let ref_ctx = e.referendum();
    let (mut unlocked, mut locked) = (0u32, 0u32);
    for m in ready(st, s) {
        let v = u32::from(match ref_ctx {
            Some(r) => {
                let spent = r
                    .records
                    .iter()
                    .any(|rec| rec.source == zvtes::referendum::Source::Vampire(m))
                    || r.abstaining.contains(&m);
                if spent {
                    0
                } else {
                    r.votes_of(st, m)
                }
            }
            None => st.votes_held(m),
        });
        if st.minions[m.index()].locked {
            locked += v;
        } else {
            unlocked += v;
        }
    }
    let edge_spent = ref_ctx.is_some_and(|r| {
        r.records
            .iter()
            .any(|rec| rec.source == zvtes::referendum::Source::Edge(s))
    });
    let edge = u32::from(seat.has_edge && !edge_spent);
    (unlocked, locked, edge)
}

/// Public star-vampire investment features: highest-capacity ready vampire's
/// capacity, blood, and attached cards, plus total public counters on
/// uncontrolled vampires.
fn star_features(st: &GameState, s: SeatId) -> [f32; 4] {
    let seat = &st.seats[s.index()];
    if seat.ousted {
        return [0.0; 4];
    }
    let mut best: Option<(u8, u8, zvtes::ids::MinionId)> = None;
    for m in ready(st, s) {
        let v = &st.minions[m.index()];
        if !v.is_vampire() {
            continue;
        }
        let cap = st.capacity_of(m).unwrap_or(0);
        let key = (cap, v.blood);
        if best.is_none_or(|(bc, bb, _)| key > (bc, bb)) {
            best = Some((cap, v.blood, m));
        }
    }
    let (cap, blood, gear) = match best {
        Some((c, b, m)) => {
            let g = st
                .cards
                .iter()
                .filter(|card| card.present() && card.host == Some(m))
                .count();
            (c as f32 / 11.0, b as f32 / 11.0, g as f32 / 4.0)
        }
        None => (0.0, 0.0, 0.0),
    };
    let unc: u32 = seat
        .uncontrolled
        .iter()
        .map(|u| u32::from(u.counters))
        .sum();
    [cap, blood, gear, unc as f32 / 11.0]
}

/// Live minion strength outside combat (base + bearer + lasting + printed).
pub(crate) fn live_strength(st: &GameState, m: MinionId) -> i32 {
    (st.base_strength(m) as i32
        + st.bearer_mod(m, Stat::Strength, ActionKind::Card)
        + st.lasting(m).1
        + st.printed_mod(m, Stat::Strength, PrintedCtx::default()))
    .max(0)
}

/// Live minion bleed (base + bearer + lasting + printed).
pub(crate) fn live_bleed(st: &GameState, m: MinionId) -> i32 {
    (st.base_bleed(m) as i32
        + st.bearer_mod(m, Stat::Bleed, ActionKind::Bleed)
        + st.lasting_bleed(m)
        + st.printed_mod(m, Stat::Bleed, PrintedCtx::default()))
    .max(0)
}

/// Live permanent minion intercept (bearer + printed).
pub(crate) fn live_intercept(st: &GameState, m: MinionId) -> i32 {
    (st.bearer_mod(m, Stat::Intercept, ActionKind::Card)
        + st.printed_mod(m, Stat::Intercept, PrintedCtx::default()))
    .max(0)
}

/// Width of each seat's deduplicated `SEAT_CTX` vector (`74d`,
/// docs/bot-v2.md §7.3): live board/lunge/star (`16`), live votes & title
/// classes (`8`), discipline ceiling (`29`), non-ash gameplay profile (`14`),
/// non-ash peaks/counters (`6`), and `V8` mandatory unlock drain (`1`).
pub const SEAT_CTX_LEN: usize = 74;

/// Controller-scoped unlock-phase pool drain from `effect`. Returns
/// `Some(drain)` for live evaluation (or `Some(1)` for static AST
/// classification in `mech::encode_ctrl_upkeep`), `None` otherwise.
pub(crate) fn ctrl_upkeep_drain(
    effect: &Effect,
    live: Option<(&GameState, &zvtes::state::CardInPlay, SeatId, SeatId)>,
) -> Option<u32> {
    match *effect {
        Effect::PoolToCounter(n) | Effect::BurnPool(n) => Some(match live {
            Some((_, _, ctrl, s)) => {
                if ctrl == s {
                    u32::from(n)
                } else {
                    0
                }
            }
            None => 1,
        }),
        Effect::PoolToCounterPlusBank { pool, .. } => Some(match live {
            Some((_, _, ctrl, s)) => {
                if ctrl == s {
                    u32::from(pool)
                } else {
                    0
                }
            }
            None => 1,
        }),
        Effect::BurnPoolPerCounter => Some(match live {
            Some((_, c, ctrl, s)) => {
                if ctrl == s {
                    u32::from(c.counters)
                } else {
                    0
                }
            }
            None => 1,
        }),
        Effect::BurnPoolPerGehennaOrSelf => Some(match live {
            Some((st, _, ctrl, s)) => {
                if ctrl == s {
                    st.gehenna_in_play().max(1) as u32
                } else {
                    0
                }
            }
            None => 1,
        }),
        Effect::TortureBurnPool(n) => Some(match live {
            Some((st, _, _, s)) => {
                let tortured = st.minions_of(s).any(|m| {
                    let v = &st.minions[m.index()];
                    v.is_vampire() && v.torture > 0
                });
                if tortured {
                    u32::from(n)
                } else {
                    0
                }
            }
            None => 1,
        }),
        _ => None,
    }
}

fn card_unlock_pool_drain(
    st: &GameState,
    s: SeatId,
    cid: CardId,
    hook_filter: Option<Hook>,
    mandatory_only: bool,
    seen_once: &mut Option<Vec<(SeatId, u16)>>,
) -> u32 {
    let c = &st.cards[cid.index()];
    if !c.present() || st.text_suppressed(cid) {
        return 0;
    }
    let Some(def) = cards::lookup(c.card) else {
        return 0;
    };
    let ctrl = st.card_controller(cid);
    let torpor_vamps = || {
        st.minions_of(s)
            .filter(|&m| st.minions[m.index()].is_vampire() && st.minions[m.index()].in_torpor)
            .count() as u32
    };
    let mut drain = 0u32;
    for r in def.riders {
        let hook_ok = match hook_filter {
            Some(h) => r.hook == h,
            None => matches!(r.hook, Hook::UnlockPhase | Hook::UnlockPhaseEnd),
        };
        if !hook_ok {
            continue;
        }
        let holds = r.requires.iter().all(|&req| match req {
            Requirement::ActiveControlsNonSect(sect) => st
                .minions_of(s)
                .any(|m| st.minions[m.index()].is_vampire() && st.sect_of(m) != Some(sect)),
            Requirement::ActiveIsAgainst => c.against.contains(s),
            Requirement::OneCopyPerTurn => true,
            other => st.rider_card_holds(other, cid).unwrap_or_else(|| {
                c.bearer()
                    .is_none_or(|h| cards::holds_for_host(other, st, h))
            }),
        });
        if !holds {
            continue;
        }
        if let Some(seen) = seen_once.as_mut() {
            if r.requires.contains(&Requirement::OneCopyPerTurn) {
                if seen.contains(&(ctrl, c.card)) {
                    continue;
                }
                seen.push((ctrl, c.card));
            }
        }
        for e in r.effects {
            if r.scope == RiderScope::Controller {
                if mandatory_only
                    && (matches!(e, Effect::BurnPoolPerGehennaOrSelf)
                        || matches!(e, Effect::TortureBurnPool(_)) && ctrl != s)
                {
                    continue;
                }
                if let Some(d) = ctrl_upkeep_drain(e, Some((st, c, ctrl, s))) {
                    drain += d;
                    continue;
                }
            }
            match (r.scope, *e) {
                (
                    RiderScope::Controller,
                    Effect::PreyBurnsPool(n)
                    | Effect::PreyPoolToController(n)
                    | Effect::PreyPoolToCounter(n),
                ) if !mandatory_only && st.prey(ctrl) == s => drain += u32::from(n),
                (RiderScope::Others, Effect::BurnPool(n)) if ctrl != s => {
                    drain += u32::from(n);
                }
                (
                    RiderScope::Others,
                    Effect::PoolOrBloodPerCounter | Effect::PoolOrRandomCardsPerCounter,
                ) if !mandatory_only && ctrl != s => drain += u32::from(c.counters),
                (RiderScope::Prey, Effect::BurnPool(n)) if st.prey(ctrl) == s => {
                    drain += u32::from(n);
                }
                (RiderScope::Prey, Effect::PoolOrAshCardsPerCounter)
                    if !mandatory_only && st.prey(ctrl) == s =>
                {
                    drain += u32::from(c.counters);
                }
                (RiderScope::Prey, Effect::PreyBurnsPoolPerTorpor) if st.prey(ctrl) == s => {
                    drain += torpor_vamps();
                }
                (RiderScope::PredatorOrPrey, Effect::BurnPoolPerHuntingGround)
                    if st.predator(ctrl) == s || st.prey(ctrl) == s =>
                {
                    drain += st
                        .cards
                        .iter()
                        .enumerate()
                        .filter(|&(j, k)| {
                            k.present()
                                && !k.effect_only
                                && st.card_controller(CardId(j as u32)) == s
                                && LIBRARY[k.card as usize]
                                    .labels
                                    .contains(&Label::HuntingGround)
                        })
                        .count() as u32;
                }
                (
                    RiderScope::Every,
                    Effect::BurnPool(n) | Effect::BurnPoolTowardBurnSelf { n, .. },
                ) => drain += u32::from(n),
                (RiderScope::Every, Effect::BurnPoolUnlessBurnVampire { pool: n, .. })
                    if !mandatory_only =>
                {
                    drain += u32::from(n);
                }
                (RiderScope::Every, Effect::ActiveBurnsPoolFixedX) => {
                    drain += u32::from(c.fixed_x);
                }
                (RiderScope::Every, Effect::UnlockBurnPoolUnlessReady { sect, pool }) => {
                    let has_sect = ready(st, s)
                        .any(|m| st.minions[m.index()].is_vampire() && st.sect_of(m) == Some(sect));
                    if !has_sect {
                        drain += u32::from(pool);
                    }
                }
                _ => {}
            }
        }
    }
    drain
}

fn printed_unlock_pool_drain(
    st: &GameState,
    s: SeatId,
    mid: MinionId,
    hook_filter: Option<Hook>,
    mandatory_only: bool,
) -> u32 {
    let m = &st.minions[mid.index()];
    if !m.ready() {
        return 0;
    }
    let Some(vdef) = cards::vampire_of(m) else {
        return 0;
    };
    let mut drain = 0u32;
    for r in vdef.riders {
        let hook_ok = match hook_filter {
            Some(h) => r.hook == h,
            None => matches!(r.hook, Hook::UnlockPhase | Hook::UnlockPhaseEnd),
        };
        if !hook_ok
            || !r
                .requires
                .iter()
                .all(|&req| cards::holds_for_host(req, st, mid))
        {
            continue;
        }
        for e in r.effects {
            match (r.scope, *e) {
                (RiderScope::Controller, Effect::BurnPool(n)) if m.owner == s => {
                    drain += u32::from(n);
                }
                (RiderScope::Controller, Effect::PreyBurnsPool(n))
                    if !mandatory_only && st.prey(m.owner) == s =>
                {
                    drain += u32::from(n);
                }
                (RiderScope::Prey, Effect::BurnPool(n)) if st.prey(m.owner) == s => {
                    drain += u32::from(n);
                }
                _ => {}
            }
        }
    }
    drain
}

/// Mandatory public unlock/discard pool drain seat `s` faces per turn cycle
/// from in-play card and vampire riders (honoring `r.requires` for `s` and
/// `!text_suppressed`) plus `Modifier::TorporPoolBurn`.
pub fn seat_unlock_drain(st: &GameState, s: SeatId) -> u32 {
    if st.seats[s.index()].ousted {
        return 0;
    }
    let mut seen_once = Some(Vec::new());
    let mut drain = 0u32;
    for i in 0..st.cards.len() {
        drain += card_unlock_pool_drain(st, s, CardId(i as u32), None, false, &mut seen_once);
    }
    for i in 0..st.minions.len() {
        drain += printed_unlock_pool_drain(st, s, MinionId(i as u32), None, false);
    }
    let torpor_burn = st
        .in_play_layers()
        .filter(|l| l.modifier == Modifier::TorporPoolBurn)
        .count() as u32;
    if torpor_burn > 0 {
        let torpor_vamps = st
            .minions_of(s)
            .filter(|&m| st.minions[m.index()].is_vampire() && st.minions[m.index()].in_torpor)
            .count() as u32;
        drain += torpor_burn * torpor_vamps;
    }
    drain
}

/// Unavoidable pool burn on `s` from card `cid`'s unlock-phase rider(s)
/// matching `hook` during `s`'s own unlock phase.
pub fn card_mandatory_unlock_pool(st: &GameState, s: SeatId, cid: CardId, hook: Hook) -> u32 {
    let mut seen = None;
    card_unlock_pool_drain(st, s, cid, Some(hook), true, &mut seen)
}

/// Unavoidable pool burn on `s` from minion `mid`'s printed unlock-phase
/// rider(s) matching `hook` during `s`'s own unlock phase.
pub fn printed_mandatory_unlock_pool(st: &GameState, s: SeatId, mid: MinionId, hook: Hook) -> u32 {
    printed_unlock_pool_drain(st, s, mid, Some(hook), true)
}

/// Unavoidable pool burn from `Hook::UnlockPhaseEnd` riders during `s`'s own
/// unlock phase.
pub fn end_of_unlock_mandatory_pool(st: &GameState, s: SeatId) -> u32 {
    let mut seen_once = Some(Vec::new());
    let mut drain = 0u32;
    for i in 0..st.cards.len() {
        drain += card_unlock_pool_drain(
            st,
            s,
            CardId(i as u32),
            Some(Hook::UnlockPhaseEnd),
            true,
            &mut seen_once,
        );
    }
    for i in 0..st.minions.len() {
        drain +=
            printed_unlock_pool_drain(st, s, MinionId(i as u32), Some(Hook::UnlockPhaseEnd), true);
    }
    drain
}

/// Live pool cost and source reference for `Choice::BurnPool`:
/// `(pool_cost, in_play_card, minion, library_card)`.
pub fn burn_pool_info(e: &Engine) -> (u8, Option<CardId>, Option<MinionId>, Option<u16>) {
    use zvtes::draws::Interrupt as Ir;
    if let Some(ir) = e.interrupt() {
        match ir {
            Ir::PoolOrMinionBurned { pool, minion, .. } => return (pool, None, Some(minion), None),
            Ir::PoolOrNoTransfers { pool, .. } => return (pool, None, None, None),
            Ir::LockOrPay { pool, card, .. } | Ir::PoolOrVampire { pool, card, .. } => {
                return (pool, Some(card), None, None);
            }
            Ir::BloodOrPool { pool, .. } => return (pool, None, None, None),
            Ir::ContestPayment { minion, .. } => return (1, None, Some(minion), None),
            _ => {}
        }
    }
    if let Some((card, _)) = e.rider_terms() {
        return (1, Some(card), None, None);
    }
    if let Some(ctx) = e.play_terms() {
        return (1, None, ctx.actor, Some(ctx.card));
    }
    if e.action().is_some() {
        return (1, None, None, None);
    }
    (0, None, None, None)
}

/// Live pool cost and source reference for `Choice::PayToCancel`:
/// `(pool_cost, in_play_card, library_card)`.
pub fn pay_to_cancel_info(e: &Engine) -> (u8, Option<CardId>, Option<u16>) {
    if let Some(zvtes::draws::Interrupt::PayOrBurn { pool, card, .. }) = e.interrupt() {
        return (pool, Some(card), None);
    }
    if let Some(top) = e.top_play() {
        let pool = cards::lookup(top.card)
            .and_then(|d| d.modes.get(top.mode as usize))
            .and_then(|md| {
                md.effects.iter().find_map(|ef| match *ef {
                    Effect::CancelableForPool(n)
                    | Effect::CancelableForPoolByTargetController(n)
                    | Effect::CancelableForPoolByAny(n) => Some(n),
                    _ => None,
                })
            })
            .unwrap_or(0);
        return (pool, None, Some(top.card));
    }
    (0, None, None)
}

/// Nominal cost of `Choice::PayContest(item)` (pool for card/library contests,
/// `0` when prey pays, blood for title contests).
pub fn contest_cost(e: &Engine, item: zvtes::game::Contest) -> u8 {
    use zvtes::game::Contest as C;
    match item {
        C::Title(m) => e.state.title_contest_cost(m),
        C::Card(_) | C::Library(_) => {
            if e.contest_paid_by_prey(item).is_some() {
                0
            } else {
                e.state.card_contest_cost(item)
            }
        }
    }
}

/// Minimum pool `seat` must burn if taking `Choice::PayContest(item)` after
/// exhausting any alternate vampire blood sources (`0` for title or prey-paid).
pub fn contest_min_pool(e: &Engine, item: zvtes::game::Contest) -> i32 {
    use zvtes::game::Contest as C;
    match item {
        C::Title(_) => 0,
        C::Card(_) | C::Library(_) if e.contest_paid_by_prey(item).is_some() => 0,
        C::Library(_) => i32::from(e.state.card_contest_cost(item)),
        C::Card(m) => {
            let cost = i32::from(e.state.card_contest_cost(item));
            let blood: i32 = e
                .contest_blood_sources(m)
                .iter()
                .map(|v| i32::from(e.state.minions[v.index()].blood))
                .sum();
            (cost - blood).max(0)
        }
    }
}

/// Per-seat context vectors (`[N, SEAT_CTX_LEN]`), in relative order
/// clockwise from `viewer`. Public information only.
pub fn seat_features(e: &Engine, viewer: SeatId) -> Vec<[f32; SEAT_CTX_LEN]> {
    let st = &e.state;
    let n = st.seats.len();
    let rounds = (st.turn as f32 / n as f32).max(1.0);
    let votes: Vec<(u32, u32, u32)> = (0..n).map(|i| seat_votes(e, SeatId(i as u8))).collect();
    let totals: Vec<i32> = votes
        .iter()
        .map(|&(u, l, eg)| (u + l + eg) as i32)
        .collect();
    let table_total: i32 = totals.iter().sum();
    let ref_info = e.referendum().map(|r| {
        let (yes, no) = r.tally(st);
        (r.caller, yes as i32 - no as i32)
    });
    let ready_bleeds: Vec<f32> = (0..n)
        .map(|i| {
            ready(st, SeatId(i as u8))
                .map(|m| live_bleed(st, m) as f32)
                .sum()
        })
        .collect();
    let mut out = Vec::with_capacity(n);
    for k in 0..n {
        let s = SeatId(((viewer.index() + k) % n) as u8);
        let seat = &st.seats[s.index()];
        let (prey, pred) = (st.prey(s), st.predator(s));
        let prey_pool = st.seats[prey.index()].pool as f32;
        let own = minions(st, s);
        let ready_vamps = ready(st, s)
            .filter(|&m| st.minions[m.index()].is_vampire())
            .count() as f32;
        let ready_allies = ready(st, s)
            .filter(|&m| !st.minions[m.index()].is_vampire())
            .count() as f32;
        let capacity: f32 = ready(st, s)
            .map(|m| st.capacity_of(m).unwrap_or(0) as f32)
            .sum();
        let equipment: f32 = ready(st, s).map(|m| st.equipment_on(m).len() as f32).sum();
        let bleed_sum = ready_bleeds[s.index()];
        let pred_bleed = ready_bleeds[pred.index()];
        let intercept_sum: f32 = ready(st, s).map(|m| live_intercept(st, m) as f32).sum();
        let star = star_features(st, s);

        let (unlocked_v, locked_v, edge_v) = votes[s.index()];
        let my_total = totals[s.index()];
        let margin = match ref_info {
            Some((caller, tally_diff)) if s == caller => {
                let others = table_total - my_total;
                (tally_diff + my_total - others) as f32 / 12.0
            }
            Some((caller, tally_diff)) => {
                (-tally_diff + my_total - totals[caller.index()]) as f32 / 12.0
            }
            None => (my_total - (table_total - my_total)) as f32 / 12.0,
        };
        let (mut pj, mut baron, mut ic, mut sabbat) = (0.0f32, 0.0f32, 0.0f32, 0.0f32);
        for m in ready(st, s) {
            if !st.minions[m.index()].is_vampire() {
                continue;
            }
            match st.title_of(m) {
                Title::Prince(_) | Title::Justicar(_) => pj += 1.0,
                Title::Baron(_) => baron += 1.0,
                Title::InnerCircle(_) => ic += 1.0,
                Title::Bishop
                | Title::Archbishop(_)
                | Title::Priscus
                | Title::Cardinal
                | Title::Regent => sabbat += 1.0,
                _ => {}
            }
        }

        let mut row = [0.0f32; SEAT_CTX_LEN];
        // Live board, lunge, and star (0..16)
        row[0] = ready_vamps / 5.0;
        row[1] = ready_allies / 5.0;
        row[2] = own[1] / 5.0;
        row[3] = own[2] / 20.0;
        row[4] = own[3] / 5.0;
        row[5] = (!seat.ousted && prey != s && bleed_sum >= prey_pool) as u8 as f32;
        row[6] = (!seat.ousted && pred != s && pred_bleed >= seat.pool as f32) as u8 as f32;
        row[7] = (prey_pool - bleed_sum) / 30.0;
        row[8] = capacity / 30.0;
        row[9] = equipment / 5.0;
        row[10] = bleed_sum / 10.0;
        row[11] = intercept_sum / 6.0;
        row[12] = star[0];
        row[13] = star[1];
        row[14] = star[2];
        row[15] = star[3];
        // Live votes and title classes (16..24)
        row[16] = unlocked_v as f32 / 8.0;
        row[17] = locked_v as f32 / 8.0;
        row[18] = edge_v as f32;
        row[19] = margin;
        row[20] = pj / 2.0;
        row[21] = baron / 2.0;
        row[22] = ic / 2.0;
        row[23] = sabbat / 2.0;
        // Discipline ceiling across ready minions (24..53, 29 slots)
        for m in ready(st, s) {
            for (j, &d) in DISCIPLINES
                .iter()
                .chain(LATE_DISCIPLINES.iter())
                .enumerate()
            {
                let lvl = match st.discipline_level(m, d) {
                    0 => 0.0,
                    1 => 0.5,
                    _ => 1.0,
                };
                if lvl > row[24 + j] {
                    row[24 + j] = lvl;
                }
            }
        }
        // Non-ash gameplay profile: 14 action/outcome counts (53..67), skipping
        // `Plays*` (`0..7`) already covered by `observed_mech[M_TYPES]`.
        let prof = &e.profiles[s.index()];
        for (j, &c) in prof.counts[7..].iter().enumerate() {
            row[53 + j] = c as f32 / rounds / 3.0;
        }
        // 6 non-ash peak/counter fields (67..73)
        row[67] = prof.max_action_stealth as f32 / 5.0;
        row[68] = prof.max_block_intercept as f32 / 5.0;
        row[69] = prof.max_bleed_declared as f32 / 5.0;
        row[70] = prof.mean_bleed_declared() / 5.0;
        row[71] = prof.vote_pool_burned as f32 / 10.0;
        row[72] = (prof.draws_since_combat as f32 / 15.0).min(1.0);
        row[73] = (seat_unlock_drain(st, s) as f32 / 6.0).min(2.0);
        out.push(row);
    }
    out
}
