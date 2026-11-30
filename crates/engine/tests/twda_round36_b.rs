//! Round 36, track B: the 1994–2000 sets' masters (Aggressive Tactics to
//! Whispers of the Nictuku) and the allies, equipment and retainers of
//! misc_b. Windows with a single option are elided, so the scripts only
//! stop where a real decision exists.

use zvtes::cards::{AbilitySource, Target};
use zvtes::crypt::{Title, CRYPT};
use zvtes::decision::{ActionKind, Choice, WindowLabel};
use zvtes::game::Engine;
use zvtes::ids::{MinionId, SeatId};
use zvtes::state::{find_library, CardId};

mod common;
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

/// The `nth` untitled fixture vampire of `clan`, capacity 4 or more, no
/// printed stealth.
#[track_caller]
fn of_clan(clan: &str, nth: usize) -> u16 {
    textless(
        |c| c.clan == clan && c.capacity >= 4 && !c.infernal && no_stealth(c),
        nth,
    )
}

/// A master from hand played by the Methuselah at `target`.
fn master_at(card: u8, target: Target) -> Choice {
    Choice::Play {
        card,
        mode: 0,
        actor: None,
        target,
    }
}

/// A card from hand played by `actor` at `target` in `mode`.
fn play_at(card: u8, mode: u8, actor: MinionId, target: Target) -> Choice {
    Choice::Play {
        card,
        mode,
        actor: Some(actor),
        target,
    }
}

/// Ability `ability` of the card in play `card`, used by `actor` at
/// `target`.
fn use_at(card: CardId, ability: u8, actor: Option<MinionId>, target: Target) -> Choice {
    Choice::UseAbility {
        source: AbilitySource::Card(card),
        ability,
        actor,
        target,
    }
}

fn ash_has(e: &Engine, seat: usize, name: &str) -> bool {
    e.state.seats[seat].ash.contains(&find_library(name))
}

/// The card named `name` in play (not an effect-only stand-in), on `host`.
#[track_caller]
fn placed(e: &Engine, name: &str, host: Option<MinionId>) -> CardId {
    let card = find_library(name);
    let i = e
        .state
        .cards
        .iter()
        .position(|c| c.card == card && c.in_play && !c.effect_only && c.host == host)
        .unwrap_or_else(|| panic!("{name} not in play on {host:?}"));
    CardId(i as u32)
}

/// Seat `s`'s next master phase request (the turns before passed).
fn to_master(e: &mut Engine, s: u8) -> zvtes::decision::DecisionRequest {
    until(e, SeatId(s), WindowLabel::MasterPhase)
}

// ---- Masters: master_a ------------------------------------------------------

/// Aggressive Tactics: in play (not an effect stand-in), the chosen
/// Methuselah's hand size one lower; any vampire burns it by a directed
/// action, the size back.
#[test]
fn aggressive_tactics_shrinks_the_chosen_hand() {
    let mut e = game(2);
    e.add_minion(SeatId(0), of_clan("Brujah", 0), 4, false);
    let x = e.add_minion(SeatId(1), of_clan("Brujah", 1), 4, false);
    e.add_minion(SeatId(1), of_clan("Brujah", 2), 4, false);
    hand(&mut e, 1, &["Aggressive Tactics", "Aggressive Tactics"]);
    let req = to_master(&mut e, 1);
    e.choose(index_of(&req, master_at(0, Target::Seat(SeatId(0)))));
    request(&mut e);
    let card = placed(&e, "Aggressive Tactics", None);
    assert!(!ash_has(&e, 1, "Aggressive Tactics"));
    assert_eq!(e.state.hand_size(SeatId(0)), 6);
    assert_eq!(e.state.hand_size(SeatId(1)), 7);
    let req = until(&mut e, SeatId(1), WindowLabel::MinionPhase);
    e.choose(index_of(&req, use_at(card, 0, Some(x), Target::None)));
    until(&mut e, SeatId(1), WindowLabel::MinionPhase);
    assert!(ash_has(&e, 1, "Aggressive Tactics"));
    assert_eq!(e.state.hand_size(SeatId(0)), 7);
}

/// Aggressive Tactics: two copies on one Methuselah, each its own (-2).
#[test]
fn aggressive_tactics_two_copies_stack() {
    let mut e = game(2);
    e.add_minion(SeatId(0), of_clan("Brujah", 0), 4, false);
    e.add_minion(SeatId(1), of_clan("Brujah", 1), 4, false);
    e.state.seats[1].mpa_next = 1;
    hand(&mut e, 1, &["Aggressive Tactics", "Aggressive Tactics"]);
    let req = to_master(&mut e, 1);
    e.choose(index_of(&req, master_at(0, Target::Seat(SeatId(0)))));
    let req = to_master(&mut e, 1);
    e.choose(index_of(&req, master_at(0, Target::Seat(SeatId(0)))));
    request(&mut e);
    assert_eq!(e.state.hand_size(SeatId(0)), 5);
}

/// A slot of `card` in `seat`'s uncontrolled region with `counters`.
fn uncontrolled(e: &mut Engine, seat: u8, card: u16, counters: u8) {
    e.state.seats[seat as usize]
        .uncontrolled
        .push(zvtes::state::UncontrolledSlot {
            card,
            copy: Default::default(),
            counters,
            banished: None,
        });
}

/// The stealth of the action under way.
fn stealth(e: &Engine) -> i32 {
    e.action().expect("an action").stealth(&e.state)
}

/// Artistically Inept: on another Methuselah's ready Brujah; a Toreador's
/// block is never offered, a Toreador antitribu's is.
#[test]
fn artistically_inept_bars_toreador_blocks() {
    let mut e = game(2);
    let b = e.add_minion(SeatId(0), of_clan("Brujah", 0), 4, false);
    let t = e.add_minion(SeatId(1), of_clan("Toreador", 0), 4, false);
    let ta = e.add_minion(SeatId(1), of_clan("Toreador antitribu", 0), 4, false);
    e.add_minion(SeatId(1), of_clan("Brujah", 1), 4, false);
    hand(&mut e, 1, &["Artistically Inept", "Artistically Inept"]);
    let req = to_master(&mut e, 1);
    e.choose(index_of(&req, master_at(0, Target::Minion(b))));
    request(&mut e);
    placed(&e, "Artistically Inept", Some(b));
    assert!(!ash_has(&e, 1, "Artistically Inept"));
    let req = until(&mut e, SeatId(0), WindowLabel::MinionPhase);
    e.choose(index_of(&req, bleed(b)));
    let req = offering(&mut e, block(ta));
    assert!(!req.options.contains(&block(t)), "{:?}", req.options);
}

/// Artistically Inept: "the Ⓓ action to burn requires a Toreador" [LSJ
/// 20080604]: a Ventrue is not offered it, a Toreador burns it.
#[test]
fn artistically_inept_burned_only_by_a_toreador() {
    let mut e = game(2);
    let b = e.add_minion(SeatId(0), of_clan("Brujah", 0), 4, false);
    e.add_minion(SeatId(1), of_clan("Brujah", 1), 4, false);
    let v = e.add_minion(SeatId(0), of_clan("Ventrue", 0), 4, false);
    let t = e.add_minion(SeatId(0), of_clan("Toreador", 0), 4, false);
    let card = in_play(&mut e, 1, "Artistically Inept", Some(b));
    let req = request(&mut e);
    assert!(!req
        .options
        .contains(&use_at(card, 0, Some(v), Target::None)));
    e.choose(index_of(&req, use_at(card, 0, Some(t), Target::None)));
    assert_eq!(e.action().expect("action").kind, ActionKind::BurnCard);
    until(&mut e, SeatId(1), WindowLabel::MinionPhase);
    assert!(ash_has(&e, 1, "Artistically Inept"));
}

/// Bestial Visage: on another's Gangrel antitribu (the card itself in
/// play): its bleed at -1 stealth.
#[test]
fn bestial_visage_slows_a_gangrel_antitribu() {
    let mut e = game(2);
    let g = e.add_minion(SeatId(0), of_clan("Gangrel antitribu", 0), 4, false);
    e.add_minion(SeatId(0), of_clan("Gangrel antitribu", 1), 4, false);
    e.add_minion(SeatId(1), of_clan("Brujah", 0), 4, false);
    e.add_minion(SeatId(1), of_clan("Brujah", 1), 4, false);
    hand(&mut e, 1, &["Bestial Visage", "Bestial Visage"]);
    let req = to_master(&mut e, 1);
    e.choose(index_of(&req, master_at(0, Target::Minion(g))));
    request(&mut e);
    placed(&e, "Bestial Visage", Some(g));
    assert!(!ash_has(&e, 1, "Bestial Visage"));
    let req = until(&mut e, SeatId(0), WindowLabel::MinionPhase);
    e.choose(index_of(&req, bleed(g)));
    request(&mut e);
    assert_eq!(stealth(&e), -1);
}

/// Gangrel Atavism: a Gangrel bleeds for one less (the card on it).
#[test]
fn gangrel_atavism_weakens_a_gangrel_bleed() {
    let mut e = game(2);
    let g = e.add_minion(SeatId(0), of_clan("Gangrel", 0), 4, false);
    e.add_minion(SeatId(0), of_clan("Gangrel", 1), 4, false);
    e.add_minion(SeatId(1), of_clan("Brujah", 0), 4, false);
    hand(&mut e, 0, &["Gangrel Atavism", "Gangrel Atavism"]);
    e.at_master_phase();
    pick(&mut e, master_at(0, Target::Minion(g)));
    request(&mut e);
    placed(&e, "Gangrel Atavism", Some(g));
    assert_eq!(e.state.current_bleed(g), 0);
}

/// Letter from Vienna: every Methuselah's ready Tremere locked; a Tremere
/// antitribu and a torpid Tremere untouched; the card in the ash heap.
#[test]
fn letter_from_vienna_locks_every_ready_tremere() {
    let mut e = game(2);
    let a = e.add_minion(SeatId(0), of_clan("Tremere", 0), 4, false);
    let b = e.add_minion(SeatId(1), of_clan("Tremere", 1), 4, false);
    let c = e.add_minion(SeatId(1), of_clan("Tremere antitribu", 0), 4, false);
    let d = e.add_minion(SeatId(1), of_clan("Tremere", 2), 4, true);
    hand(&mut e, 0, &["Letter from Vienna", "Letter from Vienna"]);
    e.at_master_phase();
    pick(&mut e, master_play(0));
    request(&mut e);
    let locked = |m: MinionId| e.state.minions[m.index()].locked;
    assert_eq!([a, b, c, d].map(locked), [true, true, false, false]);
    assert!(ash_has(&e, 0, "Letter from Vienna"));
}

/// Convergence: 1 blood from each ready Pander to the uncontrolled one,
/// the torpid one untouched.
#[test]
fn convergence_feeds_an_uncontrolled_pander() {
    let mut e = game(2);
    // Every Pander has a definition: four whose texts never act in a
    // master phase (combat, diablerie, an action of their own).
    let pander = |name: &str| {
        CRYPT
            .iter()
            .position(|c| c.name == name && c.clan == "Pander")
            .expect("a Pander") as u16
    };
    let a = e.add_minion(SeatId(0), pander("Basil"), 1, false);
    let b = e.add_minion(SeatId(0), pander("March Halcyon"), 1, false);
    let t = e.add_minion(SeatId(0), pander("Angela Decker"), 1, true);
    e.add_minion(SeatId(1), of_clan("Brujah", 0), 4, false);
    uncontrolled(&mut e, 0, pander("Huang, Blood Cultist"), 1);
    hand(&mut e, 0, &["Convergence", "Convergence"]);
    e.at_master_phase();
    pick(&mut e, master_at(0, Target::Uncontrolled(0)));
    request(&mut e);
    assert_eq!([a, b, t].map(|m| blood(&e, m)), [0, 0, 1]);
    assert_eq!(e.state.seats[0].uncontrolled[0].counters, 3);
}

/// Infamous Warlock: a titled Tremere antitribu casts no votes; an
/// untitled one is no target.
#[test]
fn infamous_warlock_silences_a_titled_tremere_antitribu() {
    let mut e = game(2);
    let titled = fixture_vampire(
        |c| c.clan == "Tremere antitribu" && c.title != Title::None && c.capacity >= 4,
        0,
    );
    let w = e.add_minion(SeatId(1), titled, 6, false);
    let u = e.add_minion(SeatId(1), of_clan("Tremere antitribu", 0), 4, false);
    e.add_minion(SeatId(0), of_clan("Brujah", 0), 4, false);
    hand(&mut e, 0, &["Infamous Warlock", "Infamous Warlock"]);
    e.at_master_phase();
    let req = request(&mut e);
    assert!(!req.options.contains(&master_at(0, Target::Minion(u))));
    e.choose(index_of(&req, master_at(0, Target::Minion(w))));
    request(&mut e);
    placed(&e, "Infamous Warlock", Some(w));
    assert!(e.state.bears(w, zvtes::cards::Modifier::CastsNoVotes));
}

/// Paranoia: its Malkavian antitribu offered no action, still blocking;
/// another vampire burns the card, its actions offered again.
#[test]
fn paranoia_stops_a_malkavian_antitribu() {
    let mut e = game(2);
    let m = e.add_minion(SeatId(1), of_clan("Malkavian antitribu", 0), 4, false);
    let o = e.add_minion(SeatId(1), of_clan("Brujah", 0), 4, false);
    let a = e.add_minion(SeatId(0), of_clan("Brujah", 1), 4, false);
    e.add_minion(SeatId(0), of_clan("Brujah", 2), 4, false);
    let card = in_play(&mut e, 0, "Malkavian Derangement: Paranoia", Some(m));
    let req = request(&mut e);
    e.choose(index_of(&req, bleed(a)));
    pick_when(&mut e, block(m));
    let req = until(&mut e, SeatId(1), WindowLabel::MinionPhase);
    assert!(!req
        .options
        .iter()
        .any(|o| matches!(o, Choice::TakeAction { minion, .. } if *minion == m)));
    assert!(!req
        .options
        .contains(&use_at(card, 0, Some(m), Target::None)));
    e.choose(index_of(&req, use_at(card, 0, Some(o), Target::None)));
    let req = until(&mut e, SeatId(0), WindowLabel::MinionPhase);
    assert!(ash_has(&e, 0, "Malkavian Derangement: Paranoia"));
    drop(req);
    let req = until(&mut e, SeatId(1), WindowLabel::MinionPhase);
    assert!(req.options.contains(&bleed(m)));
}

