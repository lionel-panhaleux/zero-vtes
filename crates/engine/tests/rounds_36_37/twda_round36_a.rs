//! Round 36, track A (`ADDED_BATCHES`): the 1994-2000 sets completed, the
//! combat cards, the modifiers and reactions, and the allies, retainers and
//! equipment of its first half. Windows with a single option are elided, so
//! the scripts only stop where a real decision exists.

use zvtes::cards::{Lasting, Target};
use zvtes::combat::Range;
use zvtes::crypt::{Sect, Title, CRYPT};
use zvtes::decision::{ActionKind, Choice, WindowLabel};
use zvtes::game::Engine;
use zvtes::ids::{MinionId, SeatId};
use zvtes::state::{find_card, find_library, CardId, Expiry};

use crate::common;
use common::*;

// ---- Helpers ----------------------------------------------------------------

/// `n` seats at seat 0's minion phase, turn 4, 10 pool each.
fn game(n: usize) -> Engine {
    let mut e = Engine::bare(n);
    for s in &mut e.state.seats {
        s.pool = 10;
    }
    e.state.turn = 4;
    e
}

/// The `nth` untitled fixture vampire matching `f` (`fixture_vampire`).
#[track_caller]
fn textless(f: impl Fn(&zvtes::crypt::CryptCard) -> bool, nth: usize) -> u16 {
    fixture_vampire(|c| f(c) && c.title == Title::None, nth)
}

/// No printed stealth (`fixture_rank` 2): a block of it is not futile.
fn no_stealth(c: &zvtes::crypt::CryptCard) -> bool {
    let i = CRYPT
        .iter()
        .position(|x| x.id == c.id)
        .expect("in the crypt");
    fixture_rank(i as u16) != Some(2)
}

/// Seat 0's A (6 blood) and a second vampire, seat 1's X (6 blood) and a
/// second one: fixture vampires of capacity 7 or more, A with `a_levels`
/// and X with `x_levels` gained.
fn duel(a_levels: &[&'static str], x_levels: &[&'static str]) -> (Engine, MinionId, MinionId) {
    let mut e = game(2);
    let big = |c: &zvtes::crypt::CryptCard| c.capacity >= 7 && no_stealth(c);
    let a = e.add_minion(SeatId(0), textless(big, 0), 6, false);
    e.add_minion(SeatId(0), textless(big, 1), 4, false);
    let x = e.add_minion(SeatId(1), textless(big, 2), 6, false);
    e.add_minion(SeatId(1), textless(big, 3), 4, false);
    e.state.minions[a.index()].gained_levels = a_levels.to_vec();
    e.state.minions[x.index()].gained_levels = x_levels.to_vec();
    (e, a, x)
}

/// A bleeds, X blocks: their combat begins.
fn fight(e: &mut Engine, a: MinionId, x: MinionId) {
    pick(e, bleed(a));
    pick_when(e, block(x));
}

/// The cards named `name` in play on `m` (not effect-only stand-ins).
fn placed(e: &Engine, name: &str, m: MinionId) -> Vec<CardId> {
    let card = find_library(name);
    e.state
        .cards
        .iter()
        .enumerate()
        .filter(|(_, c)| c.card == card && c.in_play && !c.effect_only && c.host == Some(m))
        .map(|(i, _)| CardId(i as u32))
        .collect()
}

/// The hand card `card` played by `actor` in `mode` on `target`.
fn play_on(card: u8, mode: u8, actor: MinionId, target: Target) -> Choice {
    Choice::Play {
        card,
        mode,
        actor: Some(actor),
        target,
    }
}

/// The damage pending on combat side `side`: (normal, aggravated).
fn pending(e: &Engine, side: usize) -> (u8, u8) {
    let p = e.combat().expect("combat").sides[side].pending;
    (p.normal, p.aggravated)
}

fn ash_has(e: &Engine, seat: usize, name: &str) -> bool {
    e.state.seats[seat].ash.contains(&find_library(name))
}

fn torpid(e: &Engine, m: MinionId) -> bool {
    let v = &e.state.minions[m.index()];
    v.in_play && v.in_torpor
}

fn is_play_of(o: &Choice, card: u8, m: MinionId) -> bool {
    matches!(o, Choice::Play { card: c, actor: Some(x), .. } if *c == card && *x == m)
}

fn range(e: &Engine) -> Range {
    e.combat().expect("combat").range
}

/// Pass every decision to seat 0's minion phase, hand-striking.
fn finish(e: &mut Engine) {
    until(e, SeatId(0), WindowLabel::MinionPhase);
}

// ---- Adaptability -----------------------------------------------------------

/// Adaptability [pro]: "This vampire treats all aggravated damage from the
/// opposing minion's strike as normal damage." X's aggravated hand strike
/// (1): offered only in the prevention step, A mends it with blood, no
/// torpor.
#[test]
fn adaptability_takes_the_strikes_aggravated_damage_as_normal() {
    let (mut e, a, x) = duel(&["pro"], &[]);
    e.state.minions[x.index()]
        .timed
        .push((Lasting::AggravatedHands, Expiry::Combat, SeatId(1)));
    hand(&mut e, 0, &["Adaptability"]);
    fight(&mut e, a, x);
    let req = offering(&mut e, play(0, 0, a));
    assert_eq!(req.window, WindowLabel::CombatPrevention);
    e.choose(index_of(&req, play(0, 0, a)));
    finish(&mut e);
    assert_eq!(blood(&e, a), 6 - 1 - 1, "its cost and 1 normal");
    assert!(!torpid(&e, a));
}

/// "[PRO] Cannot be used if there is no damage to prevent." [LSJ 20001114]
/// X's normal hand strike: neither mode is ever offered.
#[test]
fn adaptability_is_not_offered_without_aggravated_strike_damage() {
    let (mut e, a, x) = duel(&["pro", "pro"], &[]);
    hand(&mut e, 0, &["Adaptability"]);
    fight(&mut e, a, x);
    never_offered_where(&mut e, SeatId(0), WindowLabel::MinionPhase, |o| {
        is_play_of(o, 0, a)
    });
}

/// Adaptability [PRO]: "Prevent all aggravated damage from the opposing
/// minion's strike": X's aggravated Burst of Sunlight-free hand strike
/// prevented whole, A losing only the card's cost.
#[test]
fn adaptability_superior_prevents_the_strikes_aggravated_damage() {
    let (mut e, a, x) = duel(&["pro", "pro"], &[]);
    e.state.minions[x.index()]
        .timed
        .push((Lasting::AggravatedHands, Expiry::Combat, SeatId(1)));
    hand(&mut e, 0, &["Adaptability"]);
    fight(&mut e, a, x);
    pick_when(&mut e, play(0, 1, a));
    finish(&mut e);
    assert_eq!(blood(&e, a), 6 - 1, "its cost only");
    assert!(!torpid(&e, a));
}

// ---- Arms of the Abyss ------------------------------------------------------

/// Arms of the Abyss [OBT]: "Strike: dodge … with 1 additional strike
/// (limited)": X's hand strike dodged, then A's additional hand strike
/// lands; a second limited additional strike (Pursuit-like Arms of the
/// Abyss again) is not offered for it.
#[test]
fn arms_of_the_abyss_superior_dodges_with_an_additional_strike() {
    let (mut e, a, x) = duel(&["obt", "obt"], &[]);
    hand(&mut e, 0, &["Arms of the Abyss", "Arms of the Abyss"]);
    fight(&mut e, a, x);
    pick_when(&mut e, play(0, 1, a));
    let req = until(&mut e, SeatId(0), WindowLabel::CombatStrike);
    assert!(
        !req.options.contains(&play(0, 1, a)),
        "no second limited additional strike"
    );
    e.choose(index_of(&req, Choice::HandStrike));
    finish(&mut e);
    assert_eq!(blood(&e, a), 6, "X's strike dodged");
    assert_eq!(blood(&e, x), 6 - 1, "the additional hand strike only");
}

// ---- Call the Lamprey -------------------------------------------------------

/// Call the Lamprey [obt]: "steal 1 blood from the opposing ally. Only
/// usable during combat with an ally": not against a vampire; against a
/// 3-life ally, it ends at 2 and A gains 1.
#[test]
fn call_the_lamprey_steals_an_allys_life() {
    let (mut e, a, x) = duel(&["obt"], &[]);
    hand(&mut e, 0, &["Call the Lamprey"]);
    fight(&mut e, a, x);
    never_offered_until(&mut e, SeatId(0), WindowLabel::MinionPhase, play(0, 0, a));

    let (mut e, a, _) = duel(&["obt"], &[]);
    e.state.minions[a.index()].blood = 4;
    let ally = e.add_ally(SeatId(1), find_library("Carlton Van Wyk"));
    e.state.minions[ally.index()].blood = 3;
    hand(&mut e, 0, &["Call the Lamprey"]);
    fight(&mut e, a, ally);
    pick_when(&mut e, play(0, 0, a));
    finish(&mut e);
    assert_eq!(blood(&e, ally), 3 - 1);
    assert_eq!(blood(&e, a), 4 + 1, "the stolen point (a 0-strength ally)");
}

/// "[OBT] Can be played against a vampire with no blood." [RTR 20010711]
/// Against X with none: offered, nothing gained.
#[test]
fn call_the_lamprey_superior_against_an_empty_vampire() {
    let (mut e, a, x) = duel(&["obt", "obt"], &[]);
    e.state.minions[x.index()].blood = 0;
    hand(&mut e, 0, &["Call the Lamprey"]);
    fight(&mut e, a, x);
    pick_when(&mut e, play(0, 1, a));
    finish(&mut e);
    assert_eq!(blood(&e, a), 6 - 1, "X's hand strike only");
    assert_eq!(blood(&e, x), 0);
}

// ---- Channeling the Beast and Growing Fury ----------------------------------

/// Channeling the Beast: "hand strike … at +1 damage". "Additional damage
/// inherits all of the properties of the base damage." [RTR 19970630] [TOM
/// 19960225] A's hands aggravated: X faces 2 aggravated.
#[test]
fn channeling_the_beast_adds_one_to_a_hand_or_melee_strike() {
    let (mut e, a, x) = duel(&[], &["for"]);
    e.state.minions[a.index()]
        .timed
        .push((Lasting::AggravatedHands, Expiry::Combat, SeatId(0)));
    hand(&mut e, 0, &["Channeling the Beast"]);
    hand(&mut e, 1, &["Skin of Rock"]);
    fight(&mut e, a, x);
    pick_when(&mut e, play(0, 0, a));
    offering(&mut e, play(0, 0, x));
    assert_eq!(pending(&e, 1), (0, 2), "strength 1 + 1, aggravated");

    let (mut e, a, x) = duel(&[], &[]);
    let sword = in_play(&mut e, 0, "Bastard Sword", Some(a));
    hand(&mut e, 0, &["Channeling the Beast"]);
    fight(&mut e, a, x);
    pick_when(&mut e, play_on(0, 1, a, Target::Card(sword)));
    finish(&mut e);
    assert_eq!(blood(&e, x), 6 - 3, "strength 1, +1 the sword, +1");
}

/// "Adding damage to a strike that does not deal damage does nothing."
/// [RTR 19960221] Growing Fury: "Not usable first round of combat": never
/// in round 1; in round 2 [POT]'s hand strike lands strength + 3.
#[test]
fn growing_fury_waits_for_the_second_round() {
    let (mut e, a, x) = duel(&["pot", "pot", "obf"], &[]);
    hand(&mut e, 0, &["Growing Fury", "Fade from View"]);
    fight(&mut e, a, x);
    let fury = |o: &Choice| is_play_of(o, 0, a);
    loop {
        let req = request(&mut e);
        assert!(!req.options.iter().any(fury), "round 1: {:?}", req.window);
        if req.window == WindowLabel::CombatPress && req.seat == SeatId(0) {
            e.choose(index_of(&req, play(1, 0, a)));
            break;
        }
        e.choose(fallback(&req));
    }
    pick_when(&mut e, play(0, 2, a));
    finish(&mut e);
    assert_eq!(blood(&e, x), 6 - 1 - 4, "round 1's 1, round 2's 1 + 3");
}

// ---- Eyes of the Serpent ----------------------------------------------------

/// Eyes of the Serpent [ser]: "This acting minion cannot be blocked by
/// allies until the end of this action": X's ally is offered no block, X
/// still is. [SER]: "Strike: combat ends. Only usable in combat with an
/// ally."
#[test]
fn eyes_of_the_serpent_bars_ally_blockers_and_ends_combat_with_an_ally() {
    let (mut e, a, x) = duel(&["ser"], &[]);
    let ally = e.add_ally(SeatId(1), find_library("Carlton Van Wyk"));
    hand(&mut e, 0, &["Eyes of the Serpent"]);
    pick(&mut e, bleed(a));
    pick_when(&mut e, play(0, 0, a));
    let req = until(&mut e, SeatId(1), WindowLabel::ActionBlock);
    assert!(!req.options.contains(&block(ally)));
    assert!(req.options.contains(&block(x)));

    let (mut e, a, x) = duel(&["ser", "ser"], &[]);
    hand(&mut e, 0, &["Eyes of the Serpent"]);
    fight(&mut e, a, x);
    never_offered_until(&mut e, SeatId(0), WindowLabel::MinionPhase, play(0, 1, a));

    let (mut e, a, _) = duel(&["ser", "ser"], &[]);
    let ally = e.add_ally(SeatId(1), find_library("Carlton Van Wyk"));
    e.state.minions[ally.index()].blood = 3;
    hand(&mut e, 0, &["Eyes of the Serpent"]);
    fight(&mut e, a, ally);
    pick_when(&mut e, play(0, 1, a));
    finish(&mut e);
    assert!(e.combat().is_none());
    assert_eq!(blood(&e, ally), 3, "combat ended before the strikes");
}

// ---- Fade from View, Quick Exit, Open Grate, Movement of the Mind ----------

/// Fade from View: "[obf] Press. [OBF] Strike: dodge." [obf] continues
/// the combat (both hand strikes land twice); [OBF] dodges X's strike.
#[test]
fn fade_from_view_presses_or_dodges() {
    let (mut e, a, x) = duel(&["obf"], &[]);
    hand(&mut e, 0, &["Fade from View"]);
    fight(&mut e, a, x);
    pick_when(&mut e, play(0, 0, a));
    finish(&mut e);
    assert_eq!((blood(&e, a), blood(&e, x)), (6 - 1 - 2, 6 - 2));

    let (mut e, a, x) = duel(&["obf", "obf"], &[]);
    hand(&mut e, 0, &["Fade from View"]);
    fight(&mut e, a, x);
    pick_when(&mut e, play(0, 1, a));
    finish(&mut e);
    assert_eq!((blood(&e, a), blood(&e, x)), (6 - 1, 6));
}

/// "Press, only usable to end combat" (Open Grate, Quick Exit [obf],
/// Movement of the Mind [tha]): never offered without a press to continue
/// standing; against X's Fade from View press, it ends the combat after one
/// round. Quick Exit [OBF] dodges; Movement of the Mind [THA] maneuvers to
/// long range.
#[test]
fn ending_presses_only_answer_a_continue_press() {
    for (name, mode, levels) in [
        ("Open Grate", 0u8, &["obf"][..0]),
        ("Quick Exit", 0, &["obf"][..]),
        ("Movement of the Mind", 0, &["tha"][..]),
    ] {
        let (mut e, a, x) = duel(levels, &[]);
        hand(&mut e, 0, &[name]);
        fight(&mut e, a, x);
        never_offered_until(
            &mut e,
            SeatId(0),
            WindowLabel::MinionPhase,
            play(0, mode, a),
        );

        let (mut e, a, x) = duel(levels, &["obf"]);
        hand(&mut e, 0, &[name]);
        hand(&mut e, 1, &["Fade from View"]);
        fight(&mut e, a, x);
        pick_when(&mut e, play(0, 0, x));
        pick_when(&mut e, play(0, mode, a));
        finish(&mut e);
        assert_eq!(
            (blood(&e, a), blood(&e, x)),
            (6 - 1, 6 - 1 - 1),
            "{name}: one round, Fade from View's cost"
        );
    }

    let (mut e, a, x) = duel(&["obf", "obf"], &[]);
    hand(&mut e, 0, &["Quick Exit"]);
    fight(&mut e, a, x);
    pick_when(&mut e, play(0, 1, a));
    finish(&mut e);
    assert_eq!(blood(&e, a), 6, "dodged");

    let (mut e, a, x) = duel(&["tha", "tha"], &[]);
    hand(&mut e, 0, &["Movement of the Mind"]);
    fight(&mut e, a, x);
    pick_when(&mut e, play(0, 1, a));
    finish(&mut e);
    assert_eq!(
        (blood(&e, a), blood(&e, x)),
        (6, 6),
        "long range: no hand strike"
    );
}

// ---- Fleshcraft -------------------------------------------------------------

/// "The rest of the effect applies if the damage is prevented, it does
/// not if it is dodged." [LSJ 19990106-2] X prevents the 1 damage (Skin of
/// Rock): Fleshcraft is on X, the card itself, not in A's ash heap; dodged
/// (Fade from View [OBF]), it stays in the ash heap.
#[test]
fn fleshcraft_prevented_still_goes_on_the_opponent() {
    let (mut e, a, x) = duel(&["vic"], &["for"]);
    hand(&mut e, 0, &["Fleshcraft"]);
    hand(&mut e, 1, &["Skin of Rock"]);
    fight(&mut e, a, x);
    pick_when(&mut e, play(0, 0, a));
    pick_when(&mut e, play(0, 0, x));
    finish(&mut e);
    assert_eq!(blood(&e, x), 6, "prevented");
    assert_eq!(placed(&e, "Fleshcraft", x).len(), 1);
    assert!(!ash_has(&e, 0, "Fleshcraft"));

    let (mut e, a, x) = duel(&["vic"], &["obf", "obf"]);
    hand(&mut e, 0, &["Fleshcraft"]);
    hand(&mut e, 1, &["Fade from View"]);
    fight(&mut e, a, x);
    pick_when(&mut e, play(0, 0, a));
    pick_when(&mut e, play(0, 1, x));
    finish(&mut e);
    assert!(placed(&e, "Fleshcraft", x).is_empty());
    assert!(ash_has(&e, 0, "Fleshcraft"));
}

/// "The action to burn Fleshcraft suffers the -1 stealth penalty, so it
/// is usually a 0 stealth action." [LSJ 19970224] X's burn action declared
/// at 0 stealth ([vic]) or -1 ([VIC]); an ally under it is offered the
/// action too; once it succeeds, the card is in A's ash heap.
#[test]
fn fleshcraft_host_burns_it_at_its_own_penalty() {
    for (mode, stealth) in [(0u8, 0i8), (1, -1)] {
        let mut e = game(2);
        let x = e.add_minion(SeatId(0), textless(|c| c.capacity >= 4, 0), 4, false);
        e.add_minion(SeatId(0), textless(|c| c.capacity >= 4, 1), 4, false);
        e.add_minion(SeatId(1), textless(|c| c.capacity >= 4, 2), 4, false);
        let craft = in_play_mode(&mut e, 1, "Fleshcraft", Some(x), mode);
        pick(&mut e, granted(craft.0, x));
        request(&mut e);
        let a = e.action().expect("the burn action");
        assert_eq!(a.stealth(&e.state), stealth as i32);
        finish_turn(&mut e);
        assert!(ash_has(&e, 1, "Fleshcraft"));
        assert!(!e.state.cards[craft.index()].in_play);
    }
    let mut e = game(2);
    let ally = e.add_ally(SeatId(0), find_library("Carlton Van Wyk"));
    let craft = in_play(&mut e, 1, "Fleshcraft", Some(ally));
    let req = request(&mut e);
    assert!(req.options.contains(&granted(craft.0, ally)));
}

/// Pass to seat 1's minion phase.
fn finish_turn(e: &mut Engine) {
    until(e, SeatId(1), WindowLabel::MinionPhase);
}

// ---- Well-Aimed Car ---------------------------------------------------------

