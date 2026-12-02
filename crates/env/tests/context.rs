//! The seats' context (`zvtes_env::context`, DESIGN §5 "The seats'
//! context"): the outcomes a seat's profile counts (a bleed's pool, a
//! block that lands), and the Disciplines' fixed order. The public-only
//! reading and the choices counted are checked in `tests/obs.rs`.

#[path = "../../engine/tests/common/mod.rs"]
mod common;

use common::*;
use zvtes::game::Engine;
use zvtes::ids::SeatId;
use zvtes::profile::Count;
use zvtes::state::find_card;
use zvtes_env::context::{self, DISCIPLINES, LEN, PER_SEAT, POSITION, SLOTS};

/// The profile's `k` for the seat `rel` seats after the viewer.
fn slot(ctx: &[f32], rel: usize, k: Count) -> f32 {
    ctx[(1 + POSITION.len() + DISCIPLINES.len() + k as usize) * SLOTS + rel]
}

/// The features of the seat `rel` seats after the viewer.
fn seat(ctx: &[f32], rel: usize) -> Vec<f32> {
    (0..PER_SEAT).map(|f| ctx[f * SLOTS + rel]).collect()
}

/// The context's names as p16 first trained on them: a trained network
/// reads its columns by position, so these keep their order and a new
/// feature comes after them.
const NAMES: [&str; 62] = [
    "present",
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
    "discipline:obf",
    "discipline:pre",
    "discipline:dom",
    "discipline:pot",
    "discipline:cel",
    "discipline:for",
    "discipline:tha",
    "discipline:qui",
    "discipline:aus",
    "discipline:pro",
    "discipline:obl",
    "discipline:ani",
    "discipline:chi",
    "discipline:dem",
    "discipline:abo",
    "discipline:nec",
    "discipline:obe",
    "discipline:vic",
    "discipline:obt",
    "discipline:san",
    "discipline:spi",
    "discipline:dai",
    "discipline:ser",
    "discipline:vis",
    "discipline:myt",
    "plays_action",
    "plays_modifier",
    "plays_reaction",
    "plays_combat",
    "plays_political",
    "plays_master",
    "plays_other",
    "bleeds",
    "hunts",
    "political_actions",
    "rushes",
    "builds",
    "other_actions",
    "blocks",
    "strikes",
    "blocks_landed",
    "pool_bled",
    "stealth_shown",
    "intercept_shown",
    "actions",
    "hindrances",
];

#[test]
fn the_names_keep_their_order() {
    let names = context::names();
    assert_eq!(names.len() * SLOTS, LEN);
    assert_eq!(
        names[..NAMES.len()],
        NAMES.map(String::from),
        "append, never insert"
    );
    // A Discipline the pool gains is a new feature at the end, not an
    // insertion into the Disciplines.
    for d in zvtes::state::disciplines() {
        assert!(
            names.contains(&format!("discipline:{d}")),
            "{d}: a feature for it at the end of context::names"
        );
    }
}

#[test]
fn a_bleed_counts_its_pool_and_a_block_that_lands() {
    // Seat 0 bleeds seat 1, which has no minion to block: 1 pool bled.
    let mut e = Engine::bare(3);
    let a = e.add_minion(SeatId(0), find_card("Madison"), 6, false);
    e.add_minion(SeatId(0), find_card("Crystal Lynn"), 6, false);
    e.state.turn = 4;
    let pool = e.state.seats[1].pool;
    to_minion_phase(&mut e, SeatId(0));
    pick(&mut e, bleed(a));
    to_minion_phase(&mut e, SeatId(0));
    assert_eq!(e.state.seats[1].pool, pool - 1);
    let p = &e.profiles[0];
    assert!(p.get(Count::Bleeds) == 1 && p.get(Count::PoolBled) == 1);
    assert_eq!(e.profiles[1].get(Count::BlocksLanded), 0);
    let seen = context::features(&e, SeatId(0));
    assert!(slot(&seen, 0, Count::PoolBled) > 0.0 && slot(&seen, 1, Count::PoolBled) == 0.0);
    // From seat 1's seat, seat 0 sits two seats on (3 seats).
    assert_eq!(seat(&context::features(&e, SeatId(1)), 2), seat(&seen, 0));

    // Seat 1's minion blocks the next bleed: the block lands, no pool.
    let mut e = Engine::bare(3);
    let a = e.add_minion(SeatId(0), find_card("Madison"), 6, false);
    e.add_minion(SeatId(0), find_card("Crystal Lynn"), 6, false);
    let b = e.add_minion(SeatId(1), find_card("Donny Kowalczyk"), 6, false);
    e.state.turn = 4;
    let pool = e.state.seats[1].pool;
    to_minion_phase(&mut e, SeatId(0));
    pick(&mut e, bleed(a));
    pick_when(&mut e, block(b));
    to_minion_phase(&mut e, SeatId(0));
    assert_eq!(e.state.seats[1].pool, pool);
    let p = &e.profiles[1];
    assert!(p.get(Count::Blocks) == 1 && p.get(Count::BlocksLanded) == 1);
    assert_eq!(e.profiles[0].get(Count::PoolBled), 0);
}