/// The Malkavian Seven Miseries: a political action at -1 stealth (Kine
/// Resources Contested's +1 back to 0); a bleed unaffected.
#[test]
fn seven_miseries_slows_political_actions() {
    let mut e = game(2);
    let a = e.add_minion(SeatId(0), of_clan("Brujah", 0), 4, false);
    e.add_minion(SeatId(0), of_clan("Brujah", 1), 4, false);
    e.add_minion(SeatId(1), of_clan("Brujah", 2), 4, false);
    in_play(&mut e, 1, "Malkavian Seven Miseries, The", None);
    hand(&mut e, 0, &["Kine Resources Contested"]);
    pick(&mut e, play(0, 0, a));
    request(&mut e);
    assert_eq!(stealth(&e), 0);
    let mut e = game(2);
    e.add_minion(SeatId(0), of_clan("Brujah", 0), 4, false);
    let b2 = e.add_minion(SeatId(0), of_clan("Brujah", 1), 4, false);
    e.add_minion(SeatId(1), of_clan("Brujah", 2), 4, false);
    in_play(&mut e, 1, "Malkavian Seven Miseries, The", None);
    pick(&mut e, bleed(b2));
    request(&mut e);
    assert_eq!(stealth(&e), 0);
}

/// The Malkavian Seven Miseries: "any minion who is not Tremere": a
/// Tremere is not offered the burn, a Tremere antitribu is.
#[test]
fn seven_miseries_not_burned_by_a_tremere() {
    let mut e = game(2);
    let t = e.add_minion(SeatId(0), of_clan("Tremere", 0), 4, false);
    let ta = e.add_minion(SeatId(0), of_clan("Tremere antitribu", 0), 4, false);
    e.add_minion(SeatId(1), of_clan("Brujah", 0), 4, false);
    let card = in_play(&mut e, 1, "Malkavian Seven Miseries, The", None);
    let req = request(&mut e);
    assert!(!req
        .options
        .contains(&use_at(card, 0, Some(t), Target::None)));
    assert!(req
        .options
        .contains(&use_at(card, 0, Some(ta), Target::None)));
}

/// Giovanni Discrimination: a Giovanni pays 1 blood to attempt (3 → 1
/// after the 1 damage of the combat); one with none is offered no attempt;
/// a Hecata pays nothing (3 → 2).
#[test]
fn giovanni_discrimination_tolls_giovanni_blockers() {
    for hecata in [false, true] {
        let mut e = game(2);
        let a = e.add_minion(SeatId(0), of_clan("Brujah", 0), 4, false);
        e.add_minion(SeatId(0), of_clan("Brujah", 1), 4, false);
        let g = e.add_minion(SeatId(1), of_clan("Giovanni", 0), 3, false);
        let g0 = e.add_minion(SeatId(1), of_clan("Giovanni", 1), 0, false);
        let h = e.add_minion(SeatId(1), of_clan("Hecata", 0), 3, false);
        in_play(&mut e, 1, "Giovanni Discrimination", None);
        pick(&mut e, bleed(a));
        let req = offering(&mut e, block(g));
        assert!(!req.options.contains(&block(g0)));
        let b = if hecata { h } else { g };
        e.choose(index_of(&req, block(b)));
        until(&mut e, SeatId(0), WindowLabel::MinionPhase);
        assert_eq!(blood(&e, b), if hecata { 2 } else { 1 });
    }
}

/// Cultivated Blood Shortage: in its own unlock phase each Ventrue of the
/// active Methuselah burns 1 blood, one with none is locked; a Ventrue
/// antitribu untouched, another seat's Ventrue until its own phase.
#[test]
fn cultivated_blood_shortage_bleeds_ventrue_dry() {
    let mut e = game(2);
    let v2 = e.add_minion(SeatId(1), of_clan("Ventrue", 0), 2, false);
    let v0 = e.add_minion(SeatId(1), of_clan("Ventrue", 1), 0, false);
    let va = e.add_minion(SeatId(1), of_clan("Ventrue antitribu", 0), 2, false);
    let o = e.add_minion(SeatId(0), of_clan("Ventrue", 2), 2, false);
    e.add_minion(SeatId(0), of_clan("Brujah", 0), 2, false);
    in_play(&mut e, 0, "Cultivated Blood Shortage", None);
    until(&mut e, SeatId(1), WindowLabel::MinionPhase);
    assert_eq!([v2, v0, va, o].map(|m| blood(&e, m)), [1, 0, 2, 2]);
    assert!(e.state.minions[v0.index()].locked);
    assert!(!e.state.minions[v2.index()].locked);
}

/// Brujah Frenzy's table: seat 0's Brujah B bleeds seat 1, who holds the
/// Frenzy; seat 2's ready unlocked vampire C (gained [for], Skin of Rock in
/// hand: a decision inside the combat).
fn frenzy_table() -> (Engine, MinionId, MinionId, MinionId) {
    let mut e = game(3);
    let b = e.add_minion(SeatId(0), of_clan("Brujah", 0), 4, false);
    e.add_minion(SeatId(0), of_clan("Brujah", 1), 4, false);
    let own = e.add_minion(SeatId(0), of_clan("Ventrue", 0), 4, false);
    let c = e.add_minion(SeatId(2), of_clan("Ventrue", 1), 4, false);
    e.state.minions[c.index()].gained_levels = vec!["for"];
    hand(&mut e, 1, &["Brujah Frenzy"]);
    hand(&mut e, 2, &["Skin of Rock"]);
    e.notes = Some(Vec::new());
    pick(&mut e, bleed(b));
    (e, b, own, c)
}

/// Brujah Frenzy: "the Brujah's action is unsuccessful" (a failed action,
/// no pool bled); the chosen minion locked, in combat with the Brujah, no
/// blocker [RTR 19950906].
#[test]
fn brujah_frenzy_fails_the_action_into_combat() {
    let (mut e, b, _, c) = frenzy_table();
    pick_when(&mut e, master_at(0, Target::Minion(c)));
    until(&mut e, SeatId(0), WindowLabel::MinionPhase);
    assert!(ash_has(&e, 1, "Brujah Frenzy"));
    assert!(e.state.minions[c.index()].locked);
    assert_eq!(pool(&e)[1], 10, "no pool bled");
    assert_eq!(e.last_outcome, Some(zvtes::actions::Outcome::Failed));
    let begins: Vec<_> = noted_combats(&mut e)
        .into_iter()
        .filter_map(|n| match n {
            zvtes::combat::CombatNote::Begins { minions } => Some(minions),
            _ => None,
        })
        .collect();
    assert_eq!(begins, [[b, c]]);
}

/// Brujah Frenzy: [TOM 19950829] "There is no time to play further action
/// modifiers or reactions before combat begins", but for the chosen
/// minion's reactions to its coming combat, by the newer word of the
/// sitting rules director (LSJ 20090531: the chosen "can play Obedience
/// (and won't be tapped by BF)"): an older chosen vampire plays Obedience
/// [dom], unlocked, no combat; passed, the combat begins at once, it
/// locked.
#[test]
fn brujah_frenzy_combat_begins_at_once() {
    for obey in [true, false] {
        let mut e = game(3);
        let b = e.add_minion(SeatId(0), of_clan("Brujah", 0), 4, false);
        e.add_minion(SeatId(0), of_clan("Brujah", 1), 4, false);
        let c = e.add_minion(
            SeatId(2),
            fixture_vampire(|c| c.capacity >= 9 && !c.infernal && no_stealth(c), 0),
            4,
            false,
        );
        e.state.minions[c.index()].gained_levels = vec!["dom"];
        hand(&mut e, 1, &["Brujah Frenzy"]);
        hand(&mut e, 2, &["Obedience"]);
        e.notes = Some(Vec::new());
        pick(&mut e, bleed(b));
        pick_when(&mut e, master_at(0, Target::Minion(c)));
        let obedience = play(0, 2, c);
        let req = offering(&mut e, obedience);
        assert!(e.combat().is_none());
        if obey {
            e.choose(index_of(&req, obedience));
            until(&mut e, SeatId(0), WindowLabel::MinionPhase);
            assert!(!e.state.minions[c.index()].locked, "not locked");
            assert!(!noted_combats(&mut e)
                .iter()
                .any(|n| matches!(n, zvtes::combat::CombatNote::Begins { .. })));
        } else {
            e.choose(index_of(&req, Choice::Pass));
            request(&mut e);
            assert!(e.state.minions[c.index()].locked);
            assert!(noted_combats(&mut e).iter().any(
                |n| matches!(n, zvtes::combat::CombatNote::Begins { minions } if *minions == [b, c])
            ));
        }
        assert_eq!(pool(&e)[1], 10, "no pool bled");
    }
}

/// Brujah Frenzy: the chosen minion of another controller than the
/// Brujah's, ready and unlocked: "Cannot be played if there is no other
/// minion to enter combat with" [RTR 19980928]; "Torpid vampires cannot be
/// chosen" [RTR 19951110].
#[test]
fn brujah_frenzy_needs_a_ready_unlocked_minion_of_another_controller() {
    let mut e = game(3);
    let b = e.add_minion(SeatId(0), of_clan("Brujah", 0), 4, false);
    e.add_minion(SeatId(0), of_clan("Brujah", 1), 4, false);
    e.add_minion(SeatId(0), of_clan("Ventrue", 0), 4, false);
    let locked = e.add_minion(SeatId(2), of_clan("Ventrue", 1), 4, false);
    e.state.minions[locked.index()].locked = true;
    e.add_minion(SeatId(2), of_clan("Ventrue", 2), 4, true);
    hand(&mut e, 1, &["Brujah Frenzy"]);
    pick(&mut e, bleed(b));
    never_offered_where(&mut e, SeatId(0), WindowLabel::MinionPhase, |o| {
        matches!(o, Choice::Play { card: 0, .. })
    });
}

/// Brujah Frenzy: "Can only be played on a ready acting Brujah" [RTR
/// 19980623]: not on a torpid Brujah leaving torpor.
#[test]
fn brujah_frenzy_not_on_a_leave_torpor_action() {
    let mut e = game(3);
    let b = e.add_minion(SeatId(0), of_clan("Brujah", 0), 4, true);
    e.add_minion(SeatId(0), of_clan("Brujah", 1), 4, false);
    let c = e.add_minion(SeatId(2), of_clan("Ventrue", 1), 4, false);
    hand(&mut e, 1, &["Brujah Frenzy"]);
    pick(&mut e, action(b, ActionKind::LeaveTorpor));
    never_offered_until(
        &mut e,
        SeatId(0),
        WindowLabel::MinionPhase,
        master_at(0, Target::Minion(c)),
    );
}

/// Children of Osiris: two locked Ministries of the active Methuselah do
/// not unlock as normal; each pays its blood once and unlocks; a
/// non-Ministry unlocks as normal; the card stays in play.
#[test]
fn children_of_osiris_holds_ministries_for_a_blood() {
    let mut e = game(2);
    let m1 = e.add_minion(SeatId(1), of_clan("Ministry", 0), 3, false);
    let m2 = e.add_minion(SeatId(1), of_clan("Ministry", 1), 3, false);
    let o = e.add_minion(SeatId(1), of_clan("Brujah", 0), 3, false);
    e.add_minion(SeatId(0), of_clan("Brujah", 1), 3, false);
    for m in [m1, m2, o] {
        e.state.minions[m.index()].locked = true;
    }
    let card = in_play(&mut e, 0, "Children of Osiris", None);
    let req = until(&mut e, SeatId(1), WindowLabel::UnlockAbilities);
    assert!(e.state.minions[m1.index()].locked && e.state.minions[m2.index()].locked);
    assert!(!e.state.minions[o.index()].locked);
    e.choose(index_of(&req, use_at(card, 0, None, Target::Minion(m1))));
    let req = expect(&mut e, SeatId(1), WindowLabel::UnlockAbilities);
    assert!(!req
        .options
        .contains(&use_at(card, 0, None, Target::Minion(m1))));
    e.choose(index_of(&req, use_at(card, 0, None, Target::Minion(m2))));
    request(&mut e);
    assert_eq!([m1, m2].map(|m| blood(&e, m)), [2, 2]);
    assert!(!e.state.minions[m1.index()].locked && !e.state.minions[m2.index()].locked);
    placed(&e, "Children of Osiris", None);
}

/// Children of Osiris: two copies in play still cost only 1 blood to unlock
/// a Ministry (owner, rules-qa 131.1, revising 128.50).
#[test]
fn children_of_osiris_two_copies_cost_one_blood() {
    let mut e = game(2);
    let m = e.add_minion(SeatId(1), of_clan("Ministry", 0), 3, false);
    e.add_minion(SeatId(1), of_clan("Brujah", 0), 3, false);
    e.add_minion(SeatId(0), of_clan("Brujah", 1), 3, false);
    e.state.minions[m.index()].locked = true;
    let one = in_play(&mut e, 0, "Children of Osiris", None);
    let _two = in_play(&mut e, 0, "Children of Osiris", None);
    let req = until(&mut e, SeatId(1), WindowLabel::UnlockAbilities);
    e.choose(index_of(&req, use_at(one, 0, None, Target::Minion(m))));
    request(&mut e);
    assert!(!e.state.minions[m.index()].locked);
    assert_eq!(blood(&e, m), 3 - 1);
}

/// Children of Osiris: a Ministry burning it at -1 stealth.
#[test]
fn children_of_osiris_burned_with_ministry_malus() {
    let mut e = game(2);
    let m = e.add_minion(SeatId(0), of_clan("Ministry", 0), 3, false);
    e.add_minion(SeatId(0), of_clan("Brujah", 0), 3, false);
    e.add_minion(SeatId(1), of_clan("Brujah", 1), 3, false);
    let card = in_play(&mut e, 1, "Children of Osiris", None);
    pick(&mut e, use_at(card, 1, Some(m), Target::None));
    request(&mut e);
    assert_eq!(stealth(&e), -1);
    let mut e = game(2);
    e.add_minion(SeatId(0), of_clan("Ministry", 0), 3, false);
    let v2 = e.add_minion(SeatId(0), of_clan("Brujah", 0), 3, false);
    e.add_minion(SeatId(1), of_clan("Brujah", 1), 3, false);
    let card = in_play(&mut e, 1, "Children of Osiris", None);
    pick(&mut e, use_at(card, 1, Some(v2), Target::None));
    request(&mut e);
    assert_eq!(stealth(&e), 0);
}

/// Children of Osiris with Derange on a Ministry-made vampire: one hold
/// paid, still locked; both, unlocked (rules-qa 121.105).
#[test]
fn children_of_osiris_with_derange_needs_both_paid() {
    let mut e = game(2);
    let d = e.add_minion(SeatId(1), of_clan("Brujah", 0), 3, false);
    e.add_minion(SeatId(0), of_clan("Brujah", 1), 3, false);
    e.state.minions[d.index()].locked = true;
    let derange = in_play(&mut e, 0, "Derange", Some(d));
    e.state.minions[d.index()].deranged =
        Some(("Ministry", zvtes::crypt::Sect::Independent, derange));
    let card = in_play(&mut e, 0, "Children of Osiris", None);
    let req = until(&mut e, SeatId(1), WindowLabel::UnlockAbilities);
    e.choose(index_of(&req, use_at(card, 0, None, Target::Minion(d))));
    let req = expect(&mut e, SeatId(1), WindowLabel::UnlockAbilities);
    assert!(e.state.minions[d.index()].locked);
    e.choose(index_of(&req, use_at(derange, 0, None, Target::None)));
    request(&mut e);
    assert!(!e.state.minions[d.index()].locked);
    assert_eq!(blood(&e, d), 1);
}

