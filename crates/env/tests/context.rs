//! Per-seat context (`zvtes_env::context`, DESIGN §5): discipline list
//! completeness, profile outcome counts, vote ledger, and star features in
//! `seat_features`.

#[path = "../../engine/tests/common/mod.rs"]
mod common;

use common::*;
use zvtes::game::Engine;
use zvtes::ids::SeatId;
use zvtes::profile::Count;
use zvtes::state::find_card;
use zvtes_env::context::{self, DISCIPLINES, LATE_DISCIPLINES, SEAT_CTX_LEN};

#[test]
fn all_pool_disciplines_are_in_seat_context() {
    let all: Vec<&str> = DISCIPLINES
        .iter()
        .chain(LATE_DISCIPLINES.iter())
        .copied()
        .collect();
    assert_eq!(all.len(), 29);
    for d in zvtes::state::disciplines() {
        assert!(
            all.contains(&d),
            "{d}: missing from context::DISCIPLINES / LATE_DISCIPLINES"
        );
    }
}

#[test]
fn a_bleed_counts_its_pool_and_a_block_that_lands() {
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

    let seen = context::seat_features(&e, SeatId(0));
    assert_eq!(seen.len(), 3);
    assert_eq!(seen[0].len(), SEAT_CTX_LEN);
    // PoolBled is Count::PoolBled (index 16) -> 53 + (16 - 7) = 62.
    let pool_bled_col = 53 + (Count::PoolBled as usize - 7);
    assert!(seen[0][pool_bled_col] > 0.0 && seen[1][pool_bled_col] == 0.0);
    // From seat 1's view, seat 0 sits two seats on (3 seats).
    assert_eq!(context::seat_features(&e, SeatId(1))[2], seen[0]);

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
    let s0_a = e.add_minion(SeatId(0), find_card("Stanislava"), 11, false);
    let s1_a = e.add_minion(SeatId(1), find_card("Anneke"), 10, false);
    e.state.minions[s1_a.index()].locked = true;
    e.state.seats[1].has_edge = true;
    let sf = context::seat_features(&e, SeatId(0));
    // Vote ledger slots in SEAT_CTX: 16=unlocked, 17=locked, 18=edge,
    // 19=margin.
    assert_eq!(sf[0][16], 4.0 / 8.0);
    assert_eq!(sf[0][17], 0.0);
    assert_eq!(sf[0][18], 0.0);
    assert_eq!(sf[0][19], 0.0);
    assert_eq!(sf[1][16], 0.0);
    assert_eq!(sf[1][17], 3.0 / 8.0);
    assert_eq!(sf[1][18], 1.0);
    assert_eq!(sf[1][19], 0.0);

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
            let sf_now = context::seat_features(&e, SeatId(0));
            if req.seat == SeatId(0) && !cast_done {
                assert_eq!(sf_now[0][17], 4.0 / 8.0);
                assert_eq!(sf_now[0][19], 0.0);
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
                assert_eq!(sf_now[0][17], 0.0);
                assert_eq!(sf_now[0][19], 0.0);
                if req.seat == SeatId(1) {
                    if let Some(edge_cast) = req
                        .options
                        .iter()
                        .position(|c| matches!(c, Choice::CastEdge { favor: false }))
                    {
                        e.choose(edge_cast);
                        let Step::Decision(_) = e.run() else { break };
                        let sf_edge = context::seat_features(&e, SeatId(0));
                        assert_eq!(sf_edge[1][18], 0.0);
                        assert_eq!(sf_edge[0][19], 0.0);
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
    let mut gear = CardInPlay::new(find_library("Heart of Nizchetus"), SeatId(0), Some(star), 0);
    gear.in_play = true;
    e.state.cards.push(gear);
    e.state.seats[1].uncontrolled.push(UncontrolledSlot {
        card: find_card("Anneke"),
        copy: Default::default(),
        counters: 7,
        banished: None,
    });
    // Viewing from seat 0 must still see seat 1's public uncontrolled counters.
    // Star slots in SEAT_CTX: 12=cap, 13=blood, 14=gear,
    // 15=uncontrolled_invested.
    let sf = context::seat_features(&e, SeatId(0));
    assert_eq!(sf[0][12], 11.0 / 11.0);
    assert_eq!(sf[0][13], 9.0 / 11.0);
    assert_eq!(sf[0][14], 1.0 / 4.0);
    assert_eq!(sf[0][15], 0.0);
    assert_eq!(sf[1][15], 7.0 / 11.0);
}

#[test]
fn unlock_drain_shares_burn_pool_per_gehenna_with_mech_upkeep() {
    use zvtes::state::{find_library, CardInPlay};
    use zvtes_env::{mech, obs};

    let wt_card = find_library("Watchtower: The Wolves Feed");
    let vm = mech::vocab_mech();
    assert_eq!(
        vm[(obs::V_LIBRARY + wt_card as i32) as usize][mech::M_CTRL_UPKEEP],
        1.0,
        "Watchtower: The Wolves Feed carries controller upkeep"
    );

    let mut e = Engine::bare(3);
    let mut wt = CardInPlay::new(wt_card, SeatId(0), None, 0);
    wt.in_play = true;
    e.state.cards.push(wt);
    assert_eq!(
        context::seat_unlock_drain(&e.state, SeatId(0)),
        1,
        "minimum 1 pool drain with 0 Gehenna cards in play"
    );
    assert_eq!(context::seat_unlock_drain(&e.state, SeatId(1)), 0);

    for name in ["Blood Trade", "Blood Weakens"] {
        let mut g = CardInPlay::new(find_library(name), SeatId(1), None, 0);
        g.in_play = true;
        e.state.cards.push(g);
    }
    assert_eq!(
        context::seat_unlock_drain(&e.state, SeatId(0)),
        2,
        "Watchtower drains 1 pool per Gehenna card in play"
    );
}
