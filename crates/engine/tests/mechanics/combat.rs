//! Slice 3 of the effects framework: combat (rulebook "Combat"; spec §4).
//! The card-less machine first — a block leads to one round of hand
//! strikes at close range — then the combat cards, step by step. Windows
//! with a single option are elided, so the scripts only stop where a real
//! decision exists.

use zvtes::actions::Outcome;
use zvtes::cards::{AbilitySource, StrikeKind, Target};
use zvtes::combat::{CombatNote, StrikeHit};
use zvtes::crypt::CRYPT;
use zvtes::decision::{ActionKind, Choice, WindowLabel};
use zvtes::game::Engine;
use zvtes::ids::{MinionId, SeatId};
use zvtes::state::{find_card, find_library, CardId, CardInPlay};

use crate::common;
use common::*;

/// 2 seats at seat 0's minion phase, turn 4. Seat 0: A (POT), B (CEL);
/// seat 1: X (FOR), Y (PRO). 4 blood each.
struct Table {
    e: Engine,
    a: MinionId,
    b: MinionId,
    x: MinionId,
    y: MinionId,
}

fn table() -> Table {
    let mut e = Engine::bare(2);
    let a = e.add_minion(SeatId(0), vampire_with("POT", 0), 4, false);
    let b = e.add_minion(SeatId(0), find_card("Farah Sarroub"), 4, false);
    let x = e.add_minion(SeatId(1), find_card("Monica Giovanni"), 4, false);
    let y = e.add_minion(SeatId(1), find_card("Crystal Lynn"), 4, false);
    e.state.turn = 4;
    Table { e, a, b, x, y }
}

/// Bleed with `acting`, blocked by `blocker`; every window up to the
/// block's combat elides with no cards in hand.
fn blocked_bleed(e: &mut Engine, acting: MinionId, blocker: MinionId) {
    pick(e, bleed(acting));
    pick(e, block(blocker));
}

// Rulebook "Combat": a block leads to one round at close range; with no
// cards, both minions hand strike for 1 (default strength), the blocker
// stays locked, and the action ended blocked.
#[test]
fn card_less_combat_is_one_round_of_hand_strikes() {
    let mut t = table();
    let e = &mut t.e;
    blocked_bleed(e, t.a, t.x);
    expect(e, SeatId(0), WindowLabel::MinionPhase);
    assert_eq!((blood(e, t.a), blood(e, t.x)), (3, 3));
    assert!(e.state.minions[t.x.index()].locked);
    assert!(e.state.minions[t.a.index()].locked);
    assert_eq!(e.last_outcome, Some(Outcome::Blocked));
    assert_eq!(e.state.seats[1].pool, 30);
}

// Rulebook "Damage Resolution": damage that cannot be mended wounds; the
// vampire goes to torpor and the combat ends.
#[test]
fn unmended_damage_sends_the_blocker_to_torpor() {
    let mut t = table();
    let e = &mut t.e;
    e.state.minions[t.x.index()].blood = 0;
    blocked_bleed(e, t.a, t.x);
    expect(e, SeatId(0), WindowLabel::MinionPhase);
    assert!(e.state.minions[t.x.index()].in_torpor);
    assert_eq!(blood(e, t.a), 3);
    let _ = (t.b, t.y);
}

// spec §2.1.1 — impulse-reset inside a combat step: the acting side has
// the first opportunity; after the opponent plays, the opportunity returns
// to the acting side at the same step, and the step closes on consecutive
// declines. Torn Signpost [POT] sets a strength of 3 (spec §4.4.1: replaces
// the base).
#[test]
fn combat_step_impulse_reset() {
    let mut t = table();
    let e = &mut t.e;
    let z = e.add_minion(SeatId(1), find_card("Octane"), 4, false);
    hand(e, 0, &["Torn Signpost"]);
    hand(e, 1, &["Torn Signpost"]);
    blocked_bleed(e, t.a, z);
    // Before range: seat 0 first, declines; seat 1 plays; back to seat 0.
    let req = expect(e, SeatId(0), WindowLabel::CombatBeforeRange);
    assert_eq!(plays(&req), vec![play(0, 0, t.a), play(0, 1, t.a)]);
    pick(e, Choice::Pass);
    expect(e, SeatId(1), WindowLabel::CombatBeforeRange);
    pick(e, play(0, 1, z));
    let req = expect(e, SeatId(0), WindowLabel::CombatBeforeRange);
    assert_eq!(plays(&req).len(), 2);
    pick(e, play(0, 1, t.a));
    // Both at strength 3, hand strikes: 3 damage each way.
    expect(e, SeatId(0), WindowLabel::MinionPhase);
    assert_eq!((blood(e, t.a), blood(e, z)), (1, 1));
}

// Rulebook "Determine Range": maneuvers alternate, a minion cannot
// maneuver twice in a row, the last uncanceled one sets the range. Hand
// strikes are ineffective at long range.
#[test]
fn maneuvers_alternate_and_long_range_voids_hand_strikes() {
    let mut t = table();
    let e = &mut t.e;
    let z = e.add_minion(SeatId(1), find_card("Asmin Kobane"), 4, false);
    hand(e, 0, &["Flash", "Flash"]);
    hand(e, 1, &["Flash"]);
    blocked_bleed(e, t.b, z);
    // Determine range: seat 0 maneuvers to long; it cannot maneuver again
    // until seat 1 does.
    pick(e, play(0, 0, t.b));
    // Seat 0's window elides (a second maneuver in a row is not offered).
    let req = expect(e, SeatId(1), WindowLabel::CombatDetermineRange);
    assert_eq!(plays(&req), vec![play(0, 0, z), play(0, 1, z)]);
    pick(e, play(0, 0, z)); // back to close
    let req = expect(e, SeatId(0), WindowLabel::CombatDetermineRange);
    assert_eq!(plays(&req), vec![play(0, 0, t.b), play(0, 1, t.b)]);
    pick(e, play(0, 0, t.b)); // long again; seat 1 has nothing left
    expect(e, SeatId(0), WindowLabel::MinionPhase);
    assert_eq!((blood(e, t.b), blood(e, z)), (4, 4));
}

// Rulebook "Strike Effects": a strike: combat ends resolves first and
// alone; Majesty [PRE] unlocks the vampire before combat ends.
#[test]
fn strike_combat_ends_resolves_first_and_unlocks() {
    let mut t = table();
    let e = &mut t.e;
    let z = e.add_minion(SeatId(1), vampire_with("PRE", 0), 4, false);
    hand(e, 1, &["Majesty"]);
    blocked_bleed(e, t.a, z);
    // Seat 0 hand strikes (elided); seat 1 chooses Majesty [PRE].
    pick(e, play(0, 1, z));
    expect(e, SeatId(0), WindowLabel::MinionPhase);
    assert_eq!((blood(e, t.a), blood(e, z)), (4, 3));
    assert!(!e.state.minions[z.index()].locked);
    assert_eq!(e.last_outcome, Some(Outcome::Blocked));
}

// Rulebook "Dodge": the dodging minion is protected from the opposing
// strike (Roundhouse [POT]: hand strike at +3).
#[test]
fn dodge_voids_the_opposing_strike() {
    let mut t = table();
    let e = &mut t.e;
    let z = e.add_minion(SeatId(1), find_card("Asmin Kobane"), 4, false);
    hand(e, 0, &["Roundhouse"]);
    hand(e, 1, &["Side Strike"]);
    blocked_bleed(e, t.a, z);
    // No additional strike before strikes (spec §4.3.5): Side Strike is
    // Z's dodge only.
    pick(e, play(0, 1, t.a));
    pick(e, play(0, 0, z));
    expect(e, SeatId(0), WindowLabel::MinionPhase);
    assert_eq!((blood(e, t.a), blood(e, z)), (4, 4));
}

// Hidden Strength: X is the blood cost, chosen at play (spec §3.1.1), up
// to the vampire's blood and possibly more than needed; prevents X+1. The
// card is not offered with no damage to prevent (the prevention window is
// elided for the undamaged side).
// Rulings: [LSJ 19970224]; [RTR 20041202] [PIB 20121202]; [LSJ 20001114] [LSJ 20030121]; [LSJ 20030502].
#[test]
fn hidden_strength_x_terms_and_prevention() {
    let mut t = table();
    let e = &mut t.e;
    hand(e, 1, &["Hidden Strength"]);
    hand(e, 0, &["Roundhouse"]);
    blocked_bleed(e, t.a, t.x);
    pick(e, play(0, 1, t.a)); // 4 damage
    let req = expect(e, SeatId(1), WindowLabel::CombatPrevention);
    assert_eq!(plays(&req), vec![play(0, 0, t.x), play(0, 1, t.x)]);
    pick(e, play(0, 0, t.x));
    let req = expect(e, SeatId(1), WindowLabel::PlayTerms);
    assert_eq!(req.options, (0..=4).map(set_x).collect::<Vec<_>>());
    pick(e, set_x(2)); // prevent 3 of 4, for 2 blood
                       // 1 damage left, nothing else to play: mended.
    expect(e, SeatId(0), WindowLabel::MinionPhase);
    assert_eq!(blood(e, t.x), 1);
    assert!(!e.state.minions[t.x.index()].in_torpor);
    assert_eq!(blood(e, t.a), 3);
}

// Rulebook "Aggravated damage" and Soak rulings: Soak cannot prevent
// aggravated damage, so it is not offered against Body Flare; the first
// aggravated point wounds, each further one burns 1 blood.
// Rulings: [LSJ 20040812-2] [PIB 20130327].
#[test]
fn soak_cannot_prevent_aggravated_damage() {
    let mut t = table();
    let e = &mut t.e;
    hand(e, 1, &["Soak"]);
    hand(e, 0, &["Body Flare"]);
    let p = e.add_minion(SeatId(0), vampire_with("PRO", 1), 4, false);
    blocked_bleed(e, p, t.x);
    pick(e, play(0, 0, p)); // 2 aggravated, 2 blood
    expect(e, SeatId(0), WindowLabel::MinionPhase);
    assert!(e.state.minions[t.x.index()].in_torpor);
    assert_eq!(blood(e, t.x), 3);
    assert_eq!(blood(e, p), 4 - 2 - 1);
}

// Rulebook "Additional Strikes": one limited source per round — after
// Blur [CEL] (2 additional strikes) Side Strike [CEL] is no longer
// offered; the extra pairs are the striker's alone. Additional strike
// cards only once the first pair is over (spec §4.3.5): nothing before
// strikes, nor before the first pair resolves.
#[test]
fn additional_strikes_limited_once_per_round() {
    let mut t = table();
    let e = &mut t.e;
    hand(e, 0, &["Blur", "Side Strike"]);
    blocked_bleed(e, t.b, t.x);
    // B's strike (Side Strike's dodge is the alternative), then the
    // additional-strike window: Blur [CEL].
    let req = expect(e, SeatId(0), WindowLabel::CombatStrike);
    assert_eq!(req.options, vec![Choice::HandStrike, play(1, 0, t.b)]);
    pick(e, Choice::HandStrike);
    let req = expect(e, SeatId(0), WindowLabel::CombatAdditionalStrikes);
    assert_eq!(plays(&req).len(), 3);
    pick(e, play(0, 1, t.b));
    // Side Strike [CEL] is masked out now (the window elides); two more
    // pairs in which B strikes alone (the dodge is its other choice) and
    // X has no strike.
    for _ in 0..2 {
        let req = expect(e, SeatId(0), WindowLabel::CombatStrike);
        assert_eq!(req.options, vec![Choice::HandStrike, play(0, 0, t.b)]);
        pick(e, Choice::HandStrike);
    }
    expect(e, SeatId(0), WindowLabel::MinionPhase);
    assert_eq!((blood(e, t.b), blood(e, t.x)), (4 - 1 - 1, 4 - 3));
}

// One additional-strike card at a time (spec §4.3.5): after Pursuit
// [CEL], Quickness is not offered until Pursuit's pair has resolved; then
// a new additional-strike window offers Quickness [CEL] (not against the
// limit), its [cel] mode masked (one limited source a round).
#[test]
fn additional_strike_cards_wait_for_the_previous_pair() {
    let mut t = table();
    let e = &mut t.e;
    hand(e, 0, &["Pursuit", "Quickness"]);
    blocked_bleed(e, t.b, t.x);
    pick(e, Choice::Pass); // no maneuver; hand strikes elide (the only strike)
    let req = expect(e, SeatId(0), WindowLabel::CombatAdditionalStrikes);
    assert_eq!(
        plays(&req),
        vec![play(0, 1, t.b), play(1, 0, t.b), play(1, 1, t.b)]
    );
    assert_eq!(blood(e, t.x), 4 - 1, "the first pair resolved");
    // Pursuit [CEL]: 1 additional strike. Its pair resolves before
    // anything else is offered: the next decision is a new window,
    // Quickness [CEL] alone.
    pick(e, play(0, 1, t.b));
    let req = expect(e, SeatId(0), WindowLabel::CombatAdditionalStrikes);
    assert_eq!(blood(e, t.x), 4 - 2, "Pursuit's pair resolved");
    assert_eq!(plays(&req), vec![play(0, 1, t.b)]);
    pick(e, play(0, 1, t.b)); // Quickness [CEL]
    expect(e, SeatId(0), WindowLabel::MinionPhase);
    assert_eq!((blood(e, t.b), blood(e, t.x)), (4 - 1, 4 - 3));
}

// Immortal Grapple [POT]: only hand strikes this round (Majesty masked
// out); the optional press continues to a second round, which is at close
// range with the determine range step skipped.
// Rulings: [RTR 19970630] [ANK 20180720].
#[test]
fn immortal_grapple_bars_non_hand_strikes_and_fixes_next_round_close() {
    let mut t = table();
    let e = &mut t.e;
    let z = e.add_minion(SeatId(1), find_card("Elisha Tucker"), 4, false); // cel PRE
    hand(e, 0, &["Immortal Grapple"]);
    hand(e, 1, &["Majesty", "Flash"]);
    e.state.minions[z.index()].blood = 6;
    blocked_bleed(e, t.a, z);
    expect(e, SeatId(1), WindowLabel::CombatDetermineRange);
    pick(e, Choice::Pass);
    pick(e, play(0, 1, t.a));
    // Z's strike choice elides: hands only (Majesty masked out).
    // Press step: A's banked press continues.
    let req = expect(e, SeatId(0), WindowLabel::CombatPress);
    assert_eq!(req.options, vec![Choice::Pass, Choice::UsePress]);
    pick(e, Choice::UsePress);
    // Z may press to end with Flash [cel]; it declines.
    let req = expect(e, SeatId(1), WindowLabel::CombatPress);
    assert_eq!(plays(&req), vec![play(1, 0, z)]);
    pick(e, Choice::Pass);
    // Round 2: no determine range step (Flash's maneuver would have been
    // offered there); Majesty is back.
    let req = expect(e, SeatId(1), WindowLabel::CombatStrike);
    assert_eq!(plays(&req), vec![play(0, 0, z), play(0, 1, z)]);
    pick(e, play(0, 1, z));
    expect(e, SeatId(0), WindowLabel::MinionPhase);
    assert_eq!((blood(e, t.a), blood(e, z)), (3, 6 - 1 - 1));
}