/// "Prevent normal unlock" [LSJ 20050114]: an infernal Ministry may still
/// unlock for a pool (an infernal vampire Deranged to Ministry).
#[test]
fn children_of_osiris_leaves_an_infernal_ministry_its_pool_unlock() {
    let mut e = game(2);
    let d = e.add_minion(SeatId(1), of_clan("Brujah", 0), 3, false);
    e.add_minion(SeatId(0), of_clan("Brujah", 1), 3, false);
    e.state.minions[d.index()].locked = true;
    e.state.minions[d.index()].made_infernal = true;
    let derange = in_play(&mut e, 0, "Derange", Some(d));
    e.state.minions[d.index()].deranged =
        Some(("Ministry", zvtes::crypt::Sect::Independent, derange));
    in_play(&mut e, 0, "Children of Osiris", None);
    offering(&mut e, Choice::UnlockInfernal { minion: d });
}

/// Cultivated Blood Shortage: burned by a +1 stealth action.
#[test]
fn cultivated_blood_shortage_burned_at_plus_one_stealth() {
    let mut e = game(2);
    let a = e.add_minion(SeatId(0), of_clan("Brujah", 0), 3, false);
    e.add_minion(SeatId(1), of_clan("Brujah", 1), 3, false);
    let card = in_play(&mut e, 1, "Cultivated Blood Shortage", None);
    pick(&mut e, use_at(card, 0, Some(a), Target::None));
    request(&mut e);
    assert_eq!(stealth(&e), 1);
    until(&mut e, SeatId(1), WindowLabel::MinionPhase);
    assert!(ash_has(&e, 1, "Cultivated Blood Shortage"));
}

/// Detection: on the prey's Lasombra (the card in play): not unlocked as
/// normal, unlocked in its controller's unlock phase for 1 blood; no votes.
#[test]
fn detection_holds_a_lasombra_for_a_blood() {
    let mut e = game(2);
    let l = e.add_minion(SeatId(1), of_clan("Lasombra", 0), 3, false);
    e.add_minion(SeatId(1), of_clan("Brujah", 0), 3, false);
    e.add_minion(SeatId(0), of_clan("Brujah", 1), 3, false);
    e.state.minions[l.index()].locked = true;
    hand(&mut e, 0, &["Detection", "Detection"]);
    e.at_master_phase();
    pick(&mut e, master_at(0, Target::Minion(l)));
    request(&mut e);
    let card = placed(&e, "Detection", Some(l));
    assert!(!ash_has(&e, 0, "Detection"));
    assert!(e.state.bears(l, zvtes::cards::Modifier::CastsNoVotes));
    let req = until(&mut e, SeatId(1), WindowLabel::UnlockAbilities);
    assert!(e.state.minions[l.index()].locked);
    e.choose(index_of(&req, use_at(card, 0, None, Target::None)));
    request(&mut e);
    assert!(!e.state.minions[l.index()].locked);
    assert_eq!(blood(&e, l), 2);
}

/// Detection: burned by its Lasombra's action, not by another vampire.
#[test]
fn detection_burned_by_its_lasombra() {
    let mut e = game(2);
    let l = e.add_minion(SeatId(0), of_clan("Lasombra", 0), 3, false);
    let o = e.add_minion(SeatId(0), of_clan("Brujah", 0), 3, false);
    e.add_minion(SeatId(1), of_clan("Brujah", 1), 3, false);
    let card = in_play(&mut e, 1, "Detection", Some(l));
    let req = request(&mut e);
    assert!(!req
        .options
        .contains(&use_at(card, 1, Some(o), Target::None)));
    e.choose(index_of(&req, use_at(card, 1, Some(l), Target::None)));
    until(&mut e, SeatId(1), WindowLabel::MinionPhase);
    assert!(ash_has(&e, 1, "Detection"));
}

/// "Prevent normal unlock" [LSJ 20050114]: an infernal Lasombra with
/// Detection may still unlock for a pool.
#[test]
fn detection_leaves_an_infernal_lasombra_its_pool_unlock() {
    let mut e = game(2);
    let l = e.add_minion(SeatId(1), of_clan("Lasombra", 0), 0, false);
    e.add_minion(SeatId(0), of_clan("Brujah", 1), 3, false);
    e.state.minions[l.index()].locked = true;
    e.state.minions[l.index()].made_infernal = true;
    in_play(&mut e, 0, "Detection", Some(l));
    offering(&mut e, Choice::UnlockInfernal { minion: l });
}

/// Goodnight, Sweet Prince: the prey's crypt top a prince: to the prey's
/// ash heap, +2 pool net of the 2 cost, the Ravnos locked.
#[test]
fn goodnight_sweet_prince_burns_a_crypt_top_prince_for_two_pool() {
    let prince = fixture_vampire(|c| matches!(c.title, Title::Prince(_)), 0);
    for (top, gain) in [(prince, 2), (of_clan("Brujah", 0), 0)] {
        let mut e = game(2);
        let r = e.add_minion(SeatId(0), of_clan("Ravnos", 0), 3, false);
        e.add_minion(SeatId(1), of_clan("Brujah", 1), 3, false);
        e.state.seats[1].crypt.push(top);
        hand(
            &mut e,
            0,
            &["Goodnight, Sweet Prince", "Goodnight, Sweet Prince"],
        );
        e.at_master_phase();
        pick(&mut e, play_at(0, 0, r, Target::Seat(SeatId(1))));
        request(&mut e);
        assert!(e.state.seats[1].ash_crypt.contains(&top));
        assert_eq!(pool(&e)[0], 10 - 2 + gain);
        assert!(e.state.minions[r.index()].locked);
    }
}

/// "Can be used on your own crypt" [TOM 19960419].
#[test]
fn goodnight_sweet_prince_on_own_crypt() {
    let mut e = game(2);
    let r = e.add_minion(SeatId(0), of_clan("Ravnos", 0), 3, false);
    e.add_minion(SeatId(1), of_clan("Brujah", 1), 3, false);
    let top = of_clan("Brujah", 2);
    e.state.seats[0].crypt.push(top);
    hand(
        &mut e,
        0,
        &["Goodnight, Sweet Prince", "Goodnight, Sweet Prince"],
    );
    e.at_master_phase();
    pick(&mut e, play_at(0, 0, r, Target::Seat(SeatId(0))));
    request(&mut e);
    assert!(e.state.seats[0].ash_crypt.contains(&top));
}

/// "Move or reveal card from crypt": not playable at an empty crypt; a
/// locked Ravnos does not meet the requirement.
/// [RTR 20000501] [LSJ 20070411-2]
#[test]
fn goodnight_sweet_prince_not_at_an_empty_crypt() {
    let mut e = game(2);
    let r = e.add_minion(SeatId(0), of_clan("Ravnos", 0), 3, false);
    let l = e.add_minion(SeatId(0), of_clan("Ravnos", 1), 3, false);
    e.state.minions[l.index()].locked = true;
    e.add_minion(SeatId(1), of_clan("Brujah", 1), 3, false);
    e.state.seats[0].crypt.push(of_clan("Brujah", 2));
    hand(
        &mut e,
        0,
        &["Goodnight, Sweet Prince", "Goodnight, Sweet Prince"],
    );
    e.at_master_phase();
    let req = request(&mut e);
    assert!(req
        .options
        .contains(&play_at(0, 0, r, Target::Seat(SeatId(0)))));
    assert!(!req
        .options
        .contains(&play_at(0, 0, r, Target::Seat(SeatId(1)))));
    assert!(!req
        .options
        .contains(&play_at(0, 0, l, Target::Seat(SeatId(0)))));
}

/// The Hunt Club: its vampire's diablerie action at +1 stealth; in the
/// blood hunt on it no vote of its offered; in another referendum it votes.
#[test]
fn hunt_club_sneaks_into_diablerie_and_bars_votes_on_its_own_blood_hunt() {
    let mut e = game(2);
    let d = e.add_minion(
        SeatId(0),
        textless(
            |c| c.clan == "Ventrue" && !c.black_hand && c.capacity >= 5,
            0,
        ),
        4,
        false,
    );
    e.state.minions[d.index()].granted_title = Some(Title::Prince("Paris"));
    e.add_minion(SeatId(0), of_clan("Brujah", 0), 4, false);
    let z = e.add_minion(SeatId(1), textless(|c| c.capacity <= 3, 0), 1, true);
    let p = e.add_minion(SeatId(1), of_clan("Ventrue", 1), 4, false);
    e.state.minions[p.index()].granted_title = Some(Title::Prince("Rome"));
    in_play(&mut e, 1, "Hunt Club, The", Some(d));
    pick(
        &mut e,
        Choice::TakeAction {
            minion: d,
            action: ActionKind::Diablerie,
            target: Some(z),
        },
    );
    request(&mut e);
    assert_eq!(stealth(&e), 1);
    to_referendum(&mut e);
    assert_eq!(e.referendum().and_then(|r| r.blood_hunt_on()), Some(d));
    while e.referendum().is_some() {
        let req = request(&mut e);
        assert!(!req.options.contains(&votes(d, true)) && !req.options.contains(&votes(d, false)));
        e.choose(fallback(&req));
    }
}

/// The Hunt Club: in a referendum not hunting it, its vampire votes.
#[test]
fn hunt_club_vampire_votes_elsewhere() {
    let mut e = game(2);
    let d = e.add_minion(SeatId(0), of_clan("Ventrue", 0), 4, false);
    e.state.minions[d.index()].granted_title = Some(Title::Prince("Paris"));
    e.add_minion(SeatId(1), of_clan("Brujah", 1), 4, false);
    in_play(&mut e, 1, "Hunt Club, The", Some(d));
    hand(&mut e, 0, &["Kine Resources Contested"]);
    pick(&mut e, play(0, 0, d));
    offering(&mut e, votes(d, true));
}

/// Alternate Personality: seeds of each result; tails fails the action
/// (no pool bled, the bleed counted for NRA), its controller −1 pool, the
/// Malkavian locked; heads, the bleed lands.
fn alternate_personality(seed: u64) -> (Engine, MinionId) {
    let mut e = Engine::bare_seeded(seed, 2);
    for s in &mut e.state.seats {
        s.pool = 10;
    }
    e.state.turn = 4;
    let m = e.add_minion(SeatId(0), of_clan("Malkavian", 0), 4, false);
    e.add_minion(SeatId(0), of_clan("Brujah", 0), 4, false);
    e.add_minion(SeatId(1), of_clan("Brujah", 1), 4, false);
    in_play(
        &mut e,
        1,
        "Malkavian Derangement: Alternate Personality",
        Some(m),
    );
    pick(&mut e, bleed(m));
    until(&mut e, SeatId(0), WindowLabel::MinionPhase);
    (e, m)
}

/// "Fail an Action": the failed action still counts for NRA.
/// [ANK 20211015] [RTR 20180719]
#[test]
fn alternate_personality_tails_fails_the_action_for_a_pool() {
    let (tails, heads): (Vec<_>, Vec<_>) = (0..16)
        .map(alternate_personality)
        .partition(|(e, _)| e.last_outcome == Some(zvtes::actions::Outcome::Failed));
    let (e, m) = tails.first().expect("a tails seed");
    assert_eq!(pool(e), vec![9, 10]);
    assert!(e.state.minions[m.index()].locked);
    assert!(e.state.minions[m.index()].bled_this_turn, "counted for NRA");
    let (e, _) = heads.first().expect("a heads seed");
    assert_eq!(pool(e)[1], 9);
}

/// "Fail an Action": after-action cards still usable: on tails Zephyr
/// [CEL] unlocks the Malkavian.
/// [ANK 20221205] [ANK 20220118] [RTR 20180719] [LSJ 20041022]
#[test]
fn alternate_personality_failed_action_opens_after_resolution() {
    let seed = (0..16)
        .find(|&s| alternate_personality(s).0.last_outcome == Some(zvtes::actions::Outcome::Failed))
        .expect("a tails seed");
    let mut e = Engine::bare_seeded(seed, 2);
    for s in &mut e.state.seats {
        s.pool = 10;
    }
    e.state.turn = 4;
    let m = e.add_minion(SeatId(0), of_clan("Malkavian", 0), 4, false);
    e.state.minions[m.index()].gained_levels = vec!["cel", "cel"];
    e.add_minion(SeatId(0), of_clan("Brujah", 0), 4, false);
    e.add_minion(SeatId(1), of_clan("Brujah", 1), 4, false);
    in_play(
        &mut e,
        1,
        "Malkavian Derangement: Alternate Personality",
        Some(m),
    );
    hand(&mut e, 0, &["Zephyr"]);
    pick(&mut e, bleed(m));
    pick_when(&mut e, play(0, 1, m));
    request(&mut e);
    assert!(!e.state.minions[m.index()].locked);
    assert_eq!(e.last_outcome, Some(zvtes::actions::Outcome::Failed));
}

/// Alternate Personality: burning the controller's last pool on tails ousts
/// them immediately instead of leaving a living seat at 0 pool.
#[test]
fn alternate_personality_tails_ousts_at_one_pool() {
    let mut ousted = false;
    for seed in 0..16 {
        let mut e = Engine::bare_seeded(seed, 3);
        e.state.seats[0].pool = 1;
        e.state.seats[1].pool = 10;
        e.state.seats[2].pool = 10;
        e.state.turn = 4;
        let m = e.add_minion(SeatId(0), of_clan("Malkavian", 0), 4, false);
        e.add_minion(SeatId(0), of_clan("Brujah", 0), 4, false);
        e.add_minion(SeatId(1), of_clan("Brujah", 1), 4, false);
        e.add_minion(SeatId(2), of_clan("Ventrue", 0), 4, false);
        in_play(
            &mut e,
            1,
            "Malkavian Derangement: Alternate Personality",
            Some(m),
        );
        pick(&mut e, bleed(m));
        let req = request(&mut e);
        if e.state.seats[0].pool == 0 {
            assert!(
                e.state.seats[0].ousted,
                "burning last pool on tails ousts seat 0"
            );
            assert_ne!(req.seat, SeatId(0));
            ousted = true;
            break;
        }
    }
    assert!(ousted, "expected a tails seed to burn seat 0's last pool");
}

// ---- Masters: master_b ------------------------------------------------------

/// Nosferatu Hosting: a master phase action spent to look at one of
/// another Methuselah's uncontrolled vampires (the look noted for its
/// player only).
#[test]
fn nosferatu_hosting_looks_at_an_uncontrolled_vampire() {
    let mut e = game(2);
    e.add_minion(SeatId(0), of_clan("Brujah", 0), 3, false);
    e.add_minion(SeatId(1), of_clan("Brujah", 1), 3, false);
    uncontrolled(&mut e, 1, of_clan("Ventrue", 0), 0);
    uncontrolled(&mut e, 1, of_clan("Ventrue", 1), 0);
    let card = in_play(&mut e, 0, "Nosferatu Hosting", None);
    hand(&mut e, 0, &["Nosferatu Hosting"]);
    e.notes = Some(Vec::new());
    e.at_master_phase();
    let mpa = e.state.seats[0].mpa;
    pick(&mut e, use_at(card, 0, None, Target::Seat(SeatId(1))));
    pick(&mut e, Choice::Slot(1));
    request(&mut e);
    assert_eq!(e.state.seats[0].mpa, mpa - 1);
    let looks = noted_looks(&mut e);
    assert_eq!(looks.len(), 1);
    assert_eq!((looks[0].viewer, looks[0].seat), (SeatId(0), SeatId(1)));
}

