//! Boundary tests for `Engine::combat_outcomes` (`B2`, docs/bot-v2.md §2):
//! exact combatants, blood deltas, and torpor flags on elided rushes, blocked
//! rushes, blocks, and zero outcomes on failed blocks or canceled actions.

use crate::common;

use common::*;
use zvtes::cards::Target;
use zvtes::decision::{ActionKind, Choice, WindowLabel};
use zvtes::game::{Engine, Step};
use zvtes::ids::SeatId;
use zvtes::state::find_library;

fn v(n: usize) -> u16 {
    fixture_vampire(|c| !c.imbued && c.capacity >= 6, n)
}

#[test]
fn elided_rush_action_card_records_exact_combat_outcome() {
    let mut e = Engine::bare(2);
    e.combat_outcomes = Some(Vec::new());
    let a = e.add_minion(SeatId(0), v(0), 4, false);
    let _spare = e.add_minion(SeatId(0), v(1), 4, false);
    let t = e.add_minion(SeatId(1), v(2), 0, false);
    e.state.minions[t.index()].locked = true;
    let rush = find_library("Bum's Rush");
    e.state.seats[0].hand.push(rush);
    e.state.seats[0].library.extend([rush; 7]);

    let req = until(&mut e, SeatId(0), WindowLabel::MinionPhase);
    let i = req
        .options
        .iter()
        .position(|c| matches!(c, Choice::Play { target: Target::Minion(m), .. } if *m == t))
        .expect("rush offered");
    e.choose(i);
    let _ = until(&mut e, SeatId(0), WindowLabel::MinionPhase);
    let out = e.combat_outcomes.as_ref().unwrap();
    assert_eq!(out.len(), 1, "exactly one closed combat");
    let o = out[0];
    assert_eq!(o.combatants, [a, t]);
    assert_eq!(o.blood_before, [4, 0]);
    assert_eq!(o.blood_after, [3, 0]);
    assert_eq!(o.down, [false, true], "target sent to torpor");
}

#[test]
fn blocked_rush_records_actual_blocker_not_target() {
    let mut e = Engine::bare(2);
    e.combat_outcomes = Some(Vec::new());
    let a = e.add_minion(SeatId(0), v(0), 5, false);
    let _spare = e.add_minion(SeatId(0), v(1), 4, false);
    let t = e.add_minion(SeatId(1), v(2), 6, false);
    let b = e.add_minion(SeatId(1), v(3), 3, false);
    e.state.minions[t.index()].locked = true;
    let rush = find_library("Bum's Rush");
    e.state.seats[0].hand.push(rush);
    e.state.seats[0].library.extend([rush; 7]);

    let req = until(&mut e, SeatId(0), WindowLabel::MinionPhase);
    let i = req
        .options
        .iter()
        .position(|c| matches!(c, Choice::Play { target: Target::Minion(m), .. } if *m == t))
        .expect("rush offered");
    e.choose(i);
    let req = until(&mut e, SeatId(1), WindowLabel::ActionBlock);
    let i = index_of(&req, Choice::DeclareBlock { minion: b });
    e.choose(i);
    let _ = until(&mut e, SeatId(0), WindowLabel::MinionPhase);
    let out = e.combat_outcomes.as_ref().unwrap();
    assert_eq!(out.len(), 1);
    assert_eq!(out[0].combatants, [a, b], "fought blocker, not rush target");
    assert_eq!(out[0].blood_before, [5, 3]);
    assert_eq!(out[0].blood_after, [4, 2]);
    assert_eq!(out[0].down, [false, false]);
}