// Spec §4.9.1–4.9.2 — Telepathic Tracking [AUS] replaces the would-end
// event with a new round; the Form of Mist [PRO] after-combat continuation
// is lost when the combat continues.
// Rulings: [RTR 20020501] [LSJ 19980109] [ANK 20250613] [ANK 20250613-2];
// [RTR 20030519].
#[test]
fn would_end_replacement_loses_the_after_combat_rider() {
    let mut t = table();
    let e = &mut t.e;
    let p = e.add_minion(SeatId(0), vampire_with("PRO", 1), 4, false);
    let z = e.add_minion(SeatId(1), find_card("Monica Giovanni"), 4, false);
    hand(e, 0, &["Form of Mist"]);
    hand(e, 1, &["Telepathic Tracking"]);
    blocked_bleed(e, p, z);
    pick(e, play(0, 1, p)); // strike: combat ends
                            // End of round: seat 0 first (nothing), seat 1 plays the replacement.
    let req = expect(e, SeatId(1), WindowLabel::CombatEndOfRound);
    assert_eq!(plays(&req), vec![play(0, 1, z)]);
    pick(e, play(0, 1, z));
    // Round 2: hand strikes; no continuation offered after combat.
    expect(e, SeatId(0), WindowLabel::MinionPhase);
    assert_eq!((blood(e, p), blood(e, z)), (3, 4 - 1 - 1));
    assert_eq!(e.last_outcome, Some(Outcome::Blocked));
}

// spec §3.6.1 — continuation keeps the declines: on a hunt (undirected,
// +1 stealth) the prey declines and the predator blocks with intercept;
// after Form of Mist [PRO] the action continues with +1 stealth, the prey
// gets no new attempt although it could now reach the stealth, and the
// blocker unlocked with Cats' Guidance [ani] in the after-combat window.
// Rulings: [RTR 19980623] [LSJ 20040219] [ANK 20221130]; [ANK 20190116].
#[test]
fn continuation_keeps_declines() {
    let mut e = Engine::bare(3);
    let p = e.add_minion(SeatId(0), find_card("Crystal Lynn"), 4, false);
    let x = e.add_minion(SeatId(1), find_card("Ángel Guerrero"), 4, false);
    // A minion plays the same reaction once in an action (ANK 20190104):
    // two cards for each. Z has Animalism and Auspex.
    let z = e.add_minion(SeatId(2), find_card("Clara Hjortshøj"), 4, false);
    e.state.turn = 4;
    hand(&mut e, 0, &["Form of Mist"]);
    hand(&mut e, 1, &["Cats' Guidance", "Instinctive Reaction"]);
    hand(&mut e, 2, &["Enhanced Senses", "Cats' Guidance"]);
    pick(&mut e, action(p, ActionKind::Hunt));
    // Prey declines; predator attempts and reaches 1 intercept.
    let req = expect(&mut e, SeatId(1), WindowLabel::ActionBlock);
    assert!(req.options.contains(&block(x)));
    pick(&mut e, Choice::Pass);
    pick(&mut e, block(z));
    pick(&mut e, play(0, 0, z)); // Enhanced Senses [aus]
                                 // Combat: P plays Form of Mist [PRO].
    pick(&mut e, play(0, 1, p));
    // After combat: P may continue; Z may unlock (Cats' Guidance [ani]).
    let req = expect(&mut e, SeatId(0), WindowLabel::ActionAfterResolution);
    assert_eq!(req.options, vec![Choice::Pass, Choice::ContinueAction]);
    pick(&mut e, Choice::ContinueAction);
    let req = expect(&mut e, SeatId(2), WindowLabel::ActionAfterResolution);
    assert_eq!(plays(&req), vec![play(0, 0, z)]);
    pick(&mut e, play(0, 0, z));
    // Back in the block loop at stealth 2: the prey's decline stands (X
    // could reach 2 intercept, so a reset would offer the attempt), Z's
    // attempt cannot reach it (1 reachable), declined — the hunt resolves.
    loop {
        let req = request(&mut e);
        if e.last_outcome.is_some() {
            break;
        }
        assert!(
            !req.options.contains(&block(x)),
            "the prey got a new attempt: {:?}",
            req.options
        );
        if req.options.contains(&block(z)) {
            assert!(!e.block_can_reach(req.seat, z));
        }
        pick(&mut e, Choice::Pass);
    }
    assert!(!e.state.minions[z.index()].locked);
    assert_eq!(e.last_outcome, Some(Outcome::Successful));
    assert_eq!(blood(&e, p), 4 - 1 + 1);
}

// rules-qa 2.2 — `COMBAT_UNTIMED`: Claws of the Dead [pro] is offered at
// every impulse before the strike resolution it affects, including after
// both strikes are chosen (rulings), and not in the prevention window; the
// hand strike becomes aggravated.
// Rulings: [RTR 19960112].
#[test]
fn combat_untimed_deadline_precedes_step() {
    let mut t = table();
    let e = &mut t.e;
    let p = e.add_minion(SeatId(0), vampire_with("PRO", 1), 4, false);
    hand(e, 0, &["Claws of the Dead"]);
    hand(e, 1, &["Indomitability"]);
    blocked_bleed(e, p, t.x);
    for w in [
        WindowLabel::CombatBeforeRange,
        WindowLabel::CombatDetermineRange,
        WindowLabel::CombatBeforeStrikes,
    ] {
        let req = expect(e, SeatId(0), w);
        assert!(plays(&req).contains(&play(0, 0, p)), "{w:?}");
        // The [PRO] maneuver only in determine range.
        assert_eq!(
            plays(&req).contains(&play(0, 1, p)),
            w == WindowLabel::CombatDetermineRange
        );
        pick(e, Choice::Pass);
    }
    let req = expect(e, SeatId(0), WindowLabel::CombatBeforeResolution);
    assert_eq!(plays(&req), vec![play(0, 0, p)]);
    pick(e, play(0, 0, p));
    // Prevention on P (1 normal from X): nothing to play. On X: 1
    // aggravated — Indomitability can prevent it.
    let req = expect(e, SeatId(1), WindowLabel::CombatPrevention);
    assert_eq!(plays(&req), vec![play(0, 0, t.x), play(0, 1, t.x)]);
    pick(e, Choice::Pass);
    expect(e, SeatId(0), WindowLabel::MinionPhase);
    assert!(e.state.minions[t.x.index()].in_torpor);
    assert_eq!(blood(e, t.x), 4);
    assert_eq!(blood(e, p), 4 - 1 - 1);
}

// Taste of Vitae: at the end of the round, blood equal to what the
// opposing vampire lost to damage this round, capped by capacity.
#[test]
fn taste_of_vitae_gains_blood_lost_by_opponent() {
    let mut t = table();
    let e = &mut t.e;
    hand(e, 0, &["Roundhouse", "Taste of Vitae"]);
    hand(e, 1, &["Taste of Vitae"]);
    blocked_bleed(e, t.a, t.x);
    pick(e, play(0, 0, t.a)); // +2: 3 damage
    let req = expect(e, SeatId(0), WindowLabel::CombatEndOfRound);
    assert_eq!(plays(&req), vec![play(0, 0, t.a)]);
    pick(e, play(0, 0, t.a));
    pick(e, play(0, 0, t.x));
    expect(e, SeatId(0), WindowLabel::MinionPhase);
    let cap = e.state.capacity_of(t.a).unwrap();
    assert_eq!(blood(e, t.a), (4 - 1 + 3).min(cap));
    assert_eq!(blood(e, t.x), 4 - 3 + 1);
}

// Rulebook 2024 "End of Round": "after the press step", whether a press
// continues the combat or not — Taste of Vitae after a round that a press
// continued, then again after the next one (one a round).
#[test]
fn taste_of_vitae_after_a_round_a_press_continued() {
    let mut t = table();
    let e = &mut t.e;
    hand(
        e,
        0,
        &["Immortal Grapple", "Taste of Vitae", "Taste of Vitae"],
    );
    blocked_bleed(e, t.a, t.x);
    pick(e, play(0, 1, t.a)); // Immortal Grapple: a press
    let req = expect(e, SeatId(0), WindowLabel::CombatPress);
    assert_eq!(req.options, vec![Choice::Pass, Choice::UsePress]);
    pick(e, Choice::UsePress);
    let req = expect(e, SeatId(0), WindowLabel::CombatEndOfRound);
    assert_eq!(plays(&req), vec![play(0, 0, t.a)]);
    pick(e, play(0, 0, t.a));
    // Round 2, then its own end of round.
    let req = expect(e, SeatId(0), WindowLabel::CombatEndOfRound);
    assert_eq!(blood(e, t.a), 4 - 1 + 1 - 1);
    assert_eq!(plays(&req), vec![play(0, 0, t.a)]);
    pick(e, play(0, 0, t.a));
    expect(e, SeatId(0), WindowLabel::MinionPhase);
    assert_eq!((blood(e, t.a), blood(e, t.x)), (4, 4 - 1 - 1));
}

// Theft of Vitae [THA]: a ranged strike works at long range where the
// hand strike does not; stolen blood moves before damage is mended.
#[test]
fn ranged_steal_at_long_range() {
    let mut t = table();
    let e = &mut t.e;
    let z = e.add_minion(SeatId(0), find_card("Kassandra Tassaki"), 2, false); // CEL THA
    hand(e, 0, &["Flash", "Theft of Vitae"]);
    blocked_bleed(e, z, t.x);
    pick(e, play(0, 0, z)); // maneuver to long
    pick(e, play(0, 1, z)); // steal 2
    expect(e, SeatId(0), WindowLabel::MinionPhase);
    assert_eq!((blood(e, z), blood(e, t.x)), (4, 2));
}

// Rulebook "Leave Torpor": blocked, no combat — the blocking vampire may
// diablerise the acting vampire, and the blood hunt follows.
#[test]
fn blocked_leave_torpor_blocker_may_diablerise() {
    let mut t = table();
    let e = &mut t.e;
    let z = e.add_minion(SeatId(1), find_card("Ángel Guerrero"), 4, false);
    let tor = e.add_minion(SeatId(0), vampire_with("DOM", 0), 2, true);
    hand(e, 1, &["Cats' Guidance"]);
    pick(e, action(tor, ActionKind::LeaveTorpor));
    pick(e, block(z));
    pick(e, play(0, 1, z)); // +1 intercept
    let req = expect(e, SeatId(1), WindowLabel::TorporBlock);
    assert_eq!(req.options, vec![Choice::Pass, Choice::Diablerise]);
    pick(e, Choice::Diablerise);
    assert!(!e.state.minions[tor.index()].in_play);
    assert_eq!(blood(e, z), 6.min(e.state.capacity_of(z).unwrap()));
    // The blood hunt rotation starts at the diablerist's controller; the
    // hunt is inside the action (rules-qa 88.4), which ends blocked after it.
    expect(e, SeatId(1), WindowLabel::BloodHuntPolling);
    assert_eq!(e.last_outcome, None);
    while request(e).window == WindowLabel::BloodHuntPolling {
        pick(e, Choice::Pass);
    }
    assert_eq!(e.last_outcome, Some(Outcome::Blocked));
}

// Rulebook "Combat" / spec §4.1.3: only combat cards are playable during
// combat — a strike card's as-played window offers no wake to a locked
// vampire elsewhere (Eyes of Argus [AUS] lists CARD_AS_PLAYED), so the
// window elides.
#[test]
fn no_reaction_cards_during_combat() {
    let mut e = Engine::bare(3);
    let a = e.add_minion(SeatId(0), vampire_with("POT", 0), 4, false);
    let x = e.add_minion(SeatId(1), find_card("Monica Giovanni"), 4, false);
    let w = e.add_minion(SeatId(2), find_card("Monica Giovanni"), 4, false);
    e.state.minions[w.index()].locked = true;
    e.state.turn = 4;
    hand(&mut e, 0, &["Roundhouse"]);
    hand(&mut e, 2, &["Eyes of Argus"]);
    blocked_bleed(&mut e, a, x);
    // During the action the wake is offered to seat 2; it declines.
    while request(&mut e).window == WindowLabel::ActionBlock {
        expect(&mut e, SeatId(2), WindowLabel::ActionBlock);
        pick(&mut e, Choice::Pass);
    }
    pick(&mut e, play(0, 0, a));
    // No as-played wake for seat 2: its next offer is after resolution
    // (LSJ 20091123), declined; the rest of seat 0's turn elides.
    expect(&mut e, SeatId(2), WindowLabel::ActionAfterResolution);
    pick(&mut e, Choice::Pass);
    expect(&mut e, SeatId(1), WindowLabel::MinionPhase);
    assert!(e.state.minions[w.index()].locked);
    assert_eq!(blood(&e, x), 1);
}

// A strike is told with what it inflicts if it lands, before prevention,
// as its resolution reads it (protocol.md "combat": a strike's `n`): Torn
// Signpost [POT] sets a strength of 3, a hand strike for 3; the blocker's
// Femur of Toomler ("strength+1 aggravated damage") for 2, aggravated.
#[test]
fn a_strike_is_told_with_the_damage_it_inflicts() {
    let mut t = table();
    let e = &mut t.e;
    let z = e.add_minion(SeatId(1), find_card("Octane"), 4, false);
    let femur = find_library("Femur of Toomler");
    e.state
        .cards
        .push(CardInPlay::new(femur, SeatId(1), Some(z), 0));
    hand(e, 0, &["Torn Signpost"]);
    blocked_bleed(e, t.a, z);
    pick_when(e, play(0, 1, t.a));
    // The acting minion's hand strike declared, the blocker choosing.
    until(e, SeatId(1), WindowLabel::CombatStrike);
    let c = e.combat().expect("in combat");
    let hand_strike = c.sides[0].strike.expect("declared");
    let told = |i, k| c.strike_told(&e.state, e.action(), i, k);
    assert_eq!(
        told(0, hand_strike),
        Some(StrikeHit {
            n: 3,
            aggravated: false
        })
    );
    let weapon = StrikeKind::Melee {
        bonus: 1,
        aggravated: true,
    };
    assert_eq!(
        told(1, weapon),
        Some(StrikeHit {
            n: 2,
            aggravated: true
        })
    );
}