#[test]
fn an_action_counts_and_a_bounce_hinders() {
    // Seat 0 bleeds seat 1; seat 1 declines to block and bounces the bleed
    // to seat 2 with Deflection: one action for seat 0, one hindrance for
    // seat 1, the pool bled from seat 2.
    use zvtes::cards::Target;
    use zvtes::decision::{Choice, WindowLabel};
    use zvtes::state::find_library;
    let mut e = Engine::bare(3);
    let a = e.add_minion(SeatId(0), find_card("Madison"), 6, false);
    e.add_minion(SeatId(0), find_card("Crystal Lynn"), 6, false);
    e.add_minion(SeatId(1), find_card("Donny Kowalczyk"), 6, false);
    let c = e.add_minion(SeatId(1), find_card("Gelasia Fotiou"), 6, false);
    e.add_minion(SeatId(2), find_card("Malachi"), 6, false);
    e.state.turn = 4;
    e.state.seats[1].hand.push(find_library("Deflection"));
    to_minion_phase(&mut e, SeatId(0));
    pick(&mut e, bleed(a));
    pick(&mut e, zvtes::decision::Choice::Pass);
    expect(&mut e, SeatId(1), WindowLabel::ActionBlocksDeclined);
    pick(
        &mut e,
        Choice::Play {
            card: 0,
            mode: 0,
            actor: Some(c),
            target: Target::Seat(SeatId(2)),
        },
    );
    pick(&mut e, Choice::Pass);
    to_minion_phase(&mut e, SeatId(0));
    assert_eq!(e.profiles[0].get(Count::Actions), 1);
    assert_eq!(e.profiles[1].get(Count::Hindrances), 1);
    assert_eq!(e.profiles[1].get(Count::Actions), 0);
    assert_eq!(e.state.seats[2].pool, 29);
}

