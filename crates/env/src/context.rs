//! The seats' context (DESIGN §5 "The seats' context"): for each seat, in
//! relative order from the viewer, where it stands (pool, VPs, its minions
//! ready to act or block and what they can do, the lunge) and what it has
//! shown over the whole game (`zvtes::profile`). Public information only.
//! Laid out feature by feature, each across the seats (`names`): a trained
//! network reads it by position, so a feature is appended at the end of
//! `names` and adds `SLOTS` columns there, never inserted (`Net::load` and
//! `remap_vocab` widen an older layer with zero columns at the end;
//! `tests/context.rs` holds the names to their order).

use zvtes::cards::{self, Effect, Hook, Modifier, Requirement, RiderScope, Stat};
use zvtes::crypt::Title;
use zvtes::decision::ActionKind;
use zvtes::game::Engine;
use zvtes::ids::{MinionId, SeatId};
use zvtes::library::{Label, LIBRARY};
use zvtes::profile::PROFILE;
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

/// The Disciplines whose levels a seat's ready vampires sum
/// (`zvtes::state::disciplines` at the context's making; one the pool
/// gains later is a feature appended at the end of `names`).
pub const DISCIPLINES: [&str; 25] = [
    "obf", "pre", "dom", "pot", "cel", "for", "tha", "qui", "aus", "pro", "obl", "ani", "chi",
    "dem", "abo", "nec", "obe", "vic", "obt", "san", "spi", "dai", "ser", "vis", "myt",
];

/// Disciplines the pool gained after the context was made, appended after
/// the profile in this order (Thanatosis: round 26; Melpominee, Valeren:
/// round 28; Temporis: round 29).
pub const LATE_DISCIPLINES: [&str; 4] = ["thn", "mel", "val", "tem"];

/// Table vote ledger (`B4`, docs/bot-v2.md §2), appended at the end of
/// `names` so older checkpoints zero-pad cleanly.
pub const VOTE_LEDGER: [&str; 4] = [
    "ready_unlocked_votes",
    "ready_locked_votes",
    "edge_vote",
    "caller_vote_margin",
];

/// Star-vampire investment features (`B3`, docs/bot-v2.md §2), appended after
/// `VOTE_LEDGER` so older checkpoints zero-pad cleanly.
pub const STAR_FEATURES: [&str; 4] = [
    "max_ready_cap",
    "max_ready_blood",
    "max_ready_gear",
    "uncontrolled_invested",
];

/// A seat's features: present, its position, its Disciplines, its
/// profile per round, late Disciplines, table vote ledger, and star setup.
pub const PER_SEAT: usize = 1
    + POSITION.len()
    + DISCIPLINES.len()
    + PROFILE.len()
    + LATE_DISCIPLINES.len()
    + VOTE_LEDGER.len()
    + STAR_FEATURES.len();

/// The context's length: each feature for `SLOTS` seats, zeros past the
/// table.
pub const LEN: usize = SLOTS * PER_SEAT;

/// The features' names, in the context's order: feature `f` of the seat
/// `k` seats after the viewer is column `f * SLOTS + k`.
pub fn names() -> Vec<String> {
    let mut out = vec!["present".to_string()];
    out.extend(POSITION.iter().map(|n| n.to_string()));
    out.extend(DISCIPLINES.iter().map(|d| format!("discipline:{d}")));
    out.extend(PROFILE.iter().map(|n| n.to_string()));
    out.extend(LATE_DISCIPLINES.iter().map(|d| format!("discipline:{d}")));
    out.extend(VOTE_LEDGER.iter().map(|n| n.to_string()));
    out.extend(STAR_FEATURES.iter().map(|n| n.to_string()));
    out
}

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