// Sculpt the Flesh [pro]: "Strike: hand strike, aggravated": told
// aggravated before it resolves, and still as resolved (the strikes' note,
// taken before resolving clears the strike's riders).
#[test]
fn an_aggravated_hand_strike_is_told_aggravated() {
    let mut e = Engine::bare(2);
    // A plain Tzimisce with Protean (Sculpt the Flesh's clan).
    let tzimisce = CRYPT
        .iter()
        .enumerate()
        .find(|(i, c)| {
            c.clan == "Tzimisce"
                && c.disciplines.contains(&"pro")
                && zvtes::cards::vampire(*i as u16).is_none()
        })
        .map(|(i, _)| i as u16)
        .expect("a Tzimisce with Protean");
    let a = e.add_minion(SeatId(0), tzimisce, 5, false);
    e.add_minion(SeatId(0), plain("Ventrue", 0), 5, false);
    let b = e.add_minion(SeatId(1), plain("Brujah", 0), 5, false);
    let femur = find_library("Femur of Toomler");
    e.state
        .cards
        .push(CardInPlay::new(femur, SeatId(1), Some(b), 0));
    hand(&mut e, 0, &["Sculpt the Flesh"]);
    blocked_bleed(&mut e, a, b);
    pick_when(&mut e, play(0, 0, a));
    until(&mut e, SeatId(1), WindowLabel::CombatStrike);
    let c = e.combat().expect("in combat");
    let k = c.sides[0].strike.expect("declared");
    let sculpt = Some(StrikeHit {
        n: 1,
        aggravated: true,
    });
    assert_eq!(c.strike_told(&e.state, e.action(), 0, k), sculpt);
    e.notes = Some(Vec::new());
    until(&mut e, SeatId(0), WindowLabel::MinionPhase);
    let notes = noted_combats(&mut e);
    let told = notes.iter().find_map(|n| match n {
        CombatNote::Strikes { told, .. } => Some(told[0]),
        _ => None,
    });
    assert_eq!(told, Some(sculpt));
}

// The strikes' note keeps the strike's damage apart from the rest (a
// player tells what strike-only prevention covers): Carrion Crows' 1
// environmental damage beside a hand strike's 1.
#[test]
fn the_strike_damage_is_noted_apart_from_environmental_damage() {
    let mut t = table();
    let e = &mut t.e;
    let k = e.add_minion(SeatId(0), find_card("Keegan"), 5, false);
    hand(e, 0, &["Carrion Crows"]);
    e.notes = Some(Vec::new());
    blocked_bleed(e, k, t.x);
    pick_when(e, play(0, 0, k));
    until(e, SeatId(0), WindowLabel::MinionPhase);
    let notes = noted_combats(e);
    let strikes = notes
        .iter()
        .find_map(|n| match n {
            CombatNote::Strikes {
                damage,
                strike_damage,
                ..
            } => Some((damage[0], strike_damage[0])),
            _ => None,
        })
        .expect("the strikes noted");
    assert_eq!(strikes, (2, 1));
}

// [ANK 20250716] [PIB 20150915] "after combat" and "after block resolution"
// share the single `ActionAfterResolution` window: Freak Drive [FOR] and
// Cats' Guidance [ani] / Extortion [ser] can be ordered freely under normal
// sequencing (acting Methuselah first, or passing and playing after the
// blocker's reactions).
#[test]
fn after_resolution_orders_freak_drive_and_blocker_reactions_freely() {
    for freak_first in [true, false] {
        let mut e = Engine::bare(2);
        let a = e.add_minion(SeatId(0), vampire_with("FOR", 0), 4, false);
        e.add_minion(SeatId(0), plain("Brujah", 0), 4, false);
        let x = e.add_minion(SeatId(1), plain("Ventrue", 0), 4, false);
        e.state.minions[x.index()].gained_levels = vec!["ani", "ser"];
        e.state.turn = 4;
        hand(&mut e, 0, &["Freak Drive"]);
        hand(&mut e, 1, &["Cats' Guidance", "Extortion"]);
        blocked_bleed(&mut e, a, x);
        // Acting Methuselah gets priority first in ActionAfterResolution.
        let req = expect(&mut e, SeatId(0), WindowLabel::ActionAfterResolution);
        assert!(req.options.contains(&play(0, 1, a)), "Freak Drive [FOR]");
        if freak_first {
            pick(&mut e, play(0, 1, a));
            // Blocker plays Cats' Guidance and Extortion in the same window.
            let req = expect(&mut e, SeatId(1), WindowLabel::ActionAfterResolution);
            assert!(req.options.contains(&play(0, 0, x)), "Cats' Guidance");
            assert!(req.options.contains(&play(1, 0, x)), "Extortion");
            pick(&mut e, play(0, 0, x));
            let req = expect(&mut e, SeatId(1), WindowLabel::ActionAfterResolution);
            assert!(req.options.contains(&play(0, 0, x)), "Extortion");
            pick(&mut e, play(0, 0, x));
        } else {
            pick(&mut e, Choice::Pass);
            let req = expect(&mut e, SeatId(1), WindowLabel::ActionAfterResolution);
            assert!(req.options.contains(&play(0, 0, x)));
            assert!(req.options.contains(&play(1, 0, x)));
            pick(&mut e, play(1, 0, x)); // Extortion [ser]
            let req = expect(&mut e, SeatId(0), WindowLabel::ActionAfterResolution);
            assert!(
                req.options.contains(&play(0, 1, a)),
                "Freak Drive after Extortion"
            );
            pick(&mut e, play(0, 1, a));
            let req = expect(&mut e, SeatId(1), WindowLabel::ActionAfterResolution);
            assert!(
                req.options.contains(&play(0, 0, x)),
                "Cats' Guidance after Freak Drive"
            );
            pick(&mut e, play(0, 0, x));
        }
        expect(&mut e, SeatId(0), WindowLabel::MinionPhase);
        assert!(!e.state.minions[a.index()].locked, "Freak Drive unlocked a");
        assert!(
            !e.state.minions[x.index()].locked,
            "Cats' Guidance unlocked x"
        );
        assert!(
            e.state
                .cards
                .iter()
                .any(|c| c.in_play && c.host == Some(a) && c.card == find_library("Extortion")),
            "Extortion attached to a"
        );
    }
}

// [ANK 20230314] [ANK 20250716] After a successful rush combat, Bravo /
// Freak Drive / Monster / Provision of the Silsila share
// ActionAfterResolution and order freely; Bravo does not fire on a fizzled
// rush.
#[test]
fn after_resolution_orders_rush_effects_and_bars_bravo_on_fizzle() {
    // 1. Bravo gains 1 blood first so an empty rusher can pay Freak Drive
    // [for].
    let mut e = Engine::bare(2);
    let a = e.add_minion(SeatId(0), vampire_with("for", 0), 1, false);
    e.add_minion(SeatId(0), plain("Brujah", 0), 4, false);
    let z = e.add_minion(SeatId(1), plain("Ventrue", 0), 4, false);
    e.state.turn = 4;
    let bravo = CardId(e.state.cards.len() as u32);
    e.state.cards.push(CardInPlay::new(
        find_library("Bravo"),
        SeatId(0),
        Some(a),
        0,
    ));
    // Sport Bike on z so a's mandatory hunt stops at ActionBlock.
    e.state.cards.push(CardInPlay::new(
        find_library("Sport Bike"),
        SeatId(1),
        Some(z),
        0,
    ));
    hand(&mut e, 0, &["Bum's Rush", "Freak Drive"]);
    pick(
        &mut e,
        Choice::Play {
            card: 0,
            mode: 0,
            actor: Some(a),
            target: Target::Minion(z),
        },
    );
    pick(&mut e, Choice::Pass);
    // Hand strike drops a to 0 blood: Freak Drive [for] is unaffordable until
    // Bravo adds 1 blood in the same ActionAfterResolution window.
    let req = until(&mut e, SeatId(0), WindowLabel::ActionAfterResolution);
    assert_eq!(blood(&e, a), 0);
    let bravo_use = Choice::UseAbility {
        source: AbilitySource::Card(bravo),
        ability: 0,
        actor: None,
        target: Target::None,
    };
    assert!(req.options.contains(&bravo_use));
    assert!(
        !req.options.contains(&play(0, 0, a)),
        "0 blood before Bravo"
    );
    pick(&mut e, bravo_use);
    let req = expect(&mut e, SeatId(0), WindowLabel::ActionAfterResolution);
    assert_eq!(blood(&e, a), 1);
    assert!(
        req.options.contains(&play(0, 0, a)),
        "Freak Drive after Bravo"
    );
    pick(&mut e, play(0, 0, a));
    // Freak Drive unlocked a at 0 blood, so a immediately takes its mandatory
    // hunt (stopping at z's block window).
    expect(&mut e, SeatId(1), WindowLabel::ActionBlock);
    assert_eq!(
        e.action().map(|act| (act.acting, act.kind)),
        Some((a, ActionKind::Hunt))
    );

    // 2. Monster and Provision of the Silsila order freely (Provision refills
    // an empty Banu Haqim so Monster can burn 1 blood to unlock).
    let mut e = Engine::bare(2);
    let assamite = CRYPT
        .iter()
        .position(|c| c.clan == "Banu Haqim" && c.capacity >= 5)
        .unwrap() as u16;
    let a = e.add_minion(SeatId(0), assamite, 1, false);
    e.add_minion(SeatId(0), plain("Brujah", 0), 4, false);
    let z = e.add_minion(SeatId(1), plain("Ventrue", 0), 0, false);
    e.state.turn = 4;
    let monster = CardId(e.state.cards.len() as u32);
    e.state.cards.push(CardInPlay::new(
        find_library("Monster"),
        SeatId(0),
        Some(a),
        0,
    ));
    let pc = CardId(e.state.cards.len() as u32);
    e.state.cards.push(CardInPlay::new(
        find_library("Priority Contract"),
        SeatId(0),
        Some(z),
        0,
    ));
    e.state.cards[pc.index()].chosen = vec![a];
    hand(&mut e, 0, &["Bum's Rush", "Provision of the Silsila"]);
    pick(
        &mut e,
        Choice::Play {
            card: 0,
            mode: 0,
            actor: Some(a),
            target: Target::Minion(z),
        },
    );
    pick(&mut e, Choice::Pass); // z declines to block
    let req = until(&mut e, SeatId(0), WindowLabel::ActionAfterResolution);
    assert!(e.state.minions[z.index()].in_torpor);
    assert_eq!(blood(&e, a), 0);
    let monster_use = Choice::UseAbility {
        source: AbilitySource::Card(monster),
        ability: 0,
        actor: None,
        target: Target::None,
    };
    assert!(
        !req.options.contains(&monster_use),
        "0 blood before Provision"
    );
    pick(&mut e, play(0, 0, a)); // Provision of the Silsila
    let req = expect(&mut e, SeatId(0), WindowLabel::ActionAfterResolution);
    assert!(
        req.options.contains(&monster_use),
        "Monster after Provision"
    );
    pick(&mut e, monster_use);
    expect(&mut e, SeatId(0), WindowLabel::MinionPhase);
    assert!(!e.state.minions[a.index()].locked);

    // 3. Fizzled rush (target unlocked before Fleetness [CEL] resolves): Bravo
    // is not offered.
    let mut e = Engine::bare(2);
    let a = e.add_minion(SeatId(0), vampire_with("CEL", 0), 4, false);
    e.add_minion(SeatId(0), plain("Brujah", 0), 4, false);
    let z = e.add_minion(SeatId(1), plain("Ventrue", 0), 4, false);
    e.add_minion(SeatId(1), plain("Ventrue", 1), 4, false);
    e.state.minions[z.index()].locked = true;
    e.state.turn = 4;
    e.state.cards.push(CardInPlay::new(
        find_library("Bravo"),
        SeatId(0),
        Some(a),
        0,
    ));
    hand(&mut e, 0, &["Fleetness"]);
    pick(
        &mut e,
        Choice::Play {
            card: 0,
            mode: 1,
            actor: Some(a),
            target: Target::Minion(z),
        },
    );
    expect(&mut e, SeatId(1), WindowLabel::ActionBlock);
    e.state.minions[z.index()].locked = false;
    pick(&mut e, Choice::Pass); // decline block so Fleetness resolves and fizzles
    expect(&mut e, SeatId(0), WindowLabel::MinionPhase);
    assert_eq!(e.last_outcome, Some(Outcome::Fizzled));
    assert_eq!(blood(&e, a), 4, "Bravo did not fire on a fizzled rush");
}