#[test]
fn vote_ledger_reports_unlocked_locked_edge_and_margin() {
    let mut e = Engine::bare(3);
    // Stanislava (4 votes, unlocked) + unlocked/locked split + Edge on seat 1.
    let s0_a = e.add_minion(SeatId(0), find_card("Stanislava"), 11, false);
    let _ = s0_a;
    let s1_a = e.add_minion(SeatId(1), find_card("Anneke"), 10, false); // Justicar, 3 votes
    e.state.minions[s1_a.index()].locked = true;
    e.state.seats[1].has_edge = true;
    let f = context::features(&e, SeatId(0));
    let names = context::names();
    let idx = |name: &str, rel: usize| {
        let pos = names.iter().position(|n| n == name).unwrap();
        f[pos * SLOTS + rel]
    };
    assert_eq!(idx("ready_unlocked_votes", 0), 4.0 / 8.0);
    assert_eq!(idx("ready_locked_votes", 0), 0.0);
    assert_eq!(idx("edge_vote", 0), 0.0);
    assert_eq!(idx("caller_vote_margin", 0), 0.0); // 4 vs (3 + 1)
    assert_eq!(idx("ready_unlocked_votes", 1), 0.0);
    assert_eq!(idx("ready_locked_votes", 1), 3.0 / 8.0);
    assert_eq!(idx("edge_vote", 1), 1.0);
    assert_eq!(idx("caller_vote_margin", 1), 0.0);

    // During ReferendumPolling, cast votes and burned Edge must leave uncast
    // counts so caller_vote_margin stays invariant (no double-counting).
    use zvtes::decision::{Choice, WindowLabel};
    use zvtes::game::Step;
    use zvtes::state::find_library;
    let krc = find_library("Kine Resources Contested");
    e.state.seats[0].hand.push(krc);
    e.state.seats[0].library.extend([krc; 7]);
    let mut cast_done = false;
    while let Step::Decision(req) = e.run() {
        if req.window == WindowLabel::MinionPhase && req.seat == SeatId(0) {
            let play = req
                .options
                .iter()
                .position(|c| matches!(c, Choice::Play { actor: Some(m), .. } if *m == s0_a))
                .expect("play KRC");
            e.choose(play);
            continue;
        }
        if req.window == WindowLabel::ReferendumPolling {
            let f_now = context::features(&e, SeatId(0));
            let at = |name: &str, rel: usize| {
                let pos = names.iter().position(|n| n == name).unwrap();
                f_now[pos * SLOTS + rel]
            };
            if req.seat == SeatId(0) && !cast_done {
                // Before any cast: Stanislava (4) locked by calling, +1 card
                // vote not yet cast; Anneke (3) + Edge (1) uncast -> margin 0.
                assert_eq!(at("ready_locked_votes", 0), 4.0 / 8.0);
                assert_eq!(at("caller_vote_margin", 0), 0.0);
                let cast = req
                    .options
                    .iter()
                    .position(|c| matches!(c, Choice::CastVotes { minion, favor: true } if *minion == s0_a))
                    .expect("Stanislava casts in favor");
                e.choose(cast);
                cast_done = true;
                continue;
            }
            if cast_done {
                // Stanislava's 4 votes are now in tally_diff (+4), so uncast
                // ready_locked_votes for seat 0 is 0 and margin is still 0.
                assert_eq!(at("ready_locked_votes", 0), 0.0);
                assert_eq!(at("caller_vote_margin", 0), 0.0);
                if req.seat == SeatId(1) {
                    if let Some(edge_cast) = req
                        .options
                        .iter()
                        .position(|c| matches!(c, Choice::CastEdge { favor: false }))
                    {
                        e.choose(edge_cast);
                        let Step::Decision(_) = e.run() else { break };
                        let f_edge = context::features(&e, SeatId(0));
                        let at_e = |name: &str, rel: usize| {
                            let pos = names.iter().position(|n| n == name).unwrap();
                            f_edge[pos * SLOTS + rel]
                        };
                        // Edge moved from uncast into tally_diff (+3): still 0.
                        assert_eq!(at_e("edge_vote", 1), 0.0);
                        assert_eq!(at_e("caller_vote_margin", 0), 0.0);
                        break;
                    }
                }
            }
        }
        let pass = req
            .options
            .iter()
            .position(|c| matches!(c, Choice::Pass))
            .unwrap_or(0);
        e.choose(pass);
    }
    assert!(cast_done, "reached ReferendumPolling and cast votes");
}

#[test]
fn star_features_report_max_vampire_and_public_uncontrolled_counters() {
    use zvtes::state::{find_library, CardInPlay, UncontrolledSlot};
    let mut e = Engine::bare(3);
    let star = e.add_minion(SeatId(0), find_card("Stanislava"), 9, false);
    let _small = e.add_minion(SeatId(0), find_card("Madison"), 6, false);
    let mut gear = CardInPlay::new(
        find_library("Heart of Nizchetus"),
        SeatId(0),
        Some(star),
        0,
    );
    gear.in_play = true;
    e.state.cards.push(gear);
    e.state.seats[1].uncontrolled.push(UncontrolledSlot {
        card: find_card("Anneke"),
        copy: Default::default(),
        counters: 7,
        banished: None,
    });
    // Viewing from seat 0 must still see seat 1's public uncontrolled counters.
    let f = context::features(&e, SeatId(0));
    let names = context::names();
    let idx = |name: &str, rel: usize| {
        let pos = names.iter().position(|n| n == name).unwrap();
        f[pos * SLOTS + rel]
    };
    assert_eq!(idx("max_ready_cap", 0), 11.0 / 11.0);
    assert_eq!(idx("max_ready_blood", 0), 9.0 / 11.0);
    assert_eq!(idx("max_ready_gear", 0), 1.0 / 4.0);
    assert_eq!(idx("uncontrolled_invested", 0), 0.0);
    assert_eq!(idx("uncontrolled_invested", 1), 7.0 / 11.0);
}