/// Well-Aimed Car: "Strike: 4R damage; only usable at long range. Not
/// usable first round of combat." Round 1 at long range (A's Movement of
/// the Mind [THA]): never; round 2 at long range: X takes 4.
#[test]
fn well_aimed_car_long_range_after_the_first_round() {
    let (mut e, a, x) = duel(&["pot", "tha", "tha", "obf"], &[]);
    hand(
        &mut e,
        0,
        &[
            "Well-Aimed Car",
            "Movement of the Mind",
            "Fade from View",
            "Movement of the Mind",
        ],
    );
    fight(&mut e, a, x);
    pick_when(&mut e, play(1, 1, a));
    request(&mut e);
    assert_eq!(range(&e), Range::Long);
    let car = |o: &Choice| is_play_of(o, 0, a);
    loop {
        let req = request(&mut e);
        assert!(!req.options.iter().any(car), "round 1");
        if req.window == WindowLabel::CombatPress && req.seat == SeatId(0) {
            e.choose(index_of(&req, play(1, 0, a)));
            break;
        }
        e.choose(fallback(&req));
    }
    pick_when(&mut e, play(1, 1, a));
    request(&mut e);
    assert_eq!(range(&e), Range::Long);
    pick_when(&mut e, play(0, 0, a));
    finish(&mut e);
    assert_eq!(blood(&e, x), 6 - 4);
}

// ---- Bloodform --------------------------------------------------------------

/// Bloodform [vic]: "Only usable in combat with an ally. Strike: combat
/// ends." Never against a vampire; against an ally the combat ends, its
/// strike unresolved.
#[test]
fn bloodform_ends_combat_with_an_ally() {
    let (mut e, a, x) = duel(&["vic"], &[]);
    hand(&mut e, 0, &["Bloodform"]);
    fight(&mut e, a, x);
    never_offered_until(&mut e, SeatId(0), WindowLabel::MinionPhase, play(0, 0, a));

    let (mut e, a, _) = duel(&["vic"], &[]);
    let ally = e.add_ally(SeatId(1), find_library("Gargoyle Slave"));
    hand(&mut e, 0, &["Bloodform"]);
    fight(&mut e, a, ally);
    pick_when(&mut e, play(0, 0, a));
    finish(&mut e);
    assert_eq!(blood(&e, a), 6, "the ally's strike never resolved");
}

/// "[VIC] Immune means damage is not inflicted, even if non-preventable or
/// outside combat." [LSJ 20010627] [LSJ 20010629] [LSJ 20090304-1]
/// "Minions that cannot strike, cannot play or use the maneuver from a
/// strike (e.g. .44 Magnum, Thrown Gate)." [LSJ 20001126] X's hand strike
/// inflicts nothing on A, A's .44 Magnum maneuver is never offered and A
/// strikes not; X's aggravated hands still send A to torpor.
#[test]
fn bloodform_superior_is_immune_to_normal_damage_and_cannot_strike() {
    let (mut e, a, x) = duel(&["vic", "vic"], &[]);
    let magnum = in_play(&mut e, 0, ".44 Magnum", Some(a));
    hand(&mut e, 0, &["Bloodform"]);
    fight(&mut e, a, x);
    pick_when(&mut e, play(0, 1, a));
    let gun = |o: &Choice| matches!(o, Choice::UseAbility { source: zvtes::cards::AbilitySource::Card(c), .. } if *c == magnum);
    loop {
        let req = request(&mut e);
        assert!(!req.options.iter().any(gun), "{:?}", req.window);
        assert!(
            !(req.seat == SeatId(0) && req.window == WindowLabel::CombatStrike),
            "A strikes not"
        );
        if (req.seat, req.window) == (SeatId(0), WindowLabel::MinionPhase) {
            break;
        }
        e.choose(fallback(&req));
    }
    assert_eq!((blood(&e, a), blood(&e, x)), (6, 6));

    let (mut e, a, x) = duel(&["vic", "vic"], &[]);
    e.state.minions[x.index()]
        .timed
        .push((Lasting::AggravatedHands, Expiry::Combat, SeatId(1)));
    hand(&mut e, 0, &["Bloodform"]);
    fight(&mut e, a, x);
    pick_when(&mut e, play(0, 1, a));
    finish(&mut e);
    assert!(torpid(&e, a), "aggravated damage lands");
}

/// "Minions can (uselessly) gain additional strikes even if they cannot
/// strike." [LSJ 19970814-2] A under Bloodform [VIC]: its Blur [cel]
/// still offered in the additional strikes step.
#[test]
fn bloodform_superior_gains_useless_additional_strikes() {
    let (mut e, a, x) = duel(&["vic", "vic", "cel"], &[]);
    hand(&mut e, 0, &["Bloodform", "Blur"]);
    fight(&mut e, a, x);
    pick_when(&mut e, play(0, 1, a));
    let req = offering(&mut e, play(0, 0, a));
    assert_eq!(req.window, WindowLabel::CombatAdditionalStrikes);
}

/// "The optional press can only be used during the current round." [TOM
/// 19960521] [ANK 20180110] Bloodform [VIC]'s press, only to end combat:
/// offered against X's Fade from View press to continue, ending the combat
/// after round 1.
#[test]
fn bloodform_superior_press_ends_combat_only_this_round() {
    let (mut e, a, x) = duel(&["vic", "vic"], &["obf"]);
    hand(&mut e, 0, &["Bloodform"]);
    hand(&mut e, 1, &["Fade from View"]);
    fight(&mut e, a, x);
    pick_when(&mut e, play(0, 1, a));
    pick_when(&mut e, play(0, 0, x));
    let req = offering(&mut e, Choice::UsePress);
    assert_eq!(
        (req.seat, req.window),
        (SeatId(0), WindowLabel::CombatPress)
    );
    e.choose(index_of(&req, Choice::UsePress));
    finish(&mut e);
    assert_eq!(blood(&e, x), 6 - 1, "Fade from View's cost; one round");
}

// ---- Fire in the Blood ------------------------------------------------------

/// Fire in the Blood [POT]: "increase strength by 1 each round for the
/// remainder of combat (e.g., this vampire will get +2 strength on the
/// next round)": A (strength 1) hits for 2, then 3 after a press; [pot]
/// for 2 both rounds.
#[test]
fn fire_in_the_blood_superior_grows_each_round() {
    for (mode, total) in [(0u8, 2 + 2), (1, 2 + 3)] {
        let (mut e, a, x) = duel(&["pot", "pot", "obf"], &[]);
        hand(&mut e, 0, &["Fire in the Blood", "Fade from View"]);
        fight(&mut e, a, x);
        pick_when(&mut e, play(0, mode, a));
        pick_when(&mut e, play(0, 0, a));
        finish(&mut e);
        assert_eq!(blood(&e, x), 6 - total, "mode {mode}");
    }
}

// ---- Body of Sun ------------------------------------------------------------

/// A Corpse Minion on `m` with `life` life.
fn retainer(e: &mut Engine, m: MinionId, life: u8) -> CardId {
    let seat = e.state.minions[m.index()].owner.0;
    let r = in_play(e, seat, "Corpse Minion", Some(m));
    e.state.cards[r.index()].counters = life;
    r
}

/// Body of Sun [pro] at close range: X takes 3 aggravated, A 3 aggravated
/// too, and both combatants' retainers lose 3 life.
#[test]
fn body_of_sun_burns_both_sides_at_close_range() {
    let (mut e, a, x) = duel(&["pro"], &[]);
    let (ra, rx) = (retainer(&mut e, a, 4), retainer(&mut e, x, 4));
    hand(&mut e, 0, &["Body of Sun"]);
    fight(&mut e, a, x);
    pick_when(&mut e, play(0, 0, a));
    finish(&mut e);
    assert!(torpid(&e, x), "3 aggravated");
    assert!(!e.state.minions[a.index()].ready(), "A's own 3 aggravated");
    assert_eq!(
        (
            e.state.cards[ra.index()].counters,
            e.state.cards[rx.index()].counters
        ),
        (1, 1)
    );
}

/// Body of Sun at long range (A's Movement of the Mind [THA]): only the 1R
/// mode is offered; 1 aggravated on each retainer.
#[test]
fn body_of_sun_at_long_range_is_one_ranged() {
    let (mut e, a, x) = duel(&["pro", "tha", "tha"], &[]);
    let (ra, rx) = (retainer(&mut e, a, 4), retainer(&mut e, x, 4));
    hand(&mut e, 0, &["Body of Sun", "Movement of the Mind"]);
    fight(&mut e, a, x);
    pick_when(&mut e, play(1, 1, a));
    let req = until(&mut e, SeatId(0), WindowLabel::CombatStrike);
    assert!(
        !req.options.contains(&play(0, 0, a)),
        "the close mode masked"
    );
    e.choose(index_of(&req, play(0, 1, a)));
    finish(&mut e);
    assert_eq!(
        (
            e.state.cards[ra.index()].counters,
            e.state.cards[rx.index()].counters
        ),
        (3, 3)
    );
}

/// Body of Sun [PRO]: "this striking minion takes no damage from this
/// card, although his or her retainers still do."
#[test]
fn body_of_sun_superior_spares_the_striker_not_its_retainers() {
    let (mut e, a, x) = duel(&["pro", "pro"], &[]);
    let ra = retainer(&mut e, a, 4);
    hand(&mut e, 0, &["Body of Sun"]);
    fight(&mut e, a, x);
    pick_when(&mut e, play(0, 2, a));
    finish(&mut e);
    assert!(!torpid(&e, a) && torpid(&e, x));
    assert_eq!(blood(&e, a), 6 - 4 - 1, "its cost, X's hand strike");
    assert_eq!(e.state.cards[ra.index()].counters, 1);
}

/// "[pro] Damage done to the striking minion is environmental." [LSJ
/// 19970801] X dodges (Fade from View [OBF]): X unharmed, A still takes
/// its 3, never offered its own Adaptability [PRO] against it (no damage
/// from the opposing strike), and both retainers lose 3.
#[test]
fn body_of_sun_dodged_still_burns_the_striker_and_the_retainers() {
    let (mut e, a, x) = duel(&["pro", "pro"], &["obf", "obf"]);
    let (ra, rx) = (retainer(&mut e, a, 4), retainer(&mut e, x, 4));
    hand(&mut e, 0, &["Body of Sun", "Adaptability"]);
    hand(&mut e, 1, &["Fade from View"]);
    fight(&mut e, a, x);
    pick_when(&mut e, play(0, 0, a));
    pick_when(&mut e, play(0, 1, x));
    never_offered_where(&mut e, SeatId(0), WindowLabel::MinionPhase, |o| {
        is_play_of(o, 0, a)
    });
    assert!(torpid(&e, a) && !torpid(&e, x));
    assert_eq!(blood(&e, x), 6 - 1, "Fade from View's cost");
    assert_eq!(
        (
            e.state.cards[ra.index()].counters,
            e.state.cards[rx.index()].counters
        ),
        (1, 1)
    );
}

/// Charnas the Imp: "Cannot be damaged by host, but does not stop host from
/// using effects which would normally damage it." [RTR 19941109] "For
/// example, the host can use Body of Sun, but would not damage Charnas as a
/// result." [LSJ 19971201] At superior (A unharmed, its retainers kept):
/// A's Corpse Minion loses 3, A's Charnas none.
#[test]
fn body_of_sun_spares_charnas_on_its_striker() {
    let (mut e, a, x) = duel(&["pro", "pro"], &[]);
    let ra = retainer(&mut e, a, 4);
    let imp = in_play(&mut e, 0, "Charnas the Imp", Some(a));
    e.state.cards[imp.index()].counters = 1;
    hand(&mut e, 0, &["Body of Sun"]);
    fight(&mut e, a, x);
    pick_when(&mut e, play(0, 2, a));
    finish(&mut e);
    assert_eq!(e.state.cards[ra.index()].counters, 1);
    let c = &e.state.cards[imp.index()];
    assert!(c.in_play && c.counters == 1, "Charnas untouched");
}

/// Body of Sun's "the same amount": the printed 3, not Target Head's +2
/// ("The strike does +2 damage"; RTR 19960221): both combatants'
/// retainers lose 3 of their 6 life.
#[test]
fn body_of_sun_side_damage_is_the_printed_amount() {
    let (mut e, a, x) = duel(&["pro"], &[]);
    let (ra, rx) = (retainer(&mut e, a, 6), retainer(&mut e, x, 6));
    hand(&mut e, 0, &["Body of Sun", "Target Head"]);
    fight(&mut e, a, x);
    pick_when(&mut e, play(0, 0, a));
    pick_when(&mut e, play(0, 0, a));
    finish(&mut e);
    assert!(ash_has(&e, 0, "Target Head"), "the aim played");
    assert_eq!(
        (
            e.state.cards[ra.index()].counters,
            e.state.cards[rx.index()].counters
        ),
        (3, 3)
    );
}

// ---- Machine Blitz and Up Yours! --------------------------------------------

/// "A weapon's "current damage" is the amount of damage that it would
/// inflict if used as a strike by the bearer against a generic opponent at
/// the appropriate range." [RTR 19980623] "The "current damage" amount is
/// set when Machine Blitz is announced." [LSJ 19970224] X (strength 3)
/// bears a Meat Cleaver (strength+1): [tha] lands 2, [THA] 3; not offered
/// with X unarmed.
#[test]
fn machine_blitz_strikes_for_the_chosen_weapons_damage() {
    for (mode, n) in [(0u8, 2u8), (1, 3)] {
        let (mut e, a, x) = duel(&["tha", "tha"], &[]);
        e.state.minions[x.index()]
            .timed
            .push((Lasting::Strength(2), Expiry::Combat, SeatId(1)));
        let cleaver = in_play(&mut e, 1, "Meat Cleaver", Some(x));
        hand(&mut e, 0, &["Machine Blitz"]);
        fight(&mut e, a, x);
        pick_when(&mut e, play_on(0, mode, a, Target::Card(cleaver)));
        finish(&mut e);
        assert_eq!(blood(&e, x), 6 - n, "mode {mode}");
    }
    let (mut e, a, x) = duel(&["tha"], &[]);
    hand(&mut e, 0, &["Machine Blitz"]);
    fight(&mut e, a, x);
    never_offered_where(&mut e, SeatId(0), WindowLabel::MinionPhase, |o| {
        is_play_of(o, 0, a)
    });
}

/// "Does not count as using the weapon: no restriction nor side-effect
/// apply (eg. Bomb is not burned, Sawed-Off Shotgun can be used multiple
/// times)." [LSJ 20010806-1] On X's Bomb: 5 damage, the Bomb still on X.
#[test]
fn machine_blitz_reads_a_bomb_without_using_it() {
    let (mut e, a, x) = duel(&["tha"], &[]);
    let bomb = in_play(&mut e, 1, "Bomb", Some(x));
    hand(&mut e, 0, &["Machine Blitz"]);
    fight(&mut e, a, x);
    pick_when(&mut e, play_on(0, 0, a, Target::Card(bomb)));
    finish(&mut e);
    assert_eq!(blood(&e, x), 6 - 5);
    let c = &e.state.cards[bomb.index()];
    assert!(c.in_play && c.host == Some(x), "the Bomb not burned");
}

/// [LSJ 20010806-1]: Sawed-Off Shotgun "can be used multiple times": A's
/// Machine Blitz on X's shotgun lands 3, and X still strikes with it.
#[test]
fn machine_blitz_reads_a_spent_shotgun_and_spares_its_use() {
    let (mut e, a, x) = duel(&["tha"], &[]);
    let gun = in_play(&mut e, 1, "Sawed-Off Shotgun", Some(x));
    hand(&mut e, 0, &["Machine Blitz"]);
    fight(&mut e, a, x);
    pick_when(&mut e, play_on(0, 0, a, Target::Card(gun)));
    let req = until(&mut e, SeatId(1), WindowLabel::CombatStrike);
    let shot = *req
        .options
        .iter()
        .find(|o| {
            matches!(o, Choice::UseAbility { source: zvtes::cards::AbilitySource::Card(c), .. } if *c == gun)
        })
        .expect("the shotgun's strike still offered");
    e.choose(index_of(&req, shot));
    finish(&mut e);
    assert_eq!((blood(&e, a), blood(&e, x)), (6 - 3, 6 - 3));
}

/// "Does not inflict aggravated damage if the target weapon does." [LSJ
/// 20010806-1] X's Crusader Sword (strength+1 aggravated): 2 normal, X
/// mending it.
#[test]
fn machine_blitz_is_never_aggravated() {
    let (mut e, a, x) = duel(&["tha"], &[]);
    let sword = in_play(&mut e, 1, "Crusader Sword, The", Some(x));
    hand(&mut e, 0, &["Machine Blitz"]);
    fight(&mut e, a, x);
    pick_when(&mut e, play_on(0, 0, a, Target::Card(sword)));
    finish(&mut e);
    assert_eq!(blood(&e, x), 6 - 2);
    assert!(!torpid(&e, x));
}

/// Up Yours!: "Only usable at close range. … Strike: X damage, where X is
/// the pool cost of the chosen weapon": X's .44 Magnum (2 pool) gives 2;
/// at long range (A's Movement of the Mind [THA]) or with X unarmed, never
/// offered.
#[test]
fn up_yours_hits_for_the_weapons_pool_cost() {
    let (mut e, a, x) = duel(&[], &[]);
    let magnum = in_play(&mut e, 1, ".44 Magnum", Some(x));
    hand(&mut e, 0, &["Up Yours!"]);
    fight(&mut e, a, x);
    pick_when(&mut e, play_on(0, 0, a, Target::Card(magnum)));
    let req = until(&mut e, SeatId(1), WindowLabel::CombatStrike);
    e.choose(index_of(&req, Choice::HandStrike));
    finish(&mut e);
    assert_eq!(blood(&e, x), 6 - 2, "the Magnum's 2 pool");
    assert_eq!(blood(&e, a), 6 - 1 - 1, "its cost, X's hand strike");

    let (mut e, a, x) = duel(&["tha", "tha"], &[]);
    in_play(&mut e, 1, ".44 Magnum", Some(x));
    hand(&mut e, 0, &["Up Yours!", "Movement of the Mind"]);
    fight(&mut e, a, x);
    pick_when(&mut e, play(1, 1, a));
    never_offered_where(&mut e, SeatId(0), WindowLabel::MinionPhase, |o| {
        is_play_of(o, 0, a)
    });

    let (mut e, a, x) = duel(&[], &[]);
    hand(&mut e, 0, &["Up Yours!"]);
    fight(&mut e, a, x);
    never_offered_where(&mut e, SeatId(0), WindowLabel::MinionPhase, |o| {
        is_play_of(o, 0, a)
    });
}

// ---- Blood of Acid ----------------------------------------------------------

/// A [VIC] (and `a_more`) against X of strength 3 (`x_levels`), A's hand
/// card 0 Blood of Acid.
fn acid(a_more: &[&'static str], x_levels: &[&'static str]) -> (Engine, MinionId, MinionId) {
    let mut levels = vec!["vic", "vic"];
    levels.extend_from_slice(a_more);
    let (mut e, a, x) = duel(&[], x_levels);
    e.state.minions[a.index()].gained_levels = levels;
    e.state.minions[x.index()]
        .timed
        .push((Lasting::Strength(2), Expiry::Combat, SeatId(1)));
    hand(&mut e, 0, &["Blood of Acid"]);
    (e, a, x)
}