// [ANK 20251201] Form of Mist [PRO] + Freak Drive [FOR] share
// ActionAfterResolution (Freak Drive may be played before continuing), and
// Torrent [CEL]'s mandatory continuation runs without forcing Daring the
// Dawn's damage prematurely.
#[test]
fn after_resolution_continuations_interact_cleanly_with_after_resolution_cards() {
    // 1. Form of Mist [PRO] + Freak Drive [FOR]: Freak Drive before continuing.
    let mut e = Engine::bare(2);
    let a = e.add_minion(SeatId(0), vampire_with("PRO", 0), 4, false);
    e.state.minions[a.index()].gained_levels = vec!["for", "for"];
    e.add_minion(SeatId(0), plain("Brujah", 0), 4, false);
    let x = e.add_minion(SeatId(1), plain("Ventrue", 0), 4, false);
    e.state.minions[x.index()].gained_levels = vec!["ani"];
    e.state.turn = 4;
    hand(&mut e, 0, &["Form of Mist", "Freak Drive"]);
    hand(&mut e, 1, &["Cats' Guidance"]);
    blocked_bleed(&mut e, a, x);
    pick_when(&mut e, play(0, 1, a)); // Form of Mist [PRO]
    let req = expect(&mut e, SeatId(0), WindowLabel::ActionAfterResolution);
    assert!(req.options.contains(&Choice::ContinueAction));
    assert!(req.options.contains(&play(0, 1, a)), "Freak Drive [FOR]");
    pick(&mut e, play(0, 1, a)); // Freak Drive [FOR] first
    let req = expect(&mut e, SeatId(0), WindowLabel::ActionAfterResolution);
    assert!(req.options.contains(&Choice::ContinueAction));
    pick(&mut e, Choice::ContinueAction);
    let req = expect(&mut e, SeatId(1), WindowLabel::ActionAfterResolution);
    assert!(req.options.contains(&play(0, 0, x)), "Cats' Guidance");
    pick(&mut e, play(0, 0, x));
    // Bleed continues and lands (x cannot reach stealth 2); a stays unlocked.
    until(&mut e, SeatId(0), WindowLabel::MinionPhase);
    assert_eq!(e.last_outcome, Some(Outcome::Successful));
    assert_eq!(e.state.seats[1].pool, 29);
    assert!(!e.state.minions[a.index()].locked);

    // 2. Torrent [CEL] + Daring the Dawn: mandatory continuation runs before
    // Daring the Dawn inflicts its after-resolution aggravated damage.
    let mut e = Engine::bare(2);
    let a = e.add_minion(SeatId(0), vampire_with("CEL", 0), 4, false);
    e.state.minions[a.index()].gained_levels = vec!["for", "for"];
    e.add_minion(SeatId(0), plain("Brujah", 0), 4, false);
    let ally = e.add_ally(SeatId(1), find_library("Carlton Van Wyk"));
    e.state.turn = 4;
    hand(&mut e, 0, &["Daring the Dawn", "Torrent"]);
    pick(&mut e, bleed(a));
    pick(&mut e, play(0, 1, a)); // Daring the Dawn [FOR]
    pick_when(&mut e, block(ally));
    pick_when(&mut e, play(0, 1, a)); // Torrent [CEL]
    until(&mut e, SeatId(0), WindowLabel::MinionPhase);
    assert_eq!(e.last_outcome, Some(Outcome::Successful));
    assert_eq!(e.state.seats[1].pool, 29, "continued bleed landed");
    assert!(
        e.state.minions[a.index()].in_torpor,
        "Daring the Dawn damage after resolution"
    );
}

// [ANK 20221202] [LSJ 19980109] Non-combat combat-starters (Hidden Lurker,
// Fast Reaction, Marie-Pierre) share ActionAfterResolution, enter combat
// immediately on play (blocking Cats' Guidance until after that combat and
// dropping unused continuations), and reopen ActionAfterResolution afterward.
#[test]
fn after_resolution_combat_starters_enter_combat_immediately() {
    // 1. Hidden Lurker played first by acting Methuselah enters combat at once;
    // defender's Cats' Guidance waits until after Hidden Lurker's combat.
    let mut e = Engine::bare(2);
    let a = e.add_minion(SeatId(0), plain("Brujah", 0), 4, false);
    let l = e.add_minion(SeatId(0), vampire_with("obf", 0), 4, false);
    e.add_minion(SeatId(0), plain("Brujah", 1), 4, false);
    let x = e.add_minion(SeatId(1), plain("Ventrue", 0), 4, false);
    e.state.minions[x.index()].gained_levels = vec!["ani"];
    e.state.turn = 4;
    hand(&mut e, 0, &["Hidden Lurker"]);
    hand(&mut e, 1, &["Cats' Guidance"]);
    blocked_bleed(&mut e, a, x);
    let req = expect(&mut e, SeatId(0), WindowLabel::ActionAfterResolution);
    let lurk = play(0, 0, l);
    assert!(req.options.contains(&lurk));
    pick(&mut e, lurk);
    // Combat entered immediately; Cats' Guidance is offered only after it ends.
    let req = expect(&mut e, SeatId(1), WindowLabel::ActionAfterResolution);
    assert_eq!(blood(&e, x), 4 - 2, "Hidden Lurker's combat already fought");
    assert!(
        req.options.contains(&play(0, 0, x)),
        "Cats' Guidance after Lurker"
    );
    pick(&mut e, play(0, 0, x));
    expect(&mut e, SeatId(0), WindowLabel::MinionPhase);
    assert!(!e.state.minions[x.index()].locked);

    // 2. Fast Reaction enters combat immediately and drops an unused Form of
    // Mist continuation (LSJ 19980109).
    let mut e = Engine::bare(2);
    let a = e.add_minion(SeatId(0), vampire_with("PRO", 0), 4, false);
    e.add_minion(SeatId(0), plain("Brujah", 0), 4, false);
    let x = e.add_minion(SeatId(1), plain("Ventrue", 0), 4, false);
    let v = e.add_minion(SeatId(1), vampire_with("aus", 0), 4, false);
    e.state.turn = 4;
    hand(&mut e, 0, &["Form of Mist"]);
    hand(&mut e, 1, &["Fast Reaction"]);
    blocked_bleed(&mut e, a, x);
    pick_when(&mut e, play(0, 1, a)); // Form of Mist [PRO]
    let req = expect(&mut e, SeatId(0), WindowLabel::ActionAfterResolution);
    assert!(req.options.contains(&Choice::ContinueAction));
    pick(&mut e, Choice::Pass); // leave continuation unused
    expect(&mut e, SeatId(1), WindowLabel::ActionAfterResolution);
    pick(&mut e, play(0, 0, v));
    // Fast Reaction enters combat immediately, drops continuation, ends
    // blocked.
    expect(&mut e, SeatId(0), WindowLabel::MinionPhase);
    assert_eq!(e.last_outcome, Some(Outcome::Blocked));
    assert_eq!(blood(&e, a), 4 - 1, "Fast Reaction's combat fought");
    assert_eq!(
        e.state.seats[1].pool, 30,
        "no continuation after Fast Reaction"
    );

    // 3. Marie-Pierre shares ActionAfterResolution (ANK 20221202): acting
    // Methuselah enters her combat first, delaying Cats' Guidance until after.
    let mut e = Engine::bare(2);
    let s = e.add_minion(SeatId(0), plain("Samedi", 0), 4, false);
    let mp = e.add_minion(SeatId(0), find_card("Marie-Pierre"), 4, false);
    e.add_minion(SeatId(0), plain("Brujah", 0), 4, false);
    let x = e.add_minion(SeatId(1), plain("Ventrue", 0), 4, false);
    e.state.minions[x.index()].gained_levels = vec!["ani"];
    e.state.turn = 4;
    hand(&mut e, 1, &["Cats' Guidance"]);
    blocked_bleed(&mut e, s, x);
    let req = expect(&mut e, SeatId(0), WindowLabel::ActionAfterResolution);
    let mp_use = Choice::UseAbility {
        source: AbilitySource::Vampire(mp),
        ability: 0,
        actor: None,
        target: Target::None,
    };
    assert!(req.options.contains(&mp_use));
    pick(&mut e, mp_use);
    let req = expect(&mut e, SeatId(1), WindowLabel::ActionAfterResolution);
    assert_eq!(blood(&e, x), 4 - 2, "Marie-Pierre's combat already fought");
    assert!(
        req.options.contains(&play(0, 0, x)),
        "Cats' Guidance after Marie-Pierre"
    );
    pick(&mut e, play(0, 0, x));
    expect(&mut e, SeatId(0), WindowLabel::MinionPhase);
    assert!(!e.state.minions[x.index()].locked);
}

// Regression: Follow the Blood passing through CardAsPlayed (when a cancel is
// held and declined) must still enter and fight its combat rather than
// restoring Flow::Action.
#[test]
fn follow_the_blood_fights_after_card_as_played_window() {
    let mut e = Engine::bare(3);
    let h = e.add_minion(SeatId(0), plain("Brujah", 0), 2, false);
    e.add_minion(SeatId(0), plain("Brujah", 1), 4, false);
    let b = e.add_minion(SeatId(1), find_card("Nails"), 4, false);
    e.add_minion(SeatId(2), plain("Ventrue", 0), 4, false);
    e.state.turn = 4;
    hand(&mut e, 1, &["Follow the Blood"]);
    hand(&mut e, 2, &["Direct Intervention"]);
    pick(&mut e, action(h, ActionKind::Hunt));
    pick_when(&mut e, play(0, 0, b)); // Follow the Blood (maneuver mode)
    expect(&mut e, SeatId(2), WindowLabel::CardAsPlayed);
    pick(&mut e, Choice::Pass);
    // Combat starts and runs (Nails has optional maneuver at determine range).
    let req = expect(&mut e, SeatId(1), WindowLabel::CombatDetermineRange);
    assert!(req.options.contains(&Choice::UseManeuver));
    pick(&mut e, Choice::Pass);
    expect(&mut e, SeatId(0), WindowLabel::MinionPhase);
    assert_eq!(
        blood(&e, h),
        2 + 1 - 1,
        "hunted (+1) then fought Nails (-1)"
    );
    assert_eq!(blood(&e, b), 4 - 1, "Nails took h's hand strike");
}

// Regression: Pocket Out of Time [TEM] is not offered in ActionAfterResolution
// after an unblocked action with no combat, and Bravo does not fire when a
// rush succeeds without entering combat.
#[test]
fn pocket_out_of_time_and_bravo_require_a_combat_in_after_resolution() {
    // 1. Unblocked bleed: Pocket Out of Time [TEM] not offered after
    // resolution.
    let mut e = Engine::bare(2);
    let a = e.add_minion(SeatId(0), plain("Brujah", 0), 4, false);
    e.state.minions[a.index()].gained_levels = vec!["tem", "tem"];
    e.add_minion(SeatId(0), plain("Brujah", 1), 4, false);
    e.add_minion(SeatId(1), plain("Ventrue", 0), 4, false);
    e.state.turn = 4;
    hand(&mut e, 0, &["Pocket Out of Time"]);
    pick(&mut e, bleed(a));
    // Decline pre-combat play and ActionBlocksDeclined; prey declines block;
    // bleed resolves with no combat so ActionAfterResolution elides to
    // MinionPhase.
    let req = expect(&mut e, SeatId(0), WindowLabel::ActionBlock);
    assert!(req.options.contains(&play(0, 2, a)));
    pick(&mut e, Choice::Pass);
    pick(&mut e, Choice::Pass);
    expect(&mut e, SeatId(0), WindowLabel::ActionBlocksDeclined);
    pick(&mut e, Choice::Pass);
    expect(&mut e, SeatId(0), WindowLabel::MinionPhase);
    assert_eq!(e.last_outcome, Some(Outcome::Successful));
    assert_eq!(e.state.seats[0].hand.len(), 1);

    // 2. Rush succeeding without entering combat (sworn apart before
    // resolution): Bravo is not offered.
    let mut e = Engine::bare(2);
    let a = e.add_minion(SeatId(0), plain("Brujah", 0), 4, false);
    e.add_minion(SeatId(0), plain("Brujah", 1), 4, false);
    let z = e.add_minion(SeatId(1), plain("Ventrue", 0), 4, false);
    e.state.turn = 4;
    e.state.cards.push(CardInPlay::new(
        find_library("Bravo"),
        SeatId(0),
        Some(a),
        0,
    ));
    hand(&mut e, 0, &["Bum's Rush"]);
    pick(
        &mut e,
        Choice::Play {
            card: 0,
            mode: 0,
            actor: Some(a),
            target: Target::Minion(z),
        },
    );
    expect(&mut e, SeatId(1), WindowLabel::ActionBlock);
    e.state.minions[a.index()].oaths.0.push((z, 2));
    pick(&mut e, Choice::Pass);
    expect(&mut e, SeatId(0), WindowLabel::MinionPhase);
    assert_eq!(e.last_outcome, Some(Outcome::Successful));
    assert_eq!(blood(&e, a), 4, "Bravo did not fire without a combat");
}

// Regression: Forward Momentum and WMRH Talk Radio do not fire prematurely on
// a blocked action that continues as if unblocked (ANK 20230319).
#[test]
fn continuations_do_not_trigger_momentum_or_wmrh_prematurely() {
    // 1. Forward Momentum on a blocked bleed continued with Form of Mist [PRO]
    // and then succeeding: gains +1 counter (never -1 from the block).
    let mut e = Engine::bare(2);
    let a = e.add_minion(SeatId(0), vampire_with("PRO", 0), 4, false);
    e.add_minion(SeatId(0), plain("Brujah", 0), 4, false);
    let x = e.add_minion(SeatId(1), plain("Ventrue", 0), 4, false);
    e.state.turn = 4;
    e.state.minions[a.index()].sect_override = Some(zvtes::crypt::Sect::Sabbat);
    e.state.minions[a.index()].path_override = Some("Cathari");
    let fm = CardId(e.state.cards.len() as u32);
    e.state.cards.push(CardInPlay::new(
        find_library("Forward Momentum"),
        SeatId(0),
        None,
        0,
    ));
    e.state.cards[fm.index()].counters = 2;
    hand(&mut e, 0, &["Form of Mist"]);
    blocked_bleed(&mut e, a, x);
    pick_when(&mut e, play(0, 1, a));
    pick_when(&mut e, Choice::ContinueAction);
    until(&mut e, SeatId(0), WindowLabel::MinionPhase);
    assert_eq!(e.last_outcome, Some(Outcome::Successful));
    assert_eq!(
        e.state.cards[fm.index()].counters,
        3,
        "+1, no -1 from block"
    );

    // 2. WMRH Talk Radio: minion given +1 intercept has its first attempt
    // fail (locked out, unbarred), x blocks, action continues with Form of
    // Mist [PRO], then woken y blocks the continued action -> no pool burned
    // (ANK 20230319).
    let mut e = Engine::bare(2);
    let a = e.add_minion(SeatId(0), vampire_with("PRO", 0), 4, false);
    e.add_minion(SeatId(0), plain("Brujah", 0), 4, false);
    let x = e.add_minion(SeatId(1), plain("Ventrue", 0), 4, false);
    let y = e.add_minion(SeatId(1), plain("Ventrue", 1), 4, false);
    e.state.minions[x.index()].gained_levels = vec!["aus"];
    e.state.minions[y.index()].gained_levels = vec!["aus"];
    e.state.turn = 4;
    let wmrh = in_play(&mut e, 1, "WMRH Talk Radio", None);
    in_play(&mut e, 1, "Sport Bike", Some(x));
    in_play(&mut e, 1, "Bowl of Convergence", Some(x));
    in_play(&mut e, 1, "Sport Bike", Some(y));
    hand(&mut e, 0, &["Earth Control", "Form of Mist"]);
    hand(
        &mut e,
        1,
        &["Wake with Evening's Freshness", "Enhanced Senses"],
    );
    pick(&mut e, bleed(a));
    // y attempts; a plays Earth Control [PRO] (+2 stealth); seat 1 uses WMRH
    // on y (+1 intercept -> 2); y locks mid-attempt (fails without barring).
    pick(&mut e, block(y));
    pick_when(&mut e, play(0, 1, a));
    let wmrh_use = Choice::UseAbility {
        source: AbilitySource::Card(wmrh),
        ability: 0,
        actor: None,
        target: Target::None,
    };
    pick_when(&mut e, wmrh_use);
    e.state.minions[y.index()].locked = true;
    // x has 2 intercept (Sport Bike + Bowl) to block stealth 2; a plays Form
    // of Mist [PRO] and continues at stealth 3; WMRH has NOT burned pool yet.
    pick_when(&mut e, block(x));
    pick_when(&mut e, play(0, 1, a));
    pick_when(&mut e, Choice::ContinueAction);
    assert_eq!(
        e.state.seats[1].pool, 30,
        "WMRH deferred across continuation"
    );
    // Seat 1 wakes y and blocks stealth 3 (Sport Bike + WMRH + Enhanced
    // Senses); y blocked after WMRH, so no pool is burned at action end.
    pick_when(&mut e, play(0, 0, y));
    pick_when(&mut e, block(y));
    pick_when(&mut e, play(0, 0, y));
    until(&mut e, SeatId(0), WindowLabel::MinionPhase);
    assert_eq!(e.last_outcome, Some(Outcome::Blocked));
    assert_eq!(e.state.seats[1].pool, 30, "WMRH did not burn pool");
}