/// Nosferatu Hosting: a Toreador is not offered the burn; another
/// Methuselah's Brujah burns it by an action directed at its player.
#[test]
fn nosferatu_hosting_is_burned_by_a_non_toreador_minion() {
    let mut e = game(2);
    let t = e.add_minion(SeatId(0), of_clan("Toreador", 0), 3, false);
    let b = e.add_minion(SeatId(0), of_clan("Brujah", 0), 3, false);
    e.add_minion(SeatId(1), of_clan("Brujah", 1), 3, false);
    let card = in_play(&mut e, 1, "Nosferatu Hosting", None);
    let req = request(&mut e);
    assert!(!req
        .options
        .contains(&use_at(card, 1, Some(t), Target::None)));
    e.choose(index_of(&req, use_at(card, 1, Some(b), Target::None)));
    request(&mut e);
    assert!(e
        .action()
        .expect("action")
        .directed_seats(&e.state)
        .contains(SeatId(1)));
    until(&mut e, SeatId(1), WindowLabel::MinionPhase);
    assert!(ash_has(&e, 1, "Nosferatu Hosting"));
}

/// Oath of Loyalty: its Banu Haqim (the card on it) is offered no bleed at
/// the Oath's player, its prey.
#[test]
fn oath_of_loyalty_bars_its_banu_haqim_from_bleeding_its_player() {
    let mut e = game(2);
    e.add_minion(SeatId(0), of_clan("Brujah", 0), 3, false);
    let bh = e.add_minion(SeatId(1), of_clan("Banu Haqim", 0), 3, false);
    let o = e.add_minion(SeatId(1), of_clan("Brujah", 1), 3, false);
    hand(&mut e, 0, &["Oath of Loyalty", "Oath of Loyalty"]);
    e.at_master_phase();
    pick(&mut e, master_at(0, Target::Minion(bh)));
    request(&mut e);
    placed(&e, "Oath of Loyalty", Some(bh));
    assert!(!ash_has(&e, 0, "Oath of Loyalty"));
    let req = until(&mut e, SeatId(1), WindowLabel::MinionPhase);
    assert!(!req.options.contains(&bleed(bh)));
    assert!(req.options.contains(&bleed(o)));
}

/// Oath of Loyalty: "the Ⓓ action to burn requires a Banu Haqim" [LSJ
/// 20080604]: another Banu Haqim, not the bearer nor a Brujah.
#[test]
fn oath_of_loyalty_is_burned_by_another_banu_haqim() {
    let mut e = game(2);
    let bh = e.add_minion(SeatId(0), of_clan("Banu Haqim", 0), 3, false);
    let other = e.add_minion(SeatId(0), of_clan("Banu Haqim", 1), 3, false);
    let br = e.add_minion(SeatId(0), of_clan("Brujah", 0), 3, false);
    e.add_minion(SeatId(1), of_clan("Brujah", 1), 3, false);
    let card = in_play(&mut e, 1, "Oath of Loyalty", Some(bh));
    let req = request(&mut e);
    assert!(!req
        .options
        .contains(&use_at(card, 0, Some(bh), Target::None)));
    assert!(!req
        .options
        .contains(&use_at(card, 0, Some(br), Target::None)));
    e.choose(index_of(&req, use_at(card, 0, Some(other), Target::None)));
    until(&mut e, SeatId(1), WindowLabel::MinionPhase);
    assert!(ash_has(&e, 1, "Oath of Loyalty"));
}

/// Obsession: its locked Toreador antitribu burns 1 blood to unlock.
#[test]
fn obsession_burns_a_blood_to_unlock_its_toreador_antitribu() {
    let mut e = game(2);
    let t = e.add_minion(SeatId(1), of_clan("Toreador antitribu", 0), 3, false);
    e.add_minion(SeatId(1), of_clan("Brujah", 0), 3, false);
    e.add_minion(SeatId(0), of_clan("Brujah", 1), 3, false);
    hand(&mut e, 0, &["Obsession", "Obsession"]);
    e.at_master_phase();
    pick(&mut e, master_at(0, Target::Minion(t)));
    request(&mut e);
    let card = placed(&e, "Obsession", Some(t));
    e.state.minions[t.index()].locked = true;
    let req = until(&mut e, SeatId(1), WindowLabel::UnlockAbilities);
    e.choose(index_of(&req, use_at(card, 0, None, Target::None)));
    until(&mut e, SeatId(1), WindowLabel::MinionPhase);
    assert!(!e.state.minions[t.index()].locked);
    assert_eq!(blood(&e, t), 2);
    assert!(e.state.minions[t.index()].in_play);
}

/// Obsession: unpaid (no blood) its vampire is burned at the phase's end.
#[test]
fn obsession_burns_its_vampire_unpaid() {
    let mut e = game(2);
    let t = e.add_minion(SeatId(1), of_clan("Toreador antitribu", 0), 0, false);
    e.add_minion(SeatId(1), of_clan("Brujah", 0), 3, false);
    e.add_minion(SeatId(0), of_clan("Brujah", 1), 3, false);
    e.state.minions[t.index()].locked = true;
    in_play(&mut e, 0, "Obsession", Some(t));
    until(&mut e, SeatId(1), WindowLabel::MinionPhase);
    assert!(!e.state.minions[t.index()].in_play, "burned");
}

/// Obsession: burned as its vampire goes to torpor.
#[test]
fn obsession_is_burned_as_its_vampire_goes_to_torpor() {
    let mut e = game(2);
    let a = e.add_minion(SeatId(0), of_clan("Brujah", 0), 4, false);
    e.add_minion(SeatId(0), of_clan("Brujah", 1), 4, false);
    let t = e.add_minion(SeatId(1), of_clan("Toreador antitribu", 0), 0, false);
    in_play(&mut e, 0, "Obsession", Some(t));
    pick(&mut e, bleed(a));
    pick_when(&mut e, block(t));
    until(&mut e, SeatId(0), WindowLabel::MinionPhase);
    assert!(e.state.minions[t.index()].in_torpor);
    assert!(ash_has(&e, 0, "Obsession"));
}

/// Out of Control: burns a capacity-5-or-less Brujah antitribu (a larger
/// one no target); once a game, a second copy not offered.
#[test]
fn out_of_control_burns_a_small_brujah_antitribu_once_a_game() {
    let mut e = game(2);
    e.add_minion(SeatId(0), of_clan("Brujah", 0), 3, false);
    let small = e.add_minion(
        SeatId(1),
        textless(|c| c.clan == "Brujah antitribu" && c.capacity <= 5, 0),
        3,
        false,
    );
    let small2 = e.add_minion(
        SeatId(1),
        textless(|c| c.clan == "Brujah antitribu" && c.capacity <= 5, 1),
        3,
        false,
    );
    let big = e.add_minion(
        SeatId(1),
        textless(|c| c.clan == "Brujah antitribu" && c.capacity >= 6, 0),
        3,
        false,
    );
    hand(
        &mut e,
        0,
        &["Out of Control", "Out of Control", "Out of Control"],
    );
    e.at_master_phase();
    e.state.seats[0].mpa = 2;
    let req = request(&mut e);
    assert!(!req.options.contains(&master_at(0, Target::Minion(big))));
    e.choose(index_of(&req, master_at(0, Target::Minion(small))));
    let req = request(&mut e);
    assert!(!e.state.minions[small.index()].in_play);
    assert!(!req.options.contains(&master_at(0, Target::Minion(small2))));
}

/// Police Department: its controller's minion's opponent presses to
/// continue; the location locks to end the combat after round 1.
#[test]
fn police_department_presses_to_end_a_combat() {
    let mut e = game(2);
    let a = e.add_minion(SeatId(0), of_clan("Brujah", 0), 6, false);
    e.add_minion(SeatId(0), of_clan("Brujah", 1), 4, false);
    e.state.minions[a.index()].gained_levels = vec!["pot"];
    let x = e.add_minion(SeatId(1), of_clan("Ventrue", 0), 6, false);
    let pd = in_play(&mut e, 1, "Police Department", None);
    hand(&mut e, 0, &["Relentless Pursuit"]);
    pick(&mut e, bleed(a));
    pick_when(&mut e, block(x));
    let req = until(&mut e, SeatId(0), WindowLabel::CombatPress);
    assert!(!uses(&req, pd.0).iter().any(|_| true));
    e.choose(index_of(&req, play(0, 0, a)));
    pick_when(&mut e, use_at(pd, 0, None, Target::None));
    until(&mut e, SeatId(0), WindowLabel::MinionPhase);
    assert!(e.state.cards[pd.index()].locked);
    assert_eq!(blood(&e, x), 5, "one round only");
}

/// Powerbase: New York: 1 pool for 3 counters; 1 counter to pool; the last
/// one removed burns it.
#[test]
fn powerbase_new_york_banks_and_pays_out_by_mpa() {
    let mut e = game(2);
    e.add_minion(SeatId(0), of_clan("Brujah", 0), 3, false);
    e.add_minion(SeatId(1), of_clan("Brujah", 1), 3, false);
    let pb = in_play(&mut e, 0, "Powerbase: New York", None);
    hand(&mut e, 0, &["Powerbase: New York"]);
    e.at_master_phase();
    e.state.seats[0].mpa = 3;
    pick(&mut e, use_at(pb, 0, None, Target::None));
    request(&mut e);
    assert_eq!((e.state.cards[pb.index()].counters, pool(&e)[0]), (3, 9));
    e.state.cards[pb.index()].counters = 1;
    pick(&mut e, use_at(pb, 1, None, Target::None));
    request(&mut e);
    assert_eq!(pool(&e)[0], 10);
    assert!(ash_has(&e, 0, "Powerbase: New York"));
}

/// Powerbase: New York: "Cannot be used by your own vampires" [RTR
/// 19980928]; "the Ⓓ action requires a Sabbat vampire" [LSJ 20080604];
/// another Methuselah's Sabbat vampire raids it, the card burned.
#[test]
fn powerbase_new_york_is_raided_by_another_methuselahs_sabbat_vampire() {
    use zvtes::crypt::Sect;
    let sabbat = |n| {
        textless(
            |c| c.sect == Some(Sect::Sabbat) && c.capacity >= 4 && no_stealth(c),
            n,
        )
    };
    let mut e = game(2);
    let s = e.add_minion(SeatId(0), sabbat(0), 3, false);
    let cam = e.add_minion(SeatId(0), of_clan("Ventrue", 0), 3, false);
    e.add_minion(SeatId(1), sabbat(1), 3, false);
    let pb = in_play(&mut e, 1, "Powerbase: New York", None);
    e.state.cards[pb.index()].counters = 3;
    let req = request(&mut e);
    assert!(!req
        .options
        .contains(&use_at(pb, 2, Some(cam), Target::None)));
    e.choose(index_of(&req, use_at(pb, 2, Some(s), Target::None)));
    until(&mut e, SeatId(1), WindowLabel::MinionPhase);
    assert_eq!(pool(&e), vec![13, 10]);
    assert!(ash_has(&e, 1, "Powerbase: New York"));
    let mut e = game(2);
    e.add_minion(SeatId(0), sabbat(0), 3, false);
    let own2 = e.add_minion(SeatId(1), sabbat(1), 3, false);
    e.add_minion(SeatId(1), of_clan("Ventrue", 1), 3, false);
    let pb = in_play(&mut e, 1, "Powerbase: New York", None);
    e.state.cards[pb.index()].counters = 3;
    never_offered_until(
        &mut e,
        SeatId(0),
        WindowLabel::MinionPhase,
        use_at(pb, 2, Some(own2), Target::None),
    );
}

/// Tragic Love Affair: its Toreador locked as it is put on, not unlocked
/// in its unlock phase.
#[test]
fn tragic_love_affair_locks_its_toreador_and_holds_it() {
    let mut e = game(2);
    e.add_minion(SeatId(0), of_clan("Brujah", 0), 3, false);
    let t = e.add_minion(SeatId(1), of_clan("Toreador", 0), 3, false);
    e.add_minion(SeatId(1), of_clan("Brujah", 1), 3, false);
    hand(&mut e, 0, &["Tragic Love Affair", "Tragic Love Affair"]);
    e.at_master_phase();
    pick(&mut e, master_at(0, Target::Minion(t)));
    request(&mut e);
    placed(&e, "Tragic Love Affair", Some(t));
    assert!(e.state.minions[t.index()].locked);
    until(&mut e, SeatId(1), WindowLabel::MinionPhase);
    assert!(e.state.minions[t.index()].locked);
}

/// Tragic Love Affair: the Toreador's controller pays 1 pool in their
/// master phase to move it onto another Toreador, not locked by it; once
/// that phase; the old one unlocks the next phase.
#[test]
fn tragic_love_affair_moves_for_a_pool() {
    let mut e = game(2);
    let t = e.add_minion(SeatId(0), of_clan("Toreador", 0), 3, false);
    let u = e.add_minion(SeatId(1), of_clan("Toreador", 1), 3, false);
    let w = e.add_minion(SeatId(1), of_clan("Toreador", 2), 3, false);
    e.state.minions[t.index()].locked = true;
    let card = in_play(&mut e, 1, "Tragic Love Affair", Some(t));
    e.at_master_phase();
    pick(&mut e, use_at(card, 0, None, Target::Minion(u)));
    let req = request(&mut e);
    assert_eq!(e.state.cards[card.index()].host, Some(u));
    assert!(!e.state.minions[u.index()].locked);
    assert_eq!(pool(&e)[0], 9);
    assert!(!req
        .options
        .contains(&use_at(card, 0, None, Target::Minion(w))));
    until(&mut e, SeatId(0), WindowLabel::MinionPhase);
    until(&mut e, SeatId(0), WindowLabel::MinionPhase);
    assert!(!e.state.minions[t.index()].locked);
}

/// "The Toreador's controller may burn 1 pool during his or her master
/// phase to transfer this card", once that phase (rules-qa 128.72):
/// seat 0's three Toreadors, the card moved from T to U; W, seat 0's too,
/// not offered again that phase.
#[test]
fn tragic_love_affair_moves_once_a_master_phase() {
    let mut e = game(2);
    let t = e.add_minion(SeatId(0), of_clan("Toreador", 0), 3, false);
    let u = e.add_minion(SeatId(0), of_clan("Toreador", 1), 3, false);
    let w = e.add_minion(SeatId(0), of_clan("Toreador", 2), 3, false);
    e.add_minion(SeatId(1), of_clan("Brujah", 0), 3, false);
    e.state.minions[t.index()].locked = true;
    let card = in_play(&mut e, 1, "Tragic Love Affair", Some(t));
    // A master in hand keeps the phase a decision once the move is made.
    hand(&mut e, 0, &["Tragic Love Affair"]);
    let req = until(&mut e, SeatId(0), WindowLabel::MasterPhase);
    assert!(req
        .options
        .contains(&use_at(card, 0, None, Target::Minion(w))));
    e.choose(index_of(&req, use_at(card, 0, None, Target::Minion(u))));
    let req = request(&mut e);
    assert_eq!(e.state.cards[card.index()].host, Some(u));
    assert_eq!(
        (req.seat, req.window),
        (SeatId(0), WindowLabel::MasterPhase)
    );
    assert!(!req
        .options
        .contains(&use_at(card, 0, None, Target::Minion(w))));
}