/// "Damage from Blood of Acid is environmental." [RTR 19970630] [LSJ
/// 20020708] "Proceed with strikes damage prevention (acting player first),
/// then the target can prevent Blood of Acid damage. All damage is applied
/// at once, after all damage prevention." [ANK 20170427] [LSJ 20040805] X
/// hits A for 3, A prevents 1 (Skin of Rock): X's own prevention then
/// faces exactly 2 environmental points, no strike damage, A's strike set
/// aside meanwhile; all of it lands at once.
#[test]
fn blood_of_acid_reflects_the_damage_left_after_prevention() {
    let (mut e, a, x) = acid(&["for"], &["for"]);
    hand(&mut e, 0, &["Skin of Rock"]);
    hand(&mut e, 1, &["Skin of Rock"]);
    fight(&mut e, a, x);
    pick_when(&mut e, play(0, 0, a));
    pick_when(&mut e, play(0, 0, a));
    let mut first = true;
    loop {
        let req = request(&mut e);
        if req.seat == SeatId(1) && req.window == WindowLabel::CombatPrevention {
            if first {
                assert_eq!(pending(&e, 1), (1, 0), "A's hand strike");
                first = false;
            } else {
                assert_eq!(pending(&e, 1), (2, 0), "the acid alone");
                let c = e.combat().expect("combat");
                assert_eq!(c.sides[1].pending.strike.total(), 0, "no strike damage");
                assert_eq!(pending(&e, 0), (0, 0), "A's damage set aside");
                e.choose(index_of(&req, Choice::Pass));
                break;
            }
        }
        e.choose(fallback(&req));
    }
    finish(&mut e);
    assert!(!first);
    assert_eq!(blood(&e, a), 6 - 2 - 2, "its cost, 3 less 1");
    assert_eq!(blood(&e, x), 6 - 1 - 2, "A's hand strike, the acid");
}

/// Blood of Acid [VIC]: "As above, but the damage is aggravated": X takes 3
/// aggravated, to torpor.
#[test]
fn blood_of_acid_superior_reflects_aggravated() {
    let (mut e, a, x) = acid(&[], &[]);
    fight(&mut e, a, x);
    pick_when(&mut e, play(0, 1, a));
    finish(&mut e);
    assert!(torpid(&e, x));
    assert_eq!(blood(&e, a), 6 - 2 - 3);
}

/// "Environmental damage is not counted." [RTR 19970630] A strikes with
/// Burst of Sunlight [tha] (1 aggravated environmental on itself): X's
/// acid prevention faces X's 3 only. X dodging (Fade from View [OBF]):
/// nothing reflected.
#[test]
fn blood_of_acid_counts_neither_environmental_nor_a_dodged_strike() {
    let (mut e, a, x) = acid(&["tha"], &["for"]);
    hand(&mut e, 0, &["Burst of Sunlight"]);
    hand(&mut e, 1, &["Skin of Rock"]);
    fight(&mut e, a, x);
    pick_when(&mut e, play(0, 0, a));
    pick_when(&mut e, play(0, 0, a));
    let mut windows = Vec::new();
    loop {
        let req = request(&mut e);
        if req.seat == SeatId(1) && req.window == WindowLabel::CombatPrevention {
            windows.push(pending(&e, 1));
            if windows.len() == 2 {
                break;
            }
        }
        e.choose(fallback(&req));
    }
    assert_eq!(
        windows,
        [(0, 1), (3, 0)],
        "the strike, then the acid of X's 3"
    );

    let (mut e, a, x) = acid(&[], &["obf", "obf"]);
    hand(&mut e, 1, &["Fade from View"]);
    fight(&mut e, a, x);
    pick_when(&mut e, play(0, 0, a));
    pick_when(&mut e, play(0, 1, x));
    finish(&mut e);
    assert_eq!(
        (blood(&e, a), blood(&e, x)),
        (6 - 2, 6 - 1),
        "nothing landed on A"
    );
}

/// "Damage is applied even if the wielder goes to torpor." [PIB 20150426]
/// A at 2 blood after the cost takes 3: to torpor, X takes its 3 too.
#[test]
fn blood_of_acid_lands_though_its_vampire_goes_to_torpor() {
    let (mut e, a, x) = acid(&[], &[]);
    e.state.minions[a.index()].blood = 4;
    fight(&mut e, a, x);
    pick_when(&mut e, play(0, 0, a));
    finish(&mut e);
    assert!(torpid(&e, a));
    assert_eq!(blood(&e, x), 6 - 1 - 3, "A's hand strike, the acid");
}

/// "A single instantaneous prevention card (eg. Soak) cannot prevent both
/// the damage of a strike and Blood of Acid damage, but a lingering effect
/// like Apparition could." [ANK 20200517-2] X's Soak [FOR] on A's strike:
/// its leftover does not reach the acid, a second Soak not offered (one a
/// round), X takes 3; X's Apparition [CHI] allowance, unused on A's
/// strike, prevents 2 of the acid.
#[test]
fn blood_of_acid_one_soak_cannot_cover_both() {
    let (mut e, a, x) = acid(&[], &["for", "for"]);
    hand(&mut e, 1, &["Soak", "Soak"]);
    fight(&mut e, a, x);
    pick_when(&mut e, play(0, 0, a));
    pick_when(&mut e, play(0, 1, x));
    never_offered_where(
        &mut e,
        SeatId(0),
        WindowLabel::MinionPhase,
        |o| matches!(o, Choice::Play { actor: Some(m), .. } if *m == x),
    );
    assert_eq!(blood(&e, x), 6 - 3, "A's 1 soaked, the acid's 3 landed");

    let (mut e, a, x) = acid(&[], &["chi", "chi"]);
    hand(&mut e, 1, &["Apparition"]);
    fight(&mut e, a, x);
    pick_when(&mut e, play(0, 1, x));
    pick_when(&mut e, play(0, 0, a));
    let mut used = 0;
    loop {
        let req = request(&mut e);
        if (req.seat, req.window) == (SeatId(0), WindowLabel::MinionPhase) {
            break;
        }
        let acid_window = e.combat().is_some_and(|c| c.damage_shelf.is_some());
        if acid_window && req.options.contains(&Choice::UsePrevent) {
            used += 1;
            e.choose(index_of(&req, Choice::UsePrevent));
            continue;
        }
        e.choose(fallback(&req));
    }
    assert_eq!(used, 2);
    assert_eq!(
        blood(&e, x),
        6 - 1 - 1 - 1,
        "Apparition, A's 1, the acid's 1 left"
    );
}

/// "A vampire can play only one Blood of Acid each round": a second copy
/// not offered in round 1, offered in round 2 (A's Fade from View press).
#[test]
fn blood_of_acid_is_once_each_round() {
    let (mut e, a, x) = acid(&["obf"], &[]);
    e.state.minions[x.index()].timed.clear();
    hand(&mut e, 0, &["Blood of Acid", "Fade from View"]);
    fight(&mut e, a, x);
    pick_when(&mut e, play(0, 0, a));
    loop {
        let req = request(&mut e);
        assert!(
            !req.options.contains(&play(0, 0, a)),
            "round 1: {:?}",
            req.window
        );
        if (req.seat, req.window) == (SeatId(0), WindowLabel::CombatPress) {
            e.choose(index_of(&req, play(1, 0, a)));
            break;
        }
        e.choose(fallback(&req));
    }
    let req = offering(&mut e, play(0, 0, a));
    assert_eq!(e.combat().expect("combat").round, 2);
    assert_eq!(req.window, WindowLabel::CombatBeforeStrikes);
}

// ---- Mercy for the Weak -----------------------------------------------------

/// "The blood gain takes place after the end of combat." [RTR 19970630] A
/// (6) against X (2): combat ends before X's hand strike, X gains 1 once it
/// is over, A pays 2.
#[test]
fn mercy_for_the_weak_ends_combat_and_feeds_the_opponent_after() {
    let (mut e, a, x) = duel(&[], &[]);
    e.state.minions[x.index()].blood = 2;
    hand(&mut e, 0, &["Mercy for the Weak"]);
    fight(&mut e, a, x);
    pick_when(&mut e, play(0, 0, a));
    finish(&mut e);
    assert!(e.combat().is_none());
    assert_eq!((blood(&e, a), blood(&e, x)), (6 - 2, 2 + 1));
}

/// Mercy for the Weak's after-combat blood is told by its card.
#[test]
fn mercy_for_the_weak_gain_is_told_by_its_card() {
    use zvtes::notes::{Cause, Source};
    let (mut e, a, x) = duel(&[], &[]);
    e.state.minions[x.index()].blood = 2;
    hand(&mut e, 0, &["Mercy for the Weak"]);
    e.notes = Some(Vec::new());
    let before = e.table();
    fight(&mut e, a, x);
    pick_when(&mut e, play(0, 0, a));
    finish(&mut e);
    let gains: Vec<_> = noted_changes(&mut e, before)
        .into_iter()
        .filter(|&(_, at, n)| at == Err(x) && n > 0)
        .map(|(cause, ..)| cause)
        .collect();
    let mercy = find_library("Mercy for the Weak");
    assert!(
        matches!(gains.as_slice(), [Some(Cause::Effect(Source::Played { card, .. }))]
            if *card == mercy),
        "{gains:?}"
    );
}

/// Mercy for the Weak: "more blood than the opposing vampire", compared
/// as it is played, before its 2 blood (LSJ 20000821): A 3 against X 2
/// offered; A 2 against X 2 never; never against an ally.
#[test]
fn mercy_for_the_weak_compares_blood_before_its_cost() {
    let (mut e, a, x) = duel(&[], &[]);
    e.state.minions[a.index()].blood = 3;
    e.state.minions[x.index()].blood = 2;
    hand(&mut e, 0, &["Mercy for the Weak"]);
    fight(&mut e, a, x);
    pick_when(&mut e, play(0, 0, a));
    finish(&mut e);
    assert_eq!((blood(&e, a), blood(&e, x)), (1, 3));

    let (mut e, a, x) = duel(&[], &[]);
    e.state.minions[a.index()].blood = 2;
    e.state.minions[x.index()].blood = 2;
    hand(&mut e, 0, &["Mercy for the Weak"]);
    fight(&mut e, a, x);
    never_offered_until(&mut e, SeatId(0), WindowLabel::MinionPhase, play(0, 0, a));

    let (mut e, a, _) = duel(&[], &[]);
    let ally = e.add_ally(SeatId(1), find_library("Carlton Van Wyk"));
    hand(&mut e, 0, &["Mercy for the Weak"]);
    fight(&mut e, a, ally);
    never_offered_until(&mut e, SeatId(0), WindowLabel::MinionPhase, play(0, 0, a));
}

/// "The blood is not gained if an effect continues the combat or begins a
/// new combat." [RTR 20020501] X's Telepathic Tracking [AUS] continues it:
/// no blood; X dodging (Fade from View [OBF]): the combat ends, no blood.
#[test]
fn mercy_for_the_weak_gives_nothing_if_the_combat_continues_or_is_dodged() {
    let (mut e, a, x) = duel(&[], &["aus", "aus"]);
    e.state.minions[x.index()].blood = 3;
    hand(&mut e, 0, &["Mercy for the Weak"]);
    hand(&mut e, 1, &["Telepathic Tracking"]);
    fight(&mut e, a, x);
    pick_when(&mut e, play(0, 0, a));
    pick_when(&mut e, play(0, 1, x));
    finish(&mut e);
    assert_eq!(
        blood(&e, x),
        3 - 1 - 1,
        "its cost, A's round-2 hand strike, no gain"
    );

    let (mut e, a, x) = duel(&[], &["obf", "obf"]);
    e.state.minions[x.index()].blood = 3;
    hand(&mut e, 0, &["Mercy for the Weak"]);
    hand(&mut e, 1, &["Fade from View"]);
    fight(&mut e, a, x);
    pick_when(&mut e, play(0, 0, a));
    pick_when(&mut e, play(0, 1, x));
    finish(&mut e);
    assert_eq!(blood(&e, x), 3 - 1, "Fade from View's cost, no gain");
}

// ---- Mummify ----------------------------------------------------------------