// Regression: start_combat_after_resolution clears held_at_block (Sniper Rifle
// not usable in Hidden Lurker's combat, LSJ 20010813 / ANK 20200115), and
// The Status Perfectus cannot fire after an unrelated combat reopens
// ActionAfterResolution.
#[test]
fn post_resolution_combat_drops_held_at_block_and_bars_status_perfectus() {
    let mut e = Engine::bare(2);
    let a = e.add_minion(SeatId(0), plain("Brujah", 0), 4, false);
    let l = e.add_minion(SeatId(0), vampire_with("obf", 0), 4, false);
    e.add_minion(SeatId(0), plain("Brujah", 1), 4, false);
    let x = e.add_minion(SeatId(1), plain("Ventrue", 0), 4, false);
    let y = e.add_minion(SeatId(1), plain("Ventrue", 1), 4, false);
    e.state.minions[x.index()].sect_override = Some(zvtes::crypt::Sect::Anarch);
    e.state.minions[y.index()].sect_override = Some(zvtes::crypt::Sect::Anarch);
    e.state.turn = 4;
    let sniper = CardId(e.state.cards.len() as u32);
    e.state.cards.push(CardInPlay::new(
        find_library("Sniper Rifle"),
        SeatId(1),
        Some(x),
        0,
    ));
    let perfectus = CardId(e.state.cards.len() as u32);
    e.state.cards.push(CardInPlay::new(
        find_library("Status Perfectus, The"),
        SeatId(1),
        None,
        0,
    ));
    hand(&mut e, 0, &["Hidden Lurker"]);
    blocked_bleed(&mut e, a, x);
    // First combat (block combat): Sniper Rifle's set-long ability IS offered.
    let sniper_long = Choice::UseAbility {
        source: AbilitySource::Card(sniper),
        ability: 1,
        actor: None,
        target: Target::None,
    };
    let req = expect(&mut e, SeatId(1), WindowLabel::CombatBeforeRange);
    assert!(req.options.contains(&sniper_long));
    pick(&mut e, Choice::Pass);
    // Acting Methuselah plays Hidden Lurker -> enters combat immediately; in
    // that combat, Sniper Rifle is NOT offered (not a block combat), and after
    // it ends The Status Perfectus is NOT offered either.
    expect(&mut e, SeatId(0), WindowLabel::ActionAfterResolution);
    pick(&mut e, play(0, 0, l));
    let perfectus_use = Choice::UseAbility {
        source: AbilitySource::Card(perfectus),
        ability: 0,
        actor: None,
        target: Target::Minion(y),
    };
    loop {
        let req = request(&mut e);
        assert!(
            !req.options.contains(&sniper_long),
            "Sniper Rifle leaked into Hidden Lurker combat"
        );
        assert!(
            !req.options.contains(&perfectus_use),
            "The Status Perfectus fired after Hidden Lurker combat"
        );
        if req.seat == SeatId(0) && req.window == WindowLabel::MinionPhase {
            break;
        }
        e.choose(index_of(&req, Choice::Pass));
    }
    assert_eq!(blood(&e, x), 4 - 2, "both combats fought");
}

// [ANK 20250716] [ANK 20251201] Free ordering across Perfectionist +
// Provision of the Silsila / Pocket Out of Time, and across Go-getter [OBF] /
// Momentary Delay + Cats' Guidance [ani] / Extortion [ser] in
// ActionAfterResolution.
#[test]
fn after_resolution_orders_perfectionist_go_getter_and_momentary_delay() {
    // 1. Perfectionist (+1 blood after reaction-free rush) funds Pocket Out of
    // Time [TEM]'s 1-blood new combat in the same ActionAfterResolution window.
    let mut e = Engine::bare(2);
    let a = e.add_minion(SeatId(0), plain("Brujah", 0), 1, false);
    e.state.minions[a.index()].gained_levels = vec!["tem", "tem"];
    e.add_minion(SeatId(0), plain("Brujah", 1), 4, false);
    let z = e.add_minion(SeatId(1), plain("Ventrue", 0), 5, false);
    e.state.turn = 4;
    let perf = CardId(e.state.cards.len() as u32);
    e.state.cards.push(CardInPlay::new(
        find_library("Perfectionist"),
        SeatId(0),
        Some(a),
        0,
    ));
    hand(&mut e, 0, &["Bum's Rush", "Pocket Out of Time"]);
    pick(
        &mut e,
        Choice::Play {
            card: 0,
            mode: 0,
            actor: Some(a),
            target: Target::Minion(z),
        },
    );
    pick(&mut e, play(0, 2, a));
    pick(&mut e, Choice::Pass);
    let req = until(&mut e, SeatId(0), WindowLabel::ActionAfterResolution);
    assert_eq!(blood(&e, a), 0);
    let perf_use = Choice::UseAbility {
        source: AbilitySource::Card(perf),
        ability: 0,
        actor: None,
        target: Target::None,
    };
    let is_pocket = |o: &Choice| {
        matches!(
            o,
            Choice::UseAbility {
                source: AbilitySource::Card(c),
                ..
            } if *c != perf
        )
    };
    assert!(req.options.contains(&perf_use));
    assert!(
        !req.options.iter().any(is_pocket),
        "0 blood before Perfectionist"
    );
    pick(&mut e, perf_use);
    let req = expect(&mut e, SeatId(0), WindowLabel::ActionAfterResolution);
    assert_eq!(blood(&e, a), 1);
    let pocket_use = req
        .options
        .iter()
        .copied()
        .find(is_pocket)
        .expect("Pocket Out of Time affordable after Perfectionist");
    pick(&mut e, pocket_use);
    until(&mut e, SeatId(0), WindowLabel::MinionPhase);
    assert_eq!(blood(&e, z), 5 - 2, "rush combat plus Pocket combat");

    // 2. Go-getter [OBF] ordered after Cats' Guidance [ani] in the same window.
    let mut e = Engine::bare(2);
    let a = e.add_minion(SeatId(0), plain("Ravnos", 0), 4, false);
    e.state.minions[a.index()].gained_levels = vec!["obf", "obf"];
    e.add_minion(SeatId(0), plain("Brujah", 0), 4, false);
    let x = e.add_minion(SeatId(1), plain("Ventrue", 0), 4, false);
    e.state.minions[x.index()].gained_levels = vec!["ani"];
    in_play(&mut e, 1, "Sport Bike", Some(x));
    e.state.turn = 4;
    hand(&mut e, 0, &["Go-getter"]);
    hand(&mut e, 1, &["Cats' Guidance"]);
    pick(&mut e, action(a, ActionKind::Hunt));
    pick(&mut e, block(x));
    // Decline Go-getter [obf] (+1 stealth) so x's block succeeds.
    expect(&mut e, SeatId(0), WindowLabel::ActionBlock);
    pick(&mut e, Choice::Pass);
    let req = expect(&mut e, SeatId(0), WindowLabel::ActionAfterResolution);
    assert!(req.options.contains(&play(0, 1, a)), "Go-getter [OBF]");
    pick(&mut e, Choice::Pass);
    let req = expect(&mut e, SeatId(1), WindowLabel::ActionAfterResolution);
    assert!(req.options.contains(&play(0, 0, x)), "Cats' Guidance [ani]");
    pick(&mut e, play(0, 0, x));
    let req = expect(&mut e, SeatId(0), WindowLabel::ActionAfterResolution);
    assert!(
        req.options.contains(&play(0, 1, a)),
        "Go-getter after Cats'"
    );
    pick(&mut e, play(0, 1, a));
    // Hunt continues; x (unlocked by Cats' Guidance) is offered to block again.
    let req = expect(&mut e, SeatId(1), WindowLabel::ActionBlock);
    assert!(req.options.contains(&block(x)));

    // 3. Momentary Delay ordered before Extortion [ser] in the same window.
    let mut e = Engine::bare(2);
    let big = CRYPT
        .iter()
        .enumerate()
        .position(|(i, c)| c.capacity >= 7 && zvtes::cards::vampire(i as u16).is_none())
        .unwrap() as u16;
    let small = CRYPT
        .iter()
        .enumerate()
        .position(|(i, c)| {
            c.capacity <= 5 && c.clan == "Ventrue" && zvtes::cards::vampire(i as u16).is_none()
        })
        .unwrap() as u16;
    let a = e.add_minion(SeatId(0), big, 4, false);
    e.add_minion(SeatId(0), plain("Brujah", 0), 4, false);
    let x = e.add_minion(SeatId(1), small, 4, false);
    e.state.minions[x.index()].gained_levels = vec!["ser"];
    e.state.turn = 4;
    hand(&mut e, 0, &["Momentary Delay"]);
    hand(&mut e, 1, &["Extortion"]);
    blocked_bleed(&mut e, a, x);
    let req = expect(&mut e, SeatId(0), WindowLabel::ActionAfterResolution);
    assert!(req.options.contains(&play(0, 0, a)), "Momentary Delay");
    pick(&mut e, play(0, 0, a));
    let req = expect(&mut e, SeatId(1), WindowLabel::ActionAfterResolution);
    assert!(
        req.options.contains(&play(0, 0, x)),
        "Extortion after Delay"
    );
    pick(&mut e, play(0, 0, x));
    until(&mut e, SeatId(0), WindowLabel::MinionPhase);
    assert_eq!(e.last_outcome, Some(Outcome::Successful));
    assert_eq!(e.state.seats[1].pool, 29, "continued bleed landed");
    assert!(e
        .state
        .cards
        .iter()
        .any(|c| c.in_play && c.host == Some(a) && c.card == find_library("Extortion")));
}

// Mid-round burn via Anathema at 0 blood ends the round immediately: skips
// `CombatAdditionalStrikes` even when the surviving combatant holds Pursuit.
#[test]
fn anathema_burn_at_zero_blood_skips_additional_strikes() {
    let mut t = table();
    let e = &mut t.e;
    let rifle = in_play(e, 0, "Assault Rifle", Some(t.b));
    in_play(e, 1, "Anathema", Some(t.x));
    hand(e, 0, &["Pursuit"]);
    let cap = e.state.capacity_of(t.x).unwrap() as i32;
    let pool_before = e.state.seats[0].pool;

    blocked_bleed(e, t.b, t.x);
    // Decline maneuvers (Assault Rifle / Pursuit [cel]) at DetermineRange.
    let req = expect(e, SeatId(0), WindowLabel::CombatDetermineRange);
    assert!(req.options.contains(&Choice::Pass));
    pick(e, Choice::Pass);
    // Strike with Assault Rifle (4R), reducing x from 4 to 0 blood.
    let req = expect(e, SeatId(0), WindowLabel::CombatStrike);
    let shoot = req
        .options
        .iter()
        .copied()
        .find(|o| {
            matches!(
                *o,
                Choice::UseAbility {
                    source: AbilitySource::Card(id),
                    ..
                } if id == rifle
            )
        })
        .expect("Assault Rifle strike");
    pick(e, shoot);

    // Anathema burns x immediately; CombatAdditionalStrikes must never open.
    loop {
        let req = request(e);
        assert_ne!(
            req.window,
            WindowLabel::CombatAdditionalStrikes,
            "additional strikes offered after Anathema burned the opposing vampire: {req:?}"
        );
        if req.seat == SeatId(0) && req.window == WindowLabel::MinionPhase {
            break;
        }
        pick(e, Choice::Pass);
    }

    assert!(!e.state.minions[t.x.index()].in_play, "burned by Anathema");
    assert_eq!(e.state.seats[0].pool, pool_before + cap);
    assert_eq!(e.state.seats[0].hand.len(), 1, "Pursuit unused");
    assert!(e.combat().is_none());
}

