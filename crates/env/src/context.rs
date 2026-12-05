//! The seats' context (DESIGN §5 "The seats' context"): for each seat, in
//! relative order from the viewer, where it stands (pool, VPs, its minions
//! ready to act or block and what they can do, the lunge) and what it has
//! shown over the whole game (`zvtes::profile`). Public information only.
//! Laid out feature by feature, each across the seats (`names`): a trained
//! network reads it by position, so a feature is appended at the end of
//! `names` and adds `SLOTS` columns there, never inserted (`Net::load` and
//! `remap_vocab` widen an older layer with zero columns at the end;
//! `tests/context.rs` holds the names to their order).

use zvtes::game::Engine;
use zvtes::ids::SeatId;
use zvtes::profile::PROFILE;
use zvtes::state::GameState;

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