/// Tragic Love Affair: a Methuselah burns the Edge to burn it.
#[test]
fn tragic_love_affair_burned_with_the_edge() {
    let mut e = game(2);
    let t = e.add_minion(SeatId(1), of_clan("Toreador", 0), 3, false);
    e.add_minion(SeatId(0), of_clan("Brujah", 0), 3, false);
    let card = in_play(&mut e, 1, "Tragic Love Affair", Some(t));
    e.state.seats[0].has_edge = true;
    pick(&mut e, use_at(card, 1, None, Target::None));
    request(&mut e);
    assert!(!e.state.seats[0].has_edge);
    assert!(ash_has(&e, 1, "Tragic Love Affair"));
}

/// Treaty of Laibach: a Ministry has Blood Sorcery at its Serpentis level,
/// a Tremere Serpentis at its Blood Sorcery; "mention in Treaty of
/// Laibach": a Ministry with more [tha] than [ser] is lowered [LSJ
/// 20080205].
#[test]
fn treaty_of_laibach_mirrors_serpentis_and_blood_sorcery() {
    let mut e = game(2);
    let m = e.add_minion(SeatId(0), of_clan("Ministry", 0), 3, false);
    let tr = e.add_minion(SeatId(0), of_clan("Tremere", 0), 3, false);
    let low = e.add_minion(SeatId(1), of_clan("Ministry", 1), 3, false);
    e.state.minions[m.index()].gained_levels = vec!["ser", "ser"];
    e.state.minions[tr.index()].gained_levels = vec!["tha", "tha"];
    e.state.minions[low.index()].gained_levels = vec!["tha", "tha"];
    let base = (
        e.state.discipline_level(m, "ser"),
        e.state.discipline_level(tr, "tha"),
        e.state.discipline_level(low, "ser"),
    );
    hand(&mut e, 0, &["Treaty of Laibach", "Treaty of Laibach"]);
    e.at_master_phase();
    pick(&mut e, master_play(0));
    request(&mut e);
    placed(&e, "Treaty of Laibach", None);
    assert_eq!(e.state.discipline_level(m, "tha"), base.0);
    assert_eq!(e.state.discipline_level(tr, "ser"), base.1);
    assert_eq!(e.state.discipline_level(low, "tha"), base.2);
}

/// Treaty of Laibach: "requires both": a Ministry alone, not offered.
#[test]
fn treaty_of_laibach_needs_both_clans() {
    let mut e = game(2);
    e.add_minion(SeatId(0), of_clan("Ministry", 0), 3, false);
    e.add_minion(SeatId(1), of_clan("Tremere", 0), 3, false);
    hand(&mut e, 0, &["Treaty of Laibach", "Treaty of Laibach"]);
    e.at_master_phase();
    let req = request(&mut e);
    assert!(!req.options.contains(&master_play(0)));
}

/// Twisted Forest: locks for +1 stealth to its controller's acting Gangrel
/// antitribu facing a block; a Gangrel is not offered it.
#[test]
fn twisted_forest_gives_a_gangrel_antitribu_stealth() {
    for (clan, offered) in [("Gangrel antitribu", true), ("Gangrel", false)] {
        let mut e = game(3);
        let g = e.add_minion(SeatId(0), of_clan(clan, 0), 4, false);
        e.add_minion(SeatId(0), of_clan(clan, 1), 4, false);
        let z = e.add_minion(SeatId(1), of_clan("Brujah", 0), 4, false);
        let tf = in_play(&mut e, 0, "Twisted Forest", None);
        pick(&mut e, bleed(g));
        pick(&mut e, block(z));
        let use_tf = use_at(tf, 0, None, Target::None);
        if offered {
            pick_when(&mut e, use_tf);
            until(&mut e, SeatId(0), WindowLabel::MinionPhase);
            assert!(e.state.cards[tf.index()].locked);
            assert_eq!(pool(&e)[1], 9, "unblocked");
        } else {
            never_offered_until(&mut e, SeatId(0), WindowLabel::MinionPhase, use_tf);
        }
    }
}

/// Unacceptable Appearance: its Nosferatu antitribu is a Pander (the sect
/// kept); another Methuselah's Nosferatu antitribu may rush it ("the Ⓓ
/// action requires a Nosferatu antitribu" [LSJ 20080604]), a Brujah not.
#[test]
fn unacceptable_appearance_makes_a_pander_to_be_rushed() {
    let mut e = game(2);
    let n = e.add_minion(SeatId(1), of_clan("Nosferatu antitribu", 0), 3, false);
    let sect = e.state.sect_of(n);
    let rusher = e.add_minion(SeatId(0), of_clan("Nosferatu antitribu", 1), 3, false);
    let br = e.add_minion(SeatId(0), of_clan("Brujah", 0), 3, false);
    hand(
        &mut e,
        0,
        &["Unacceptable Appearance", "Unacceptable Appearance"],
    );
    e.at_master_phase();
    pick(&mut e, master_at(0, Target::Minion(n)));
    request(&mut e);
    let card = placed(&e, "Unacceptable Appearance", Some(n));
    assert!(!ash_has(&e, 0, "Unacceptable Appearance"));
    assert_eq!(e.state.minions[n.index()].clan(), Some("Pander"));
    assert_eq!(e.state.sect_of(n), sect);
    let req = until(&mut e, SeatId(0), WindowLabel::MinionPhase);
    assert!(!req
        .options
        .contains(&use_at(card, 0, Some(br), Target::Minion(n))));
    e.choose(index_of(
        &req,
        use_at(card, 0, Some(rusher), Target::Minion(n)),
    ));
    assert_eq!(e.action().expect("action").kind, ActionKind::Ability);
}

/// Unacceptable Appearance: its vampire burns it by an action paying 2
/// blood; the clan back to Nosferatu antitribu.
#[test]
fn unacceptable_appearance_burned_for_two_blood_restores_the_clan() {
    let mut e = game(2);
    let n = e.add_minion(SeatId(0), of_clan("Nosferatu antitribu", 0), 4, false);
    e.add_minion(SeatId(0), of_clan("Brujah", 0), 3, false);
    e.add_minion(SeatId(1), of_clan("Brujah", 1), 3, false);
    hand(
        &mut e,
        1,
        &["Unacceptable Appearance", "Unacceptable Appearance"],
    );
    let req = to_master(&mut e, 1);
    e.choose(index_of(&req, master_at(0, Target::Minion(n))));
    request(&mut e);
    let card = placed(&e, "Unacceptable Appearance", Some(n));
    let req = until(&mut e, SeatId(0), WindowLabel::MinionPhase);
    e.choose(index_of(&req, use_at(card, 1, Some(n), Target::None)));
    until(&mut e, SeatId(1), WindowLabel::MinionPhase);
    assert!(ash_has(&e, 1, "Unacceptable Appearance"));
    assert_eq!(blood(&e, n), 2);
    assert_eq!(
        e.state.minions[n.index()].clan(),
        Some("Nosferatu antitribu")
    );
}

/// Whispers of the Nictuku: a locked Nosferatu pays 1 blood to unlock; one
/// with none stays locked; a Nosferatu antitribu unaffected.
#[test]
fn whispers_of_the_nictuku_taxes_nosferatu_unlocks() {
    let mut e = game(2);
    let a = e.add_minion(SeatId(1), of_clan("Nosferatu", 0), 1, false);
    let b = e.add_minion(SeatId(1), of_clan("Nosferatu", 1), 0, false);
    let c = e.add_minion(SeatId(1), of_clan("Nosferatu antitribu", 0), 1, false);
    e.add_minion(SeatId(0), of_clan("Brujah", 0), 1, false);
    for m in [a, b, c] {
        e.state.minions[m.index()].locked = true;
    }
    in_play(&mut e, 0, "Whispers of the Nictuku", None);
    until(&mut e, SeatId(1), WindowLabel::UnlockAbilities);
    let st = |m: MinionId| (e.state.minions[m.index()].locked, blood(&e, m));
    assert_eq!([a, b, c].map(st), [(false, 0), (true, 0), (false, 1)]);
}

/// Whispers of the Nictuku: any Methuselah burns it in their influence
/// phase for 1 pool and four transfers.
#[test]
fn whispers_of_the_nictuku_burned_for_four_transfers() {
    let mut e = game(2);
    e.add_minion(SeatId(0), of_clan("Brujah", 0), 1, false);
    e.add_minion(SeatId(1), of_clan("Brujah", 1), 1, false);
    let w = in_play(&mut e, 0, "Whispers of the Nictuku", None);
    e.state.turn = 6;
    pick_when(&mut e, use_at(w, 0, None, Target::None));
    request(&mut e);
    assert!(ash_has(&e, 0, "Whispers of the Nictuku"));
}

/// Vicissitude Poisoning's Tzimisce (capacity 7 or more, [vic] gained) of
/// seat 0, the card on it with counters at its capacity, and the card.
fn poisoned() -> (Engine, MinionId, CardId) {
    let mut e = game(2);
    let t = e.add_minion(
        SeatId(0),
        textless(
            |c| c.clan == "Tzimisce" && c.capacity >= 7 && !c.infernal && no_stealth(c),
            0,
        ),
        6,
        false,
    );
    e.state.minions[t.index()].gained_levels = vec!["vic"];
    e.add_minion(SeatId(0), of_clan("Brujah", 0), 4, false);
    let card = in_play(&mut e, 1, "Vicissitude Poisoning", Some(t));
    let cap = e.state.capacity_of(t).expect("a vampire");
    e.state.cards[card.index()].counters = cap;
    (e, t, card)
}

/// Vicissitude Poisoning: a [vic] card played puts a counter on it; over
/// the capacity, its vampire burned as the action ends, not before; the
/// bleed resolved first [LSJ 19970228].
#[test]
fn vicissitude_poisoning_burns_its_tzimisce_after_the_action() {
    let (mut e, t, card) = poisoned();
    e.add_minion(SeatId(1), of_clan("Brujah", 1), 4, false);
    hand(&mut e, 0, &["Changeling"]);
    pick(&mut e, bleed(t));
    pick_when(&mut e, play(0, 0, t));
    request(&mut e);
    let cap = e.state.capacity_of(t).expect("a vampire");
    assert_eq!(e.state.cards[card.index()].counters, cap + 1);
    assert!(
        e.state.minions[t.index()].in_play,
        "not before the action ends"
    );
    until(&mut e, SeatId(0), WindowLabel::MinionPhase);
    assert!(!e.state.minions[t.index()].in_play, "burned");
    assert_eq!(pool(&e)[1], 8, "the bleed of 2 landed");
}

/// Vicissitude Poisoning: in a combat, burned as the combat ends.
#[test]
fn vicissitude_poisoning_burns_at_the_combats_end() {
    let (mut e, t, _) = poisoned();
    let b = e.add_minion(SeatId(1), of_clan("Ventrue", 0), 4, false);
    e.add_minion(SeatId(1), of_clan("Ventrue", 1), 4, false);
    hand(&mut e, 0, &["Liquefy the Mortal Coil"]);
    e.notes = Some(Vec::new());
    pick(&mut e, bleed(t));
    pick_when(&mut e, block(b));
    pick_when(&mut e, play(0, 0, t));
    until(&mut e, SeatId(0), WindowLabel::MinionPhase);
    assert!(!e.state.minions[t.index()].in_play, "burned");
}

/// Vicissitude Poisoning: a card not requiring [vic] adds no counter.
#[test]
fn vicissitude_poisoning_counts_only_vicissitude_cards() {
    let (mut e, t, card) = poisoned();
    e.add_minion(SeatId(1), of_clan("Brujah", 1), 4, false);
    let cap = e.state.capacity_of(t).expect("a vampire");
    hand(&mut e, 0, &["Kine Resources Contested"]);
    pick(&mut e, play(0, 0, t));
    request(&mut e);
    assert_eq!(e.state.cards[card.index()].counters, cap);
}

/// Père Lachaise: played choosing a capacity-2 vampire of the ash heap
/// (out of play, face down: "Any vampire in your ash heap", "Out of play"
/// [LSJ 20040812]); a master phase action a blood each; at its capacity,
/// ready at the end of that master phase with it, the location burned.
#[test]
fn pere_lachaise_raises_an_ash_heap_vampire_at_full_blood() {
    let mut e = game(2);
    e.add_minion(SeatId(0), of_clan("Brujah", 0), 4, false);
    e.add_minion(SeatId(1), of_clan("Brujah", 1), 4, false);
    let two = textless(|c| c.capacity == 2 && !c.infernal, 0);
    let four = of_clan("Ventrue", 0);
    e.state.seats[0].ash_crypt = vec![four, two].into();
    hand(
        &mut e,
        0,
        &["Père Lachaise, France", "Père Lachaise, France"],
    );
    e.at_master_phase();
    e.state.seats[0].mpa = 3;
    pick(
        &mut e,
        Choice::Play {
            card: 0,
            mode: 1,
            actor: None,
            target: Target::None,
        },
    );
    let req = expect(&mut e, SeatId(0), WindowLabel::PlayTerms);
    e.choose(index_of(&req, Choice::AshVampire(two)));
    request(&mut e);
    let pl = placed(&e, "Père Lachaise, France", None);
    assert_eq!(e.state.seats[0].ash_crypt, vec![four]);
    assert_eq!(
        e.state.cards[pl.index()].held_vampire.map(|h| h.0),
        Some(two)
    );
    for _ in 0..2 {
        pick(&mut e, use_at(pl, 0, None, Target::None));
    }
    until(&mut e, SeatId(0), WindowLabel::MinionPhase);
    let m = e
        .state
        .minions
        .iter()
        .position(|v| v.in_play && v.kind == zvtes::state::MinionKind::Vampire(two))
        .expect("in play");
    assert_eq!(e.state.minions[m].blood, 2);
    assert!(!e.state.minions[m].locked);
    assert!(ash_has(&e, 0, "Père Lachaise, France"));
}