// Held strikes quarantine full `StrikeState`: surviving strikers keep `held`
// riders and `as_ranged`; torpored strikers drop `held_self` without placing
// it during the first-strike pass (ANK 20200203-1).
#[test]
fn held_strike_preserves_riders_and_as_ranged_and_drops_on_torpor() {
    // 1. Sculpt the Flesh [VIC] (`held` rider) survives Quick Jab first strike
    // and attaches to the opposing vampire when its held strike lands.
    let mut e = Engine::bare(2);
    let a = e.add_minion(SeatId(0), vampire_with("cel", 0), 4, false);
    e.add_minion(SeatId(0), plain("Brujah", 0), 4, false);
    let x = e.add_minion(SeatId(1), plain("Tzimisce", 0), 4, false);
    e.state.minions[x.index()].gained_levels = vec!["vic", "vic"];
    e.state.turn = 4;
    hand(&mut e, 0, &["Quick Jab"]);
    hand(&mut e, 1, &["Sculpt the Flesh"]);
    blocked_bleed(&mut e, a, x);
    pick_when(&mut e, play(0, 0, a)); // Quick Jab (first strike, cap 1)
    pick_when(&mut e, play(0, 1, x)); // Sculpt the Flesh [VIC] (hand+1 + held)
    until(&mut e, SeatId(0), WindowLabel::MinionPhase);
    assert_eq!(blood(&e, x), 3, "Quick Jab dealt 1");
    assert_eq!(blood(&e, a), 2, "Sculpt the Flesh [VIC] dealt 2");
    assert!(
        e.state
            .cards
            .iter()
            .any(|c| c.in_play && c.host == Some(a) && c.card == find_library("Sculpt the Flesh")),
        "held Sculpt the Flesh attached on held-strike resolution"
    );

    // 2. Molotov Cocktail (`held_self`) torpored by Quick Jab first strike
    // never attaches during the first-strike pass and stays in the ash heap.
    let mut e = Engine::bare(2);
    let a = e.add_minion(SeatId(0), vampire_with("cel", 0), 4, false);
    e.add_minion(SeatId(0), plain("Brujah", 0), 4, false);
    let x = e.add_minion(SeatId(1), plain("Ventrue", 0), 0, false);
    e.state.turn = 4;
    hand(&mut e, 0, &["Quick Jab"]);
    hand(&mut e, 1, &["Molotov Cocktail"]);
    blocked_bleed(&mut e, a, x);
    pick_when(&mut e, play(0, 0, a));
    pick_when(&mut e, play(0, 0, x));
    until(&mut e, SeatId(0), WindowLabel::MinionPhase);
    assert!(e.state.minions[x.index()].in_torpor, "x torpored first");
    let molotov = find_library("Molotov Cocktail");
    assert!(
        !e.state.cards.iter().any(|c| c.in_play && c.card == molotov),
        "Molotov Cocktail must not attach when held strike never resolves"
    );
    assert!(
        e.state.seats[1].ash.contains(&molotov),
        "Molotov Cocktail stays in ash heap"
    );

    // 3. Blood of the Cobra [QUI] (`as_ranged`) playing Vascular Explosion at
    // long range against Ruth McGinley's .44 Magnum gun first strike preserves
    // `as_ranged` across the hold and inflicts 2 unpreventable damage.
    let mut e = Engine::bare(2);
    let a = e.add_minion(SeatId(0), find_card("Ruth McGinley"), 5, false);
    e.add_minion(SeatId(0), plain("Brujah", 0), 4, false);
    let x = e.add_minion(SeatId(1), vampire_with("QUI", 0), 5, false);
    e.state.turn = 4;
    let gun = in_play(&mut e, 0, ".44 Magnum", Some(a));
    hand(&mut e, 1, &["Blood of the Cobra", "Vascular Explosion"]);
    blocked_bleed(&mut e, a, x);
    // Maneuver to long range with .44 Magnum.
    let req = expect(&mut e, SeatId(0), WindowLabel::CombatDetermineRange);
    let man = req
        .options
        .iter()
        .copied()
        .find(|o| {
            matches!(
                *o,
                Choice::UseAbility {
                    source: AbilitySource::Card(id),
                    ability: 1,
                    ..
                } if id == gun
            )
        })
        .expect(".44 Magnum maneuver");
    pick(&mut e, man);
    // Maneuvering with .44 Magnum commits Ruth's strike (eliding her strike
    // window); x plays Blood of the Cobra [QUI] (mode 1) and chooses Vascular
    // Explosion [qui] (mode 0, 2 unpreventable close-only damage, as ranged).
    pick_when(&mut e, play(0, 1, x));
    let req = expect(&mut e, SeatId(1), WindowLabel::PlayTerms);
    let vasc = req
        .options
        .iter()
        .copied()
        .find(|o| matches!(*o, Choice::EmployFromHand { mode: 0, .. }))
        .expect("Vascular Explosion [qui]");
    pick(&mut e, vasc);
    until(&mut e, SeatId(0), WindowLabel::MinionPhase);
    assert_eq!(blood(&e, x), 5 - 2 - 2, "2 blood cost + 2R Magnum damage");
    assert_eq!(
        blood(&e, a),
        5 - 2,
        "held Vascular Explosion kept as_ranged at long range"
    );

    // 4. Eye of Unforgiving Heaven [val] (`pool_if_burned`) survives Quick Jab
    // first strike (leaving x at 0 blood, ready), then burns x on the held
    // pass and grants +2 pool rather than being consumed during first strike.
    let mut e = Engine::bare(2);
    let a = e.add_minion(SeatId(0), vampire_with("cel", 0), 4, false);
    e.add_minion(SeatId(0), plain("Brujah", 0), 4, false);
    let x = e.add_minion(SeatId(1), plain("Salubri", 0), 1, false);
    e.state.minions[x.index()].gained_levels = vec!["val"];
    e.state.turn = 4;
    hand(&mut e, 0, &["Quick Jab"]);
    hand(&mut e, 1, &["Eye of Unforgiving Heaven"]);
    blocked_bleed(&mut e, a, x);
    pick_when(&mut e, play(0, 0, a));
    pick_when(&mut e, play(0, 0, x));
    until(&mut e, SeatId(0), WindowLabel::MinionPhase);
    assert!(!e.state.minions[x.index()].in_play, "x burned on held pass");
    assert_eq!(
        e.state.seats[1].pool, 32,
        "pool_if_burned survived first-strike quarantine"
    );
}

// `stage_aim_damage` shelves `PendingDamage` (including `keep_normal`) under
// `ShelfReason::Aim` so base `keep_normal` never leaks into nested aim
// prevention (Dawn Operation + Psychic Assault + Target Vitals).
#[test]
fn nested_aim_prevention_shelves_keep_normal_with_typed_shelf() {
    let mut e = Engine::bare(2);
    let a = e.add_minion(SeatId(0), vampire_with("FOR", 0), 6, false);
    e.state.minions[a.index()].gained_levels = vec!["aus", "aus"];
    e.add_minion(SeatId(0), plain("Brujah", 0), 4, false);
    let x = e.add_minion(SeatId(1), vampire_with("for", 0), 6, false);
    e.state.turn = 4;
    hand(
        &mut e,
        0,
        &["Dawn Operation", "Psychic Assault", "Target Vitals"],
    );
    hand(
        &mut e,
        1,
        &["Unflinching Persistence", "Unflinching Persistence"],
    );
    pick(&mut e, bleed(a));
    // Play Dawn Operation [FOR] (mode 1: all combat damage aggravated).
    pick(&mut e, play(0, 1, a));
    pick(&mut e, block(x));
    // Strike with Psychic Assault [AUS] (2R normal, NeverAggravatedStrike),
    // then play Target Vitals (+2 aim).
    pick_when(&mut e, play(0, 1, a));
    let req = expect(&mut e, SeatId(0), WindowLabel::CombatStrike);
    let aim = req
        .options
        .iter()
        .copied()
        .find(|o| matches!(*o, Choice::Play { .. }))
        .expect("Target Vitals");
    pick(&mut e, aim);
    pick_when(&mut e, Choice::Pass);
    // Base prevention window for x: 2 normal (not aggravated), keep_normal = 2.
    expect(&mut e, SeatId(1), WindowLabel::CombatPrevention);
    {
        let c = e.combat().expect("combat");
        assert_eq!(c.sides[1].pending.normal, 2);
        assert_eq!(c.sides[1].pending.aggravated, 0);
        assert_eq!(c.sides[1].pending.keep_normal, 2);
        assert!(c.damage_shelf.is_none());
    }
    pick(&mut e, Choice::Pass);
    // Nested aim prevention window: base PendingDamage (keep_normal = 2) is
    // shelved under ShelfReason::Aim; active keep_normal is 2 (not 4).
    expect(&mut e, SeatId(1), WindowLabel::CombatPrevention);
    {
        let c = e.combat().expect("combat");
        let shelf = c.damage_shelf.as_ref().expect("aim shelf");
        assert_eq!(shelf.reason, zvtes::combat::ShelfReason::Aim);
        assert_eq!(shelf.sides[1].damage.normal, 2);
        assert_eq!(shelf.sides[1].keep_normal, 2);
        assert_eq!(c.sides[1].pending.normal, 2);
        assert_eq!(c.sides[1].pending.aggravated, 0);
        assert_eq!(
            c.sides[1].pending.keep_normal, 2,
            "base keep_normal shelved instead of accumulating to 4"
        );
    }
    pick(&mut e, play(0, 0, x)); // prevent 1 of the 2 aim damage
    pick(&mut e, Choice::Pass);
    until(&mut e, SeatId(0), WindowLabel::MinionPhase);
    assert!(
        !e.state.minions[x.index()].in_torpor,
        "all damage stayed normal"
    );
    assert_eq!(blood(&e, x), 6 - 3, "2 base + 1 unprevented aim normal");
}

// [RTR 19941109] [PIB 20140324] [ANK 20200422] Environmental damage resolves
// during normal strike resolution, never during a first-strike pass: Muddled
// Vampire Hunter's first strike torporizing the opposing vampire ends combat
// before Groaning Corpse inflicts damage; if the vampire survives, normal
// strike resolution still applies Groaning Corpse and burns the hunter.
#[test]
fn first_strike_torpor_stops_groaning_corpse_environmental_damage() {
    for (foe_blood, hunter_survives) in [(3u8, true), (5u8, false)] {
        let mut e = Engine::bare(2);
        let hunter = e.add_ally(SeatId(0), find_library("Muddled Vampire Hunter"));
        e.add_minion(SeatId(0), plain("Malkavian", 0), 4, false);
        let foe = e.add_minion(SeatId(1), vampire_with("thn", 0), foe_blood, false);
        e.add_minion(SeatId(1), plain("Brujah", 0), 4, false);
        hand(&mut e, 1, &["Groaning Corpse"]);
        let hunter_card = CardId(
            e.state
                .cards
                .iter()
                .position(|c| c.body == Some(hunter))
                .expect("ally card") as u32,
        );
        pick(
            &mut e,
            Choice::UseAbility {
                source: AbilitySource::Card(hunter_card),
                ability: 0,
                actor: Some(hunter),
                target: Target::Minion(foe),
            },
        );
        pick_when(&mut e, play(0, 0, foe));
        until(&mut e, SeatId(0), WindowLabel::MinionPhase);
        assert_eq!(
            e.state.minions[hunter.index()].in_play,
            hunter_survives,
            "foe_blood={foe_blood}"
        );
        assert_eq!(
            e.state.minions[foe.index()].in_torpor,
            hunter_survives,
            "foe_blood={foe_blood}"
        );
    }
}

// [RTR 19941109] [TOM 19951216] [PIB 20140324] [ANK 20200422] Retainer damage
// resolves during normal strike resolution: Muddled Vampire Hunter torporizing
// a vampire bearing Murder of Crows on first strike survives; if the vampire
// survives, normal strike resolution applies Murder of Crows and burns it.
#[test]
fn first_strike_torpor_stops_retainer_damage() {
    for (foe_blood, hunter_survives) in [(3u8, true), (5u8, false)] {
        let mut e = Engine::bare(2);
        let hunter = e.add_ally(SeatId(0), find_library("Muddled Vampire Hunter"));
        e.add_minion(SeatId(0), plain("Malkavian", 0), 4, false);
        let foe = e.add_minion(SeatId(1), plain("Gangrel", 0), foe_blood, false);
        e.add_minion(SeatId(1), plain("Brujah", 0), 4, false);
        let crows = in_play(&mut e, 1, "Murder of Crows", Some(foe));
        e.state.cards[crows.index()].counters = 1;
        let hunter_card = CardId(
            e.state
                .cards
                .iter()
                .position(|c| c.body == Some(hunter))
                .expect("ally card") as u32,
        );
        pick(
            &mut e,
            Choice::UseAbility {
                source: AbilitySource::Card(hunter_card),
                ability: 0,
                actor: Some(hunter),
                target: Target::Minion(foe),
            },
        );
        until(&mut e, SeatId(0), WindowLabel::MinionPhase);
        assert_eq!(
            e.state.minions[foe.index()].in_torpor,
            hunter_survives,
            "foe_blood={foe_blood}"
        );
        assert_eq!(
            e.state.minions[hunter.index()].in_play,
            hunter_survives,
            "foe_blood={foe_blood}"
        );
        if hunter_survives {
            assert_eq!(blood(&e, hunter), 1);
        }
    }
}

// [PIB 20140324] Even when the opponent cannot strike (Lapse [TEM] leaves no
// held strike), first-strike torpor stops environmental damage, while survival
// still runs the deferred normal strike resolution pass.
#[test]
fn first_strike_defers_environmental_damage_without_opposing_strike() {
    // Lapse costs 2 blood: 4 left if torpor stops Carrion Crows, 3 if foe
    // lives.
    for (foe_blood, expected_elimelech_blood) in [(1u8, 4u8), (4u8, 3u8)] {
        let mut e = Engine::bare(2);
        let elimelech = e.add_minion(SeatId(0), find_card("Elimelech the Twice-Damned"), 6, false);
        e.state.minions[elimelech.index()]
            .gained_levels
            .extend(["tem", "tem"]);
        e.add_minion(SeatId(0), plain("Brujah", 0), 4, false);
        let foe = e.add_minion(SeatId(1), vampire_with("ani", 0), foe_blood, false);
        e.add_minion(SeatId(1), plain("Ventrue", 0), 4, false);
        hand(&mut e, 0, &["Lapse"]);
        hand(&mut e, 1, &["Carrion Crows"]);
        blocked_bleed(&mut e, elimelech, foe);
        pick_when(&mut e, play(0, 0, foe));
        pick_when(&mut e, play(0, 2, elimelech));
        until(&mut e, SeatId(0), WindowLabel::MinionPhase);
        assert_eq!(
            blood(&e, elimelech),
            expected_elimelech_blood,
            "foe_blood={foe_blood}"
        );
        assert_eq!(
            e.state.minions[foe.index()].in_torpor,
            foe_blood == 1,
            "foe_blood={foe_blood}"
        );
    }
}