/// The levels seat `s`'s ready vampires have in each of `of`, summed,
/// over 6.
pub fn disciplines(st: &GameState, s: SeatId, of: &[&str]) -> Vec<f32> {
    let mut out = vec![0.0; of.len()];
    for m in ready(st, s) {
        for (x, d) in out.iter_mut().zip(of) {
            *x += st.discipline_level(m, d) as f32 / 6.0;
        }
    }
    out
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

/// Public star-vampire investment features (`STAR_FEATURES`): highest-capacity
/// ready vampire's capacity, blood, and attached cards, plus total public
/// counters on uncontrolled vampires.
fn star_features(st: &GameState, s: SeatId) -> [f32; STAR_FEATURES.len()] {
    let seat = &st.seats[s.index()];
    if seat.ousted {
        return [0.0; STAR_FEATURES.len()];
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

/// The context `viewer` reads (`LEN`, `names`' order): for each seat from
/// the viewer's, clockwise, present, its position, its Disciplines, its
/// profile per round, late Disciplines, table vote ledger, and star setup.
pub fn features(e: &Engine, viewer: SeatId) -> Vec<f32> {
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
    let mut out = vec![0.0; LEN];
    for k in 0..n.min(SLOTS) {
        let s = SeatId(((viewer.index() + k) % n) as u8);
        let profile = e.profiles[s.index()]
            .counts
            .map(|c| c as f32 / rounds / 3.0);
        let (unlocked, locked, edge) = votes[s.index()];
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
        let ledger = [
            unlocked as f32 / 8.0,
            locked as f32 / 8.0,
            edge as f32,
            margin,
        ];
        let seat = std::iter::once(1.0)
            .chain(position(st, s))
            .chain(disciplines(st, s, &DISCIPLINES))
            .chain(profile)
            .chain(disciplines(st, s, &LATE_DISCIPLINES))
            .chain(ledger)
            .chain(star_features(st, s));
        for (f, x) in seat.enumerate() {
            out[f * SLOTS + k] = x;
        }
    }
    out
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

/// Width of each seat's deduplicated `obs >= 6` `SEAT_CTX` vector (`74d`,
/// docs/bot-v2.md §7.3): live board/lunge/star (`16`), live votes & title
/// classes (`8`), discipline ceiling (`29`), non-ash gameplay profile (`14`),
/// non-ash peaks/counters (`6`), and `obs=10` mandatory unlock drain (`1`).
pub const SEAT_CTX_LEN: usize = 74;

/// Mandatory public unlock/discard pool drain seat `s` faces per turn cycle
/// from in-play card and vampire riders (honoring `r.requires` for `s` and
/// `!text_suppressed`) plus `Modifier::TorporPoolBurn`.
pub(crate) fn seat_unlock_drain(st: &GameState, s: SeatId) -> u32 {
    if st.seats[s.index()].ousted {
        return 0;
    }
    let torpor_vamps = || {
        st.minions_of(s)
            .filter(|&m| st.minions[m.index()].is_vampire() && st.minions[m.index()].in_torpor)
            .count() as u32
    };
    let mut drain = 0u32;
    let mut seen_once: Vec<(SeatId, u16)> = Vec::new();
    for (i, c) in st.cards.iter().enumerate() {
        if !c.present() {
            continue;
        }
        let cid = CardId(i as u32);
        if st.text_suppressed(cid) {
            continue;
        }
        let Some(def) = cards::lookup(c.card) else {
            continue;
        };
        let ctrl = st.card_controller(cid);
        for r in def.riders {
            if !matches!(r.hook, Hook::UnlockPhase | Hook::UnlockPhaseEnd) {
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
            if r.requires.contains(&Requirement::OneCopyPerTurn) {
                if seen_once.contains(&(ctrl, c.card)) {
                    continue;
                }
                seen_once.push((ctrl, c.card));
            }
            for e in r.effects {
                match (r.scope, *e) {
                    (RiderScope::Controller, Effect::PoolToCounter(n) | Effect::BurnPool(n))
                        if ctrl == s =>
                    {
                        drain += u32::from(n);
                    }
                    (RiderScope::Controller, Effect::TortureBurnPool(n)) => {
                        let tortured = st.minions_of(s).any(|m| {
                            let v = &st.minions[m.index()];
                            v.is_vampire() && v.torture > 0
                        });
                        if tortured {
                            drain += u32::from(n);
                        }
                    }
                    (RiderScope::Controller, Effect::PoolToCounterPlusBank { pool, .. })
                        if ctrl == s =>
                    {
                        drain += u32::from(pool);
                    }
                    (RiderScope::Controller, Effect::BurnPoolPerCounter) if ctrl == s => {
                        drain += u32::from(c.counters);
                    }
                    (
                        RiderScope::Controller,
                        Effect::PreyBurnsPool(n)
                        | Effect::PreyPoolToController(n)
                        | Effect::PreyPoolToCounter(n),
                    ) if st.prey(ctrl) == s => drain += u32::from(n),
                    (RiderScope::Others, Effect::BurnPool(n)) if ctrl != s => {
                        drain += u32::from(n);
                    }
                    (
                        RiderScope::Others,
                        Effect::PoolOrBloodPerCounter | Effect::PoolOrRandomCardsPerCounter,
                    ) if ctrl != s => drain += u32::from(c.counters),
                    (RiderScope::Prey, Effect::BurnPool(n)) if st.prey(ctrl) == s => {
                        drain += u32::from(n);
                    }
                    (RiderScope::Prey, Effect::PoolOrAshCardsPerCounter) if st.prey(ctrl) == s => {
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
                        Effect::BurnPool(n)
                        | Effect::BurnPoolTowardBurnSelf { n, .. }
                        | Effect::BurnPoolUnlessBurnVampire { pool: n, .. },
                    ) => drain += u32::from(n),
                    (RiderScope::Every, Effect::ActiveBurnsPoolFixedX) => {
                        drain += u32::from(c.fixed_x);
                    }
                    (RiderScope::Every, Effect::UnlockBurnPoolUnlessReady { sect, pool }) => {
                        let has_sect = ready(st, s).any(|m| {
                            st.minions[m.index()].is_vampire() && st.sect_of(m) == Some(sect)
                        });
                        if !has_sect {
                            drain += u32::from(pool);
                        }
                    }
                    _ => {}
                }
            }
        }
    }
    for (i, m) in st.minions.iter().enumerate() {
        if !m.ready() {
            continue;
        }
        let mid = MinionId(i as u32);
        let Some(vdef) = cards::vampire_of(m) else {
            continue;
        };
        for r in vdef.riders {
            if !matches!(r.hook, Hook::UnlockPhase | Hook::UnlockPhaseEnd) {
                continue;
            }
            if !r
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
                    (RiderScope::Controller, Effect::PreyBurnsPool(n)) if st.prey(m.owner) == s => {
                        drain += u32::from(n);
                    }
                    (RiderScope::Prey, Effect::BurnPool(n)) if st.prey(m.owner) == s => {
                        drain += u32::from(n);
                    }
                    _ => {}
                }
            }
        }
    }
    let torpor_burn = st
        .in_play_layers()
        .filter(|l| l.modifier == Modifier::TorporPoolBurn)
        .count() as u32;
    if torpor_burn > 0 {
        drain += torpor_burn * torpor_vamps();
    }
    drain
}

/// Per-seat `obs >= 6` context vectors (`[N, SEAT_CTX_LEN]`), in relative
/// order clockwise from `viewer`. Public information only.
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