/// A, its bleed blocked by X, strikes with Mummify in `mode`.
fn mummified(levels: &[&'static str], mode: u8) -> (Engine, MinionId, MinionId) {
    let (mut e, a, x) = duel(levels, &[]);
    hand(&mut e, 0, &["Mummify", "Rapid Healing"]);
    fight(&mut e, a, x);
    pick_when(&mut e, play(0, mode, a));
    (e, a, x)
}

/// "The unlock effect takes place before the end of combat. The rest of
/// the effect takes place after the end of combat." [RTR 19970630] A, its
/// bleed blocked, ends the combat unlocked, in torpor, Mummify itself on
/// it (not a stand-in, out of the ash heap).
#[test]
fn mummify_unlocks_and_sends_its_vampire_to_torpor_after_combat() {
    let (mut e, a, _) = mummified(&["ser"], 0);
    finish(&mut e);
    let v = &e.state.minions[a.index()];
    assert!(!v.locked && v.in_torpor);
    assert_eq!(placed(&e, "Mummify", a).len(), 1);
    assert!(!ash_has(&e, 0, "Mummify"));
}

/// Mummify [ser]: "This vampire cannot attempt a leave torpor action":
/// neither the rulebook action nor Rapid Healing [for] (LSJ 19980126);
/// [SER]: both offered.
#[test]
fn mummify_bars_the_leave_torpor_action_and_rapid_healing() {
    for (mode, barred) in [(0u8, true), (1, false)] {
        let (mut e, a, _) = mummified(&["ser", "ser", "for"], mode);
        finish(&mut e);
        until(&mut e, SeatId(1), WindowLabel::MinionPhase);
        let req = until(&mut e, SeatId(0), WindowLabel::MinionPhase);
        let leave = req.options.contains(&action(a, ActionKind::LeaveTorpor));
        let healing = req.options.iter().any(|o| is_play_of(o, 0, a));
        assert_eq!((leave, healing), (!barred, !barred), "mode {mode}");
    }
}

/// "Burn this card if the vampire leaves torpor": another of seat 0's
/// vampires rescues A; A is ready, Mummify in the ash heap.
#[test]
fn mummify_burns_when_its_vampire_is_rescued() {
    let (mut e, a, _) = mummified(&["ser"], 0);
    finish(&mut e);
    until(&mut e, SeatId(1), WindowLabel::MinionPhase);
    until(&mut e, SeatId(0), WindowLabel::MinionPhase);
    let b = MinionId(1);
    pick(
        &mut e,
        Choice::TakeAction {
            minion: b,
            action: ActionKind::Rescue,
            target: Some(a),
        },
    );
    for _ in 0..30 {
        if !e.state.minions[a.index()].in_torpor {
            break;
        }
        let req = request(&mut e);
        e.choose(fallback(&req));
    }
    assert!(!e.state.minions[a.index()].in_torpor);
    assert!(placed(&e, "Mummify", a).is_empty());
    assert!(ash_has(&e, 0, "Mummify"));
}

/// "If combat continues or a new combat begins, the vampire unlocks but
/// does not go to torpor." [RTR 20020501] [LSJ 20020505] "If the combat
/// continues or another combat is queued, the after combat effect does not
/// happen/is not usable" [RTR 20020501] [LSJ 19980109] [ANK 20250613] [ANK
/// 20250613-2]: X's Telepathic Tracking [AUS] continues the combat: A
/// unlocked, ready, Mummify in the ash heap.
#[test]
fn mummify_continued_combat_only_unlocks() {
    let (mut e, a, x) = duel(&["ser"], &["aus", "aus"]);
    hand(&mut e, 0, &["Mummify"]);
    hand(&mut e, 1, &["Telepathic Tracking"]);
    fight(&mut e, a, x);
    pick_when(&mut e, play(0, 0, a));
    pick_when(&mut e, play(0, 1, x));
    finish(&mut e);
    let v = &e.state.minions[a.index()];
    assert!(!v.locked && !v.in_torpor);
    assert!(placed(&e, "Mummify", a).is_empty());
    assert!(ash_has(&e, 0, "Mummify"));
}

/// Martinelli's Ring: "She can't play Mummify on herself, since that is a
/// card that requires [ser]" [LSJ 20080212]: the ring's [ser] bearer is
/// never offered it.
#[test]
fn martinellis_ring_bars_mummify_itself() {
    let (mut e, a, x) = duel(&["ser"], &[]);
    in_play(&mut e, 0, "Martinelli's Ring", Some(a));
    hand(&mut e, 0, &["Mummify"]);
    fight(&mut e, a, x);
    never_offered_where(&mut e, SeatId(0), WindowLabel::MinionPhase, |o| {
        is_play_of(o, 0, a)
    });
}

// ---- Nosferatu Putrescence --------------------------------------------------

/// Three seats: seat 0's A bleeds seat 1, whose Nosferatu X blocks; seat
/// 2's Z holds Nosferatu Putrescence, in torpor if `torpid`.
fn putrescence(torpid: bool, clan: &str) -> (Engine, MinionId, MinionId, MinionId) {
    let mut e = game(3);
    let big = |c: &zvtes::crypt::CryptCard| c.capacity >= 4 && no_stealth(c);
    let a = e.add_minion(SeatId(0), textless(big, 0), 6, false);
    e.add_minion(SeatId(0), textless(big, 1), 4, false);
    let x = e.add_minion(SeatId(1), plain(clan, 0), 4, false);
    let z = e.add_minion(SeatId(2), textless(big, 2), 4, torpid);
    hand(&mut e, 2, &["Nosferatu Putrescence"]);
    pick(&mut e, bleed(a));
    pick_when(&mut e, block(x));
    (e, a, x, z)
}

/// "Can be played by a minion of a Methuselah not involved in the current
/// combat." [ANK 20181101] Seat 2's Z puts it on X: the card itself on X,
/// out of seat 2's ash heap; X's hand strike does 1 less (none).
#[test]
fn nosferatu_putrescence_by_an_uninvolved_methuselah() {
    let (mut e, a, x, z) = putrescence(false, "Nosferatu");
    pick_when(&mut e, play_on(0, 1, z, Target::Minion(x)));
    finish(&mut e);
    assert_eq!(placed(&e, "Nosferatu Putrescence", x).len(), 1);
    assert!(!ash_has(&e, 2, "Nosferatu Putrescence"));
    assert_eq!(blood(&e, a), 6, "X strikes for 1 - 1");
}

/// "Can be used by a vampire in torpor." [LSJ 20020416] Z in torpor: still
/// offered.
#[test]
fn nosferatu_putrescence_from_torpor() {
    let (mut e, _, x, z) = putrescence(true, "Nosferatu");
    let req = offering(&mut e, play_on(0, 1, z, Target::Minion(x)));
    assert_eq!(req.seat, SeatId(2));
}

/// "Put this card on a Nosferatu in combat": with a Ventrue blocker,
/// never offered.
#[test]
fn nosferatu_putrescence_needs_a_nosferatu() {
    let (mut e, _, _, z) = putrescence(false, "Ventrue");
    never_offered_where(&mut e, SeatId(0), WindowLabel::MinionPhase, |o| {
        is_play_of(o, 0, z)
    });
}

// ---- Shadow of the Wolf -----------------------------------------------------

/// "The +1 damage only applies to the additional strike." [LSJ 19970331]
/// A (strength 1): the first hand strike lands 1, the additional one 2.
#[test]
fn shadow_of_the_wolf_additional_strike_at_plus_one() {
    let (mut e, a, x) = duel(&["pro"], &[]);
    hand(&mut e, 0, &["Shadow of the Wolf"]);
    fight(&mut e, a, x);
    pick_when(&mut e, play(0, 0, a));
    finish(&mut e);
    assert_eq!(blood(&e, x), 6 - 1 - 2);
}

/// "[PRO] The optional press can only be used during the current round."
/// [TOM 19960521] [ANK 20180110] The press offered in round 1; used to
/// continue, none banked in round 2.
#[test]
fn shadow_of_the_wolf_superior_press_this_round_only() {
    let (mut e, a, x) = duel(&["pro", "pro"], &[]);
    hand(&mut e, 0, &["Shadow of the Wolf"]);
    fight(&mut e, a, x);
    pick_when(&mut e, play(0, 1, a));
    pick_when(&mut e, Choice::UsePress);
    never_offered_until(
        &mut e,
        SeatId(0),
        WindowLabel::MinionPhase,
        Choice::UsePress,
    );
    assert_eq!(
        blood(&e, x),
        6 - (1 + 2) - 1,
        "round 1's two strikes, round 2's"
    );
}

// ---- Weakness ---------------------------------------------------------------

/// Weakness [qui]: "Strike: burn one Master Discipline card on the opposing
/// vampire (Remove excess blood)": X's Thaumaturgy (capacity +1) to its
/// owner's ash heap, X drained back to its printed capacity.
#[test]
fn weakness_burns_a_master_discipline_card_and_drains_excess() {
    let (mut e, a, x) = duel(&["qui"], &[]);
    let thaum = in_play(&mut e, 1, "Thaumaturgy", Some(x));
    let full = e.state.capacity_of(x).expect("a vampire");
    e.state.minions[x.index()].blood = full;
    hand(&mut e, 0, &["Weakness"]);
    fight(&mut e, a, x);
    pick_when(&mut e, play_on(0, 0, a, Target::Card(thaum)));
    finish(&mut e);
    assert!(!e.state.cards[thaum.index()].in_play);
    assert!(ash_has(&e, 1, "Thaumaturgy"));
    assert_eq!(e.state.capacity_of(x), Some(full - 1));
    assert_eq!(blood(&e, x), full - 1, "the excess drained");
}

/// Weakness: with no Master Discipline card on X, [qui] never offered;
/// [QUI] offered, X loses 1 (RTR 20010711's precedent).
#[test]
fn weakness_superior_with_nothing_to_burn_still_hurts() {
    let (mut e, a, x) = duel(&["qui"], &[]);
    hand(&mut e, 0, &["Weakness"]);
    fight(&mut e, a, x);
    never_offered_where(&mut e, SeatId(0), WindowLabel::MinionPhase, |o| {
        matches!(
            o,
            Choice::Play {
                card: 0,
                mode: 0 | 1,
                ..
            }
        )
    });

    let (mut e, a, x) = duel(&["qui", "qui"], &[]);
    hand(&mut e, 0, &["Weakness"]);
    fight(&mut e, a, x);
    pick_when(&mut e, play(0, 2, a));
    finish(&mut e);
    assert_eq!(blood(&e, x), 6 - 1);
}

/// Weakness dodged (Fade from View [OBF]): the card stays.
#[test]
fn weakness_dodged_burns_nothing() {
    let (mut e, a, x) = duel(&["qui"], &["obf", "obf"]);
    let thaum = in_play(&mut e, 1, "Thaumaturgy", Some(x));
    hand(&mut e, 0, &["Weakness"]);
    hand(&mut e, 1, &["Fade from View"]);
    fight(&mut e, a, x);
    pick_when(&mut e, play_on(0, 0, a, Target::Card(thaum)));
    pick_when(&mut e, play(0, 1, x));
    finish(&mut e);
    assert!(e.state.cards[thaum.index()].in_play);
}

// ---- Reform Body ------------------------------------------------------------

fn diablerize(a: MinionId, x: MinionId) -> Choice {
    Choice::TakeAction {
        minion: a,
        action: ActionKind::Diablerie,
        target: Some(x),
    }
}

/// "If the vampire saves himself from diablerie, the diablerie is
/// considered unsuccessful. The diablerist gets nothing from the victim,
/// and no Blood Hunt is called." [LSJ 19970224] A diablerizes the torpid
/// X, who plays Reform Body [vic] from torpor: X stays in torpor with its
/// blood, A gains none, no diablerie recorded.
#[test]
fn reform_body_saves_a_diablerized_vampire() {
    let (mut e, a, _) = duel(&[], &["vic"]);
    let x = {
        let t = e.add_minion(SeatId(1), textless(|c| c.capacity >= 4, 6), 2, true);
        e.state.minions[t.index()].gained_levels = vec!["vic"];
        t
    };
    hand(&mut e, 1, &["Reform Body"]);
    pick(&mut e, diablerize(a, x));
    let req = until(&mut e, SeatId(1), WindowLabel::ResolutionChoice);
    e.choose(index_of(&req, play(0, 0, x)));
    finish(&mut e);
    assert!(torpid(&e, x));
    assert_eq!(blood(&e, x), 2);
    assert_eq!(blood(&e, a), 6, "no blood taken");
    assert!(e.state.minions[a.index()].diableries.0.is_empty());
    assert!(ash_has(&e, 1, "Reform Body"));
}

/// Reform Body [VIC], "as a combat card by either combatant", the locked
/// blocker: X, empty, burned by A's Burning Wrath, goes to torpor with 2
/// blood instead; the combat over.
#[test]
fn reform_body_superior_in_combat_sends_to_torpor_with_blood() {
    let (mut e, a, x) = duel(&["pot"], &["vic", "vic"]);
    e.state.minions[x.index()].blood = 0;
    hand(&mut e, 0, &["Burning Wrath"]);
    hand(&mut e, 1, &["Reform Body"]);
    fight(&mut e, a, x);
    pick_when(&mut e, play(0, 0, a));
    let req = until(&mut e, SeatId(1), WindowLabel::ResolutionChoice);
    e.choose(index_of(&req, play(0, 1, x)));
    finish(&mut e);
    assert!(e.combat().is_none());
    assert!(torpid(&e, x));
    assert_eq!(blood(&e, x), 2);
}

/// "Cannot be played when burned as a result of a Blood Hunt referendum."
/// [LSJ 20010814-4] [LSJ 20070417] X diablerizes A with Amaranth in combat;
/// seat 0's prince passes the blood hunt: X burns, never offered the card.
#[test]
fn reform_body_not_against_a_blood_hunt() {
    let mut e = game(2);
    let mid = |c: &zvtes::crypt::CryptCard| (4..=8).contains(&c.capacity) && no_stealth(c);
    let a = e.add_minion(SeatId(0), textless(mid, 0), 1, false);
    let p = e.add_minion(SeatId(0), plain("Ventrue", 2), 4, false);
    e.state.minions[p.index()].granted_title = Some(Title::Prince("Paris"));
    let x = e.add_minion(SeatId(1), textless(mid, 2), 4, false);
    e.add_minion(SeatId(1), textless(mid, 3), 4, false);
    e.state.minions[x.index()].gained_levels = vec!["vic"];
    e.state.minions[x.index()]
        .timed
        .push((Lasting::Strength(1), Expiry::EndOfTurn, SeatId(1)));
    hand(&mut e, 1, &["Amaranth", "Reform Body"]);
    fight(&mut e, a, x);
    pick_when(&mut e, play(0, 0, x));
    let mut voted = false;
    for _ in 0..300 {
        let req = request(&mut e);
        assert!(!req.options.iter().any(|o| is_play_of(o, 0, x)), "{req:?}");
        if req.options.contains(&votes(p, true)) {
            voted = true;
            e.choose(index_of(&req, votes(p, true)));
            continue;
        }
        if (req.seat, req.window) == (SeatId(0), WindowLabel::MinionPhase) {
            break;
        }
        e.choose(fallback(&req));
    }
    assert!(voted);
    assert!(!e.state.minions[x.index()].in_play, "burned");
}

/// "If a second Jimmy Dunn is brought out during an action, and the first
/// Jimmy (if he has Vicissitude) plays Reform Body, the first Jimmy will go
/// to torpor (from Reform Body), but will then be burned anyhow, since he
/// cannot be contested." [LSJ 19990719] [RTR 19991001] Seat 0 diablerizes
/// seat 2's Soul Gem bearer: the Gem brings seat 2's Jimmy out; seat 1's
/// Jimmy, given [vic], plays Reform Body: spent, and he burns.
#[test]
fn jimmy_dunn_reform_body_still_burns() {
    let mut e = game(3);
    let a = e.add_minion(SeatId(0), plain("Brujah", 0), 6, false);
    e.add_minion(SeatId(0), plain("Brujah", 1), 4, false);
    let jimmy = find_card("Jimmy Dunn");
    let first = e.add_minion(SeatId(1), jimmy, 4, false);
    e.state.minions[first.index()].gained_levels = vec!["vic"];
    let bearer = e.add_minion(SeatId(2), textless(|c| c.capacity >= 6, 0), 2, true);
    e.add_minion(SeatId(2), plain("Ventrue", 0), 4, false);
    in_play(&mut e, 2, "Soul Gem of Etrius", Some(bearer));
    e.state.seats[2].crypt = vec![jimmy].into();
    hand(&mut e, 1, &["Reform Body"]);
    pick(&mut e, diablerize(a, bearer));
    let req = until(&mut e, SeatId(1), WindowLabel::ResolutionChoice);
    e.choose(index_of(&req, play(0, 0, first)));
    finish(&mut e);
    assert!(!e.state.minions[first.index()].in_play, "burned anyhow");
    assert!(ash_has(&e, 1, "Reform Body"));
    assert!(e
        .state
        .minions
        .iter()
        .any(|m| m.in_play && m.owner == SeatId(2) && m.name() == "Jimmy Dunn"));
}

// ---- Twisting the Knife -----------------------------------------------------

/// A (`levels`, strength 1 + `more`) and X (`x_levels`), A holding
/// Twisting the Knife and X `x_hand`; their combat begun.
fn knife(
    levels: &[&'static str],
    more: i8,
    x_levels: &[&'static str],
    x_hand: &[&str],
) -> (Engine, MinionId, MinionId) {
    let (mut e, a, x) = duel(levels, x_levels);
    e.state.minions[a.index()]
        .timed
        .push((Lasting::Strength(more), Expiry::Combat, SeatId(0)));
    hand(&mut e, 0, &["Twisting the Knife", "Twisting the Knife"]);
    hand(&mut e, 1, x_hand);
    fight(&mut e, a, x);
    (e, a, x)
}

/// Twisting the Knife [pot]: after the preventions, A's 3 landing, the
/// additional point; X's own prevention then faces that point alone (LSJ
/// 20070930: "He cannot go back and prevent the damage that enabled the
/// additional damage … although he can prevent the new additional
/// damage"): X's Skin of Rock takes it (X loses 3); unprevented, 4.
#[test]
fn twisting_the_knife_adds_a_preventable_point() {
    for (prevent, lost) in [(true, 3u8), (false, 4)] {
        let (mut e, a, x) = knife(&["pot"], 2, &["for"], &["Skin of Rock"]);
        let req = offering(&mut e, play(0, 0, a));
        assert_eq!(req.window, WindowLabel::CombatPrevention);
        e.choose(index_of(&req, play(0, 0, a)));
        let req = until(&mut e, SeatId(1), WindowLabel::CombatPrevention);
        assert_eq!(pending(&e, 1), (1, 0), "the new point alone");
        let pick = if prevent { play(0, 0, x) } else { Choice::Pass };
        e.choose(index_of(&req, pick));
        finish(&mut e);
        assert_eq!(blood(&e, x), 6 - lost);
    }
}

/// "Damage dodged or prevented is not successfully inflicted." [LSJ
/// 20020215] X prevents 1 of A's 3 (Skin of Rock): never offered; X dodges
/// (Fade from View [OBF]): never offered.
#[test]
fn twisting_the_knife_needs_three_successfully_inflicted() {
    let (mut e, a, x) = knife(&["pot"], 2, &["for"], &["Skin of Rock"]);
    pick_when(&mut e, play(0, 0, x));
    never_offered_until(&mut e, SeatId(0), WindowLabel::MinionPhase, play(0, 0, a));

    let (mut e, a, x) = knife(&["pot"], 2, &["obf", "obf"], &["Fade from View"]);
    pick_when(&mut e, play(0, 1, x));
    never_offered_until(&mut e, SeatId(0), WindowLabel::MinionPhase, play(0, 0, a));
}

/// "Only one Twisting the Knife may be played by a vampire during a strike
/// phase": the second copy never offered in that exchange. [POT]: "The
/// optional press can only be used during the current round." [TOM
/// 19960521] [ANK 20180110] The press offered in round 1.
#[test]
fn twisting_the_knife_once_each_exchange_and_its_press() {
    let (mut e, a, _) = knife(&["pot", "pot"], 2, &[], &[]);
    pick_when(&mut e, play(0, 1, a));
    let mut pressed = false;
    loop {
        let req = request(&mut e);
        assert!(
            !req.options.iter().any(|o| is_play_of(o, 0, a)),
            "{:?}",
            req.window
        );
        if req.options.contains(&Choice::UsePress) {
            pressed = true;
            e.choose(index_of(&req, Choice::Pass));
            continue;
        }
        if e.combat().is_none_or(|c| c.round > 1) {
            break;
        }
        e.choose(fallback(&req));
    }
    assert!(pressed, "round 1's press");
}

/// "Since it is a separate damaging effect and is inflicted by the
/// minion" (LSJ 20020108): Nephandus's "1 less damage" reduces it too: A
/// (strength 4) lands 3 on it, the point reduced to none.
#[test]
fn twisting_the_knife_reduced_by_nephandus() {
    let (mut e, a, _) = duel(&["pot"], &[]);
    e.state.minions[a.index()]
        .timed
        .push((Lasting::Strength(3), Expiry::Combat, SeatId(0)));
    let n = e.add_ally(SeatId(1), find_library("Nephandus"));
    e.state.minions[n.index()].blood = 9;
    hand(&mut e, 0, &["Twisting the Knife"]);
    fight(&mut e, a, n);
    pick_when(&mut e, play(0, 0, a));
    finish(&mut e);
    assert_eq!(blood(&e, n), 9 - 3, "4 less 1; the knife's point less 1");
}

/// Petra: "Damage Petra inflicts on Baali is aggravated": the knife's point
/// too, inflicted by her (LSJ 20020108).
#[test]
fn petra_twists_the_knife_aggravated_on_a_baali() {
    let mut e = game(2);
    let petra = e.add_minion(SeatId(0), find_card("Petra"), 6, false);
    e.add_minion(SeatId(0), textless(|c| c.capacity >= 4, 0), 4, false);
    let baali = CRYPT
        .iter()
        .position(|c| c.clan == "Baali" && c.capacity >= 4 && !c.adv)
        .expect("a Baali") as u16;
    let x = e.add_minion(SeatId(1), baali, 6, false);
    e.add_minion(SeatId(1), textless(|c| c.capacity >= 4, 1), 4, false);
    e.state.minions[petra.index()].gained_levels = vec!["pot"];
    e.state.minions[x.index()].gained_levels = vec!["for"];
    e.state.minions[petra.index()]
        .timed
        .push((Lasting::Strength(2), Expiry::Combat, SeatId(0)));
    hand(&mut e, 0, &["Twisting the Knife"]);
    hand(&mut e, 1, &["Skin of Rock"]);
    fight(&mut e, petra, x);
    pick_when(&mut e, play(0, 0, petra));
    until(&mut e, SeatId(1), WindowLabel::CombatPrevention);
    assert_eq!(pending(&e, 1), (0, 1));
}

// ---- Primal Instincts -------------------------------------------------------

fn uses_card(o: &Choice, card: CardId) -> bool {
    matches!(o, Choice::UseAbility { source: zvtes::cards::AbilitySource::Card(c), .. } if *c == card)
}

/// "If the strike is canceled, the rest of the effect is also canceled."
/// [RTR 20040501] At long range (Movement of the Mind [THA]) A strikes with
/// Thrown Sewer Lid [POT] (3R, an optional press); once X chose, A's Primal
/// Instincts [AUS] cancels it: A chooses anew (its hand strike, useless at
/// long range): X takes nothing, A has no press, the Lid in the ash heap.
#[test]
fn primal_instincts_cancels_own_strike_and_chooses_again() {
    let (mut e, a, x) = duel(&["aus", "aus", "pot", "pot", "tha", "tha"], &[]);
    hand(
        &mut e,
        0,
        &[
            "Primal Instincts",
            "Thrown Sewer Lid",
            "Movement of the Mind",
            "Primal Instincts",
        ],
    );
    fight(&mut e, a, x);
    pick_when(&mut e, play(2, 1, a));
    pick_when(&mut e, play(1, 1, a));
    let req = offering(&mut e, play(0, 1, a));
    assert_eq!(req.window, WindowLabel::CombatBeforeResolution);
    e.choose(index_of(&req, play(0, 1, a)));
    let req = request(&mut e);
    assert_eq!(
        (req.seat, req.window),
        (SeatId(0), WindowLabel::CombatStrike)
    );
    assert!(
        req.options.contains(&play(0, 0, a)),
        "chosen anew: the other copy's dodge too"
    );
    e.choose(index_of(&req, Choice::HandStrike));
    never_offered_until(
        &mut e,
        SeatId(0),
        WindowLabel::MinionPhase,
        Choice::UsePress,
    );
    assert_eq!(blood(&e, x), 6);
    assert!(ash_has(&e, 0, "Thrown Sewer Lid"));
}

/// "If the strike is canceled, the rest of the effect is also canceled."
/// [RTR 20040501] A strikes Mummify [ser], then cancels it with Primal
/// Instincts [AUS] for its hand strike (elided, its hand empty): after
/// combat A is not in torpor, Mummify in the ash heap, nothing on A.
#[test]
fn primal_instincts_cancels_mummify_whole() {
    let (mut e, a, x) = duel(&["aus", "aus", "ser"], &[]);
    hand(&mut e, 0, &["Mummify", "Primal Instincts"]);
    fight(&mut e, a, x);
    pick_when(&mut e, play(0, 0, a));
    pick_when(&mut e, play(0, 1, a));
    finish(&mut e);
    assert!(!e.state.minions[a.index()].in_torpor);
    assert!(placed(&e, "Mummify", a).is_empty());
    assert!(ash_has(&e, 0, "Mummify"));
    assert_eq!(blood(&e, x), 6 - 1, "A's hand strike");
}

/// RTR 20040501 cancels the strike card only: X's Grasp of the Python
/// [SER], struck after A's hand strike, keeps its next round (close, hand
/// strikes only), and A's Body Arsenal [vic], played before Primal
/// Instincts [AUS], keeps A's hand strikes aggravated.
#[test]
fn primal_instincts_keeps_what_was_played_after_the_strike() {
    let (mut e, a, x) = duel(&["aus", "aus", "vic"], &["ser", "ser"]);
    hand(
        &mut e,
        0,
        &["Body Arsenal", "Primal Instincts", "Primal Instincts"],
    );
    hand(&mut e, 1, &["Grasp of the Python"]);
    fight(&mut e, a, x);
    pick_when(&mut e, Choice::HandStrike);
    pick_when(&mut e, play(0, 1, x));
    pick_when(&mut e, play(0, 0, a));
    pick_when(&mut e, play(0, 1, a));
    let req = request(&mut e);
    assert_eq!(
        (req.seat, req.window),
        (SeatId(0), WindowLabel::CombatStrike)
    );
    let c = e.combat().expect("combat");
    assert!(c.sides[0].aggravated_hands, "Body Arsenal kept");
    assert_eq!(c.next_round_range, Some(Range::Close));
    assert!(c.next_round_hand_only, "X's Grasp kept");
}

/// Primal Instincts with no strike of its own to cancel (X's Blur pair, A
/// with none): a legal no-op, no new strike offered to A.
#[test]
fn primal_instincts_in_a_pair_without_its_strike_gives_none() {
    let (mut e, a, x) = duel(&["aus", "aus"], &["cel"]);
    hand(&mut e, 0, &["Primal Instincts", "Primal Instincts"]);
    hand(&mut e, 1, &["Blur"]);
    fight(&mut e, a, x);
    pick_when(&mut e, Choice::HandStrike);
    pick_when(&mut e, play(0, 0, x));
    for _ in 0..50 {
        let req = request(&mut e);
        let pair = e.combat().map(|c| c.pair);
        if pair == Some(1) && req.options.contains(&play(0, 1, a)) {
            e.choose(index_of(&req, play(0, 1, a)));
            break;
        }
        e.choose(fallback(&req));
    }
    assert_eq!(e.combat().expect("combat").pair, 1, "played in X's pair");
    never_offered_until(
        &mut e,
        SeatId(0),
        WindowLabel::MinionPhase,
        Choice::HandStrike,
    );
}

/// Rapid Thought [CEL] ("the opposing minion chooses his or her strike
/// first"): A's strike chosen last; X's Body Arsenal [vic] played before
/// A's Primal Instincts [AUS] is kept.
#[test]
fn primal_instincts_after_rapid_thought_keeps_the_later_card() {
    let (mut e, a, x) = duel(&["aus", "aus", "cel", "cel"], &["vic"]);
    hand(
        &mut e,
        0,
        &["Rapid Thought", "Primal Instincts", "Primal Instincts"],
    );
    hand(&mut e, 1, &["Body Arsenal"]);
    fight(&mut e, a, x);
    pick_when(&mut e, play(0, 1, a));
    pick_when(&mut e, Choice::HandStrike);
    pick_when(&mut e, play(0, 0, x));
    pick_when(&mut e, play(0, 1, a));
    let req = request(&mut e);
    assert_eq!(
        (req.seat, req.window),
        (SeatId(0), WindowLabel::CombatStrike)
    );
    assert!(e.combat().expect("combat").sides[1].aggravated_hands);
}

/// "Only usable by the acting vampire": X, the blocker, with [AUS], never
/// offered it; [aus] dodges (A's hand strike on X does nothing).
#[test]
fn primal_instincts_only_for_the_acting_vampire_and_inferior_dodges() {
    let (mut e, a, x) = duel(&[], &["aus", "aus"]);
    hand(&mut e, 1, &["Primal Instincts"]);
    fight(&mut e, a, x);
    never_offered_until(&mut e, SeatId(0), WindowLabel::MinionPhase, play(0, 1, x));

    let (mut e, a, x) = duel(&[], &["aus"]);
    hand(&mut e, 1, &["Primal Instincts"]);
    fight(&mut e, a, x);
    pick_when(&mut e, play(0, 0, x));
    finish(&mut e);
    assert_eq!(blood(&e, x), 6 - 1, "its cost; A's strike dodged");
}

/// "When choosing the new replacement strike, you are still bound by the
/// rules" (LSJ 20000914): A maneuvered with its .44 Magnum, committing its
/// strike; Primal Instincts' new strike is the Magnum's again (2 damage),
/// no hand strike to choose instead.
#[test]
fn primal_instincts_after_a_maneuver_keeps_the_strike() {
    let (mut e, a, x) = duel(&["aus", "aus"], &[]);
    let gun = in_play(&mut e, 0, ".44 Magnum", Some(a));
    hand(&mut e, 0, &["Primal Instincts"]);
    fight(&mut e, a, x);
    let req = until(&mut e, SeatId(0), WindowLabel::CombatDetermineRange);
    let m = *req
        .options
        .iter()
        .find(|o| uses_card(o, gun))
        .expect("the Magnum's maneuver");
    e.choose(index_of(&req, m));
    pick_when(&mut e, play(0, 1, a));
    finish(&mut e);
    assert_eq!(blood(&e, x), 6 - 2, "the Magnum's strike");
}

// ---- Blood Brother Ambush ---------------------------------------------------

/// Seat 0's Brujah antitribu A (`levels`, `blood`, torpid if `torpid`) and
/// a second vampire, seat 1's X (`x_levels`) and a second one; A holds
/// Blood Brother Ambush and `more`.
fn ambush(
    levels: &[&'static str],
    torpid: bool,
    x_levels: &[&'static str],
    more: &[&str],
) -> (Engine, MinionId, MinionId) {
    let mut e = game(2);
    let a = e.add_minion(SeatId(0), plain("Brujah antitribu", 0), 4, torpid);
    e.state.minions[a.index()].gained_levels = levels.to_vec();
    e.add_minion(SeatId(0), plain("Brujah antitribu", 1), 4, false);
    let x = e.add_minion(SeatId(1), plain("Ventrue", 0), 4, false);
    e.state.minions[x.index()].gained_levels = x_levels.to_vec();
    e.add_minion(SeatId(1), plain("Ventrue", 1), 4, false);
    hand(&mut e, 0, &["Blood Brother Ambush"]);
    hand(&mut e, 0, more);
    (e, a, x)
}

/// "No other modifier can be played afterwards, combat begins
/// immediately." [LSJ 20010806-2] A, blocked, plays it: the next decision
/// is the combat's, between the 3-life ally (the card itself in play) and
/// X; the ally may play Roundhouse [pot] as a vampire, never [POT]; A's
/// blood untouched; after combat the card in the ash heap, the action
/// blocked. Groups "Meets inferior discipline" [ANK 20180111], "Meets a
/// single discipline" [LSJ 20011217] [LSJ 20090508], "Meets missing
/// disciplines" [LSJ 20020218].
#[test]
fn blood_brother_ambush_fights_the_blocker_and_burns_after() {
    let (mut e, a, x) = ambush(&[], false, &[], &["Roundhouse"]);
    pick(&mut e, bleed(a));
    pick_when(&mut e, block(x));
    pick_when(&mut e, play(0, 0, a));
    request(&mut e);
    let c = e.combat().expect("combat begun at once");
    let ally = c.sides[0].minion;
    assert_eq!(c.sides[1].minion, x);
    assert!(e.state.minions[ally.index()].is_ally());
    assert_eq!(blood(&e, ally), 3);
    let card = e.state.minions[ally.index()].ally_id().expect("its card");
    assert!(!e.state.cards[card.index()].effect_only);
    assert!(!ash_has(&e, 0, "Blood Brother Ambush"));
    let req = until(&mut e, SeatId(0), WindowLabel::CombatStrike);
    assert!(req.options.contains(&play(0, 0, ally)), "Roundhouse [pot]");
    assert!(!req.options.contains(&play(0, 1, ally)), "never [POT]");
    assert!(
        req.options.iter().any(|o| uses_card(o, card)),
        "its 2R strike"
    );
    e.choose(index_of(&req, play(0, 0, ally)));
    finish(&mut e);
    assert_eq!(blood(&e, a), 4 - 2, "its cost only");
    assert!(!e.state.minions[ally.index()].in_play);
    assert!(ash_has(&e, 0, "Blood Brother Ambush"));
    assert_eq!(e.last_outcome, Some(zvtes::actions::Outcome::Blocked));
}

/// "While a minion has an effect that allows them to play cards that
/// require Discipline(s), they do not actually have those Discipline(s)."
/// [LSJ 19980303] The ally has no Potence.
#[test]
fn blood_brother_ambush_ally_has_no_potence() {
    let (mut e, a, x) = ambush(&[], false, &[], &[]);
    pick(&mut e, bleed(a));
    pick_when(&mut e, block(x));
    pick_when(&mut e, play(0, 0, a));
    request(&mut e);
    let ally = e.combat().expect("combat").sides[0].minion;
    assert_eq!(e.state.discipline_level(ally, "pot"), 0);
}

/// "Can be used by a Brujah Antitribu taking an action while in torpor. If
/// this happens, the blocker loses the opportunity to commit diablerie."
/// [RTR 20010711] A, torpid, takes the leave-torpor action, blocked: the
/// ally fights X, no diablerie, A still in torpor.
#[test]
fn blood_brother_ambush_fights_for_a_torpid_brujah_antitribu() {
    let (mut e, a, x) = ambush(&[], true, &["obt"], &[]);
    hand(&mut e, 1, &["Eyes of the Night"]);
    pick(&mut e, action(a, ActionKind::LeaveTorpor));
    pick_when(&mut e, block(x));
    pick_when(&mut e, play(0, 0, x));
    pick_when(&mut e, play(0, 0, a));
    request(&mut e);
    let c = e.combat().expect("the ambush's combat");
    assert_ne!(c.sides[0].minion, a);
    never_offered_where(&mut e, SeatId(0), WindowLabel::MinionPhase, |o| {
        matches!(o, Choice::Diablerise)
    });
    assert!(torpid(&e, a));
}

/// "The vampire playing it is not considered having burned a minion …, but
/// the opponent is" [LSJ 20090922] [ANK 20220916]; Taking the Skin:
/// Minion's [RTR 19960124] [LSJ 20090922] [ANK 20181022] [ANK 20220916]: a
/// 3-strength [abo] blocker burns the ally in round 1 and is offered Taking the
/// Skin: Minion.
#[test]
fn blood_brother_ambush_burned_by_the_blocker_is_its_burn() {
    let (mut e, a, x) = ambush(&[], false, &["abo"], &[]);
    e.state.minions[x.index()]
        .timed
        .push((Lasting::Strength(2), Expiry::EndOfTurn, SeatId(1)));
    hand(&mut e, 1, &["Taking the Skin: Minion"]);
    pick(&mut e, bleed(a));
    pick_when(&mut e, block(x));
    pick_when(&mut e, play(0, 0, a));
    pick_when(&mut e, play(0, 1, x));
    request(&mut e);
    assert_eq!(placed(&e, "Taking the Skin: Minion", x).len(), 1);
}

/// "No other modifier can be played afterwards, combat begins
/// immediately." [LSJ 20010806-2] "Can I play Change of Target after the
/// BBambush then? … The answer is "no", because BBA starts combat": X,
/// older, holds Mental Maze [obf] against the younger A; offered after the
/// block (control), never once Blood Brother Ambush is played.
#[test]
fn blood_brother_ambush_leaves_no_window_after_it() {
    for ambushed in [false, true] {
        let mut e = game(2);
        let young = |c: &zvtes::crypt::CryptCard| c.clan == "Brujah antitribu" && c.capacity <= 5;
        let a = e.add_minion(SeatId(0), textless(young, 0), 4, false);
        e.add_minion(SeatId(0), textless(young, 1), 4, false);
        let old = |c: &zvtes::crypt::CryptCard| c.capacity >= 8 && no_stealth(c);
        let x = e.add_minion(SeatId(1), textless(old, 0), 4, false);
        e.state.minions[x.index()].gained_levels = vec!["obf"];
        e.add_minion(SeatId(1), textless(old, 1), 4, false);
        hand(&mut e, 0, &["Blood Brother Ambush"]);
        hand(&mut e, 1, &["Mental Maze"]);
        pick(&mut e, bleed(a));
        pick_when(&mut e, block(x));
        let maze = |o: &Choice| matches!(o, Choice::Play { actor: Some(m), .. } if *m == x);
        if ambushed {
            pick_when(&mut e, play(0, 0, a));
            never_offered_where(&mut e, SeatId(0), WindowLabel::MinionPhase, maze);
        } else {
            let mut seen = false;
            while e.combat().is_none() {
                let req = request(&mut e);
                if req.options.iter().any(maze) {
                    seen = true;
                    break;
                }
                e.choose(fallback(&req));
            }
            assert!(seen, "Mental Maze offered without the ambush");
        }
    }
}

// ---- Cardinal Sin: Failure of Mission ---------------------------------------

fn sabbat(c: &zvtes::crypt::CryptCard) -> bool {
    c.sect == Some(zvtes::crypt::Sect::Sabbat) && c.capacity >= 4 && no_stealth(c)
}

/// Three seats: seat 1's untitled Sabbat A bleeds seat 2, whose cardinal X
/// blocks holding Failure of Mission; seat 0 has a Sabbat vampire Z, seat 1
/// a second one B. `titled`: A a bishop.
fn failure(titled: bool) -> (Engine, [MinionId; 4]) {
    let mut e = game(3);
    let z = e.add_minion(SeatId(0), textless(sabbat, 0), 4, false);
    e.add_minion(SeatId(0), textless(sabbat, 4), 4, false);
    let a = e.add_minion(SeatId(1), textless(sabbat, 1), 4, false);
    let b = e.add_minion(SeatId(1), textless(sabbat, 2), 4, false);
    let x = e.add_minion(SeatId(2), textless(sabbat, 3), 4, false);
    e.add_minion(SeatId(2), textless(sabbat, 5), 4, false);
    e.state.minions[x.index()].granted_title = Some(Title::Cardinal);
    if titled {
        e.state.minions[a.index()].granted_title = Some(Title::Bishop);
    }
    e.state.active = SeatId(1);
    hand(&mut e, 2, &["Cardinal Sin: Failure of Mission"]);
    (e, [z, a, b, x])
}

/// Failure of Mission: "Only usable when this vampire has blocked a Sabbat
/// vampire without a title, before combat begins. Put this card on that
/// vampire. You still control this card." The cardinal X plays it: the
/// card itself on A, X's Methuselah its controller; never against a
/// titled A.
#[test]
fn cardinal_sin_failure_of_mission_marks_an_untitled_sabbat_attacker() {
    let (mut e, [_, a, _, x]) = failure(false);
    pick(&mut e, bleed(a));
    pick_when(&mut e, block(x));
    pick_when(&mut e, play(0, 0, x));
    request(&mut e);
    let on = placed(&e, "Cardinal Sin: Failure of Mission", a);
    assert_eq!(on.len(), 1);
    assert_eq!(e.state.card_controller(on[0]), SeatId(2));
    assert!(!ash_has(&e, 2, "Cardinal Sin: Failure of Mission"));

    let (mut e, [_, a, _, x]) = failure(true);
    pick(&mut e, bleed(a));
    pick_when(&mut e, block(x));
    never_offered_until(&mut e, SeatId(2), WindowLabel::MinionPhase, play(0, 0, x));
}

/// "Any Sabbat vampire controlled by another Methuselah may enter combat
/// with the vampire with this card as a Ⓓ action" (RTR 19991001); "Any
/// Sabbat vampire can burn this card as a Ⓓ action"; action requirements
/// from a card in play [LSJ 20080604]: on seat 0's turn its Sabbat Z is
/// offered both, seat 1's B (A's own controller's) only the burn.
#[test]
fn cardinal_sin_failure_of_mission_rush_by_another_methuselahs_sabbat_vampire() {
    let (mut e, [z, a, b, x]) = failure(false);
    pick(&mut e, bleed(a));
    pick_when(&mut e, block(x));
    pick_when(&mut e, play(0, 0, x));
    request(&mut e);
    let card = placed(&e, "Cardinal Sin: Failure of Mission", a)[0];
    until(&mut e, SeatId(2), WindowLabel::MinionPhase);
    let req = until(&mut e, SeatId(0), WindowLabel::MinionPhase);
    let rush = Choice::UseAbility {
        source: zvtes::cards::AbilitySource::Card(card),
        ability: 0,
        actor: Some(z),
        target: Target::Minion(a),
    };
    assert!(req.options.contains(&rush), "{:?}", uses(&req, card.0));
    assert!(req
        .options
        .iter()
        .any(|o| matches!(o, Choice::UseAbility { ability: 1, actor: Some(m), .. } if *m == z)));
    let req = until(&mut e, SeatId(1), WindowLabel::MinionPhase);
    let mine = uses(&req, card.0);
    assert!(
        mine.iter()
            .all(|o| matches!(o, Choice::UseAbility { ability: 1, .. })),
        "{mine:?}"
    );
    assert!(mine
        .iter()
        .any(|o| matches!(o, Choice::UseAbility { actor: Some(m), .. } if *m == b)));
}

// ---- Conflict of Interests --------------------------------------------------

/// "Usable during the polling step" [PIB 20150105] [LSJ 19980107] Conflict
/// of Interests: "Cancel the votes and ballots of a vampire who belongs to
/// the same clan as this reacting minion": seat 0's textless prince calls
/// Kine Resources Contested and votes in favor; seat 1's R, of its clan,
/// cancels them: the referendum fails. A vampire of another clan is no
/// target.
#[test]
fn conflict_of_interests_cancels_a_same_clan_vampires_votes() {
    let prince = CRYPT
        .iter()
        .enumerate()
        .position(|(i, c)| {
            matches!(c.title, Title::Prince(_))
                && zvtes::cards::vampire(i as u16).is_none()
                && CRYPT
                    .iter()
                    .filter(|o| o.clan == c.clan && o.title == Title::None)
                    .count()
                    > 3
        })
        .expect("a textless prince") as u16;
    let clan = CRYPT[prince as usize].clan;
    let mut e = game(2);
    let a = e.add_minion(SeatId(0), prince, 4, false);
    let other = e.add_minion(
        SeatId(0),
        plain(
            if clan == "Brujah" {
                "Ventrue"
            } else {
                "Brujah"
            },
            0,
        ),
        4,
        false,
    );
    let r = e.add_minion(SeatId(1), plain(clan, 0), 4, false);
    e.add_minion(SeatId(1), plain(clan, 1), 4, false);
    hand(&mut e, 0, &["Kine Resources Contested"]);
    hand(&mut e, 1, &["Conflict of Interests"]);
    pick(&mut e, play(0, 0, a));
    pick(&mut e, alloc(0, 1));
    pick(&mut e, votes(a, true));
    let req = offering(&mut e, play_on(0, 0, r, Target::Minion(a)));
    assert!(!req
        .options
        .contains(&play_on(0, 0, r, Target::Minion(other))));
    e.choose(index_of(&req, play_on(0, 0, r, Target::Minion(a))));
    request(&mut e);
    close_polling(&mut e);
    assert_eq!(pool(&e), vec![10, 10], "the prince's votes canceled: fails");
}

// ---- The Deadliest Sin, Eyes of the Dead, Eyes of the Night ----------------

/// Seat 1's vampire D diablerizes seat 0's torpid T; seat 0's V (`levels`,
/// no intercept) may block, holding `card`; seat 2 a third Methuselah.
fn diablerie(
    levels: &[&'static str],
    card: &str,
    owner_of_t: u8,
) -> (Engine, MinionId, MinionId, MinionId) {
    let mut e = game(3);
    let v = e.add_minion(
        SeatId(0),
        textless(|c| c.capacity >= 4 && no_stealth(c), 0),
        4,
        false,
    );
    e.state.minions[v.index()].gained_levels = levels.to_vec();
    let t = e.add_minion(
        SeatId(owner_of_t),
        textless(|c| c.capacity >= 4, 1),
        2,
        true,
    );
    let d = e.add_minion(
        SeatId(1),
        textless(|c| c.capacity >= 4 && no_stealth(c), 2),
        4,
        false,
    );
    e.add_minion(SeatId(1), textless(|c| c.capacity >= 4, 3), 4, false);
    e.add_minion(SeatId(2), textless(|c| c.capacity >= 4, 4), 4, false);
    e.state.active = SeatId(1);
    e.state.minions[d.index()].next_action_stealth = 1;
    hand(&mut e, 0, &[card]);
    pick(&mut e, diablerize(d, t));
    (e, v, t, d)
}

/// The Deadliest Sin: "Only usable when a vampire attempts to commit
/// diablerie. This reacting vampire gets +2 intercept. If this vampire
/// successfully blocks and combat occurs, … +2 strength until the end of
/// combat": V reaches D's 1 stealth, its hand strike lands 3.
#[test]
fn the_deadliest_sin_intercepts_a_diablerie_and_strikes_harder() {
    let (mut e, v, _, d) = diablerie(&[], "Deadliest Sin, The", 0);
    pick_when(&mut e, block(v));
    pick_when(&mut e, play(0, 0, v));
    until(&mut e, SeatId(1), WindowLabel::MinionPhase);
    assert_eq!(blood(&e, d), 4 - 3);
}

/// "The Blood Brother Ambush combat is not the resulting-from-block combat.
/// The Resulting-from-block combat does not occur (by card text on BBA)."
/// [LSJ 20060223] V plays The Deadliest Sin and blocks D's diablerie; D, a
/// Brujah antitribu, plays Blood Brother Ambush: V fights the ally without
/// the +2 strength.
#[test]
fn the_deadliest_sin_lapses_in_a_blood_brother_ambush_combat() {
    let mut e = game(3);
    let v = e.add_minion(
        SeatId(0),
        textless(|c| c.capacity >= 4 && no_stealth(c), 0),
        4,
        false,
    );
    let t = e.add_minion(SeatId(0), textless(|c| c.capacity >= 4, 1), 2, true);
    let d = e.add_minion(SeatId(1), plain("Brujah antitribu", 0), 4, false);
    e.add_minion(SeatId(1), plain("Brujah antitribu", 1), 4, false);
    e.add_minion(SeatId(2), textless(|c| c.capacity >= 4, 4), 4, false);
    e.state.active = SeatId(1);
    e.state.minions[d.index()].next_action_stealth = 1;
    hand(&mut e, 0, &["Deadliest Sin, The"]);
    hand(&mut e, 1, &["Blood Brother Ambush"]);
    pick(&mut e, diablerize(d, t));
    pick_when(&mut e, block(v));
    pick_when(&mut e, play(0, 0, v));
    pick_when(&mut e, play(0, 0, d));
    request(&mut e);
    let c = e.combat().expect("the ambush's combat");
    assert!(e.state.minions[c.sides[0].minion.index()].is_ally());
    assert_eq!(c.sides[1].minion, v);
    assert_eq!(c.sides[1].strength_mods, 0, "no +2 strength");
}

/// Eyes of the Dead [nec]: "… a vampire who is attempting to diablerize one
/// of your vampires … +1 intercept": V blocks D's diablerie of seat 0's T;
/// the diablerie of seat 2's vampire: never offered.
#[test]
fn eyes_of_the_dead_intercepts_a_diablerie_of_your_vampire() {
    let (mut e, v, t, _) = diablerie(&["nec"], "Eyes of the Dead", 0);
    pick_when(&mut e, block(v));
    pick_when(&mut e, play(0, 0, v));
    until(&mut e, SeatId(1), WindowLabel::MinionPhase);
    assert_eq!(e.last_outcome, Some(zvtes::actions::Outcome::Blocked));
    assert!(torpid(&e, t), "the diablerie blocked");

    let (mut e, v, _, _) = diablerie(&["nec"], "Eyes of the Dead", 2);
    never_offered_until(&mut e, SeatId(1), WindowLabel::MinionPhase, play(0, 0, v));
}

/// Eyes of the Night [OBT]: "+1 intercept … with 1 optional maneuver or
/// press during the resulting combat if this vampire blocks": the
/// maneuver offered once in the combat.
#[test]
fn eyes_of_the_night_intercepts_and_maneuvers_or_presses_if_it_blocks() {
    let (mut e, v, _, _) = diablerie(&["obt", "obt"], "Eyes of the Night", 0);
    pick_when(&mut e, block(v));
    pick_when(&mut e, play(0, 1, v));
    let req = offering(&mut e, Choice::UseManeuver);
    assert_eq!(req.window, WindowLabel::CombatDetermineRange);
    e.choose(index_of(&req, Choice::UseManeuver));
    never_offered_until(
        &mut e,
        SeatId(1),
        WindowLabel::MinionPhase,
        Choice::UsePress,
    );
}

// ---- Immaculate Vitae -------------------------------------------------------

/// Seat 0's hunter H (2 blood), a diseased S and a third vampire, seat 1's
/// [qui] R (`levels`) holding Immaculate Vitae.
fn vitae(levels: &[&'static str]) -> (Engine, MinionId, MinionId, MinionId) {
    let mut e = game(2);
    let fit = |c: &zvtes::crypt::CryptCard| c.capacity >= 5 && no_stealth(c);
    let h = e.add_minion(SeatId(0), textless(fit, 0), 2, false);
    let sick = e.add_minion(SeatId(0), textless(fit, 1), 2, false);
    e.state.minions[sick.index()].disease = true;
    e.add_minion(SeatId(0), textless(fit, 2), 4, false);
    let r = e.add_minion(SeatId(1), textless(fit, 3), 4, false);
    e.state.minions[r.index()].gained_levels = levels.to_vec();
    e.add_minion(SeatId(1), textless(fit, 4), 4, false);
    hand(&mut e, 1, &["Immaculate Vitae"]);
    (e, h, sick, r)
}

/// Immaculate Vitae [qui]: "Put this card on that vampire; that vampire
/// cannot block this reacting vampire. Burn this card if that vampire goes
/// into torpor." On H after its hunt, the card itself, H's controller's;
/// next turn R bleeds seat 0: H not offered the block, seat 0's other
/// vampire is; H to torpor: the card in seat 1's ash heap.
#[test]
fn immaculate_vitae_marks_the_hunter_and_bars_its_blocks() {
    let (mut e, h, _, r) = vitae(&["qui"]);
    pick(&mut e, action(h, ActionKind::Hunt));
    pick_when(&mut e, play_on(0, 0, r, Target::Minion(h)));
    request(&mut e);
    let on = placed(&e, "Immaculate Vitae", h);
    assert_eq!(on.len(), 1);
    assert_eq!(e.state.card_controller(on[0]), SeatId(0));
    assert!(!ash_has(&e, 1, "Immaculate Vitae"));
    until(&mut e, SeatId(1), WindowLabel::MinionPhase);
    pick(&mut e, bleed(r));
    let req = until(&mut e, SeatId(0), WindowLabel::ActionBlock);
    assert!(!req.options.contains(&block(h)));
    assert!(req.options.contains(&block(MinionId(2))));
    e.damage(h, 9);
    assert!(torpid(&e, h));
    assert!(ash_has(&e, 1, "Immaculate Vitae"));
}

/// Immaculate Vitae [QUI]: "the acting vampire does not gain blood from the
/// current hunting action": H back to its 2.
#[test]
fn immaculate_vitae_superior_takes_the_hunts_blood() {
    let (mut e, h, _, r) = vitae(&["qui", "qui"]);
    pick(&mut e, action(h, ActionKind::Hunt));
    pick_when(&mut e, play_on(0, 1, r, Target::Minion(h)));
    request(&mut e);
    assert_eq!(blood(&e, h), 2);
}

/// "A hunt is not successful if no blood is gained, even if the hunt
/// action is still successful." [LSJ 20050720-2] The diseased S's hunt:
/// never offered.
#[test]
fn immaculate_vitae_needs_a_hunt_that_gained_blood() {
    let (mut e, _, sick, r) = vitae(&["qui"]);
    pick(&mut e, action(sick, ActionKind::Hunt));
    never_offered_until(
        &mut e,
        SeatId(0),
        WindowLabel::MinionPhase,
        play_on(0, 0, r, Target::Minion(sick)),
    );
}

// ---- Innocent Bystander -----------------------------------------------------

/// Innocent Bystander: "Only usable when this acting vampire successfully
/// bleeds a Methuselah. Remove the top card of that Methuselah's crypt from
/// the game": seat 1's crypt top into its removed cards. "Cannot be played
/// when the target crypt is empty." [RTR 20000501] [LSJ 20070411-2]
#[test]
fn innocent_bystander_removes_the_bled_crypts_top() {
    for empty in [false, true] {
        let mut e = game(2);
        let a = e.add_minion(SeatId(0), plain("Ventrue antitribu", 0), 4, false);
        e.add_minion(SeatId(0), plain("Ventrue antitribu", 1), 4, false);
        let (first, second) = (
            textless(|c| c.capacity >= 4, 5),
            textless(|c| c.capacity >= 4, 6),
        );
        if !empty {
            e.state.seats[1].crypt = vec![first, second].into();
        }
        hand(&mut e, 0, &["Innocent Bystander"]);
        pick(&mut e, bleed(a));
        if empty {
            never_offered_until(&mut e, SeatId(0), WindowLabel::MinionPhase, play(0, 0, a));
            continue;
        }
        pick_when(&mut e, play(0, 0, a));
        request(&mut e);
        let crypt = &e.state.seats[1].crypt;
        assert_eq!(crypt.len(), 1);
        let left = if crypt.contains(&first) {
            second
        } else {
            first
        };
        assert!(
            e.state.seats[1].removed_crypt.contains(&left),
            "the top removed"
        );
    }
}

// ---- Mistaken Identity ------------------------------------------------------

/// Seat 0's Ventrue antitribu (`clan`) H hunts; seat 1's R holds Mistaken
/// Identity.
fn mistaken(clan: &str) -> (Engine, MinionId, MinionId) {
    let mut e = game(2);
    let h = e.add_minion(SeatId(0), plain(clan, 0), 3, false);
    e.add_minion(SeatId(0), plain(clan, 1), 4, false);
    let r = e.add_minion(
        SeatId(1),
        textless(|c| c.capacity >= 4 && no_stealth(c), 0),
        4,
        false,
    );
    e.add_minion(SeatId(1), textless(|c| c.capacity >= 4, 1), 4, false);
    hand(&mut e, 1, &["Mistaken Identity"]);
    (e, h, r)
}

/// Mistaken Identity: "The action fails and the acting vampire goes to
/// torpor": the hunt failed, no blood gained, H in torpor. "If the action
/// fails, the action has reached resolution, so is subject to NRA" [ANK
/// 20211015] [RTR 20180719]; "If an action fails, it was not blocked" [LSJ
/// 20070219]; "modifiers and reactions that can be used at the end/after
/// an action can still be used afterwards" [ANK 20221205] [ANK 20220118]
/// [RTR 20180719] [LSJ 20041022]: the outcome a failure, not a block. Not
/// offered on another clan's hunt.
#[test]
fn mistaken_identity_fails_a_ventrue_antitribu_hunt_into_torpor() {
    let (mut e, h, r) = mistaken("Ventrue antitribu");
    pick(&mut e, action(h, ActionKind::Hunt));
    pick_when(
        &mut e,
        Choice::Play {
            card: 0,
            mode: 0,
            actor: Some(r),
            target: Target::Minion(h),
        },
    );
    request(&mut e);
    assert!(torpid(&e, h));
    assert_eq!(blood(&e, h), 3);
    assert_eq!(e.last_outcome, Some(zvtes::actions::Outcome::Failed));

    let (mut e, h, r) = mistaken("Brujah");
    pick(&mut e, action(h, ActionKind::Hunt));
    never_offered_where(&mut e, SeatId(0), WindowLabel::MinionPhase, |o| {
        is_play_of(o, 0, r)
    });
}

/// "Cannot be used while a block is being attempted, or has already been
/// successful." [ANK 20260316] [LSJ 20041022] R attempting to block H's
/// hunt: offered its Eyes of the Night [obt], never Mistaken Identity; the
/// block made, the combat's, none.
#[test]
fn mistaken_identity_not_during_a_block_attempt() {
    let (mut e, h, r) = mistaken("Ventrue antitribu");
    e.state.minions[r.index()].gained_levels = vec!["obt"];
    hand(&mut e, 1, &["Eyes of the Night"]);
    pick(&mut e, action(h, ActionKind::Hunt));
    let req = until(&mut e, SeatId(1), WindowLabel::ActionBlock);
    e.choose(index_of(&req, block(r)));
    let req = offering(&mut e, play(1, 0, r));
    assert!(!req.options.iter().any(|o| is_play_of(o, 0, r)), "{req:?}");
    e.choose(index_of(&req, play(1, 0, r)));
    never_offered_where(&mut e, SeatId(0), WindowLabel::MinionPhase, |o| {
        is_play_of(o, 0, r)
    });
}

// ---- Walk through Arcadia ---------------------------------------------------

/// Walk through Arcadia: "Flip a coin. If it is heads, this action is
/// unblockable. If it is tails, this vampire takes 1 unpreventable
/// environmental damage." Over seeds, both faces: heads, seat 1 offered no
/// block and A's blood its cost only; tails, 1 more burned, the block
/// still offered.
#[test]
fn walk_through_arcadia_flips_unblockable_or_damage() {
    let mut seen = [false, false];
    for seed in 0..40u64 {
        let mut e = Engine::bare_seeded(seed, 2);
        for s in &mut e.state.seats {
            s.pool = 10;
        }
        e.state.turn = 4;
        let a = e.add_minion(SeatId(0), plain("Malkavian antitribu", 0), 4, false);
        e.add_minion(SeatId(0), plain("Malkavian antitribu", 1), 4, false);
        let x = e.add_minion(
            SeatId(1),
            textless(|c| c.capacity >= 4 && no_stealth(c), 0),
            4,
            false,
        );
        e.add_minion(SeatId(1), textless(|c| c.capacity >= 4, 1), 4, false);
        hand(&mut e, 0, &["Walk through Arcadia"]);
        pick(&mut e, bleed(a));
        pick_when(&mut e, play(0, 0, a));
        let mut offered = false;
        loop {
            let req = request(&mut e);
            offered |= req.options.contains(&block(x));
            if (req.seat, req.window) == (SeatId(1), WindowLabel::ActionBlock)
                || e.action().is_none()
            {
                break;
            }
            e.choose(fallback(&req));
        }
        let heads = blood(&e, a) == 4 - 1;
        if heads {
            assert!(!offered, "seed {seed}: unblockable");
        } else {
            assert_eq!(blood(&e, a), 4 - 1 - 1, "seed {seed}");
            assert!(offered, "seed {seed}: still blockable");
        }
        seen[heads as usize] = true;
        if seen == [true, true] {
            return;
        }
    }
    panic!("both faces not seen: {seen:?}");
}

// ---- Allies, retainers and equipment ----------------------------------------

fn ally_card(e: &Engine, m: MinionId) -> CardId {
    e.state.minions[m.index()].ally_id().expect("an ally card")
}

/// Seat 0's ally `name` and a vampire, seat 1's two vampires.
fn with_ally(name: &str) -> (Engine, MinionId, MinionId) {
    let mut e = game(2);
    let ally = e.add_ally(SeatId(0), find_library(name));
    e.add_minion(SeatId(0), textless(|c| c.capacity >= 4, 0), 4, false);
    let x = e.add_minion(
        SeatId(1),
        textless(|c| c.capacity >= 4 && no_stealth(c), 1),
        4,
        false,
    );
    e.add_minion(
        SeatId(1),
        textless(|c| c.capacity >= 4 && no_stealth(c), 2),
        4,
        false,
    );
    (e, ally, x)
}

fn act(card: CardId, ability: u8, actor: MinionId, target: Target) -> Choice {
    Choice::UseAbility {
        source: zvtes::cards::AbilitySource::Card(card),
        ability,
        actor: Some(actor),
        target,
    }
}

/// "His action is directed against the Methuselah controlling the
/// equipment, not the minion it's on." [LSJ 20090324] The prey's .44
/// Magnum burned, the action directed at seat 1; its Dartmoor, a location
/// in play (LSJ 20080114), never a target.
#[test]
fn arcanum_investigator_burns_an_equipment_of_the_prey() {
    let (mut e, inv, x) = with_ally("Arcanum Investigator");
    let magnum = in_play(&mut e, 1, ".44 Magnum", Some(x));
    let moor = in_play(&mut e, 1, "Dartmoor, England", Some(x));
    let card = ally_card(&e, inv);
    let req = request(&mut e);
    assert!(!req.options.contains(&act(card, 0, inv, Target::Card(moor))));
    e.choose(index_of(&req, act(card, 0, inv, Target::Card(magnum))));
    request(&mut e);
    let directed = e.action().expect("action").directed_seats(&e.state);
    assert!(directed.contains(SeatId(1)));
    until(&mut e, SeatId(0), WindowLabel::MinionPhase);
    assert!(ash_has(&e, 1, ".44 Magnum"));
}

/// The Bruisers: "can burn a location controlled by your prey as a Ⓓ
/// action"; "An action directed at a card controlled by another
/// Methuselah is directed at that Methuselah." [LSJ 20090324] The prey's
/// Arcane Library burned; the predator's never offered.
#[test]
fn the_bruisers_burn_a_location_of_the_prey() {
    let mut e = game(3);
    let b = e.add_ally(SeatId(0), find_library("Bruisers, The"));
    e.add_minion(SeatId(0), textless(|c| c.capacity >= 4, 0), 4, false);
    e.add_minion(
        SeatId(1),
        textless(|c| c.capacity >= 4 && no_stealth(c), 1),
        4,
        false,
    );
    e.add_minion(SeatId(2), textless(|c| c.capacity >= 4, 2), 4, false);
    let near = in_play(&mut e, 1, "Arcane Library", None);
    let far = in_play(&mut e, 2, "Arcane Library", None);
    let card = ally_card(&e, b);
    let req = request(&mut e);
    assert!(!req.options.contains(&act(card, 0, b, Target::Card(far))));
    e.choose(index_of(&req, act(card, 0, b, Target::Card(near))));
    request(&mut e);
    assert!(e
        .action()
        .expect("action")
        .directed_seats(&e.state)
        .contains(SeatId(1)));
    until(&mut e, SeatId(0), WindowLabel::MinionPhase);
    assert!(ash_has(&e, 1, "Arcane Library"));
}

/// Bastard Sword: "Melee weapon. Strength+1 damage each strike": a
/// 1-strength bearer's strike lands 2; under Erosion's melee bar never
/// offered. Chainsaw ("Weapon", no melee one: rules-qa 127.236) still is.
#[test]
fn bastard_sword_strikes_for_strength_plus_one() {
    let (mut e, a, x) = duel(&[], &[]);
    let sword = in_play(&mut e, 0, "Bastard Sword", Some(a));
    fight(&mut e, a, x);
    let req = until(&mut e, SeatId(0), WindowLabel::CombatStrike);
    let strike = *req
        .options
        .iter()
        .find(|o| uses_card(o, sword))
        .expect("its strike");
    e.choose(index_of(&req, strike));
    finish(&mut e);
    assert_eq!(blood(&e, x), 6 - 2);

    let (mut e, a, x) = duel(&[], &[]);
    let sword = in_play(&mut e, 0, "Bastard Sword", Some(a));
    let saw = in_play(&mut e, 0, "Chainsaw", Some(a));
    in_play_mode(&mut e, 1, "Erosion", Some(a), 0);
    fight(&mut e, a, x);
    let req = until(&mut e, SeatId(0), WindowLabel::CombatStrike);
    assert!(
        !req.options.iter().any(|o| uses_card(o, sword)),
        "a melee weapon"
    );
    assert!(
        req.options.iter().any(|o| uses_card(o, saw)),
        "no melee weapon"
    );
}

/// "A second copy allows a second use in the same combat." [ANK 20230316]
/// Chainsaw: "only usable once each combat": round 1 the first copy, round
/// 2 (A's Fade from View press) only the second.
#[test]
fn chainsaw_strikes_once_each_combat_per_copy() {
    let (mut e, a, x) = duel(&["obf"], &[]);
    let first = in_play(&mut e, 0, "Chainsaw", Some(a));
    let second = in_play(&mut e, 0, "Chainsaw", Some(a));
    hand(&mut e, 0, &["Fade from View"]);
    fight(&mut e, a, x);
    let req = until(&mut e, SeatId(0), WindowLabel::CombatStrike);
    let strike = *req
        .options
        .iter()
        .find(|o| uses_card(o, first))
        .expect("the first");
    e.choose(index_of(&req, strike));
    pick_when(&mut e, play(0, 0, a));
    let req = until(&mut e, SeatId(0), WindowLabel::CombatStrike);
    assert_eq!(e.combat().expect("combat").round, 2);
    assert!(!req.options.iter().any(|o| uses_card(o, first)));
    let strike = *req
        .options
        .iter()
        .find(|o| uses_card(o, second))
        .expect("the second");
    e.choose(index_of(&req, strike));
    finish(&mut e);
    assert_eq!(blood(&e, x), 6 - 3 - 3);
}

/// The Crimson Sentinel: "If this weapon successfully inflicts damage on
/// an opponent in combat, add a soul counter to it at the end of that
/// round. This weapon does one additional point of damage each strike for
/// each soul counter": round 1 lands 2, none counted during it, one at its
/// end; round 2 lands 3.
#[test]
fn crimson_sentinel_gains_a_soul_counter_after_a_landed_round() {
    let (mut e, a, x) = duel(&["obf"], &[]);
    let w = in_play(&mut e, 0, "Crimson Sentinel, The", Some(a));
    hand(&mut e, 0, &["Fade from View"]);
    fight(&mut e, a, x);
    let strike = |e: &mut Engine| {
        let req = until(e, SeatId(0), WindowLabel::CombatStrike);
        let s = *req
            .options
            .iter()
            .find(|o| uses_card(o, w))
            .expect("its strike");
        e.choose(index_of(&req, s));
    };
    strike(&mut e);
    let req = until(&mut e, SeatId(0), WindowLabel::CombatPress);
    assert_eq!(
        e.state.cards[w.index()].counters,
        0,
        "not before the round ends"
    );
    e.choose(index_of(&req, play(0, 0, a)));
    strike(&mut e);
    assert_eq!(e.state.cards[w.index()].counters, 1);
    finish(&mut e);
    assert_eq!(blood(&e, x), 6 - 2 - 3);
    assert_eq!(e.state.cards[w.index()].counters, 2);
}

/// "Successfully inflicts" (rules-qa 116.138): X's Soak [for] prevents
/// the Sentinel's 2: no counter. "The Soul Counters on the Crimson Sentinel
/// only increase the damage done when striking with the Sentinel" (LSJ
/// 19980112): with 2 counters, A's hand strike still lands 1.
#[test]
fn crimson_sentinel_counts_only_its_landed_strikes() {
    let (mut e, a, x) = duel(&[], &["for"]);
    let w = in_play(&mut e, 0, "Crimson Sentinel, The", Some(a));
    hand(&mut e, 1, &["Soak"]);
    fight(&mut e, a, x);
    let req = until(&mut e, SeatId(0), WindowLabel::CombatStrike);
    let s = *req
        .options
        .iter()
        .find(|o| uses_card(o, w))
        .expect("its strike");
    e.choose(index_of(&req, s));
    pick_when(&mut e, play(0, 0, x));
    finish(&mut e);
    assert_eq!(e.state.cards[w.index()].counters, 0);

    let (mut e, a, x) = duel(&[], &[]);
    let w = in_play(&mut e, 0, "Crimson Sentinel, The", Some(a));
    e.state.cards[w.index()].counters = 2;
    fight(&mut e, a, x);
    let req = until(&mut e, SeatId(0), WindowLabel::CombatStrike);
    e.choose(index_of(&req, Choice::HandStrike));
    finish(&mut e);
    assert_eq!(blood(&e, x), 6 - 1);
}

/// Dartmoor, England: "+1 stealth on any action requiring Animalism [ani]
/// or Protean [pro]": A's employ of a Jackal [ani] at +1; its bleed at 0.
/// Loss [qui] ("an equipment or location on a minion"), the prey's: burns
/// it, a location in play (LSJ 20080114).
#[test]
fn dartmoor_gives_stealth_on_an_animalism_action() {
    let (mut e, a, _) = duel(&["ani"], &[]);
    in_play(&mut e, 0, "Dartmoor, England", Some(a));
    hand(&mut e, 0, &["Jackal"]);
    pick(&mut e, play(0, 0, a));
    request(&mut e);
    assert_eq!(
        e.action().expect("the employ").stealth(&e.state),
        1 + 1,
        "an employ's +1, Dartmoor's"
    );

    let (mut e, a, _) = duel(&[], &[]);
    in_play(&mut e, 0, "Dartmoor, England", Some(a));
    pick(&mut e, bleed(a));
    request(&mut e);
    assert_eq!(e.action().expect("the bleed").stealth(&e.state), 0);

    let (mut e, a, x) = duel(&["qui"], &[]);
    let moor = in_play(&mut e, 1, "Dartmoor, England", Some(x));
    hand(&mut e, 0, &["Loss"]);
    pick(&mut e, play_on(0, 0, a, Target::Card(moor)));
    until(&mut e, SeatId(0), WindowLabel::MinionPhase);
    assert!(ash_has(&e, 1, "Dartmoor, England"));
}

/// Faithful Servant: "If the vampire with this retainer is in torpor, he
/// or she gains 1 blood at the beginning of his or her minion phase": the
/// torpid T fed at seat 0's next minion phase; the ready A not.
#[test]
fn faithful_servant_feeds_its_torpid_vampire_as_the_minion_phase_begins() {
    let (mut e, a, _) = duel(&[], &[]);
    let t = e.add_minion(SeatId(0), textless(|c| c.capacity >= 4, 5), 0, true);
    in_play(&mut e, 0, "Faithful Servant", Some(t));
    in_play(&mut e, 0, "Faithful Servant", Some(a));
    until(&mut e, SeatId(1), WindowLabel::MinionPhase);
    until(&mut e, SeatId(0), WindowLabel::MinionPhase);
    assert_eq!(blood(&e, t), 1);
    assert_eq!(blood(&e, a), 6);
}

/// Fortune Teller: "During your minion phase, you may look at one card
/// picked at random from your prey's hand": offered once in seat 0's
/// minion phase, not twice.
#[test]
fn fortune_teller_looks_at_a_random_prey_card_once_each_minion_phase() {
    let (mut e, a, _) = duel(&[], &[]);
    let ft = in_play(&mut e, 0, "Fortune Teller", Some(a));
    hand(&mut e, 1, &["Soak"]);
    let req = request(&mut e);
    let look = *req
        .options
        .iter()
        .find(|o| uses_card(o, ft))
        .expect("offered");
    e.choose(index_of(&req, look));
    let req = request(&mut e);
    assert!(!req.options.iter().any(|o| uses_card(o, ft)), "once");
}

/// Gargoyle Slave: "cannot use ranged weapons": its .44 Magnum's strike
/// never offered, a Meat Cleaver's is; "may prevent one damage each
/// combat"; "Does not count as a "slave" nor as a "Gargoyle"" [LSJ
/// 20011210-4] (no slave rule, no Gargoyle label).
#[test]
fn gargoyle_slave_cannot_use_a_ranged_weapon() {
    let mut e = game(2);
    let a = e.add_minion(
        SeatId(0),
        textless(|c| c.capacity >= 4 && no_stealth(c), 0),
        6,
        false,
    );
    e.add_minion(SeatId(0), textless(|c| c.capacity >= 4, 1), 4, false);
    let g = e.add_ally(SeatId(1), find_library("Gargoyle Slave"));
    let magnum = in_play(&mut e, 1, ".44 Magnum", Some(g));
    let cleaver = in_play(&mut e, 1, "Meat Cleaver", Some(g));
    assert_eq!(
        e.state.minions[g.index()].clan(),
        None,
        "no Gargoyle, no slave"
    );
    fight(&mut e, a, g);
    let req = until(&mut e, SeatId(1), WindowLabel::CombatStrike);
    assert!(!req.options.iter().any(|o| uses_card(o, magnum)));
    assert!(req.options.iter().any(|o| uses_card(o, cleaver)));
    e.choose(index_of(&req, Choice::HandStrike));
    let card = ally_card(&e, g);
    let req = offering(
        &mut e,
        Choice::UseAbility {
            source: zvtes::cards::AbilitySource::Card(card),
            ability: 0,
            actor: None,
            target: Target::None,
        },
    );
    assert_eq!(req.window, WindowLabel::CombatPrevention);
}

/// Gargoyle Slave: "If Gargoyle has less than 3 life, he or she can gain
/// one life as a +1 stealth action": not at 3; at 2, back to 3.
#[test]
fn gargoyle_slave_heals_only_below_three_life() {
    let (mut e, g, _) = with_ally("Gargoyle Slave");
    let card = ally_card(&e, g);
    let heal = act(card, 1, g, Target::None);
    let req = request(&mut e);
    assert!(!req.options.contains(&heal));
    let (mut e, g, _) = with_ally("Gargoyle Slave");
    e.state.minions[g.index()].blood = 2;
    pick(&mut e, heal);
    until(&mut e, SeatId(1), WindowLabel::MinionPhase);
    assert_eq!(blood(&e, g), 3);
}

/// Ghouled Street Thug: "can play cards requiring basic Potence [pot] as a
/// 2-capacity vampire" — Roundhouse [pot], never [POT] — and "can strike:
/// 1R damage".
#[test]
fn ghouled_street_thug_plays_basic_potence_and_strikes_at_range() {
    let mut e = game(2);
    let a = e.add_minion(
        SeatId(0),
        textless(|c| c.capacity >= 4 && no_stealth(c), 0),
        6,
        false,
    );
    e.add_minion(SeatId(0), textless(|c| c.capacity >= 4, 1), 4, false);
    let t = e.add_ally(SeatId(1), find_library("Ghouled Street Thug"));
    hand(&mut e, 1, &["Roundhouse"]);
    fight(&mut e, a, t);
    let req = until(&mut e, SeatId(1), WindowLabel::CombatStrike);
    assert!(req.options.contains(&play(0, 0, t)));
    assert!(!req.options.contains(&play(0, 1, t)));
    let card = ally_card(&e, t);
    assert!(
        req.options.iter().any(|o| uses_card(o, card)),
        "its 1R strike"
    );
}

/// Inveraray, Scotland: "may move 1 blood to this card as an action; no
/// more than 3 blood may be put on this card. This vampire gets +X bleed":
/// two actions, 2 counters, A's bleed at +2; at 3, the action not offered,
/// nor Church of the Order of St. Blaise for it ("can you use the Order on
/// Inveraray … if it already has 3 blood? … No", LSJ 20040518).
#[test]
fn inveraray_banks_blood_for_its_vampires_bleed() {
    let (mut e, a, _) = duel(&[], &[]);
    let inv = in_play(&mut e, 0, "Inveraray, Scotland", Some(a));
    let bank = act(inv, 0, a, Target::None);
    pick(&mut e, bank);
    until(&mut e, SeatId(1), WindowLabel::MinionPhase);
    until(&mut e, SeatId(0), WindowLabel::MinionPhase);
    pick(&mut e, bank);
    until(&mut e, SeatId(1), WindowLabel::MinionPhase);
    until(&mut e, SeatId(0), WindowLabel::MinionPhase);
    assert_eq!(e.state.cards[inv.index()].counters, 2);
    assert_eq!(blood(&e, a), 6 - 2);
    pick(&mut e, bleed(a));
    request(&mut e);
    assert_eq!(e.action().expect("the bleed").bleed_amount(&e.state), 1 + 2);
}

/// At 3 blood: neither its action nor the Order's counter.
#[test]
fn inveraray_takes_no_fourth_blood() {
    let (mut e, a, _) = duel(&[], &[]);
    let inv = in_play(&mut e, 0, "Inveraray, Scotland", Some(a));
    e.state.cards[inv.index()].counters = 3;
    let church = in_play(&mut e, 0, "Church of the Order of St. Blaise", None);
    e.state.minions[a.index()].granted_title = None;
    let req = request(&mut e);
    assert!(!req.options.contains(&act(inv, 0, a, Target::None)));
    assert!(!req.options.iter().any(|o| matches!(o,
        Choice::UseAbility { source: zvtes::cards::AbilitySource::Card(c), target: Target::Card(t), .. }
            if *c == church && *t == inv)));
    e.state.cards[inv.index()].counters = 2;
    let (mut e2, a2, _) = duel(&[], &[]);
    let inv2 = in_play(&mut e2, 0, "Inveraray, Scotland", Some(a2));
    e2.state.cards[inv2.index()].counters = 2;
    let church2 = in_play(&mut e2, 0, "Church of the Order of St. Blaise", None);
    let req = request(&mut e2);
    assert!(req.options.iter().any(|o| matches!(o,
        Choice::UseAbility { source: zvtes::cards::AbilitySource::Card(c), target: Target::Card(t), .. }
            if *c == church2 && *t == inv2)), "below 3 the Order reaches it");
}

/// "Inveraray explicitly provides its +bleed to vampires, not allies"
/// (LSJ 20000506): on an ally, +0.
#[test]
fn inveraray_gives_an_ally_no_bleed() {
    let mut e = game(2);
    let ally = e.add_ally(SeatId(0), find_library("Gargoyle Slave"));
    e.add_minion(SeatId(0), textless(|c| c.capacity >= 4, 0), 4, false);
    e.add_minion(SeatId(1), textless(|c| c.capacity >= 4, 1), 4, false);
    let inv = in_play(&mut e, 0, "Inveraray, Scotland", Some(ally));
    e.state.cards[inv.index()].counters = 2;
    pick(&mut e, bleed(ally));
    request(&mut e);
    assert_eq!(e.action().expect("the bleed").bleed_amount(&e.state), 0);
}

/// Jackal: "If your prey controls a ready Ministry or Banu Haqim, the
/// minion with this retainer gets +1 stealth. [ANI] … +2": A's bleed at
/// +1 / +2 while seat 1's Ministry vampire is ready, +0 once it is in
/// torpor; on an ally employer too ("any employer", RTR 19960531). "The
/// discipline level used to recruit it decides which version it is"
/// [RTR 19941109] [ANK 20180612]: the mode in play.
#[test]
fn jackal_sneaks_its_minion_while_the_prey_has_a_ready_ministry() {
    for (mode, n) in [(0u8, 1i32), (1, 2)] {
        let (mut e, a, _) = duel(&[], &[]);
        let m = e.add_minion(SeatId(1), plain("Ministry", 0), 4, false);
        in_play_mode(&mut e, 0, "Jackal", Some(a), mode);
        pick(&mut e, bleed(a));
        request(&mut e);
        assert_eq!(
            e.action().expect("bleed").stealth(&e.state),
            n,
            "mode {mode}"
        );
        e.state.minions[m.index()].in_torpor = true;
        assert_eq!(e.action().expect("bleed").stealth(&e.state), 0, "read live");
    }
    let mut e = game(2);
    let ally = e.add_ally(SeatId(0), find_library("Gargoyle Slave"));
    e.add_minion(SeatId(0), textless(|c| c.capacity >= 4, 0), 4, false);
    e.add_minion(SeatId(1), plain("Ministry", 0), 4, false);
    in_play(&mut e, 0, "Jackal", Some(ally));
    pick(&mut e, bleed(ally));
    request(&mut e);
    assert_eq!(e.action().expect("bleed").stealth(&e.state), 1);
}

// ---- Goth Band --------------------------------------------------------------

/// Seat 0's Goth Band and a vampire; seat 1's vampire; a Leadership Vacuum
/// of each (seat 1's with `theirs` counters, its X 3), seat 0's empty.
fn goth(theirs: u8) -> (Engine, MinionId, CardId, CardId, CardId) {
    let (mut e, band, _) = with_ally("Goth Band");
    let lv_theirs = in_play(&mut e, 1, "Leadership Vacuum", None);
    e.state.cards[lv_theirs.index()].counters = theirs;
    e.state.cards[lv_theirs.index()].fixed_x = 3;
    let lv_mine = in_play(&mut e, 0, "Leadership Vacuum", None);
    let card = ally_card(&e, band);
    (e, band, card, lv_theirs, lv_mine)
}

/// "The counter moved to your master card by Goth Band is transformed into
/// the type of counter normally used by the target master card." [RTR
/// 19970306] "Changing the numbers on counters on the card does not change
/// the X value (eg. Goth Band)." [ANK 20221024] A counter from seat 1's
/// Leadership Vacuum to seat 0's, named as announced, the action directed
/// at seat 1; the X of seat 1's unchanged.
#[test]
fn goth_band_moves_a_counter_from_another_methuselahs_master_card() {
    let (mut e, band, card, theirs, mine) = goth(2);
    pick(&mut e, act(card, 0, band, Target::Card(theirs)));
    request(&mut e);
    assert_eq!(
        e.action().expect("action").counter_to,
        Some(mine),
        "named as announced"
    );
    assert!(e
        .action()
        .expect("action")
        .directed_seats(&e.state)
        .contains(SeatId(1)));
    until(&mut e, SeatId(1), WindowLabel::MinionPhase);
    assert_eq!(e.state.cards[theirs.index()].counters, 1);
    assert_eq!(e.state.cards[mine.index()].counters, 1);
    assert_eq!(e.state.cards[theirs.index()].fixed_x, 3, "X unchanged");
}

/// "Your Goth Band cannot move a counter from a card you control." [RTR
/// 19980707] Seat 0's own Leadership Vacuum with counters: no target; seat
/// 1's empty one neither.
#[test]
fn goth_band_cannot_take_from_its_own_master_card() {
    let (mut e, band, card, theirs, mine) = goth(0);
    e.state.cards[mine.index()].counters = 2;
    let req = request(&mut e);
    assert!(!req
        .options
        .contains(&act(card, 0, band, Target::Card(mine))));
    assert!(!req
        .options
        .contains(&act(card, 0, band, Target::Card(theirs))));
}

// ---- Guardian Ghoul ---------------------------------------------------------

/// Guardian Ghoul: "If a card played or controlled by another Methuselah
/// would burn a location you control, you can instead burn Guardian
/// Ghoul." The Bruisers' burn of seat 1's Arcane Library: seat 1 burns its
/// ghoul instead, the location stays; declined, the location burns. Its
/// controller's own burn: never asked.
#[test]
fn guardian_ghoul_burns_instead_of_the_location() {
    for save in [true, false] {
        let mut e = game(2);
        let b = e.add_ally(SeatId(0), find_library("Bruisers, The"));
        e.add_minion(SeatId(0), textless(|c| c.capacity >= 4, 0), 4, false);
        e.add_minion(
            SeatId(1),
            textless(|c| c.capacity >= 4 && no_stealth(c), 1),
            4,
            false,
        );
        let ghoul = e.add_ally(SeatId(1), find_library("Guardian Ghoul"));
        let lib = in_play(&mut e, 1, "Arcane Library", None);
        let card = ally_card(&e, b);
        pick(&mut e, act(card, 0, b, Target::Card(lib)));
        let ghoul_card = ally_card(&e, ghoul);
        let req = offering(&mut e, Choice::BurnInPlay { card: ghoul_card.0 });
        assert_eq!(
            (req.seat, req.window),
            (SeatId(1), WindowLabel::ResolutionChoice)
        );
        let pick = if save {
            Choice::BurnInPlay { card: ghoul_card.0 }
        } else {
            Choice::Pass
        };
        e.choose(index_of(&req, pick));
        until(&mut e, SeatId(1), WindowLabel::MinionPhase);
        assert_eq!(e.state.cards[lib.index()].in_play, save, "save {save}");
        assert_eq!(e.state.minions[ghoul.index()].in_play, !save);
    }
}

/// Conquest of Humanity: "The chosen location is burned unless its
/// controller burns 2 pool": seat 1 picks seat 2's Parthenon and seat 2
/// declines to pay. The burning card is the event, played and controlled
/// by its player (owner, 2026-11-28: LSJ 20001121): seat 0's Conquest,
/// another Methuselah's card, offers seat 2's ghoul, the location stays;
/// seat 2's own Conquest offers none, the location burns.
#[test]
fn guardian_ghoul_saves_a_location_from_conquest_of_humanity() {
    for player in [0u8, 2] {
        let mut e = game(3);
        for s in 0..3 {
            e.add_minion(
                SeatId(s),
                textless(|c| c.capacity >= 4, s as usize),
                4,
                false,
            );
        }
        let conquest = in_play(&mut e, player, "Conquest of Humanity", None);
        let place = in_play(&mut e, 2, "Parthenon, The", None);
        let ghoul = e.add_ally(SeatId(2), find_library("Guardian Ghoul"));
        let ghoul_card = ally_card(&e, ghoul);
        until(&mut e, SeatId(1), WindowLabel::UnlockAbilities);
        pick(
            &mut e,
            Choice::UseAbility {
                source: zvtes::cards::AbilitySource::Card(conquest),
                ability: 0,
                actor: None,
                target: Target::Card(place),
            },
        );
        let req = expect(&mut e, SeatId(2), WindowLabel::ResolutionChoice);
        e.choose(index_of(&req, Choice::Pass));
        if player == 0 {
            let req = offering(&mut e, Choice::BurnInPlay { card: ghoul_card.0 });
            assert_eq!(req.seat, SeatId(2));
            e.choose(index_of(&req, Choice::BurnInPlay { card: ghoul_card.0 }));
            assert!(e.state.cards[place.index()].in_play);
            assert!(!e.state.minions[ghoul.index()].in_play);
        } else {
            never_offered_until(
                &mut e,
                SeatId(1),
                WindowLabel::MinionPhase,
                Choice::BurnInPlay { card: ghoul_card.0 },
            );
            assert!(!e.state.cards[place.index()].in_play);
            assert!(e.state.minions[ghoul.index()].in_play);
        }
    }
}

/// "So, you could 'save' the location via Guardian Ghoul, but then it
/// would immediately be burned again, since it has no counters." [LSJ
/// 20001121] Seat 0's Goth Band takes the last blood of seat 1's
/// Powerbase: Barranquilla; it burns at once in seat 0's turn, offering seat
/// 1 its ghoul: taken, the ghoul burns, then the Powerbase.
#[test]
fn guardian_ghoul_offered_when_goth_band_empties_a_powerbase() {
    let (mut e, band, _) = with_ally("Goth Band");
    let pb = in_play(&mut e, 1, "Powerbase: Barranquilla", None);
    e.state.cards[pb.index()].counters = 1;
    in_play(&mut e, 0, "Leadership Vacuum", None);
    let ghoul = e.add_ally(SeatId(1), find_library("Guardian Ghoul"));
    let ghoul_card = ally_card(&e, ghoul);
    let card = ally_card(&e, band);
    pick(&mut e, act(card, 0, band, Target::Card(pb)));
    let req = offering(&mut e, Choice::BurnInPlay { card: ghoul_card.0 });
    assert_eq!(req.seat, SeatId(1));
    assert_eq!(e.state.active, SeatId(0), "at once, in seat 0's turn");
    assert_eq!(e.state.cards[pb.index()].counters, 0, "emptied by the band");
    e.choose(index_of(&req, Choice::BurnInPlay { card: ghoul_card.0 }));
    assert!(!e.state.minions[ghoul.index()].in_play);
    assert!(!e.state.cards[pb.index()].in_play, "burned again");
}

/// Goth Band emptying Ravnos Carnival burns it immediately; Church of the
/// Order of St. Blaise may save it first (ahead of Guardian Ghoul) or decline
/// into Guardian Ghoul.
#[test]
fn goth_band_empties_ravnos_carnival_with_church_and_ghoul() {
    for save_with_church in [true, false] {
        let (mut e, band, _) = with_ally("Goth Band");
        let rc = in_play(&mut e, 1, "Ravnos Carnival", None);
        e.state.cards[rc.index()].counters = 1;
        let ch = in_play(&mut e, 1, "Church of the Order of St. Blaise", None);
        in_play(&mut e, 0, "Leadership Vacuum", None);
        let ghoul = e.add_ally(SeatId(1), find_library("Guardian Ghoul"));
        let ghoul_card = ally_card(&e, ghoul);
        let card = ally_card(&e, band);
        pick(&mut e, act(card, 0, band, Target::Card(rc)));
        let save_choice = Choice::UseAbility {
            source: zvtes::cards::AbilitySource::Card(ch),
            ability: 0,
            actor: None,
            target: Target::Card(rc),
        };
        let req = until(&mut e, SeatId(1), WindowLabel::ResolutionChoice);
        assert_eq!(req.seat, SeatId(1));
        assert_eq!(e.state.active, SeatId(0));
        assert_eq!(e.state.cards[rc.index()].counters, 0);
        assert!(req.options.contains(&save_choice));
        if save_with_church {
            e.choose(index_of(&req, save_choice));
            let _ = request(&mut e);
            assert!(e.state.cards[rc.index()].in_play);
            assert_eq!(e.state.cards[rc.index()].counters, 1);
            assert!(e.state.minions[ghoul.index()].in_play);
        } else {
            e.choose(index_of(&req, Choice::Pass));
            let req = offering(&mut e, Choice::BurnInPlay { card: ghoul_card.0 });
            e.choose(index_of(&req, Choice::Pass));
            let _ = request(&mut e);
            assert!(!e.state.cards[rc.index()].in_play);
            assert!(e.state.minions[ghoul.index()].in_play);
        }
    }
}

/// Powerbase: Mexico City raided to 0 blood: Church of the Order of St. Blaise
/// may add a counter before it burns (LSJ 20050105-1).
#[test]
fn church_of_st_blaise_saves_raided_powerbase_mexico_city() {
    let mut e = game(2);
    let a = e.add_minion(SeatId(0), plain("Brujah antitribu", 0), 4, false);
    e.add_minion(SeatId(0), plain("Brujah antitribu", 1), 4, false);
    e.add_minion(SeatId(1), textless(|c| c.capacity >= 4, 2), 4, false);
    let mc = in_play(&mut e, 1, "Powerbase: Mexico City", None);
    e.state.cards[mc.index()].counters = 3;
    let ch = in_play(&mut e, 1, "Church of the Order of St. Blaise", None);
    pick(&mut e, act(mc, 0, a, Target::None));
    let save_choice = Choice::UseAbility {
        source: zvtes::cards::AbilitySource::Card(ch),
        ability: 0,
        actor: None,
        target: Target::Card(mc),
    };
    let req = until(&mut e, SeatId(1), WindowLabel::ResolutionChoice);
    assert_eq!(req.seat, SeatId(1));
    assert_eq!(e.state.cards[mc.index()].counters, 0);
    assert!(req.options.contains(&save_choice));
    e.choose(index_of(&req, save_choice));
    let _ = request(&mut e);
    assert!(e.state.cards[mc.index()].in_play);
    assert_eq!(e.state.cards[mc.index()].counters, 1);
    assert_eq!(e.state.seats[0].pool, 10 + 3);
}

/// Unique empty location (Powerbase: Barranquilla at X=0) played against a
/// rival copy with Church of the Order of St. Blaise unlocked: Church save is
/// asked before contesting (LSJ 20050105-1; spec §1.13.2). Saving contests
/// both copies; passing burns the incoming copy leaving the rival uncontested.
#[test]
fn unique_empty_location_defers_contest_until_church_save_resolves() {
    for save in [true, false] {
        let mut e = game(2);
        e.add_minion(SeatId(0), plain("Ventrue", 0), 4, false);
        e.add_minion(SeatId(1), plain("Ventrue", 1), 4, false);
        let rival = in_play(&mut e, 1, "Powerbase: Barranquilla", None);
        e.state.cards[rival.index()].counters = 3;
        let ch = in_play(&mut e, 0, "Church of the Order of St. Blaise", None);
        hand(&mut e, 0, &["Powerbase: Barranquilla"]);
        e.at_master_phase();
        pick(
            &mut e,
            Choice::Play {
                card: 0,
                mode: 0,
                actor: None,
                target: Target::None,
            },
        );
        let req = request(&mut e);
        let pb = CardId(e.state.cards.len() as u32 - 1);
        let save_choice = Choice::UseAbility {
            source: zvtes::cards::AbilitySource::Card(ch),
            ability: 0,
            actor: None,
            target: Target::Card(pb),
        };
        assert_eq!(req.seat, SeatId(0));
        assert_eq!(req.window, WindowLabel::ResolutionChoice);
        assert!(req.options.contains(&save_choice));
        assert!(!e.state.cards[rival.index()].contested, "not contested yet");
        if save {
            e.choose(index_of(&req, save_choice));
        } else {
            e.choose(index_of(&req, Choice::Pass));
        }
        let _ = request(&mut e);
        assert_eq!(e.state.cards[ch.index()].locked, save);
        assert_eq!(e.state.cards[pb.index()].in_play, save);
        assert_eq!(e.state.cards[pb.index()].contested, save);
        assert_eq!(e.state.cards[rival.index()].contested, save);
        if save {
            assert_eq!(e.state.cards[pb.index()].counters, 1);
        }
    }
}

/// Bounty prints "Burn this card when it has no counters": Goth Band removing
/// its last counter burns Bounty immediately.
#[test]
fn goth_band_empties_and_burns_bounty() {
    let (mut e, band, _) = with_ally("Goth Band");
    let host = e.add_minion(SeatId(1), textless(|c| c.capacity >= 4, 2), 4, false);
    let bounty = in_play(&mut e, 1, "Bounty", Some(host));
    e.state.cards[bounty.index()].counters = 1;
    in_play(&mut e, 0, "Leadership Vacuum", None);
    let card = ally_card(&e, band);
    pick(&mut e, act(card, 0, band, Target::Card(bounty)));
    until(&mut e, SeatId(0), WindowLabel::MinionPhase);
    assert!(!e.state.cards[bounty.index()].in_play);
    assert!(ash_has(&e, 1, "Bounty"));
}

/// Week of Nightmares prints "If this card has no counters, each Ravnos burns
/// 1 blood for each nightmare counter on them or is burned, then burn this
/// card and the nightmare counters": Goth Band removing its last counter
/// triggers that resolution and burns Week of Nightmares.
#[test]
fn goth_band_emptying_week_of_nightmares_triggers_resolution() {
    let (mut e, band, _) = with_ally("Goth Band");
    let rav = e.add_minion(SeatId(1), plain("Ravnos", 0), 4, false);
    e.state.minions[rav.index()].nightmare = 2;
    let won = in_play(&mut e, 1, "Week of Nightmares", None);
    e.state.cards[won.index()].counters = 1;
    in_play(&mut e, 0, "Leadership Vacuum", None);
    let card = ally_card(&e, band);
    pick(&mut e, act(card, 0, band, Target::Card(won)));
    until(&mut e, SeatId(0), WindowLabel::MinionPhase);
    assert!(!e.state.cards[won.index()].in_play);
    assert_eq!(e.state.minions[rav.index()].blood, 2);
    assert_eq!(e.state.minions[rav.index()].nightmare, 0);
}

/// Powerbase: New York: "Burn this card when the last blood counter on it is
/// removed": Goth Band takes it, the card burns at once, seat 1 offered its
/// ghoul (declined: burned).
#[test]
fn goth_band_burns_the_new_york_it_empties() {
    let (mut e, band, _) = with_ally("Goth Band");
    let ny = in_play(&mut e, 1, "Powerbase: New York", None);
    e.state.cards[ny.index()].counters = 1;
    in_play(&mut e, 0, "Leadership Vacuum", None);
    let ghoul = e.add_ally(SeatId(1), find_library("Guardian Ghoul"));
    let ghoul_card = ally_card(&e, ghoul);
    let card = ally_card(&e, band);
    pick(&mut e, act(card, 0, band, Target::Card(ny)));
    let req = offering(&mut e, Choice::BurnInPlay { card: ghoul_card.0 });
    assert_eq!(req.seat, SeatId(1));
    assert_eq!(e.state.active, SeatId(0), "at once, in seat 0's turn");
    e.choose(index_of(&req, Choice::Pass));
    assert!(!e.state.cards[ny.index()].in_play);
    assert!(e.state.minions[ghoul.index()].in_play);
}

/// "Any vampire may burn this location as a Ⓓ action" taken by another
/// Methuselah's vampire (LSJ 20001121): seat 1 burns its ghoul instead,
/// its Powerbase: Barranquilla stays.
#[test]
fn guardian_ghoul_saves_a_location_from_its_own_burn_action() {
    let mut e = game(2);
    let a = e.add_minion(SeatId(0), textless(|c| c.capacity >= 4, 0), 4, false);
    e.add_minion(SeatId(0), textless(|c| c.capacity >= 4, 1), 4, false);
    e.add_minion(SeatId(1), textless(|c| c.capacity >= 4, 2), 4, false);
    let pb = in_play(&mut e, 1, "Powerbase: Barranquilla", None);
    e.state.cards[pb.index()].counters = 3;
    let ghoul = e.add_ally(SeatId(1), find_library("Guardian Ghoul"));
    let ghoul_card = ally_card(&e, ghoul);
    pick(&mut e, act(pb, 1, a, Target::None));
    let req = offering(&mut e, Choice::BurnInPlay { card: ghoul_card.0 });
    assert_eq!(req.seat, SeatId(1));
    e.choose(index_of(&req, Choice::BurnInPlay { card: ghoul_card.0 }));
    assert!(e.state.cards[pb.index()].in_play);
    assert!(!e.state.minions[ghoul.index()].in_play);
}

/// Powerbase: Mexico City's own action by seat 0's Sabbat vampire: its blood
/// taken, seat 1 offered its ghoul before the card burns (declined).
#[test]
fn guardian_ghoul_offered_against_powerbase_mexico_citys_action() {
    let mut e = game(2);
    let a = e.add_minion(SeatId(0), plain("Brujah antitribu", 0), 4, false);
    e.add_minion(SeatId(0), plain("Brujah antitribu", 1), 4, false);
    e.add_minion(SeatId(1), textless(|c| c.capacity >= 4, 2), 4, false);
    let mc = in_play(&mut e, 1, "Powerbase: Mexico City", None);
    e.state.cards[mc.index()].counters = 3;
    let ghoul = e.add_ally(SeatId(1), find_library("Guardian Ghoul"));
    let ghoul_card = ally_card(&e, ghoul);
    pick(&mut e, act(mc, 0, a, Target::None));
    let req = offering(&mut e, Choice::BurnInPlay { card: ghoul_card.0 });
    assert_eq!(req.seat, SeatId(1));
    e.choose(index_of(&req, Choice::Pass));
    assert!(!e.state.cards[mc.index()].in_play);
    assert_eq!(e.state.seats[0].pool, 10 + 3);
}

/// "Another Methuselah": seat 1's own Bomb burning its own Arcane Library
/// asks nothing.
#[test]
fn guardian_ghoul_is_not_offered_against_its_own_controllers_burn() {
    let mut e = game(2);
    let a = e.add_minion(SeatId(0), textless(|c| c.capacity >= 4, 0), 4, false);
    e.add_minion(SeatId(0), textless(|c| c.capacity >= 4, 1), 4, false);
    e.add_minion(SeatId(1), textless(|c| c.capacity >= 4, 2), 4, false);
    let ghoul = e.add_ally(SeatId(0), find_library("Guardian Ghoul"));
    let bomb = in_play(&mut e, 0, "Bomb", Some(a));
    let lib = in_play(&mut e, 0, "Arcane Library", None);
    let ghoul_card = ally_card(&e, ghoul);
    pick(&mut e, act(bomb, 1, a, Target::Card(lib)));
    never_offered_until(
        &mut e,
        SeatId(1),
        WindowLabel::MinionPhase,
        Choice::BurnInPlay { card: ghoul_card.0 },
    );
    assert!(!e.state.cards[lib.index()].in_play);
}

/// Jericho Founding, its political action card seat 0's: seat 1 keeps
/// none and is offered its ghoul for its Arcane Library; taken, the ghoul
/// burns and the library stays (LSJ 20001121).
#[test]
fn guardian_ghoul_saves_a_location_from_jericho_founding() {
    let mut e = game(2);
    let caller = e.add_minion(
        SeatId(0),
        textless(|c| c.sect == Some(Sect::Anarch) && c.capacity >= 4, 0),
        4,
        false,
    );
    e.state.minions[caller.index()].granted_title = Some(Title::Votes(1));
    e.add_minion(SeatId(1), textless(|c| c.capacity >= 4, 1), 4, false);
    let ghoul = e.add_ally(SeatId(1), find_library("Guardian Ghoul"));
    let ghoul_card = ally_card(&e, ghoul);
    let lib = in_play(&mut e, 1, "Arcane Library", None);
    hand(&mut e, 0, &["Jericho Founding"]);
    pick(&mut e, play(0, 0, caller));
    pick_when(&mut e, votes(caller, true));
    close_polling(&mut e);
    let req = offering(&mut e, Choice::BurnInPlay { card: ghoul_card.0 });
    assert_eq!(req.seat, SeatId(1));
    e.choose(index_of(&req, Choice::BurnInPlay { card: ghoul_card.0 }));
    request(&mut e);
    assert!(e.state.cards[lib.index()].in_play);
    assert!(!e.state.minions[ghoul.index()].in_play);
}

/// Well-Aimed Car [POT]: "The optional press can only be used during the
/// current round." [TOM 19960521] [ANK 20180110] Round 2 at long range,
/// the Car's press offered in that round's press step.
#[test]
fn well_aimed_car_superior_press_this_round() {
    let (mut e, a, x) = duel(&["pot", "pot", "tha", "tha", "obf"], &[]);
    hand(
        &mut e,
        0,
        &[
            "Well-Aimed Car",
            "Movement of the Mind",
            "Fade from View",
            "Movement of the Mind",
        ],
    );
    fight(&mut e, a, x);
    pick_when(&mut e, play(1, 1, a));
    pick_when(&mut e, play(1, 0, a));
    pick_when(&mut e, play(1, 1, a));
    pick_when(&mut e, play(0, 1, a));
    let req = until(&mut e, SeatId(0), WindowLabel::CombatPress);
    assert!(req.options.contains(&Choice::UsePress));
}

/// Growing Fury [POT]: "Additional damage inherits all of the properties of
/// the base damage." [RTR 19970630] [TOM 19960225] A's hands aggravated in
/// round 2: the hand strike's 1 + 3 lands aggravated.
#[test]
fn growing_fury_adds_to_an_aggravated_hand_strike() {
    let (mut e, a, x) = duel(&["pot", "pot", "obf"], &["for"]);
    hand(&mut e, 0, &["Growing Fury", "Fade from View"]);
    hand(&mut e, 1, &["Skin of Rock", "Skin of Rock"]);
    fight(&mut e, a, x);
    pick_when(&mut e, play(1, 0, a));
    e.state.minions[a.index()]
        .timed
        .push((Lasting::AggravatedHands, Expiry::Combat, SeatId(0)));
    pick_when(&mut e, play(0, 2, a));
    loop {
        let req = request(&mut e);
        if req.seat == SeatId(1)
            && req.window == WindowLabel::CombatPrevention
            && e.combat().is_some_and(|c| c.round == 2)
        {
            break;
        }
        e.choose(fallback(&req));
    }
    assert_eq!(pending(&e, 1), (0, 4));
}

/// [ANK 20171212] Mental Maze "can be played if the requirement was met at
/// the time of block, even if an older slave replaced the acting vampire
/// since": a 3-capacity Tremere blocked by a 5-capacity [obf] vampire, the
/// 7-capacity slave Ublo-Satha locked into the block in its place; Mental
/// Maze still ends the action, no combat, no bleed.
#[test]
fn mental_maze_after_an_older_slave_takes_the_block() {
    let mut e = game(2);
    let a = e.add_minion(
        SeatId(0),
        textless(|c| c.clan == "Tremere" && c.capacity == 3, 0),
        3,
        false,
    );
    let g = e.add_minion(SeatId(0), find_card("Ublo-Satha"), 4, false);
    e.add_minion(SeatId(0), textless(|c| c.clan == "Brujah", 0), 4, false);
    let z = e.add_minion(
        SeatId(1),
        textless(
            |c| c.capacity == 5 && c.clan != "Ministry" && c.disciplines.contains(&"obf"),
            0,
        ),
        4,
        false,
    );
    hand(&mut e, 1, &["Mental Maze"]);
    pick(&mut e, bleed(a));
    pick_when(&mut e, block(z));
    let slave = |o: &Choice| matches!(o, Choice::UseAbility { source: zvtes::cards::AbilitySource::Vampire(m), .. } if *m == g);
    loop {
        let req = request(&mut e);
        if let Some(i) = req.options.iter().position(slave) {
            e.choose(i);
            break;
        }
        e.choose(fallback(&req));
    }
    assert!(
        e.state.minions[g.index()].locked,
        "the slave took the block"
    );
    pick_when(&mut e, play(0, 0, z));
    until(&mut e, SeatId(0), WindowLabel::MinionPhase);
    assert_eq!(e.state.seats[1].pool, 10, "no bleed");
    assert_eq!(blood(&e, g), 4, "no combat");
    assert!(e.state.minions[z.index()].locked, "[obf]: locked");
    assert!(ash_has(&e, 1, "Mental Maze"));
}

/// [LSJ 20030224] Hall of Mirrors: "If a limited effect is canceled
/// (bleed, additional strike), then the limit is not triggered and another
/// limited effect can be used": A's Arms of the Abyss [OBT] (an additional
/// strike, limited) canceled as it is played, A's second copy at [OBT]
/// still offered as the strike chosen again.
#[test]
fn hall_of_mirrors_cancels_a_limited_strike_and_its_limit() {
    let (mut e, a, x) = duel(&["obt", "obt"], &["chi", "chi"]);
    hand(&mut e, 0, &["Arms of the Abyss", "Arms of the Abyss"]);
    hand(&mut e, 1, &["Hall of Mirrors"]);
    fight(&mut e, a, x);
    pick_when(&mut e, play(0, 1, a));
    pick_when(&mut e, play(0, 1, x));
    let req = until(&mut e, SeatId(0), WindowLabel::CombatStrike);
    assert_eq!(blood(&e, x), 6 - 1, "Hall of Mirrors' blood");
    assert!(ash_has(&e, 0, "Arms of the Abyss"), "canceled");
    assert!(req.options.contains(&play(0, 1, a)), "{:?}", req.options);
}