// [LSJ 20070509] [LSJ 20100518] A retainer using a combat-ends weapon (Flash
// Grenade) resolves during normal strike resolution, never before first strike:
// first-strike torpor leaves the Flash Grenade unburned, while survival lets
// the Ghoul Retainer end combat and burn the Flash Grenade before normal
// strikes deal damage.
#[test]
fn first_strike_resolves_before_retainer_combat_ends_weapon() {
    for (foe_blood, torpored) in [(3u8, true), (5u8, false)] {
        let mut e = Engine::bare(2);
        let hunter = e.add_ally(SeatId(0), find_library("Muddled Vampire Hunter"));
        e.add_minion(SeatId(0), plain("Malkavian", 0), 4, false);
        let foe = e.add_minion(SeatId(1), plain("Brujah", 0), foe_blood, false);
        e.add_minion(SeatId(1), plain("Ventrue", 0), 4, false);
        let ghoul = in_play(&mut e, 1, "Ghoul Retainer", Some(foe));
        e.state.cards[ghoul.index()].counters = 2;
        let grenade = in_play(&mut e, 1, "Flash Grenade", Some(foe));
        let hunter_card = CardId(
            e.state
                .cards
                .iter()
                .position(|c| c.body == Some(hunter))
                .expect("ally card") as u32,
        );
        pick(
            &mut e,
            Choice::UseAbility {
                source: AbilitySource::Card(hunter_card),
                ability: 0,
                actor: Some(hunter),
                target: Target::Minion(foe),
            },
        );
        pick_when(
            &mut e,
            Choice::UseAbility {
                source: AbilitySource::Card(ghoul),
                ability: 0,
                actor: None,
                target: Target::Card(grenade),
            },
        );
        until(&mut e, SeatId(0), WindowLabel::MinionPhase);
        assert_eq!(
            e.state.minions[foe.index()].in_torpor,
            torpored,
            "foe_blood={foe_blood}"
        );
        assert!(
            e.state.minions[hunter.index()].in_play,
            "hunter survives both cases (foe_blood={foe_blood})"
        );
        assert_eq!(
            e.state.cards[grenade.index()].present(),
            torpored,
            "grenade stays unburned when first strike torpors foe (foe_blood={foe_blood})"
        );
    }
}

// [rulebook "Dodge"] A Dodge chosen in a first-strike pair still voids a
// deferred Winged Second strike resolved during `held_pass`.
#[test]
fn first_strike_dodge_still_blocks_winged_second() {
    let mut e = Engine::bare(2);
    let actor = e.add_minion(SeatId(0), plain("Ventrue", 0), 5, false);
    e.add_minion(SeatId(0), plain("Brujah", 0), 4, false);
    let elimelech = e.add_minion(SeatId(1), find_card("Elimelech the Twice-Damned"), 5, false);
    let second = e.add_minion(SeatId(1), find_card("Aabbt Kindred"), 4, false);
    e.state.minions[second.index()].gained_levels = vec!["FLIGHT", "FLIGHT"];
    hand(&mut e, 0, &["Dodge"]);
    hand(&mut e, 1, &["Winged Second"]);
    blocked_bleed(&mut e, actor, elimelech);
    pick_when(&mut e, play(0, 0, second));
    pick_when(&mut e, play(0, 0, actor));
    until(&mut e, SeatId(0), WindowLabel::MinionPhase);
    assert_eq!(
        blood(&e, actor),
        5,
        "dodge blocks both first strike and Winged Second"
    );
}

// [RTR 19941109] [PIB 20140324] Duma Rafiki's weapon-burn choice defers until
// normal strike resolution: first-strike torpor never offers it and leaves the
// weapon intact, while survival offers and burns the weapon on the normal pass.
#[test]
fn first_strike_defers_duma_rafiki_weapon_burn_prompt() {
    for (foe_blood, torpored) in [(1u8, true), (4u8, false)] {
        let mut e = Engine::bare(2);
        let elimelech = e.add_minion(SeatId(0), find_card("Elimelech the Twice-Damned"), 6, false);
        e.add_minion(SeatId(0), plain("Brujah", 0), 4, false);
        let gun = in_play(&mut e, 0, ".44 Magnum", Some(elimelech));
        let foe = e.add_minion(SeatId(1), plain("Ventrue", 0), foe_blood, false);
        e.add_minion(SeatId(1), plain("Gangrel", 0), 4, false);
        let duma = in_play(&mut e, 1, "Duma Rafiki", Some(foe));
        e.state.cards[duma.index()].counters = 2;
        blocked_bleed(&mut e, elimelech, foe);
        pick_when(
            &mut e,
            Choice::UseAbility {
                source: AbilitySource::Card(gun),
                ability: 0,
                actor: None,
                target: Target::None,
            },
        );
        let mut prompted = false;
        for _ in 0..200 {
            let req = request(&mut e);
            if req.seat == SeatId(0) && req.window == WindowLabel::MinionPhase {
                break;
            }
            if let Some(i) = req
                .options
                .iter()
                .position(|c| *c == Choice::BurnInPlay { card: gun.0 })
            {
                prompted = true;
                e.choose(i);
            } else {
                e.choose(fallback(&req));
            }
        }
        assert_eq!(prompted, !torpored, "foe_blood={foe_blood}");
        assert_eq!(
            e.state.cards[gun.index()].present(),
            torpored,
            "foe_blood={foe_blood}"
        );
    }
}

// [ANK 20171226] A first-strike hand strike that inflicts damage keeps
// `hand_landed` across a deferred environmental normal pass so Shoulder Drop
// stays playable in `CombatAdditionalStrike`.
#[test]
fn first_strike_hand_landed_survives_deferred_environmental_pass() {
    let mut e = Engine::bare(2);
    let elimelech = e.add_minion(SeatId(0), find_card("Elimelech the Twice-Damned"), 6, false);
    e.add_minion(SeatId(0), plain("Brujah", 0), 4, false);
    let foe = e.add_minion(SeatId(1), plain("Gangrel", 0), 4, false);
    e.state.minions[foe.index()].gained_levels.push("ani");
    e.add_minion(SeatId(1), plain("Ventrue", 0), 4, false);
    hand(&mut e, 0, &["Shoulder Drop"]);
    hand(&mut e, 1, &["Carrion Crows"]);
    blocked_bleed(&mut e, elimelech, foe);
    pick_when(&mut e, play(0, 0, foe));
    pick_when(&mut e, play(0, 0, elimelech));
    until(&mut e, SeatId(0), WindowLabel::MinionPhase);
    assert_eq!(blood(&e, foe), 1, "4 - 2 Elimelech hand - 1 Shoulder Drop");
    assert_eq!(
        blood(&e, elimelech),
        4,
        "6 - 1 foe hand - 1 deferred Carrion Crows"
    );
}

// [LSJ 20050129] Michael diCarlo's range-setting ability applies only to the
// initial combat resulting from his successful enter-combat action — never in
// follow-up combats (Psyche!, Blissful Agony [VAL], Illusions of the Kindred,
// Coordinate Attacks), and still applies if his rush was blocked, continued
// via Form of Mist [PRO], and then succeeded.
#[test]
fn michael_dicarlo_only_sets_range_in_initial_action_success_combat() {
    let michael_use = |m: MinionId| Choice::UseAbility {
        source: AbilitySource::Vampire(m),
        ability: 0,
        actor: None,
        target: Target::None,
    };

    // 1. Psyche! follow-up combat after a successful rush: offered in combat 1,
    // never offered in combat 2.
    {
        let mut e = Engine::bare(2);
        let m = e.add_minion(SeatId(0), find_card("Michael diCarlo"), 5, false);
        e.add_minion(SeatId(0), plain("Brujah", 0), 4, false);
        let x = e.add_minion(SeatId(1), plain("Ventrue", 0), 5, false);
        e.state.turn = 4;
        hand(&mut e, 0, &["Bum's Rush", "Psyche!"]);
        pick(
            &mut e,
            Choice::Play {
                card: 0,
                mode: 0,
                actor: Some(m),
                target: Target::Minion(x),
            },
        );
        pick(&mut e, Choice::Pass); // x declines block
        let req = expect(&mut e, SeatId(0), WindowLabel::CombatBeforeRange);
        assert!(req.options.contains(&michael_use(m)));
        pick(&mut e, michael_use(m));
        assert_eq!(
            e.combat().expect("combat 1").range,
            zvtes::combat::Range::Long
        );
        // End of round: play Psyche! [CEL].
        pick_when(&mut e, play(0, 1, m));
        never_offered_until(&mut e, SeatId(0), WindowLabel::MinionPhase, michael_use(m));
        // Combat 1 at long (0 damage); combat 2 at close (1 damage each).
        assert_eq!((blood(&e, m), blood(&e, x)), (4, 4));
    }

    // 2. Blissful Agony [VAL] redirected combat after a successful rush.
    {
        let mut e = Engine::bare(2);
        let m = e.add_minion(SeatId(0), find_card("Michael diCarlo"), 5, false);
        e.add_minion(SeatId(0), plain("Brujah", 0), 4, false);
        let x = e.add_minion(SeatId(1), plain("Ventrue", 0), 5, false);
        e.state.minions[x.index()].gained_levels = vec!["val", "val"];
        let y = e.add_minion(SeatId(1), plain("Gangrel", 0), 5, false);
        e.state.turn = 4;
        hand(&mut e, 0, &["Bum's Rush"]);
        hand(&mut e, 1, &["Blissful Agony"]);
        pick(
            &mut e,
            Choice::Play {
                card: 0,
                mode: 0,
                actor: Some(m),
                target: Target::Minion(x),
            },
        );
        pick(&mut e, Choice::Pass);
        // Pass Michael's range-set in combat 1 so Blissful Agony [VAL]
        // redirects to y at close range.
        expect(&mut e, SeatId(0), WindowLabel::CombatBeforeRange);
        pick(&mut e, Choice::Pass);
        pick_when(
            &mut e,
            Choice::Play {
                card: 0,
                mode: 2,
                actor: Some(x),
                target: Target::Minion(y),
            },
        );
        never_offered_until(&mut e, SeatId(0), WindowLabel::MinionPhase, michael_use(m));
        assert_eq!(blood(&e, y), 4, "redirected combat against y was fought");
    }

    // 3. Illusions of the Kindred follow-up combat after a successful rush.
    {
        let mut e = Engine::bare(2);
        let m = e.add_minion(SeatId(0), find_card("Michael diCarlo"), 5, false);
        e.add_minion(SeatId(0), plain("Brujah", 0), 4, false);
        let x = e.add_minion(SeatId(1), plain("Ventrue", 0), 5, false);
        e.state.minions[x.index()].gained_levels = vec!["chi", "chi"];
        e.state.seats[1].crypt.push(plain("Gangrel", 0));
        e.state.turn = 4;
        hand(&mut e, 0, &["Bum's Rush"]);
        hand(&mut e, 1, &["Illusions of the Kindred"]);
        pick(
            &mut e,
            Choice::Play {
                card: 0,
                mode: 0,
                actor: Some(m),
                target: Target::Minion(x),
            },
        );
        pick(&mut e, Choice::Pass);
        expect(&mut e, SeatId(0), WindowLabel::CombatBeforeRange);
        pick(&mut e, Choice::Pass);
        pick_when(&mut e, play(0, 1, x)); // Illusions [CHI]
        never_offered_until(&mut e, SeatId(0), WindowLabel::MinionPhase, michael_use(m));
        assert_eq!(
            blood(&e, m),
            4,
            "Illusions ended combat 1, illusion struck m in combat 2"
        );
    }

    // 4. Coordinate Attacks follow-up combat after a successful rush.
    {
        let mut e = Engine::bare(2);
        let m = e.add_minion(SeatId(0), find_card("Michael diCarlo"), 5, false);
        e.add_minion(SeatId(0), plain("Brujah", 0), 4, false);
        let ilse = e.add_minion(SeatId(1), find_card("Ilse"), 5, false);
        let karl = e.add_minion(SeatId(1), find_card("Karl"), 5, false);
        e.state.turn = 4;
        hand(&mut e, 0, &["Bum's Rush"]);
        hand(&mut e, 1, &["Coordinate Attacks"]);
        pick(
            &mut e,
            Choice::Play {
                card: 0,
                mode: 0,
                actor: Some(m),
                target: Target::Minion(ilse),
            },
        );
        pick(&mut e, Choice::Pass);
        expect(&mut e, SeatId(0), WindowLabel::CombatBeforeRange);
        pick(&mut e, Choice::Pass);
        pick_when(&mut e, play(0, 0, karl));
        never_offered_until(&mut e, SeatId(0), WindowLabel::MinionPhase, michael_use(m));
        assert_eq!(blood(&e, karl), 4, "Coordinate Attacks combat was fought");
    }

    // 5. Blocked rush continued with Form of Mist [PRO] -> succeeds -> Michael
    // IS offered his ability in the resulting action-success combat.
    {
        let mut e = Engine::bare(2);
        let m = e.add_minion(SeatId(0), find_card("Michael diCarlo"), 5, false);
        e.state.minions[m.index()].gained_levels = vec!["pro", "pro"];
        e.add_minion(SeatId(0), plain("Brujah", 0), 4, false);
        let x = e.add_minion(SeatId(1), plain("Ventrue", 0), 5, false);
        let z = e.add_minion(SeatId(1), plain("Gangrel", 0), 5, false);
        e.state.turn = 4;
        hand(&mut e, 0, &["Bum's Rush", "Form of Mist"]);
        pick(
            &mut e,
            Choice::Play {
                card: 0,
                mode: 0,
                actor: Some(m),
                target: Target::Minion(x),
            },
        );
        pick(&mut e, block(z));
        // Not offered in the block combat; play Form of Mist [PRO] to
        // continue.
        let req = expect(&mut e, SeatId(0), WindowLabel::CombatStrike);
        assert!(!req.options.contains(&michael_use(m)));
        pick(&mut e, play(0, 1, m));
        pick_when(&mut e, Choice::ContinueAction);
        // x declines block; rush succeeds into an ActionSuccess combat.
        let req = until(&mut e, SeatId(0), WindowLabel::CombatBeforeRange);
        assert!(
            req.options.contains(&michael_use(m)),
            "continued rush enters ActionSuccess combat"
        );
        pick(&mut e, michael_use(m));
        assert_eq!(
            e.combat().expect("rush combat").range,
            zvtes::combat::Range::Long
        );
    }
}