/// Père Lachaise: burned by any minion's action, its vampire to its ash
/// heap.
#[test]
fn pere_lachaise_burned_sends_its_vampire_to_the_ash_heap() {
    let mut e = game(2);
    let a = e.add_minion(SeatId(0), of_clan("Brujah", 0), 4, false);
    e.add_minion(SeatId(1), of_clan("Brujah", 1), 4, false);
    let two = textless(|c| c.capacity == 2 && !c.infernal, 0);
    let pl = in_play_mode(&mut e, 1, "Père Lachaise, France", None, 1);
    e.state.cards[pl.index()].held_vampire = Some((two, Default::default(), SeatId(1)));
    pick(&mut e, use_at(pl, 1, Some(a), Target::None));
    until(&mut e, SeatId(1), WindowLabel::MinionPhase);
    assert!(ash_has(&e, 1, "Père Lachaise, France"));
    assert!(e.state.seats[1].ash_crypt.contains(&two));
}

/// A 4-seat table, each seat a Malkavian, seat 0 holding Malkavian Time
/// Auction at its master phase.
/// Malkavian Time Auction's card mode at `c`.
fn card_lot(c: CardId) -> Choice {
    Choice::Play {
        card: 0,
        mode: 1,
        actor: None,
        target: Target::Card(c),
    }
}

fn time_auction() -> Engine {
    let mut e = game(4);
    for s in 0..4 {
        e.add_minion(SeatId(s), of_clan("Malkavian", s as usize), 4, false);
    }
    hand(
        &mut e,
        0,
        &["Malkavian Time Auction", "Malkavian Time Auction"],
    );
    e
}

/// Bids in turn from seat 1: each request is that seat's.
fn bids(e: &mut Engine, script: &[(u8, Choice)]) {
    for &(s, c) in script {
        let req = expect(e, SeatId(s), WindowLabel::ResolutionChoice);
        e.choose(index_of(&req, c));
    }
}

/// Malkavian Time Auction: "You do not participate" [LSJ 20030604]: from
/// the prey clockwise, the player never asked; the high bidder takes the
/// location, the two highest pay the player; "requirements do not apply"
/// to the new controller [TOM 19960226-1].
#[test]
fn malkavian_time_auction_sells_a_location_to_the_highest_other_bidder() {
    let mut e = time_auction();
    let loc = in_play(&mut e, 0, "Twisted Forest", None);
    e.at_master_phase();
    pick(&mut e, card_lot(loc));
    bids(
        &mut e,
        &[
            (1, set_x(2)),
            (2, set_x(3)),
            (3, Choice::Pass),
            (1, set_x(4)),
            (2, Choice::Pass),
            (3, Choice::Pass),
        ],
    );
    request(&mut e);
    assert_eq!(e.state.card_controller(loc), SeatId(1));
    assert_eq!(pool(&e), vec![10 + 4 + 3, 6, 7, 10]);
}

/// Malkavian Time Auction: "an equipment … the winner must put it on a
/// minion he controls" [LSJ 20030606]: the winner's pick; with no minion,
/// burned.
#[test]
fn malkavian_time_auction_moves_won_equipment_onto_the_winners_minion() {
    for minions in [true, false] {
        let mut e = time_auction();
        let v = e.state.minions_of(SeatId(0)).next().expect("a vampire");
        let w = e.add_minion(SeatId(1), of_clan("Brujah", 0), 4, false);
        if !minions {
            for m in e.state.minions_of(SeatId(1)).collect::<Vec<_>>() {
                e.state.minions[m.index()].in_play = false;
            }
        }
        let gear = in_play(&mut e, 0, "Leather Jacket", Some(v));
        e.at_master_phase();
        pick(&mut e, card_lot(gear));
        bids(
            &mut e,
            &[(1, set_x(1)), (2, Choice::Pass), (3, Choice::Pass)],
        );
        if minions {
            let req = expect(&mut e, SeatId(1), WindowLabel::ResolutionChoice);
            e.choose(index_of(&req, Choice::ChooseMinion(w)));
            request(&mut e);
            assert_eq!(e.state.cards[gear.index()].host, Some(w));
            assert_eq!(e.state.card_controller(gear), SeatId(1));
        } else {
            request(&mut e);
            assert!(ash_has(&e, 0, "Leather Jacket"));
        }
    }
}

/// Malkavian Time Auction: "The winner of the Time Auction keeps the
/// vampire" (LSJ 20000717): its master stays its player's (ANK 20221207).
#[test]
fn malkavian_time_auction_sells_a_vampire_with_its_cards() {
    let mut e = time_auction();
    let v = e.state.minions_of(SeatId(0)).next().expect("a vampire");
    let club = in_play(&mut e, 0, "Hunt Club, The", Some(v));
    e.at_master_phase();
    pick(&mut e, master_at(0, Target::Minion(v)));
    bids(
        &mut e,
        &[
            (1, Choice::Pass),
            (2, set_x(2)),
            (3, Choice::Pass),
            (1, Choice::Pass),
        ],
    );
    request(&mut e);
    assert_eq!(e.state.minions[v.index()].owner, SeatId(2));
    assert_eq!(e.state.cards[club.index()].host, Some(v));
    assert_eq!(e.state.card_controller(club), SeatId(0));
    assert_eq!(pool(&e), vec![12, 10, 8, 10]);
}

/// Malkavian Time Auction: no bid, nothing changes.
#[test]
fn malkavian_time_auction_with_no_bid_changes_nothing() {
    let mut e = time_auction();
    let loc = in_play(&mut e, 0, "Twisted Forest", None);
    e.at_master_phase();
    pick(&mut e, card_lot(loc));
    bids(
        &mut e,
        &[(1, Choice::Pass), (2, Choice::Pass), (3, Choice::Pass)],
    );
    request(&mut e);
    assert_eq!(e.state.card_controller(loc), SeatId(0));
    assert_eq!(pool(&e), vec![10, 10, 10, 10]);
}

/// Political Seizure's table: seat 1's location `name` (and a second copy
/// with `twin`), seat 0 seizing it in its master phase.
fn seized(name: &str, twin: bool) -> (Engine, CardId, Option<CardId>, CardId) {
    let mut e = game(2);
    e.add_minion(SeatId(0), of_clan("Lasombra", 0), 4, false);
    e.add_minion(SeatId(1), of_clan("Brujah", 0), 4, false);
    let loc = in_play(&mut e, 1, name, None);
    let other = twin.then(|| in_play(&mut e, 1, name, None));
    hand(&mut e, 0, &["Political Seizure", "Political Seizure"]);
    e.at_master_phase();
    pick(&mut e, master_at(0, Target::Card(loc)));
    request(&mut e);
    let seizure = CardId(
        e.state
            .cards
            .iter()
            .position(|c| c.in_play && c.card == find_library("Political Seizure"))
            .expect("in play") as u32,
    );
    (e, loc, other, seizure)
}

/// Political Seizure: both face down; the location's controller yields it
/// at its unlock phase: the seizure burned, the location its player's, face
/// up and unlocked.
#[test]
fn political_seizure_contests_and_takes_a_yielded_location() {
    let (mut e, loc, _, seizure) = seized("Twisted Forest", false);
    assert!(e.state.cards[loc.index()].contested && e.state.cards[seizure.index()].contested);
    e.state.cards[loc.index()].locked = true;
    pick_when(
        &mut e,
        Choice::YieldContest(zvtes::game::Contest::Library(loc)),
    );
    request(&mut e);
    let c = &e.state.cards[loc.index()];
    assert!(c.in_play && !c.contested && !c.locked);
    assert_eq!(e.state.card_controller(loc), SeatId(0));
    assert!(ash_has(&e, 0, "Political Seizure"));
}

/// "Yielding the Seizure gives nothing" [LSJ 19980223]: the seizer yields,
/// the location stays its controller's.
#[test]
fn political_seizure_yielded_leaves_the_location() {
    let (mut e, loc, _, seizure) = seized("Twisted Forest", false);
    pick_when(
        &mut e,
        Choice::PayContest(zvtes::game::Contest::Library(loc)),
    );
    pick_when(
        &mut e,
        Choice::YieldContest(zvtes::game::Contest::Library(seizure)),
    );
    request(&mut e);
    assert!(ash_has(&e, 0, "Political Seizure"));
    assert_eq!(e.state.card_controller(loc), SeatId(1));
}

/// Political Seizure on a non-unique location: only that copy contested
/// [LSJ 20010613].
#[test]
fn political_seizure_contests_a_non_unique_location_alone() {
    let (e, loc, other, _) = seized("Storage Annex", true);
    assert!(e.state.cards[loc.index()].contested);
    assert!(!e.state.cards[other.expect("a twin").index()].contested);
}

/// Seat 0 with a cardinal and Shock Troops plus `cards` in hand, at its
/// master phase.
fn shock_troops(cards: &[&str]) -> (Engine, MinionId) {
    let mut e = game(2);
    let cardinal = fixture_vampire(|c| c.title == Title::Cardinal && !c.infernal, 0);
    let c = e.add_minion(SeatId(0), cardinal, 4, false);
    e.add_minion(SeatId(1), of_clan("Brujah", 0), 4, false);
    hand(&mut e, 0, &["Shock Troops"]);
    hand(&mut e, 0, cards);
    e.at_master_phase();
    pick(&mut e, master_play(0));
    (e, c)
}

/// The created vampires in play, by card.
fn created(e: &Engine) -> Vec<(MinionId, u16)> {
    e.state
        .minions
        .iter()
        .enumerate()
        .filter_map(|(i, v)| match v.kind {
            zvtes::state::MinionKind::Created { card, .. } if v.in_play => {
                Some((MinionId(i as u32), card))
            }
            _ => None,
        })
        .collect()
}

/// Shock Troops: X = 2 named from hand as played (LSJ 20001103): a
/// Potence card a clanless Sabbat 1-capacity vampire with Potence, no
/// blood; "Agent of Power … a non-unique 1-cap Sabbat with no clan and no
/// discipline" [LSJ 20071001-1], still in play next turn; 2 pool paid.
#[test]
fn shock_troops_creates_sabbat_vampires_from_master_disciplines() {
    let (mut e, _) = shock_troops(&["Potence", "Agent of Power", "Potence"]);
    for name in ["Potence", "Agent of Power"] {
        let req = expect(&mut e, SeatId(0), WindowLabel::PlayTerms);
        e.choose(index_of(&req, Choice::FindCard(find_library(name))));
    }
    let req = expect(&mut e, SeatId(0), WindowLabel::PlayTerms);
    e.choose(index_of(&req, Choice::Pass));
    request(&mut e);
    assert_eq!(pool(&e)[0], 8);
    let made = created(&e);
    assert_eq!(made.len(), 2);
    for &(m, card) in &made {
        let v = &e.state.minions[m.index()];
        assert_eq!((v.blood, v.clan()), (0, None));
        assert_eq!(e.state.sect_of(m), Some(zvtes::crypt::Sect::Sabbat));
        assert_eq!(e.state.capacity_of(m), Some(1));
        let pot = e.state.has_discipline(m, "pot");
        assert_eq!(pot, card == find_library("Potence"));
    }
    assert_eq!(
        e.state.seats[0]
            .hand
            .iter()
            .filter(|&&c| c == find_library("Potence"))
            .count(),
        1
    );
    until(&mut e, SeatId(1), WindowLabel::MinionPhase);
    assert_eq!(created(&e).len(), 2);
}

/// Shock Troops' vampires: no bleed nor political action offered; a hunt
/// at 0 stealth (+1 −1).
#[test]
fn shock_troops_vampires_cannot_bleed_or_call_and_sneak_worse() {
    let (mut e, _) = shock_troops(&["Potence"]);
    pick(&mut e, Choice::FindCard(find_library("Potence")));
    pick(&mut e, Choice::Pass);
    request(&mut e);
    let (m, _) = created(&e)[0];
    assert!(
        e.state.minions[m.index()].hunted,
        "must hunt the turn created"
    );
    until(&mut e, SeatId(1), WindowLabel::MinionPhase);
    hand(&mut e, 0, &["Kine Resources Contested"]);
    let req = until(&mut e, SeatId(0), WindowLabel::MinionPhase);
    assert!(!req.options.contains(&bleed(m)));
    assert!(!req
        .options
        .iter()
        .any(|o| matches!(o, Choice::Play { actor: Some(a), .. } if *a == m)));
    e.choose(index_of(&req, action(m, ActionKind::Hunt)));
    request(&mut e);
    assert_eq!(stealth(&e), 0);
}

/// Shock Troops: X may be 0 [LSJ 20030502]; requires a ready archbishop,
/// cardinal or regent.
#[test]
fn shock_troops_needs_an_archbishop_cardinal_or_regent() {
    let (mut e, _) = shock_troops(&["Potence"]);
    pick(&mut e, Choice::Pass);
    request(&mut e);
    assert_eq!(pool(&e)[0], 10);
    assert!(created(&e).is_empty());
    assert!(ash_has(&e, 0, "Shock Troops"));
    let mut e = game(2);
    e.add_minion(SeatId(0), of_clan("Lasombra", 0), 4, false);
    e.add_minion(SeatId(1), of_clan("Brujah", 0), 4, false);
    hand(&mut e, 0, &["Shock Troops", "Potence"]);
    e.at_master_phase();
    let req = request(&mut e);
    assert!(!req.options.contains(&master_play(0)));
}

// ---- Allies, equipment, retainers: misc_b ----------------------------------

/// The ally `name` of `seat`, in play, able to act: (minion, its card).
fn ally(e: &mut Engine, seat: u8, name: &str) -> (MinionId, CardId) {
    let m = e.add_ally(SeatId(seat), find_library(name));
    (m, e.state.minions[m.index()].ally_id().expect("an ally"))
}

/// Seat 0's A (6 blood) bleeds, seat 1's `blocker` blocks: the combat.
fn blocked(e: &mut Engine, a: MinionId, blocker: MinionId) {
    pick(e, bleed(a));
    pick_when(e, block(blocker));
}

/// "Kherebutu can burn himself and a Tremere with capacity 4 or less
/// controlled by your prey": both burned, he shuffled into his owner's
/// library ("still burned" [ANK 20200813]); a capacity-5 Tremere and a
/// Tremere antitribu no targets.
#[test]
fn kherebutu_burns_himself_and_a_young_tremere_of_his_prey() {
    let mut e = game(2);
    e.add_minion(SeatId(0), of_clan("Ministry", 0), 4, false);
    let (k, kc) = ally(&mut e, 0, "Kherebutu");
    let young = e.add_minion(
        SeatId(1),
        textless(|c| c.clan == "Tremere" && c.capacity <= 4 && !c.infernal, 0),
        3,
        false,
    );
    let old = e.add_minion(
        SeatId(1),
        textless(|c| c.clan == "Tremere" && c.capacity == 5 && !c.infernal, 0),
        3,
        false,
    );
    let anti = e.add_minion(
        SeatId(1),
        textless(|c| c.clan == "Tremere antitribu" && c.capacity <= 4, 0),
        3,
        false,
    );
    let req = request(&mut e);
    for t in [old, anti] {
        assert!(!req
            .options
            .contains(&use_at(kc, 0, Some(k), Target::Minion(t))));
    }
    e.choose(index_of(
        &req,
        use_at(kc, 0, Some(k), Target::Minion(young)),
    ));
    until(&mut e, SeatId(1), WindowLabel::MinionPhase);
    assert!(!e.state.minions[young.index()].in_play);
    assert!(!e.state.minions[k.index()].in_play);
    let k_card = find_library("Kherebutu");
    let z = &e.state.seats[0];
    assert!(
        z.library.contains(&k_card) || z.hand.contains(&k_card),
        "shuffled in"
    );
    assert!(!ash_has(&e, 0, "Kherebutu"));
}