#[test]
fn canceled_rush_records_zero_combats() {
    let mut e = Engine::bare(2);
    e.combat_outcomes = Some(Vec::new());
    let _a = e.add_minion(SeatId(0), v(0), 5, false);
    let _spare = e.add_minion(SeatId(0), v(1), 4, false);
    let t = e.add_minion(SeatId(1), v(2), 4, false);
    let rush = find_library("Bum's Rush");
    let di = find_library("Direct Intervention");
    e.state.seats[0].hand.push(rush);
    e.state.seats[0].library.extend([rush; 7]);
    e.state.seats[1].hand.push(di);
    e.state.seats[1].library.extend([di; 7]);

    let req = until(&mut e, SeatId(0), WindowLabel::MinionPhase);
    let i = req
        .options
        .iter()
        .position(|c| matches!(c, Choice::Play { target: Target::Minion(m), .. } if *m == t))
        .expect("rush offered");
    e.choose(i);
    let req = until(&mut e, SeatId(1), WindowLabel::CardAsPlayed);
    let i = req
        .options
        .iter()
        .position(|c| matches!(c, Choice::Play { .. }))
        .expect("DI offered");
    e.choose(i);
    let _ = until(&mut e, SeatId(0), WindowLabel::MinionPhase);
    assert!(
        e.combat_outcomes.as_ref().unwrap().is_empty(),
        "canceled rush emits no combat outcome"
    );
}

#[test]
fn failed_block_followed_by_other_blocker_records_only_actual_combatants() {
    let mut e = Engine::bare(2);
    e.combat_outcomes = Some(Vec::new());
    let a = e.add_minion(SeatId(0), v(0), 5, false);
    let _spare = e.add_minion(SeatId(0), v(1), 4, false);
    e.state.minions[a.index()].gained_levels.push("obf");
    let failed_b = e.add_minion(SeatId(1), v(2), 4, false);
    let real_b = e.add_minion(SeatId(1), v(3), 4, false);
    e.state.minions[real_b.index()].gained_levels.push("aus");
    let cloak = find_library("Cloak the Gathering");
    let enhanced = find_library("Enhanced Senses");
    e.state.seats[0].hand.push(cloak);
    e.state.seats[0].library.extend([cloak; 7]);
    e.state.seats[1].hand.push(enhanced);
    e.state.seats[1].library.extend([enhanced; 7]);

    let req = until(&mut e, SeatId(0), WindowLabel::MinionPhase);
    let i = index_of(
        &req,
        Choice::TakeAction {
            minion: a,
            action: ActionKind::Bleed,
            target: None,
        },
    );
    e.choose(i);
    let req = until(&mut e, SeatId(1), WindowLabel::ActionBlock);
    let i = index_of(&req, Choice::DeclareBlock { minion: failed_b });
    e.choose(i);
    let mut played_cloak = false;
    let mut declared_real = false;
    let mut played_enhanced = false;
    loop {
        match e.run() {
            Step::Over(_) => panic!("unexpected game over"),
            Step::Decision(req) => {
                if req.window == WindowLabel::MinionPhase && req.seat == SeatId(0) {
                    break;
                }
                if !played_cloak && req.seat == SeatId(0) && req.window == WindowLabel::ActionBlock
                {
                    if let Some(i) = req
                        .options
                        .iter()
                        .position(|c| matches!(c, Choice::Play { .. }))
                    {
                        played_cloak = true;
                        e.choose(i);
                        continue;
                    }
                }
                if played_cloak
                    && !declared_real
                    && req.seat == SeatId(1)
                    && req.window == WindowLabel::ActionBlock
                {
                    if let Some(i) = req
                        .options
                        .iter()
                        .position(|c| *c == Choice::DeclareBlock { minion: real_b })
                    {
                        declared_real = true;
                        e.choose(i);
                        continue;
                    }
                }
                if declared_real
                    && !played_enhanced
                    && req.seat == SeatId(1)
                    && req.window == WindowLabel::ActionBlock
                {
                    if let Some(i) = req.options.iter().position(
                        |c| matches!(c, Choice::Play { actor: Some(m), .. } if *m == real_b),
                    ) {
                        played_enhanced = true;
                        e.choose(i);
                        continue;
                    }
                }
                e.choose(fallback(&req));
            }
        }
    }
    assert!(played_cloak && declared_real && played_enhanced);
    let out = e.combat_outcomes.as_ref().unwrap();
    assert_eq!(out.len(), 1);
    assert_eq!(
        out[0].combatants,
        [a, real_b],
        "only actual combatants recorded"
    );
    assert_ne!(out[0].combatants[1], failed_b);
}