// Erick "Shophet125" Franco's conviction gain applies only to the initial
// combat of his enter-combat action, not Psyche! or Blissful Agony follow-ups.
#[test]
fn erick_franco_cannot_gain_conviction_in_follow_up_combats() {
    let erick_use = |m: MinionId| Choice::UseAbility {
        source: AbilitySource::Vampire(m),
        ability: 0,
        actor: None,
        target: Target::None,
    };

    // 1. Psyche! follow-up combat.
    {
        let mut e = Engine::bare(2);
        let erick = e.add_minion(
            SeatId(0),
            find_card("Erick \"Shophet125\" Franco"),
            4,
            false,
        );
        e.add_minion(SeatId(0), plain("Brujah", 0), 4, false);
        let x = e.add_minion(SeatId(1), plain("Ventrue", 0), 5, false);
        e.state.minions[x.index()].gained_levels = vec!["cel", "cel"];
        e.state.turn = 4;
        hand(&mut e, 0, &["Bum's Rush", "Second Sight", "Second Sight"]);
        hand(&mut e, 1, &["Psyche!"]);
        pick(
            &mut e,
            Choice::Play {
                card: 0,
                mode: 0,
                actor: Some(erick),
                target: Target::Minion(x),
            },
        );
        pick(&mut e, Choice::Pass);
        pick(&mut e, erick_use(erick));
        pick(
            &mut e,
            Choice::TakeFrom {
                zone: zvtes::decision::Zone::Hand,
                card: find_library("Second Sight"),
            },
        );
        pick_when(&mut e, play(0, 1, x)); // Psyche! [CEL]
        never_offered_until(
            &mut e,
            SeatId(0),
            WindowLabel::MinionPhase,
            erick_use(erick),
        );
        assert_eq!(e.state.convictions(erick).len(), 1);
    }

    // 2. Coordinate Attacks follow-up combat with a second monster.
    {
        let mut e = Engine::bare(2);
        let erick = e.add_minion(
            SeatId(0),
            find_card("Erick \"Shophet125\" Franco"),
            4,
            false,
        );
        e.add_minion(SeatId(0), plain("Brujah", 0), 4, false);
        let ilse = e.add_minion(SeatId(1), find_card("Ilse"), 5, false);
        let karl = e.add_minion(SeatId(1), find_card("Karl"), 5, false);
        e.state.turn = 4;
        hand(&mut e, 0, &["Bum's Rush", "Second Sight", "Second Sight"]);
        hand(&mut e, 1, &["Coordinate Attacks"]);
        pick(
            &mut e,
            Choice::Play {
                card: 0,
                mode: 0,
                actor: Some(erick),
                target: Target::Minion(ilse),
            },
        );
        pick(&mut e, Choice::Pass);
        pick(&mut e, erick_use(erick));
        pick(
            &mut e,
            Choice::TakeFrom {
                zone: zvtes::decision::Zone::Hand,
                card: find_library("Second Sight"),
            },
        );
        pick_when(&mut e, play(0, 0, karl));
        never_offered_until(
            &mut e,
            SeatId(0),
            WindowLabel::MinionPhase,
            erick_use(erick),
        );
        assert_eq!(e.state.convictions(erick).len(), 1);
    }
}

// Backstab is usable only by the blocking vampire in the initial block combat,
// not in a Psyche! or Hidden Lurker follow-up combat.
#[test]
fn backstab_is_not_offered_in_follow_up_combats() {
    // 1. Psyche! follow-up combat after a block.
    {
        let mut e = Engine::bare(2);
        let a = e.add_minion(SeatId(0), plain("Brujah", 0), 5, false);
        e.state.minions[a.index()].gained_levels = vec!["cel", "cel"];
        e.add_minion(SeatId(0), plain("Brujah", 1), 4, false);
        let x = e.add_minion(SeatId(1), plain("Ventrue", 0), 5, false);
        e.state.minions[x.index()].gained_levels = vec!["cel"];
        e.state.turn = 4;
        hand(&mut e, 0, &["Psyche!"]);
        hand(&mut e, 1, &["Backstab"]);
        blocked_bleed(&mut e, a, x);
        // Decline Backstab in initial block combat; a plays Psyche! [CEL].
        pick_when(&mut e, play(0, 1, a));
        never_offered_until(&mut e, SeatId(0), WindowLabel::MinionPhase, play(0, 0, x));
        assert_eq!(blood(&e, x), 3, "both combats fought without Backstab");
    }

    // 2. Hidden Lurker follow-up combat after a block.
    {
        let mut e = Engine::bare(2);
        let a = e.add_minion(SeatId(0), plain("Brujah", 0), 5, false);
        let l = e.add_minion(SeatId(0), vampire_with("obf", 0), 5, false);
        e.add_minion(SeatId(0), plain("Brujah", 1), 4, false);
        let x = e.add_minion(SeatId(1), plain("Ventrue", 0), 5, false);
        e.state.minions[x.index()].gained_levels = vec!["cel"];
        e.state.turn = 4;
        hand(&mut e, 0, &["Hidden Lurker"]);
        hand(&mut e, 1, &["Backstab"]);
        blocked_bleed(&mut e, a, x);
        pick_when(&mut e, play(0, 0, l)); // Hidden Lurker
        never_offered_until(&mut e, SeatId(0), WindowLabel::MinionPhase, play(0, 0, x));
        assert_eq!(
            blood(&e, x),
            3,
            "block combat and Hidden Lurker combat fought"
        );
    }
}

// Block-origin combat abilities (Foresee, Phobia, The Spawning Pool, Padraic
// Conroy, Jason, Haven Affinity + Sniper Rifle) apply only to the initial
// block combat, not Psyche! follow-ups or slave replacement combats.
#[test]
fn block_origin_combat_abilities_do_not_leak_into_follow_up_combats() {
    // 1. Foresee + Psyche!: offered in block combat, not in Psyche! combat.
    {
        let mut e = Engine::bare(2);
        let a = e.add_minion(SeatId(0), plain("Brujah", 0), 5, false);
        e.state.minions[a.index()].gained_levels = vec!["cel", "cel"];
        e.add_minion(SeatId(0), plain("Brujah", 1), 4, false);
        let x = e.add_minion(SeatId(1), find_card("Earl \"Shaka74\" Deams"), 4, false);
        let foresee = in_play(&mut e, 1, "Foresee", Some(x));
        in_play(&mut e, 1, "Second Sight", Some(x));
        e.state.turn = 4;
        hand(&mut e, 0, &["Psyche!"]);
        blocked_bleed(&mut e, a, x);
        let fs_use = ability(foresee.0, 0);
        let req = expect(&mut e, SeatId(1), WindowLabel::CombatBeforeRange);
        assert!(req.options.contains(&fs_use));
        pick(&mut e, Choice::Pass);
        pick_when(&mut e, play(0, 1, a)); // Psyche! [CEL]
        never_offered_until(&mut e, SeatId(0), WindowLabel::MinionPhase, fs_use);
    }

    // 2. Phobia + Psyche!: offered in block combat, not in Psyche! combat.
    {
        let mut e = Engine::bare(2);
        let a = e.add_minion(SeatId(0), plain("Brujah", 0), 5, false);
        e.state.minions[a.index()].gained_levels = vec!["cel", "cel"];
        e.add_minion(SeatId(0), plain("Brujah", 1), 4, false);
        let x = e.add_minion(SeatId(1), plain("Ventrue", 0), 5, false);
        let phobia = in_play(&mut e, 1, "Phobia", Some(a));
        e.state.cards[phobia.index()].counters = 5;
        e.state.turn = 4;
        hand(&mut e, 0, &["Psyche!"]);
        blocked_bleed(&mut e, a, x);
        let ph_use = ability(phobia.0, 1);
        let req = expect(&mut e, SeatId(1), WindowLabel::CombatBeforeRange);
        assert!(req.options.contains(&ph_use));
        pick(&mut e, Choice::Pass);
        pick_when(&mut e, play(0, 1, a)); // Psyche! [CEL]
        never_offered_until(&mut e, SeatId(0), WindowLabel::MinionPhase, ph_use);
    }

    // 3. The Spawning Pool + Psyche!: round 2 of a Psyche! combat does not
    // offer The Spawning Pool.
    {
        let mut e = Engine::bare(2);
        let a = e.add_minion(SeatId(0), fixture_vampire(|c| c.capacity >= 6, 0), 6, false);
        e.state.minions[a.index()].gained_levels = vec!["cel", "cel"];
        e.add_minion(SeatId(0), plain("Brujah", 1), 4, false);
        let x = e.add_minion(SeatId(1), fixture_vampire(|c| c.capacity >= 6, 1), 6, false);
        let pool_loc = in_play(&mut e, 1, "Spawning Pool, The", None);
        e.state.cards[pool_loc.index()].counters = 2;
        e.state.turn = 4;
        hand(&mut e, 0, &["Psyche!", "Psyche!"]);
        blocked_bleed(&mut e, a, x);
        // Round 1 of block combat: play Psyche! [CEL] to queue a new combat.
        pick_when(&mut e, play(0, 1, a));
        // Round 1 of Psyche! combat: press with second Psyche! [cel] to
        // reach round 2.
        pick_when(&mut e, play(0, 0, a));
        let sp_use = ability(pool_loc.0, 1);
        never_offered_until(&mut e, SeatId(0), WindowLabel::MinionPhase, sp_use);
        assert_eq!(
            blood(&e, a),
            3,
            "3 rounds of hand strikes, no Spawning Pool"
        );
    }

    // 4. Padraic Conroy + Psyche!: discards once for the initial block combat,
    // not again for the Psyche! follow-up combat.
    {
        let mut e = Engine::bare(2);
        let older = fixture_vampire(|c| c.capacity >= 7, 0);
        let a = e.add_minion(SeatId(0), older, 7, false);
        e.state.minions[a.index()].gained_levels = vec!["cel", "cel"];
        e.add_minion(SeatId(0), plain("Brujah", 0), 4, false);
        let p = e.add_minion(SeatId(1), find_card("Padraic Conroy"), 4, false);
        e.state.turn = 4;
        hand(&mut e, 0, &["Psyche!"]);
        hand(&mut e, 1, &["Fake Out", "Fake Out"]);
        blocked_bleed(&mut e, a, p);
        request(&mut e);
        assert_eq!(e.state.seats[1].ash.len(), 1, "discarded once on block");
        pick_when(&mut e, play(0, 1, a)); // Psyche! [CEL]
        until(&mut e, SeatId(0), WindowLabel::MinionPhase);
        assert_eq!(
            e.state.seats[1].ash.len(),
            1,
            "no second discard in Psyche!"
        );
    }

    // 5. Jason, The World's Voice + Psyche!: blocker burns 1 blood after the
    // initial block combat, not a second time after the Psyche! follow-up.
    {
        let mut e = Engine::bare(2);
        let j = e.add_minion(SeatId(0), find_card("Jason, The World's Voice"), 6, false);
        e.state.minions[j.index()].gained_levels = vec!["cel", "cel"];
        e.add_minion(SeatId(0), plain("Brujah", 0), 4, false);
        let b = e.add_minion(SeatId(1), plain("Ventrue", 0), 6, false);
        e.state.turn = 4;
        hand(&mut e, 0, &["Psyche!"]);
        pick_when(&mut e, bleed(j));
        pick_when(&mut e, block(b));
        pick_when(&mut e, play(0, 1, j)); // Psyche! [CEL]
        until(&mut e, SeatId(0), WindowLabel::MinionPhase);
        assert_eq!(
            blood(&e, b),
            6 - 1 - 1 - 1,
            "two hand strikes plus one Jason burn (not two)"
        );
    }

    // 6. Slave replacement combat (ANK 20200115): neither Haven Affinity
    // (superior combat cards) nor Sniper Rifle (set range long) applies.
    {
        let mut e = Engine::bare(2);
        let tremere = e.add_minion(SeatId(0), plain("Tremere", 0), 5, false);
        let slave = e.add_minion(SeatId(0), find_card("Cedric"), 5, false);
        e.add_minion(SeatId(0), plain("Brujah", 0), 4, false);
        let tzim = e.add_minion(SeatId(1), plain("Tzimisce", 0), 5, false);
        e.state.minions[tzim.index()].gained_levels = vec!["vic"]; // basic only
        let rifle = in_play(&mut e, 1, "Sniper Rifle", Some(tzim));
        in_play(&mut e, 1, "Haven Affinity", Some(tzim));
        e.state.turn = 4;
        hand(&mut e, 1, &["Breath of the Dragon"]);
        blocked_bleed(&mut e, tremere, tzim);
        // Cedric (Tremere slave) takes the combat instead of the Tremere.
        let take_combat = Choice::UseAbility {
            source: AbilitySource::Vampire(slave),
            ability: 1,
            actor: None,
            target: Target::None,
        };
        pick(&mut e, take_combat);
        let rifle_set = ability(rifle.0, 1);
        // Neither Sniper Rifle nor Breath of the Dragon [VIC] is offered.
        never_offered_where(&mut e, SeatId(0), WindowLabel::MinionPhase, |o| {
            *o == rifle_set || *o == play(0, 1, tzim)
        });
    }
}

// After-resolution block checks (CombatFromBlock for Hidden Lurker,
// ActorHasBlocked for Cedric) still work after a block combat + Psyche! chain.
#[test]
fn after_resolution_block_checks_survive_psyche_follow_up() {
    let mut e = Engine::bare(2);
    let a = e.add_minion(SeatId(0), plain("Brujah", 0), 5, false);
    e.state.minions[a.index()].gained_levels = vec!["cel", "cel"];
    let l = e.add_minion(SeatId(0), vampire_with("obf", 0), 5, false);
    e.add_minion(SeatId(0), plain("Brujah", 1), 4, false);
    let cedric = e.add_minion(SeatId(1), find_card("Cedric"), 5, false);
    e.state.turn = 4;
    hand(&mut e, 0, &["Psyche!", "Hidden Lurker"]);
    blocked_bleed(&mut e, a, cedric);
    pick_when(&mut e, play(0, 1, a));
    // After Psyche! combat ends, ActionAfterResolution still offers Hidden
    // Lurker to seat 0 and Cedric's unlock to seat 1.
    let req = expect(&mut e, SeatId(0), WindowLabel::ActionAfterResolution);
    assert!(
        req.options.contains(&play(0, 0, l)),
        "Hidden Lurker offered after Psyche! combat"
    );
    pick(&mut e, Choice::Pass);
    let cedric_unlock = Choice::UseAbility {
        source: AbilitySource::Vampire(cedric),
        ability: 0,
        actor: None,
        target: Target::None,
    };
    let req = expect(&mut e, SeatId(1), WindowLabel::ActionAfterResolution);
    assert!(
        req.options.contains(&cedric_unlock),
        "Cedric unlock offered after Psyche! combat"
    );
    pick(&mut e, cedric_unlock);
    until(&mut e, SeatId(0), WindowLabel::MinionPhase);
    assert!(!e.state.minions[cedric.index()].locked);
}