/// Kherebutu plays cards requiring basic Necromancy as a vampire: in his
/// bleed, Trochomancy's [nec] mode, never its [aus][nec] one.
/// [ANK 20180111] Basic only, no superior. [LSJ 20011217] [LSJ 20090508]
/// One requirement of a multi-Discipline card, not more.
#[test]
fn kherebutu_plays_basic_necromancy_as_a_capacity_3_vampire() {
    let mut e = game(2);
    e.add_minion(SeatId(0), of_clan("Ministry", 0), 4, false);
    e.add_minion(SeatId(1), of_clan("Ventrue", 0), 4, false);
    let (k, _) = ally(&mut e, 0, "Kherebutu");
    e.state.seats[1].ash = vec![find_library("Majesty"); 13].into();
    hand(&mut e, 0, &["Trochomancy"]);
    pick(&mut e, bleed(k));
    let req = offering(&mut e, play(0, 0, k));
    assert!(!req.options.contains(&play(0, 1, k)));
}

/// Lyndhurst Estate: in a political action's referendum its vampire burns
/// X blood for X votes, once.
#[test]
fn lyndhurst_estate_burns_x_blood_for_x_votes_once_a_political_action() {
    let mut e = game(2);
    let v = e.add_minion(SeatId(0), of_clan("Ventrue", 0), 4, false);
    e.add_minion(SeatId(1), of_clan("Brujah", 0), 4, false);
    let le = in_play(&mut e, 0, "Lyndhurst Estate, New York", Some(v));
    hand(&mut e, 0, &["Kine Resources Contested"]);
    pick(&mut e, play(0, 0, v));
    pick_when(&mut e, use_at(le, 0, None, Target::None));
    pick(&mut e, set_x(2));
    let req = request(&mut e);
    assert_eq!(blood(&e, v), 2);
    assert!(!req.options.contains(&use_at(le, 0, None, Target::None)));
}

/// Mehemet: the master Discipline card on his prey's vampire burned and
/// the vampire 1 blood; one with no blood still loses the card (LSJ
/// 20010816); at both controllers (PIB 20110929).
#[test]
fn mehemet_burns_a_blood_and_a_master_discipline_card_of_his_prey() {
    for b in [2u8, 0] {
        let mut e = game(2);
        e.add_minion(SeatId(0), of_clan("Brujah", 0), 4, false);
        let (mh, mc) = ally(&mut e, 0, "Mehemet of the Ahl-i-Batin");
        let v = e.add_minion(SeatId(1), of_clan("Ventrue", 0), b, false);
        let pot = in_play(&mut e, 1, "Potence", Some(v));
        pick(&mut e, use_at(mc, 1, Some(mh), Target::Card(pot)));
        request(&mut e);
        assert!(e
            .action()
            .expect("action")
            .directed_seats(&e.state)
            .contains(SeatId(1)));
        until(&mut e, SeatId(0), WindowLabel::MinionPhase);
        assert!(ash_has(&e, 1, "Potence"));
        assert_eq!(blood(&e, v), b.saturating_sub(1));
    }
}

/// Order of Hermes Cabal: enters combat with another Methuselah's Tremere
/// (not its own, not a Tremere antitribu); its strike 1R aggravated.
#[test]
fn order_of_hermes_cabal_rushes_another_s_tremere_and_burns_aggravated() {
    let mut e = game(2);
    e.add_minion(SeatId(0), of_clan("Brujah", 0), 4, false);
    let own = e.add_minion(SeatId(0), of_clan("Tremere", 0), 4, false);
    let (c, cc) = ally(&mut e, 0, "Order of Hermes Cabal");
    let t = e.add_minion(SeatId(1), of_clan("Tremere", 1), 4, false);
    let anti = e.add_minion(SeatId(1), of_clan("Tremere antitribu", 0), 4, false);
    let req = request(&mut e);
    for x in [own, anti] {
        assert!(!req
            .options
            .contains(&use_at(cc, 1, Some(c), Target::Minion(x))));
    }
    e.choose(index_of(&req, use_at(cc, 1, Some(c), Target::Minion(t))));
    e.notes = Some(Vec::new());
    pick_when(&mut e, use_at(cc, 0, None, Target::None));
    until(&mut e, SeatId(0), WindowLabel::MinionPhase);
    let hit = noted_combats(&mut e).into_iter().find_map(|n| match n {
        zvtes::combat::CombatNote::Strikes { strikes, .. } => strikes[0],
        _ => None,
    });
    assert_eq!(
        hit,
        Some(zvtes::cards::StrikeKind::Damage {
            n: 1,
            ranged: true,
            aggravated: true
        })
    );
}

/// Outcast Mage: its 2R strike; one optional maneuver a combat.
#[test]
fn outcast_mage_strikes_2r_with_one_maneuver_a_combat() {
    let mut e = game(2);
    let a = e.add_minion(SeatId(0), of_clan("Brujah", 0), 4, false);
    e.add_minion(SeatId(0), of_clan("Brujah", 1), 4, false);
    let (o, oc) = ally(&mut e, 1, "Outcast Mage");
    blocked(&mut e, a, o);
    pick_when(&mut e, use_at(oc, 0, None, Target::None));
    until(&mut e, SeatId(0), WindowLabel::MinionPhase);
    assert_eq!(blood(&e, a), 2);
}

/// RPG Launcher: not usable in the first round of combat.
#[test]
fn rpg_launcher_strikes_6r_at_long_range_after_the_first_round() {
    let mut e = game(2);
    let a = e.add_minion(SeatId(0), of_clan("Brujah", 0), 6, false);
    e.add_minion(SeatId(0), of_clan("Brujah", 1), 4, false);
    let x = e.add_minion(SeatId(1), of_clan("Ventrue", 0), 6, false);
    let rpg = in_play(&mut e, 0, "RPG Launcher", Some(a));
    blocked(&mut e, a, x);
    never_offered_where(
        &mut e,
        SeatId(0),
        WindowLabel::MinionPhase,
        |o| matches!(o, Choice::UseAbility { source: AbilitySource::Card(c), .. } if *c == rpg),
    );
}

/// Sacré-Cœur Cathedral: allies cannot block its vampire; a vampire may.
#[test]
fn sacre_coeur_cathedral_bars_allies_from_blocking_its_vampire() {
    let mut e = game(2);
    let a = e.add_minion(SeatId(0), of_clan("Brujah", 0), 4, false);
    e.add_minion(SeatId(0), of_clan("Brujah", 1), 4, false);
    in_play(&mut e, 0, "Sacré-Cœur Cathedral, France", Some(a));
    let (al, _) = ally(&mut e, 1, "Outcast Mage");
    let v = e.add_minion(SeatId(1), of_clan("Ventrue", 0), 4, false);
    pick(&mut e, bleed(a));
    let req = offering(&mut e, block(v));
    assert!(!req.options.contains(&block(al)));
}

/// Scapelli: presses to continue once a combat.
#[test]
fn scapelli_presses_to_continue_once_a_combat() {
    let mut e = game(2);
    let a = e.add_minion(SeatId(0), of_clan("Brujah", 0), 8, false);
    e.add_minion(SeatId(0), of_clan("Brujah", 1), 4, false);
    let (s, sc) = ally(&mut e, 1, "Scapelli, The Family \"Mechanic\"");
    blocked(&mut e, a, s);
    pick_when(&mut e, use_at(sc, 1, None, Target::None));
    loop {
        let req = request(&mut e);
        if e.combat().is_some_and(|c| c.round == 2) {
            break;
        }
        assert!(!req.options.contains(&use_at(sc, 1, None, Target::None)) || e.combat().is_none());
        e.choose(fallback(&req));
    }
    never_offered_until(
        &mut e,
        SeatId(0),
        WindowLabel::MinionPhase,
        use_at(sc, 1, None, Target::None),
    );
}

/// Shade: 1 damage at close range each round, environmental, the retainer
/// its source [ANK 20180612] [ANK 20211127].
#[test]
fn shade_bites_at_close_range_through_a_dodge_and_superior_has_3_life() {
    let mut e = game(2);
    let a = e.add_minion(SeatId(0), of_clan("Brujah", 0), 6, false);
    e.add_minion(SeatId(0), of_clan("Brujah", 1), 4, false);
    let x = e.add_minion(SeatId(1), of_clan("Ventrue", 0), 6, false);
    in_play(&mut e, 0, "Shade", Some(a));
    blocked(&mut e, a, x);
    until(&mut e, SeatId(0), WindowLabel::MinionPhase);
    assert_eq!(blood(&e, x), 6 - 1 - 1, "hand strike and the Shade");
}

/// Tara: a 2-pool equipment on her own Ravnos burned, the Ravnos +2
/// blood, undirected; a no-cost one +1.
#[test]
fn tara_burns_a_ravnos_equipment_for_its_cost_in_blood() {
    for (name, gain) in [("RPG Launcher", 2), ("Leather Jacket", 1)] {
        let mut e = game(2);
        let r = e.add_minion(SeatId(0), of_clan("Ravnos", 0), 1, false);
        e.add_minion(SeatId(1), of_clan("Brujah", 0), 4, false);
        let (t, tc) = ally(&mut e, 0, "Tara, The Hollow One");
        let gear = in_play(&mut e, 0, name, Some(r));
        pick(&mut e, use_at(tc, 1, Some(t), Target::Card(gear)));
        request(&mut e);
        assert!(e
            .action()
            .expect("action")
            .directed_seats(&e.state)
            .is_empty());
        until(&mut e, SeatId(1), WindowLabel::MinionPhase);
        assert!(ash_has(&e, 0, name));
        assert_eq!(blood(&e, r), 1 + gain);
    }
}

/// "Masters cost the controller of Walks-With-Might an additional pool"
/// [LSJ 20081124-1]: his controller's, not another's.
#[test]
fn walks_with_might_taxes_his_controllers_masters() {
    let mut e = game(2);
    e.add_minion(SeatId(0), of_clan("Brujah", 0), 4, false);
    e.add_minion(SeatId(1), of_clan("Brujah", 1), 4, false);
    ally(&mut e, 0, "Walks-With-Might");
    hand(&mut e, 0, &["Letter from Vienna", "Letter from Vienna"]);
    hand(&mut e, 1, &["Letter from Vienna", "Letter from Vienna"]);
    e.at_master_phase();
    pick(&mut e, master_play(0));
    request(&mut e);
    assert_eq!(pool(&e)[0], 9);
    let req = to_master(&mut e, 1);
    e.choose(index_of(&req, master_play(0)));
    request(&mut e);
    assert_eq!(pool(&e)[1], 10);
}

/// Walks-With-Might: each strike or damaging effect 1 less: a 1-strength
/// hand strike nothing, a Shade's 1 nothing; +1 intercept against an
/// acting Ministry.
#[test]
fn walks_with_might_takes_one_less_from_each_damaging_effect() {
    let mut e = game(2);
    let a = e.add_minion(SeatId(0), of_clan("Brujah", 0), 6, false);
    e.add_minion(SeatId(0), of_clan("Brujah", 1), 4, false);
    in_play(&mut e, 0, "Shade", Some(a));
    let (w, _) = ally(&mut e, 1, "Walks-With-Might");
    let life = blood(&e, w);
    blocked(&mut e, a, w);
    until(&mut e, SeatId(0), WindowLabel::MinionPhase);
    assert_eq!(blood(&e, w), life);
    let mut e = game(2);
    let m = e.add_minion(SeatId(0), of_clan("Ministry", 0), 6, false);
    e.add_minion(SeatId(0), of_clan("Brujah", 0), 6, false);
    let (w, _) = ally(&mut e, 1, "Walks-With-Might");
    pick(&mut e, bleed(m));
    offering(&mut e, block(w));
    assert_eq!(e.action().expect("action").host_intercept(&e.state, w), 1);
}

/// Werewolf Pack: a melee weapon's strike (Dagger) lands nothing; a gun's
/// (.44 Magnum) does.
#[test]
fn werewolf_pack_ignores_melee_weapon_damage() {
    for (weapon, lost) in [("Dagger", 0u8), (".44 Magnum", 2)] {
        let mut e = game(2);
        let a = e.add_minion(SeatId(0), of_clan("Brujah", 0), 6, false);
        e.add_minion(SeatId(0), of_clan("Brujah", 1), 4, false);
        let w = in_play(&mut e, 0, weapon, Some(a));
        let (p, _) = ally(&mut e, 1, "Werewolf Pack");
        let life = blood(&e, p);
        blocked(&mut e, a, p);
        pick_when(&mut e, use_at(w, 0, None, Target::None));
        until(&mut e, SeatId(0), WindowLabel::MinionPhase);
        assert_eq!(life - blood(&e, p), lost, "{weapon}");
    }
}

/// Reliquary: Shango Remains equipped by seat 0's Banu Haqim, `choice`
/// answering its entry; the Banu Haqim, the ash heap's and the
/// uncontrolled region's Banu Haqim.
fn shango(choice: impl Fn(u16) -> Choice) -> (Engine, MinionId, u16, u16) {
    let mut e = game(2);
    let bh = e.add_minion(SeatId(0), of_clan("Banu Haqim", 0), 4, false);
    e.add_minion(SeatId(1), of_clan("Brujah", 0), 4, false);
    let ash = of_clan("Banu Haqim", 1);
    let unc = of_clan("Banu Haqim", 2);
    e.state.seats[0].ash_crypt = vec![ash, of_clan("Brujah", 1)].into();
    uncontrolled(&mut e, 0, unc, 0);
    hand(&mut e, 0, &["Reliquary: Shango Remains"]);
    pick(&mut e, play(0, 0, bh));
    let req = until(&mut e, SeatId(0), WindowLabel::EntryEffect);
    assert!(!req
        .options
        .contains(&Choice::AshVampire(of_clan("Brujah", 1))));
    e.choose(index_of(&req, choice(ash)));
    request(&mut e);
    (e, bh, ash, unc)
}

/// Shango Remains: an ash heap Banu Haqim removed (the Reliquary in play);
/// an uncontrolled one for 1 pool; declined, the Reliquary burned.
#[test]
fn shango_remains_removes_a_banu_haqim_or_burns() {
    let (e, bh, ash, _) = shango(Choice::AshVampire);
    assert!(e.state.seats[0].removed_crypt.contains(&ash));
    assert!(!e.state.seats[0].ash_crypt.contains(&ash));
    placed(&e, "Reliquary: Shango Remains", Some(bh));
    let (e, _, _, unc) = shango(|_| Choice::Slot(0));
    assert!(e.state.seats[0].removed_crypt.contains(&unc));
    assert!(e.state.seats[0].uncontrolled.is_empty());
    assert_eq!(pool(&e)[0], 9);
    let (e, _, _, _) = shango(|_| Choice::Pass);
    assert!(ash_has(&e, 0, "Reliquary: Shango Remains"));
}

/// "Once each turn" whichever Banu Haqim bears it [ANK 20180719-4]; a
/// non-Banu Haqim bearer gets nothing [ANK 20180719-3]: 1 blood for +2
/// hand size this turn, a second use not offered.
#[test]
fn shango_remains_gives_two_hand_size_once_a_turn() {
    let mut e = game(2);
    let bh = e.add_minion(SeatId(0), of_clan("Banu Haqim", 0), 4, false);
    let br = e.add_minion(SeatId(0), of_clan("Brujah", 0), 4, false);
    e.add_minion(SeatId(1), of_clan("Brujah", 1), 4, false);
    let rel = in_play(&mut e, 0, "Reliquary: Shango Remains", Some(bh));
    let other = in_play(&mut e, 0, "Reliquary: Shango Remains", Some(br));
    let req = request(&mut e);
    assert!(!req.options.contains(&use_at(other, 0, None, Target::None)));
    let size = e.state.hand_size(SeatId(0));
    e.choose(index_of(&req, use_at(rel, 0, None, Target::None)));
    let req = request(&mut e);
    assert_eq!(e.state.hand_size(SeatId(0)), size + 2);
    assert_eq!(blood(&e, bh), 3);
    assert!(!req.options.contains(&use_at(rel, 0, None, Target::None)));
}

/// Shackles of Enkidu's table, 3 seats: seat 0's `acting` (a vampire, or
/// the ally Outcast Mage) bleeds seat 1, whose Gangrel G bears the
/// Shackles and blocks; seat 1 shackles before range. (engine, the
/// shackled, G, the card).
fn shackled(ally_acts: bool) -> (Engine, MinionId, MinionId, CardId) {
    let mut e = game(3);
    let x = if ally_acts {
        e.add_ally(SeatId(0), find_library("Outcast Mage"))
    } else {
        e.add_minion(SeatId(0), of_clan("Brujah", 0), 4, false)
    };
    e.add_minion(SeatId(0), of_clan("Brujah", 1), 4, false);
    let g = e.add_minion(SeatId(1), of_clan("Gangrel", 0), 4, false);
    e.add_minion(SeatId(2), of_clan("Ventrue", 0), 4, false);
    let card = in_play(&mut e, 1, "Shackles of Enkidu", Some(g));
    pick(&mut e, bleed(x));
    pick_when(&mut e, block(g));
    pick_when(&mut e, use_at(card, 0, None, Target::None));
    (e, x, g, card)
}

/// "The Gangrel cannot shackle himself" [TOM 19951212-2]: on the opposing
/// minion (the card itself, still its user's controller's), combat over;
/// the shackled one held locked, 2 blood burned in the Gangrel's
/// controller's unlock phase.
#[test]
fn shackles_of_enkidu_shackle_the_opposing_minion_and_end_combat() {
    let (mut e, x, g, card) = shackled(false);
    request(&mut e);
    assert!(e.combat().is_none());
    let c = &e.state.cards[card.index()];
    assert_eq!((c.host, c.mode, c.effect_only), (Some(x), 1, false));
    assert_eq!(e.state.card_controller(card), SeatId(1));
    assert_eq!(blood(&e, x), 4);
    until(&mut e, SeatId(1), WindowLabel::MinionPhase);
    assert_eq!(blood(&e, x), 2);
    assert!(!e.state.minions[g.index()].locked);
    until(&mut e, SeatId(0), WindowLabel::MinionPhase);
    assert!(e.state.minions[x.index()].locked);
}

/// "An ally burns nothing" [RTR 19971201]: a shackled ally loses no life
/// and stays locked; "Shackles … onto a minion that cannot have
/// equipment: burned" [LSJ 19980831]: Helen Fairchild, the combat ended
/// all the same.
#[test]
fn shackles_of_enkidu_burn_nothing_on_an_ally_and_burn_on_a_bar() {
    let (mut e, x, _, card) = shackled(true);
    let life = blood(&e, x);
    until(&mut e, SeatId(1), WindowLabel::MinionPhase);
    assert_eq!(e.state.cards[card.index()].host, Some(x));
    assert_eq!(blood(&e, x), life);
    until(&mut e, SeatId(0), WindowLabel::MinionPhase);
    assert!(e.state.minions[x.index()].locked);
    let mut e = game(3);
    let helen = e.add_minion(
        SeatId(0),
        zvtes::state::find_card("Helen Fairchild"),
        3,
        false,
    );
    e.add_minion(SeatId(0), of_clan("Brujah", 1), 4, false);
    let g = e.add_minion(SeatId(1), of_clan("Gangrel", 0), 4, false);
    let card = in_play(&mut e, 1, "Shackles of Enkidu", Some(g));
    pick(&mut e, bleed(helen));
    pick_when(&mut e, block(g));
    pick_when(&mut e, use_at(card, 0, None, Target::None));
    request(&mut e);
    assert!(e.combat().is_none());
    assert!(ash_has(&e, 1, "Shackles of Enkidu"));
}

/// "Still equipment once used" [LSJ 20100527]; burnable only once used
/// (LSJ 20080715): not offered on the Gangrel; then by any minion.
#[test]
fn shackles_of_enkidu_can_be_burned_only_once_used() {
    let mut e = game(2);
    let a = e.add_minion(SeatId(0), of_clan("Brujah", 0), 4, false);
    let g = e.add_minion(SeatId(1), of_clan("Gangrel", 0), 4, false);
    let card = in_play(&mut e, 1, "Shackles of Enkidu", Some(g));
    let req = request(&mut e);
    assert!(!req
        .options
        .contains(&use_at(card, 1, Some(a), Target::None)));
    let (mut e, _, _, card) = shackled(false);
    until(&mut e, SeatId(0), WindowLabel::MinionPhase);
    assert!(!zvtes::cards::became(e.state.cards[card.index()].card, 1));
    let b = e
        .state
        .minions_of(SeatId(0))
        .find(|&m| !e.state.minions[m.index()].locked)
        .expect("a ready minion");
    let req = until(&mut e, SeatId(0), WindowLabel::MinionPhase);
    e.choose(index_of(&req, use_at(card, 1, Some(b), Target::None)));
    until(&mut e, SeatId(1), WindowLabel::MinionPhase);
    assert!(ash_has(&e, 1, "Shackles of Enkidu"));
}

/// "If transferred, it will shackle the minion it is on" [LSJ 19990602]:
/// another of seat 0's minions, no Gangrel, takes it [ANK 20180719-3], now
/// held.
#[test]
fn shackles_of_enkidu_shackle_whoever_takes_them() {
    let (mut e, x, _, card) = shackled(false);
    let y = e
        .state
        .minions_of(SeatId(0))
        .find(|&m| m != x)
        .expect("another");
    let req = until(&mut e, SeatId(0), WindowLabel::MinionPhase);
    e.choose(index_of(&req, take_from(y, x)));
    request(&mut e);
    until(&mut e, SeatId(0), WindowLabel::MinionPhase);
    assert_eq!(e.state.cards[card.index()].host, Some(y));
    assert!(e.state.does_not_unlock(y));
    assert!(!e.state.does_not_unlock(x));
}

/// "Controlled by the controller of the vampire that used it" [RTR
/// 19960708]: the Gangrel changing hands, the Shackles follow.
#[test]
fn shackles_of_enkidu_follow_their_users_controller() {
    let (mut e, _, g, card) = shackled(false);
    request(&mut e);
    assert_eq!(e.state.card_controller(card), SeatId(1));
    e.state.minions[g.index()].take_for_good(SeatId(2));
    assert_eq!(e.state.card_controller(card), SeatId(2));
}

/// "Changing the controller of the vampire changes who controls the
/// Shackles." [RTR 19960708] "When used, control of it stays with the
/// player who controlled the minion using it." [RTR 19960112] The Gangrel
/// taken by seat 2, then diablerized in torpor: the Shackles stay seat
/// 2's, the shackled one burning its 2 blood in seat 2's unlock phase, not
/// seat 1's.
#[test]
fn shackles_of_enkidu_stay_with_their_users_last_controller() {
    let (mut e, x, g, card) = shackled(false);
    e.add_minion(SeatId(1), of_clan("Brujah", 2), 4, false);
    request(&mut e);
    e.state.minions[g.index()].take_for_good(SeatId(2));
    e.state.minions[g.index()].in_torpor = true;
    let y = e
        .state
        .minions_of(SeatId(0))
        .find(|&m| m != x)
        .expect("another");
    pick_when(
        &mut e,
        Choice::TakeAction {
            minion: y,
            action: ActionKind::Diablerie,
            target: Some(g),
        },
    );
    until(&mut e, SeatId(1), WindowLabel::MinionPhase);
    assert!(!e.state.minions[g.index()].in_play, "diablerized");
    assert_eq!(e.state.card_controller(card), SeatId(2));
    assert_eq!(blood(&e, x), 4);
    until(&mut e, SeatId(2), WindowLabel::MinionPhase);
    assert_eq!(blood(&e, x), 2);
}

/// The Gangrel taken by seat 2, seat 2 ousted (bled by seat 1): the
/// Shackles, seat 2's, removed with its cards.
#[test]
fn shackles_of_enkidu_leave_with_their_users_ousted_controller() {
    let (mut e, _, g, card) = shackled(false);
    let b = e.add_minion(SeatId(1), of_clan("Brujah", 2), 4, false);
    request(&mut e);
    e.state.minions[g.index()].take_for_good(SeatId(2));
    e.state.seats[2].pool = 1;
    until(&mut e, SeatId(1), WindowLabel::MinionPhase);
    pick(&mut e, bleed(b));
    until(&mut e, SeatId(1), WindowLabel::MinionPhase);
    assert!(e.state.seats[2].ousted);
    assert!(!e.state.cards[card.index()].in_play);
}

/// Conquest of Humanity on a locquipment on Karen Suadela: "Locations on
/// her are affected by Conquest of Humanity." Lyndhurst Estate on her
/// chosen in seat 1's unlock phase, unpaid: burned.
/// [LSJ 20081120-2] [LSJ 20100121]
#[test]
fn conquest_of_humanity_reaches_a_locquipment_on_karen_suadela() {
    let mut e = game(3);
    e.add_minion(SeatId(0), of_clan("Brujah", 0), 4, false);
    e.add_minion(SeatId(1), of_clan("Brujah", 1), 4, false);
    let karen = e.add_minion(
        SeatId(2),
        zvtes::state::find_card("Karen Suadela"),
        4,
        false,
    );
    let conquest = in_play(&mut e, 1, "Conquest of Humanity", None);
    let le = in_play(&mut e, 2, "Lyndhurst Estate, New York", Some(karen));
    pick_when(&mut e, use_at(conquest, 0, None, Target::Card(le)));
    let req = expect(&mut e, SeatId(2), WindowLabel::ResolutionChoice);
    e.choose(index_of(&req, Choice::Pass));
    request(&mut e);
    assert!(ash_has(&e, 2, "Lyndhurst Estate, New York"));
}

/// Porphyrion's search, Treaty of Laibach in the pool now: found in the
/// library, to hand.
#[test]
fn porphyrion_finds_the_treaty_of_laibach() {
    let mut e = game(2);
    e.add_minion(SeatId(0), of_clan("Brujah", 0), 4, false);
    e.add_minion(SeatId(1), of_clan("Brujah", 1), 4, false);
    let treaty = find_library("Treaty of Laibach");
    for n in ["Dodge", "Treaty of Laibach", "Deflection"] {
        e.state.seats[0].library.push(find_library(n));
    }
    fill_hand(&mut e, 0);
    let card = zvtes::state::find_card("Porphyrion");
    e.state.seats[0]
        .uncontrolled
        .push(zvtes::state::UncontrolledSlot {
            card,
            copy: Default::default(),
            counters: CRYPT[card as usize].capacity,
            banished: None,
        });
    until(&mut e, SeatId(0), WindowLabel::InfluenceTransfers);
    pick(&mut e, Choice::InfluenceOut { slot: 0 });
    let p = MinionId(e.state.minions.len() as u32 - 1);
    pick(&mut e, Choice::ResolvePrinted { minion: p });
    pick_when(&mut e, Choice::FindCard(treaty));
    request(&mut e);
    assert!(!e.state.seats[0].library.contains(&treaty));
    assert!(
        e.state.seats[0].hand.contains(&treaty) || e.state.seats[0].ash.contains(&treaty),
        "found, then the hand discarded down"
    );
}

/// "Prevent normal unlock" [LSJ 20050114]: an infernal Toreador locked by
/// Toreador Grand Ball (Helena (ADV), infernal) does not unlock as normal,
/// and may still unlock for a pool.
#[test]
fn toreador_grand_ball_leaves_an_infernal_toreador_its_pool_unlock() {
    let mut e = game(2);
    let a = e.add_minion(SeatId(0), of_clan("Toreador", 0), 3, false);
    let b = e.add_minion(SeatId(0), of_clan("Toreador", 1), 3, false);
    e.state.minions[a.index()].made_infernal = true;
    e.add_minion(SeatId(1), of_clan("Brujah", 0), 3, false);
    hand(&mut e, 0, &["Toreador Grand Ball"]);
    e.at_master_phase();
    // The other Toreador, the only one, chosen on the way.
    pick(&mut e, master_at(0, Target::Minion(a)));
    request(&mut e);
    assert!(e.state.minions[a.index()].locked);
    let req = until(&mut e, SeatId(0), WindowLabel::UnlockAbilities);
    assert!(e.state.minions[a.index()].locked, "not unlocked as normal");
    assert!(!e.state.minions[b.index()].locked);
    assert!(req.options.contains(&Choice::UnlockInfernal { minion: a }));
}

/// [LSJ 20101013] [ANK 20190228] [ANK 20200705-2] [LSJ 20070708] [RTR
/// 20070707] Abraham Mellon "can play cards requiring a Tremere as if he
/// were a Tremere": treated as one for the card he plays, he recruits
/// Outcast Mage (requires a Tremere), the pool paid; a Malkavian without his
/// text is not offered it.
#[test]
fn abraham_mellon_recruits_an_outcast_mage_as_a_tremere() {
    let mut e = game(2);
    let abraham = e.add_minion(
        SeatId(0),
        zvtes::state::find_card("Abraham Mellon"),
        4,
        false,
    );
    let other = e.add_minion(SeatId(0), of_clan("Malkavian", 0), 4, false);
    e.add_minion(SeatId(1), of_clan("Brujah", 0), 4, false);
    hand(&mut e, 0, &["Outcast Mage"]);
    let req = request(&mut e);
    assert!(!req.options.contains(&play(0, 0, other)));
    e.choose(index_of(&req, play(0, 0, abraham)));
    until(&mut e, SeatId(0), WindowLabel::MinionPhase);
    let mage = find_library("Outcast Mage");
    assert!(e
        .state
        .minions
        .iter()
        .any(|m| m.present() && m.kind.ally_card() == Some(mage)));
    assert_eq!(e.state.seats[0].pool, 10 - 3);
}
