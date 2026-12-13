//! Boundary tests for card-text-vs-definition audit fixes (Layer 1 & Layer 2).

use zvtes::cards::{AbilitySource, Target};
use zvtes::crypt::{Sect, Title, CRYPT};
use zvtes::decision::{ActionKind, Choice, WindowLabel};
use zvtes::game::Engine;
use zvtes::ids::{MinionId, SeatId};
use zvtes::state::{find_library, UncontrolledSlot};

use crate::common;
use common::*;

fn start_combat(e: &mut Engine, atk: MinionId, def: MinionId) {
    until(e, SeatId(0), WindowLabel::MinionPhase);
    pick(e, bleed(atk));
    pick_when(e, block(def));
}

fn game(n: usize) -> Engine {
    let mut e = Engine::bare(n);
    for s in &mut e.state.seats {
        s.pool = 10;
    }
    e.state.turn = 4;
    e
}

#[track_caller]
fn find_crypt(name: &str) -> u16 {
    CRYPT
        .iter()
        .position(|c| c.name == name && !c.adv)
        .unwrap_or_else(|| panic!("no {name}")) as u16
}

#[track_caller]
fn textless(f: impl Fn(&zvtes::crypt::CryptCard) -> bool, nth: usize) -> u16 {
    fixture_vampire(|c| f(c) && c.title == Title::None, nth)
}

#[test]
fn curmudgeon_and_traditionalist_are_trifles() {
    for card_name in ["Curmudgeon", "Traditionalist"] {
        let mut e = game(2);
        let v = e.add_minion(SeatId(0), textless(|_| true, 0), 4, false);
        e.add_minion(SeatId(1), textless(|_| true, 1), 4, false);
        hand(&mut e, 0, &[card_name, "Blood Doll"]);
        e.state.seats[0].library.extend([find_library("Soak"); 6]);
        e.state.seats[1].library.extend([find_library("Soak"); 6]);
        let req = until(&mut e, SeatId(0), WindowLabel::MasterPhase);
        assert_eq!(e.state.seats[0].mpa, 1);
        let play_trifle = Choice::Play {
            card: 0,
            mode: 0,
            actor: None,
            target: Target::Minion(v),
        };
        assert!(req.options.contains(&play_trifle));
        pick(&mut e, play_trifle);
        // Trifle refunds 1 master phase action, so Blood Doll is playable right after.
        let req2 = expect(&mut e, SeatId(0), WindowLabel::MasterPhase);
        assert_eq!(e.state.seats[0].mpa, 1);
        assert!(
            req2.options.iter().any(|o| matches!(
                o,
                Choice::Play {
                    target: Target::Minion(_),
                    ..
                }
            )),
            "{card_name} should grant a bonus master phase action"
        );
    }
}

#[test]
fn two_wrongs_is_out_of_turn_trifle() {
    // 4-player table (0 -> 1 -> 2 -> 3 -> 0): Seat 0 bleeds Seat 1, Seat 1 deflects
    // to Seat 2 (Seat 0 is not Seat 2's predator), Seat 2 plays Two Wrongs out of turn.
    let mut e = game(4);
    let v0 = e.add_minion(SeatId(0), textless(|_| true, 0), 4, false);
    let v1 = e.add_minion(
        SeatId(1),
        fixture_vampire(
            |c| c.disciplines.iter().any(|&d| d == "dom" || d == "DOM"),
            0,
        ),
        5,
        false,
    );
    e.add_minion(SeatId(2), textless(|_| true, 2), 4, false);
    e.add_minion(SeatId(3), textless(|_| true, 3), 4, false);
    hand(&mut e, 1, &["Deflection"]);
    hand(&mut e, 2, &["Two Wrongs", "Blood Doll"]);
    for seat in &mut e.state.seats {
        seat.library.extend([find_library("Soak"); 8]);
    }
    until(&mut e, SeatId(0), WindowLabel::MinionPhase);
    pick(&mut e, bleed(v0));
    pick_when(
        &mut e,
        Choice::Play {
            card: 0,
            mode: 0,
            actor: Some(v1),
            target: Target::Seat(SeatId(2)),
        },
    );
    pick_when(&mut e, master_play(0));
    // Out-of-turn trifle refunds the master phase action consumed for the next turn.
    let req = until(&mut e, SeatId(2), WindowLabel::MasterPhase);
    assert_eq!(
        e.state.seats[2].mpa, 1,
        "Two Wrongs (out-of-turn trifle) must leave Seat 2 with 1 master phase action on its next turn"
    );
    assert!(!plays(&req).is_empty());
}

#[test]
fn unholy_radiance_usable_by_locked_reacting_laibon() {
    let mut e = game(2);
    let caller = e.add_minion(SeatId(0), textless(|_| true, 0), 5, false);
    let laibon = e.add_minion(
        SeatId(1),
        fixture_vampire(|c| c.sect == Some(Sect::Laibon), 0),
        5,
        false,
    );
    for _ in 0..3 {
        in_play(&mut e, 1, "Orun", Some(laibon));
    }
    e.state.minions[laibon.index()].locked = true;
    hand(&mut e, 0, &["Kine Resources Contested"]);
    hand(&mut e, 1, &["Unholy Radiance"]);
    for seat in &mut e.state.seats {
        seat.library.extend([find_library("Soak"); 6]);
    }
    until(&mut e, SeatId(0), WindowLabel::MinionPhase);
    pick(&mut e, play(0, 0, caller));
    let play_ur = play(0, 0, laibon);
    let req = offering(&mut e, play_ur);
    assert_eq!(req.seat, SeatId(1));
    assert_eq!(req.window, WindowLabel::ReferendumPolling);
    pick(&mut e, play_ur);
    // Cast the 4 votes gained by Unholy Radiance (for Seat 1's locked Laibon).
    let req2 = until(&mut e, SeatId(1), WindowLabel::ReferendumPolling);
    assert!(
        req2.options.contains(&Choice::CastVotes {
            minion: laibon,
            favor: false,
        }),
        "Unholy Radiance should grant castable votes to the locked reacting Laibon: {:?}",
        req2.options
    );
}

#[test]
fn new_blood_and_paulo_de_castille_gate_entry_on_own_influence_phase() {
    // 1. New Blood entering play outside its controller's influence phase (via
    // Soul Gem of Etrius) must NOT prompt ChooseCircle or draw a crypt card.
    {
        let mut e = game(2);
        let bearer = e.add_minion(SeatId(0), textless(|c| c.capacity >= 6, 0), 6, false);
        e.add_minion(SeatId(0), textless(|_| true, 1), 4, false);
        e.add_minion(SeatId(1), textless(|_| true, 2), 4, false);
        in_play(&mut e, 0, "Soul Gem of Etrius", Some(bearer));
        let nb = find_crypt("New Blood");
        let extra = textless(|_| true, 3);
        // Crypt top is popped from the back (`take_top` uses `pop`), so `nb` goes last.
        e.state.seats[0].crypt = vec![extra, nb].into();
        e.burn(bearer);
        assert!(
            e.state
                .minions
                .iter()
                .any(|m| m.owner == SeatId(0) && m.in_play && m.crypt_card() == Some(nb)),
            "Soul Gem of Etrius must bring New Blood into play"
        );
        never_offered_where(&mut e, SeatId(0), WindowLabel::MinionPhase, |o| {
            matches!(o, Choice::ChooseCircle(_))
        });
        assert_eq!(
            e.state.seats[0].uncontrolled.len(),
            0,
            "New Blood entering play outside influence phase must not draw from crypt"
        );
        assert_eq!(e.state.seats[0].crypt.len(), 1);
    }

    // 2. Paulo de Castille entering play outside its controller's influence phase
    // (via Soul Gem of Etrius) must NOT offer distributing blood to an uncontrolled Lasombra.
    {
        let mut e = game(2);
        let bearer = e.add_minion(SeatId(0), textless(|c| c.capacity >= 8, 0), 8, false);
        e.add_minion(SeatId(0), textless(|_| true, 1), 4, false);
        e.add_minion(SeatId(1), textless(|_| true, 2), 4, false);
        in_play(&mut e, 0, "Soul Gem of Etrius", Some(bearer));
        let paulo = find_crypt("Paulo de Castille");
        let las = textless(|c| c.clan == "Lasombra", 0);
        e.state.seats[0].crypt = vec![paulo].into();
        e.state.seats[0].uncontrolled.push(UncontrolledSlot {
            card: las,
            copy: Default::default(),
            counters: 1,
            banished: None,
        });
        e.burn(bearer);
        assert!(
            e.state
                .minions
                .iter()
                .any(|m| m.owner == SeatId(0) && m.in_play && m.crypt_card() == Some(paulo)),
            "Soul Gem of Etrius must bring Paulo de Castille into play"
        );
        never_offered_where(&mut e, SeatId(0), WindowLabel::MinionPhase, |o| {
            matches!(o, Choice::ChooseCard(_))
        });
        assert_eq!(
            e.state.seats[0].uncontrolled[0].counters, 1,
            "Paulo de Castille entering play outside influence phase must not distribute blood"
        );
    }
}

#[test]
fn ambrosio_unlocks_another_methuselahs_ready_lasombra() {
    let mut e = game(2);
    let ambrosio = e.add_minion(
        SeatId(0),
        find_crypt("Ambrosio Luis Monçada, Plenipotentiary"),
        10,
        false,
    );
    let other_las = e.add_minion(SeatId(1), textless(|c| c.clan == "Lasombra", 0), 5, false);
    e.state.minions[other_las.index()].locked = true;
    for seat in &mut e.state.seats {
        seat.library.extend([find_library("Soak"); 6]);
    }
    let req = until(&mut e, SeatId(0), WindowLabel::DiscardPhase);
    let unlock_other = Choice::UseAbility {
        source: AbilitySource::Vampire(ambrosio),
        ability: 0,
        actor: None,
        target: Target::Minion(other_las),
    };
    assert!(
        req.options.contains(&unlock_other),
        "Ambrosio must be allowed to unlock another Methuselah's locked ready Lasombra"
    );
    pick(&mut e, unlock_other);
    request(&mut e);
    assert!(!e.state.minions[other_las.index()].locked);
}

#[test]
fn robert_carter_and_living_manse_give_bleed_only_to_vampires() {
    let mut e = game(2);
    let vamp = e.add_minion(SeatId(0), textless(|_| true, 0), 5, false);
    let ally = e.add_ally(SeatId(0), find_library("Bima"));
    e.add_minion(SeatId(1), textless(|_| true, 1), 5, false);
    in_play(&mut e, 0, "Robert Carter", Some(ally));
    in_play(&mut e, 0, "Living Manse", Some(ally));
    assert_eq!(
        e.state.current_bleed(ally),
        1,
        "Ally hosting Robert Carter and Living Manse must not get their vampire-only bleed bonuses"
    );
    in_play(&mut e, 0, "Robert Carter", Some(vamp));
    in_play(&mut e, 0, "Living Manse", Some(vamp));
    assert_eq!(
        e.state.current_bleed(vamp),
        4,
        "Vampire hosting Robert Carter (+2) and Living Manse (+1) must bleed for 4"
    );
}

#[test]
fn powerbase_la_unlocks_other_methuselahs_anarch_and_silas_does_not_trigger_unlock() {
    // 1. Powerbase: Los Angeles can unlock another Methuselah's locked ready Anarch.
    {
        let mut e = game(2);
        e.add_minion(SeatId(0), textless(|_| true, 0), 4, false);
        let other_anarch = e.add_minion(
            SeatId(1),
            fixture_vampire(|c| c.sect == Some(Sect::Anarch), 0),
            4,
            false,
        );
        e.state.minions[other_anarch.index()].locked = true;
        hand(&mut e, 0, &["Soak", "Bait and Switch"]);
        let la = in_play(&mut e, 0, "Powerbase: Los Angeles", None);
        until(&mut e, SeatId(0), WindowLabel::DiscardPhase);
        pick(&mut e, ability(la.0, 0));
        pick(&mut e, Choice::Discard(0));
        let k = e.state.seats[0]
            .hand
            .iter()
            .position(|&c| c == find_library("Bait and Switch"))
            .unwrap() as u8;
        pick(&mut e, Choice::Discard(k));
        let req = expect(&mut e, SeatId(0), WindowLabel::ResolutionChoice);
        assert!(
            req.options.contains(&Choice::ChooseMinion(other_anarch)),
            "Powerbase: Los Angeles must offer another Methuselah's ready Anarch"
        );
        pick(&mut e, Choice::ChooseMinion(other_anarch));
        request(&mut e);
        assert!(!e.state.minions[other_anarch.index()].locked);
    }

    // 2. Silas's granted discard phase action must NOT trigger Powerbase: Los Angeles's Anarch unlock.
    {
        let mut e = game(2);
        let silas = e.add_minion(SeatId(0), find_crypt("Silas"), 5, false);
        let my_anarch = e.add_minion(
            SeatId(0),
            fixture_vampire(|c| c.sect == Some(Sect::Anarch), 0),
            4,
            false,
        );
        e.add_minion(SeatId(1), textless(|_| true, 1), 4, false);
        e.state.minions[my_anarch.index()].locked = true;
        hand(&mut e, 0, &["Soak", "Bait and Switch"]);
        for seat in &mut e.state.seats {
            seat.library.extend([find_library("Soak"); 6]);
        }
        until(&mut e, SeatId(0), WindowLabel::DiscardPhase);
        pick(
            &mut e,
            Choice::UseAbility {
                source: AbilitySource::Vampire(silas),
                ability: 0,
                actor: None,
                target: Target::None,
            },
        );
        assert_eq!(e.state.seats[0].dpa, 2);
        assert_eq!(e.state.seats[0].granted_dpa, 0);
        pick(&mut e, Choice::Discard(0));
        let k = e.state.seats[0]
            .hand
            .iter()
            .position(|&c| c == find_library("Bait and Switch"))
            .unwrap() as u8;
        pick(&mut e, Choice::Discard(k));
        let req = request(&mut e);
        assert_ne!(
            req.window,
            WindowLabel::ResolutionChoice,
            "Silas's granted discard phase action must not trigger Powerbase: Los Angeles's Anarch unlock"
        );
        assert!(e.state.minions[my_anarch.index()].locked);
    }
}

#[test]
fn powerbase_la_galarics_legacy_and_first_discard_unlock_edge_cases() {
    use zvtes::library::{Label, LIBRARY};
    use zvtes::state::Release;

    // 1. Every library card making a vampire Anarch carries Label::MakesAnarch.
    for name in [
        "Galaric's Legacy",
        "Red Question, The",
        "Field Training",
        "Chameleon",
        "Go Anarch",
        "Anarch Secession",
        "Seattle Committee",
        "Twilight Camp",
    ] {
        let card = find_library(name);
        assert!(
            LIBRARY[card as usize].labels.contains(&Label::MakesAnarch),
            "{name} must carry Label::MakesAnarch"
        );
    }

    // 2. Lock Powerbase: Los Angeles, then discard Galaric's Legacy FIRST:
    // unlocks a ready Anarch immediately, leaves 1 normal DPA, and a second
    // Anarch discard does not unlock a second Anarch.
    {
        let mut e = game(2);
        let a1 = e.add_minion(
            SeatId(0),
            fixture_vampire(|c| c.sect == Some(Sect::Anarch), 0),
            4,
            false,
        );
        let a2 = e.add_minion(
            SeatId(0),
            fixture_vampire(|c| c.sect == Some(Sect::Anarch), 1),
            4,
            false,
        );
        let other = e.add_minion(
            SeatId(1),
            fixture_vampire(|c| c.sect == Some(Sect::Anarch), 2),
            4,
            false,
        );
        e.state.minions[a1.index()].locked = true;
        e.state.minions[a2.index()].locked = true;
        e.state.minions[other.index()].locked = true;
        hand(&mut e, 0, &["Galaric's Legacy", "Bait and Switch"]);
        for seat in &mut e.state.seats {
            seat.library.extend([find_library("Soak"); 6]);
        }
        let la = in_play(&mut e, 0, "Powerbase: Los Angeles", None);
        until(&mut e, SeatId(0), WindowLabel::DiscardPhase);
        pick(&mut e, ability(la.0, 0));
        assert_eq!((e.state.seats[0].dpa, e.state.seats[0].granted_dpa), (2, 1));
        pick(&mut e, Choice::Discard(0));
        let req = expect(&mut e, SeatId(0), WindowLabel::ResolutionChoice);
        assert!(req.options.contains(&Choice::ChooseMinion(a1)));
        assert!(req.options.contains(&Choice::ChooseMinion(other)));
        pick(&mut e, Choice::ChooseMinion(a1));
        let req = expect(&mut e, SeatId(0), WindowLabel::DiscardPhase);
        assert!(!e.state.minions[a1.index()].locked);
        assert_eq!((e.state.seats[0].dpa, e.state.seats[0].granted_dpa), (1, 0));
        let k = e.state.seats[0]
            .hand
            .iter()
            .position(|&c| c == find_library("Bait and Switch"))
            .unwrap() as u8;
        assert!(req.options.contains(&Choice::Discard(k)));
        pick(&mut e, Choice::Discard(k));
        let next = request(&mut e);
        assert_ne!(
            next.window,
            WindowLabel::ResolutionChoice,
            "second discard uses normal DPA and must not unlock a second Anarch"
        );
        assert!(e.state.minions[a2.index()].locked);
    }

    // 3. Second-discard order, discard-before-lock order, and The Red Question
    // all trigger Powerbase: Los Angeles's unlock.
    for (first_card, lock_before_first, anarch_card) in [
        (Some("Soak"), true, "Galaric's Legacy"),
        (Some("Soak"), false, "Galaric's Legacy"),
        (None, true, "Red Question, The"),
    ] {
        let mut e = game(2);
        let a = e.add_minion(
            SeatId(0),
            fixture_vampire(|c| c.sect == Some(Sect::Anarch), 0),
            4,
            false,
        );
        e.add_minion(SeatId(1), textless(|_| true, 0), 4, false);
        e.state.minions[a.index()].locked = true;
        let cards = match first_card {
            Some(c) => vec![c, anarch_card],
            None => vec![anarch_card],
        };
        hand(&mut e, 0, &cards);
        for seat in &mut e.state.seats {
            seat.library.extend([find_library("Soak"); 6]);
        }
        let la = in_play(&mut e, 0, "Powerbase: Los Angeles", None);
        until(&mut e, SeatId(0), WindowLabel::DiscardPhase);
        if lock_before_first {
            pick(&mut e, ability(la.0, 0));
        }
        if first_card.is_some() {
            pick(&mut e, Choice::Discard(0));
        }
        if !lock_before_first {
            pick(&mut e, ability(la.0, 0));
        }
        let k = e.state.seats[0]
            .hand
            .iter()
            .position(|&c| c == find_library(anarch_card))
            .unwrap() as u8;
        pick(&mut e, Choice::Discard(k));
        let req = expect(&mut e, SeatId(0), WindowLabel::ResolutionChoice);
        assert!(req.options.contains(&Choice::ChooseMinion(a)));
        pick(&mut e, Choice::ChooseMinion(a));
        request(&mut e);
        assert!(!e.state.minions[a.index()].locked);
    }

    // 4. Replacement edge cases: Port Authority delays replacement to next
    // unlock phase and Visit from the Capuchin replaces with a counter burn,
    // yet first-discard Powerbase: Los Angeles still unlocks a ready Anarch.
    for delayed in [true, false] {
        let mut e = game(2);
        let a = e.add_minion(
            SeatId(0),
            fixture_vampire(|c| c.sect == Some(Sect::Anarch), 0),
            4,
            false,
        );
        e.add_minion(SeatId(1), textless(|_| true, 0), 4, false);
        e.state.minions[a.index()].locked = true;
        hand(&mut e, 0, &["Galaric's Legacy", "Soak"]);
        for seat in &mut e.state.seats {
            seat.library.extend([find_library("Soak"); 12]);
        }
        let la = in_play(&mut e, 0, "Powerbase: Los Angeles", None);
        let capuchin = if delayed {
            in_play(&mut e, 1, "Port Authority", None);
            None
        } else {
            let c = in_play(&mut e, 0, "Visit from the Capuchin", None);
            e.state.cards[c.index()].counters = 4;
            Some(c)
        };
        until(&mut e, SeatId(0), WindowLabel::DiscardPhase);
        pick(&mut e, ability(la.0, 0));
        let lib_before = e.state.seats[0].library.len();
        assert!(lib_before > 0);
        pick(&mut e, Choice::Discard(0));
        if delayed {
            assert_eq!(e.state.seats[0].held[Release::NextUnlockPhase], 1);
            assert_eq!(e.state.seats[0].library.len(), lib_before);
        } else {
            let c = capuchin.unwrap();
            assert_eq!(e.state.cards[c.index()].counters, 3);
            assert_eq!(e.state.seats[0].library.len(), lib_before);
        }
        let req = expect(&mut e, SeatId(0), WindowLabel::ResolutionChoice);
        assert!(req.options.contains(&Choice::ChooseMinion(a)));
        pick(&mut e, Choice::ChooseMinion(a));
        request(&mut e);
        assert!(!e.state.minions[a.index()].locked);
    }

    // 5. Toll edge cases: Camarilla Threat charges 1 pool; non-fatal still
    // unlocks a ready Anarch, fatal ousts without prompting UnlockAnarch.
    for start_pool in [5, 1] {
        let mut e = game(3);
        let a = e.add_minion(
            SeatId(0),
            fixture_vampire(|c| c.sect == Some(Sect::Anarch), 0),
            4,
            false,
        );
        e.add_minion(SeatId(1), textless(|_| true, 0), 4, false);
        e.add_minion(SeatId(2), textless(|_| true, 1), 4, false);
        e.state.minions[a.index()].locked = true;
        e.state.seats[0].pool = start_pool;
        hand(&mut e, 0, &["Galaric's Legacy", "Soak"]);
        for seat in &mut e.state.seats {
            seat.library.extend([find_library("Soak"); 12]);
        }
        let la = in_play(&mut e, 0, "Powerbase: Los Angeles", None);
        in_play(&mut e, 1, "Camarilla Threat", None);
        until(&mut e, SeatId(0), WindowLabel::DiscardPhase);
        pick(&mut e, ability(la.0, 0));
        pick(&mut e, Choice::Discard(0));
        if start_pool > 1 {
            assert_eq!(e.state.seats[0].pool, start_pool - 1);
            let req = expect(&mut e, SeatId(0), WindowLabel::ResolutionChoice);
            assert!(req.options.contains(&Choice::ChooseMinion(a)));
            pick(&mut e, Choice::ChooseMinion(a));
            request(&mut e);
            assert!(!e.state.minions[a.index()].locked);
        } else {
            request(&mut e);
            assert!(e.state.seats[0].ousted);
        }
    }

    // 6. Spending Powerbase: Los Angeles's granted DPA via an ability
    // (NSA Trio) must decrement granted_dpa so Silas's DPA cannot inherit it.
    {
        let mut e = game(2);
        let silas = e.add_minion(SeatId(0), find_crypt("Silas"), 5, false);
        let a = e.add_minion(
            SeatId(0),
            fixture_vampire(|c| c.sect == Some(Sect::Anarch), 0),
            4,
            false,
        );
        e.add_minion(SeatId(1), textless(|_| true, 0), 4, false);
        e.state.minions[a.index()].locked = true;
        hand(&mut e, 0, &["Soak", "Galaric's Legacy"]);
        for seat in &mut e.state.seats {
            seat.library.extend([find_library("Soak"); 6]);
        }
        let la = in_play(&mut e, 0, "Powerbase: Los Angeles", None);
        let nsa = in_play(&mut e, 1, "NSA Trio", None);
        until(&mut e, SeatId(0), WindowLabel::DiscardPhase);
        pick(&mut e, Choice::Discard(0));
        pick(&mut e, ability(la.0, 0));
        assert_eq!((e.state.seats[0].dpa, e.state.seats[0].granted_dpa), (1, 1));
        pick(&mut e, ability(nsa.0, 0));
        assert_eq!((e.state.seats[0].dpa, e.state.seats[0].granted_dpa), (0, 0));
        pick(
            &mut e,
            Choice::UseAbility {
                source: AbilitySource::Vampire(silas),
                ability: 0,
                actor: None,
                target: Target::None,
            },
        );
        assert_eq!((e.state.seats[0].dpa, e.state.seats[0].granted_dpa), (1, 0));
        let k = e.state.seats[0]
            .hand
            .iter()
            .position(|&c| c == find_library("Galaric's Legacy"))
            .unwrap() as u8;
        pick(&mut e, Choice::Discard(k));
        let req = request(&mut e);
        assert_ne!(
            req.window,
            WindowLabel::ResolutionChoice,
            "Silas's DPA must not inherit Powerbase: Los Angeles's already-spent granted_dpa"
        );
        assert!(e.state.minions[a.index()].locked);
    }
}

// [LSJ 20080812] No Confidence: "Is not a card requiring an Anarch."
#[test]
fn no_confidence_is_not_a_card_requiring_an_anarch() {
    use zvtes::library::{Label, LIBRARY};

    let nc = find_library("No Confidence");
    assert!(
        !LIBRARY[nc as usize].labels.contains(&Label::RequiresAnarch)
            && !LIBRARY[nc as usize].labels.contains(&Label::MakesAnarch),
        "No Confidence must not carry RequiresAnarch or MakesAnarch"
    );

    // Discarding No Confidence with Powerbase: Los Angeles must not unlock.
    {
        let mut e = game(2);
        let a = e.add_minion(
            SeatId(0),
            fixture_vampire(|c| c.sect == Some(Sect::Anarch), 0),
            4,
            false,
        );
        e.add_minion(SeatId(1), textless(|_| true, 0), 4, false);
        e.state.minions[a.index()].locked = true;
        hand(&mut e, 0, &["No Confidence"]);
        for seat in &mut e.state.seats {
            seat.library.extend([find_library("Soak"); 6]);
        }
        let la = in_play(&mut e, 0, "Powerbase: Los Angeles", None);
        until(&mut e, SeatId(0), WindowLabel::DiscardPhase);
        pick(&mut e, ability(la.0, 0));
        pick(&mut e, Choice::Discard(0));
        let req = request(&mut e);
        assert_ne!(req.window, WindowLabel::ResolutionChoice);
        assert!(e.state.minions[a.index()].locked);
    }

    // Garibaldi-Meucci Museum must not offer No Confidence from ash heap.
    {
        let mut e = game(2);
        e.add_minion(
            SeatId(0),
            fixture_vampire(|c| c.sect == Some(Sect::Anarch), 0),
            4,
            false,
        );
        e.add_minion(SeatId(1), textless(|_| true, 0), 4, false);
        hand(&mut e, 0, &["Soak"]);
        e.state.seats[0].ash.extend([nc]);
        for seat in &mut e.state.seats {
            seat.library.extend([find_library("Soak"); 6]);
        }
        let gmm = in_play(&mut e, 0, "Garibaldi-Meucci Museum", None);
        never_offered_until(
            &mut e,
            SeatId(0),
            WindowLabel::MinionPhase,
            ability(gmm.0, 0),
        );
    }
}

#[test]
fn wave1a_forced_awakening_and_embrace_reject_allies() {
    // 1. Forced Awakening: "Only usable by a locked vampire." Locked ally must not be offered it.
    {
        let mut e = game(2);
        let acting = e.add_minion(SeatId(0), textless(|_| true, 0), 4, false);
        let ally = e.add_ally(SeatId(1), find_library("Bima"));
        e.add_minion(SeatId(1), textless(|_| true, 1), 4, false);
        e.state.minions[ally.index()].locked = true;
        hand(&mut e, 1, &["Forced Awakening"]);
        for seat in &mut e.state.seats {
            seat.library.extend([find_library("Soak"); 6]);
        }
        until(&mut e, SeatId(0), WindowLabel::MinionPhase);
        pick(&mut e, bleed(acting));
        never_offered_where(
            &mut e,
            SeatId(1),
            WindowLabel::MinionPhase,
            |o| matches!(o, Choice::Play { actor: Some(m), .. } if *m == ally),
        );
    }

    // 2. The Embrace: "Requires a non-sterile vampire." Even with The Shard, London + Edge
    // reducing blood cost to 0, an ally must not be offered The Embrace (prevented a panic).
    {
        let mut e = game(2);
        let ally = e.add_ally(SeatId(0), find_library("Bima"));
        e.add_minion(SeatId(0), textless(|_| true, 0), 4, false);
        e.add_minion(SeatId(1), textless(|_| true, 1), 4, false);
        in_play(&mut e, 0, "Shard, London, The", None);
        e.state.seats[0].has_edge = true;
        hand(&mut e, 0, &["Embrace, The"]);
        let req = until(&mut e, SeatId(0), WindowLabel::MinionPhase);
        assert!(
            !req.options
                .iter()
                .any(|o| matches!(o, Choice::Play { actor: Some(m), .. } if *m == ally)),
            "Ally must not be offered The Embrace even with The Shard, London"
        );
    }
}

#[test]
fn wave1a_kindred_spirits_zero_bleed_grants_no_pool() {
    // Both [dem] and [DEM] reduced to 0 (Telepathic Counter, Visions of
    // Zapathasura [obf][pre] and [OBF][PRE]) must pay 0 pool; an unreduced
    // bleed (>= 1) must pay exactly 1 pool (never 2).
    for (mode, reaction, r_mode, discs) in [
        (0u8, "Telepathic Counter", 0u8, &["aus"][..]),
        (1, "Visions of Zapathasura", 0, &["obf", "pre"][..]),
        (
            1,
            "Visions of Zapathasura",
            1,
            &["obf", "obf", "pre", "pre"][..],
        ),
    ] {
        let mut e = game(2);
        let actor = e.add_minion(SeatId(0), textless(|_| true, 0), 5, false);
        e.state.minions[actor.index()].gained_levels = vec!["dem", "dem"];
        let reactor = e.add_minion(SeatId(1), textless(|_| true, 1), 5, false);
        e.state.minions[reactor.index()].gained_levels = discs.to_vec();
        hand(&mut e, 0, &["Kindred Spirits"]);
        hand(&mut e, 1, &[reaction]);
        for seat in &mut e.state.seats {
            seat.library.extend([find_library("Soak"); 6]);
        }
        until(&mut e, SeatId(0), WindowLabel::MinionPhase);
        let before = e.state.seats[0].pool;
        pick(
            &mut e,
            Choice::Play {
                card: 0,
                mode,
                actor: Some(actor),
                target: Target::Seat(SeatId(1)),
            },
        );
        pick_when(&mut e, play(0, r_mode, reactor));
        until(&mut e, SeatId(1), WindowLabel::MinionPhase);
        assert_eq!(
            e.state.seats[0].pool, before,
            "Kindred Spirits mode {mode} reduced to 0 by {reaction} mode {r_mode} must pay 0 pool"
        );
    }

    for (mode, expected_bleed) in [(0u8, 1), (1, 2)] {
        let mut e = game(2);
        let actor = e.add_minion(SeatId(0), textless(|_| true, 0), 5, false);
        e.state.minions[actor.index()].gained_levels = vec!["dem", "dem"];
        e.add_minion(SeatId(1), textless(|_| true, 1), 5, false);
        hand(&mut e, 0, &["Kindred Spirits"]);
        for seat in &mut e.state.seats {
            seat.library.extend([find_library("Soak"); 6]);
        }
        until(&mut e, SeatId(0), WindowLabel::MinionPhase);
        let (before0, before1) = (e.state.seats[0].pool, e.state.seats[1].pool);
        pick(
            &mut e,
            Choice::Play {
                card: 0,
                mode,
                actor: Some(actor),
                target: Target::Seat(SeatId(1)),
            },
        );
        until(&mut e, SeatId(1), WindowLabel::MinionPhase);
        assert_eq!(
            e.state.seats[1].pool,
            before1 - expected_bleed,
            "Kindred Spirits mode {mode} bleed amount"
        );
        assert_eq!(
            e.state.seats[0].pool,
            before0 + 1,
            "Kindred Spirits mode {mode} (>= 1 bleed) must pay exactly 1 pool"
        );
    }
}

#[test]
fn wave1a_i_am_legion_action_success_and_social_charm_the_rising() {
    // I am Legion [DAI][OBF] ("if this action is successful"): still pays 1
    // pool on an unblocked bleed reduced to 0 by Visions of Zapathasura.
    let mut e = game(2);
    let actor = e.add_minion(SeatId(0), textless(|_| true, 0), 5, false);
    e.state.minions[actor.index()].gained_levels = vec!["dai", "dai", "obf", "obf"];
    let reactor = e.add_minion(SeatId(1), textless(|_| true, 1), 5, false);
    e.state.minions[reactor.index()].gained_levels = vec!["obf", "obf", "pre", "pre"];
    hand(&mut e, 0, &["I am Legion"]);
    hand(&mut e, 1, &["Visions of Zapathasura"]);
    for seat in &mut e.state.seats {
        seat.library.extend([find_library("Soak"); 6]);
    }
    until(&mut e, SeatId(0), WindowLabel::MinionPhase);
    let before = e.state.seats[0].pool;
    pick(&mut e, bleed(actor));
    pick_when(&mut e, play(0, 3, actor));
    pick_when(&mut e, play(0, 1, reactor));
    until(&mut e, SeatId(1), WindowLabel::MinionPhase);
    assert_eq!(
        e.state.seats[0].pool,
        before + 1,
        "I am Legion pays on action success even when the bleed is reduced to 0"
    );

    // Social Charm [PRE] and Legal Manipulations [PRE] share IfBleedSuccessful
    // with Kindred Spirits: under The Rising (LSJ 20100206-2), bleed pool
    // comes before the Edge, so a seat without Edge or VP gains 0 pool.
    for card in ["Social Charm", "Legal Manipulations"] {
        let mut e = game(2);
        let a = e.add_minion(SeatId(0), textless(|_| true, 0), 5, false);
        e.state.minions[a.index()].gained_levels = vec!["pre", "pre"];
        e.add_minion(SeatId(0), textless(|_| true, 1), 4, false);
        e.add_minion(SeatId(1), textless(|_| true, 2), 4, false);
        in_play(&mut e, 1, "Rising, The", None);
        hand(&mut e, 0, &[card]);
        until(&mut e, SeatId(0), WindowLabel::MinionPhase);
        let before0 = e.state.seats[0].pool;
        pick(&mut e, play(0, 1, a));
        until(&mut e, SeatId(0), WindowLabel::MinionPhase);
        assert!(e.state.seats[0].has_edge, "{card} takes the Edge");
        assert_eq!(
            e.state.seats[0].pool, before0,
            "{card} pool comes before Edge under The Rising (LSJ 20100206-2)"
        );
    }
}

#[test]
fn wave1a_anarch_free_press_locks_on_other_methuselahs_anarch_hunt() {
    let mut e = game(2);
    let other_anarch = e.add_minion(
        SeatId(0),
        fixture_vampire(|c| c.sect == Some(Sect::Anarch) && c.capacity >= 5, 0),
        3,
        false,
    );
    e.add_minion(SeatId(1), textless(|_| true, 0), 4, false);
    let afp = in_play(&mut e, 1, "Anarch Free Press, The", None);
    for seat in &mut e.state.seats {
        seat.library.extend([find_library("Soak"); 6]);
    }
    until(&mut e, SeatId(0), WindowLabel::MinionPhase);
    pick(
        &mut e,
        action(other_anarch, zvtes::decision::ActionKind::Hunt),
    );
    // Seat 1 (controlling The Anarch Free Press) must be offered locking it to feed Seat 0's Anarch.
    pick_when(&mut e, ability(afp.0, 1));
    request(&mut e);
    assert!(e.state.cards[afp.0 as usize].locked);
    assert_eq!(
        blood(&e, other_anarch),
        5,
        "3 + 1 hunt + 1 Anarch Free Press"
    );
}

#[test]
fn wave1a_telepathic_vote_counting_abbot_crypts_sons_saulot_and_alamut() {
    // 1. Telepathic Vote Counting [AUS]: must not target an ally.
    {
        let mut e = game(2);
        let caller = e.add_minion(SeatId(0), vampire_with("AUS", 0), 6, false);
        let ally = e.add_ally(SeatId(1), find_library("Bima"));
        e.add_minion(SeatId(1), textless(|_| true, 0), 4, false);
        hand(
            &mut e,
            0,
            &["Kine Resources Contested", "Telepathic Vote Counting"],
        );
        for seat in &mut e.state.seats {
            seat.library.extend([find_library("Soak"); 6]);
        }
        until(&mut e, SeatId(0), WindowLabel::MinionPhase);
        pick(&mut e, play(0, 0, caller));
        to_referendum(&mut e);
        let req = request(&mut e);
        assert!(
            !req.options.iter().any(|o| matches!(
                o,
                Choice::Play {
                    target: Target::Minion(m),
                    ..
                } if *m == ally
            )),
            "Telepathic Vote Counting [AUS] must not offer targeting an ally"
        );
    }

    // 2. Abbot: bearer losing Sabbat sect loses the +1 intercept.
    {
        let mut e = game(2);
        let attacker = e.add_minion(SeatId(0), textless(|_| true, 0), 4, false);
        let sabbat = e.add_minion(
            SeatId(1),
            fixture_vampire(|c| c.sect == Some(Sect::Sabbat), 0),
            4,
            false,
        );
        in_play(&mut e, 1, "Abbot", Some(sabbat));
        e.state.minions[sabbat.index()].sect_override = Some(Sect::Camarilla);
        until(&mut e, SeatId(0), WindowLabel::MinionPhase);
        pick(&mut e, bleed(attacker));
        pick_when(&mut e, block(sabbat));
        assert_eq!(
            e.action().expect("action").attempt_intercept(&e.state),
            0,
            "Non-Sabbat bearer of Abbot must not get +1 intercept"
        );
    }

    // 3. Alamut: torpid controlled vampire stays a legal target (D28 / legal no-op).
    {
        let mut e = game(2);
        let caller = e.add_minion(SeatId(0), textless(|_| true, 0), 4, false);
        let torpid = e.add_minion(SeatId(0), textless(|_| true, 1), 4, true);
        e.add_minion(SeatId(1), textless(|_| true, 2), 4, false);
        let al = in_play(&mut e, 0, "Alamut", None);
        e.state.cards[al.index()].counters = 2;
        hand(&mut e, 0, &["Kine Resources Contested"]);
        until(&mut e, SeatId(0), WindowLabel::MinionPhase);
        pick(&mut e, play(0, 0, caller));
        let use_torpid = Choice::UseAbility {
            source: AbilitySource::Card(al),
            ability: 0,
            actor: None,
            target: Target::Minion(torpid),
        };
        let req = offering(&mut e, use_torpid);
        assert_eq!(req.window, WindowLabel::ReferendumPolling);
    }

    // 4. Saulot's Guiding Wisdom: torpid vampire is a legal Abstain target.
    {
        let mut e = game(2);
        let caller = e.add_minion(SeatId(0), textless(|_| true, 0), 5, false);
        let salubri = e.add_minion(SeatId(0), textless(|c| c.clan == "Salubri", 0), 5, false);
        let torpid = e.add_minion(SeatId(1), textless(|_| true, 1), 4, true);
        let sgw = in_play(&mut e, 0, "Saulot's Guiding Wisdom", Some(salubri));
        hand(&mut e, 0, &["Kine Resources Contested"]);
        until(&mut e, SeatId(0), WindowLabel::MinionPhase);
        pick(&mut e, play(0, 0, caller));
        let abstain_torpid = Choice::UseAbility {
            source: AbilitySource::Card(sgw),
            ability: 0,
            actor: None,
            target: Target::Minion(torpid),
        };
        let req = offering(&mut e, abstain_torpid);
        assert_eq!(req.window, WindowLabel::ReferendumPolling);
    }

    // 5. Crypt's Sons: non-Anarch bearer cannot use its continue-unblocked ability; Anarch bearer can.
    {
        let mut e = game(2);
        let non_anarch = e.add_minion(
            SeatId(0),
            fixture_vampire(|c| c.sect == Some(Sect::Camarilla), 0),
            5,
            false,
        );
        let defender = e.add_minion(SeatId(1), textless(|_| true, 0), 5, false);
        let cs = in_play(&mut e, 0, "Crypt's Sons", Some(non_anarch));
        e.state.cards[cs.index()].counters = 3;
        start_combat(&mut e, non_anarch, defender);
        never_offered_where(
            &mut e,
            SeatId(1),
            WindowLabel::MinionPhase,
            |o| matches!(o, Choice::UseAbility { source: AbilitySource::Card(id), .. } if *id == cs),
        );
    }
    {
        let mut e = game(2);
        let anarch = e.add_minion(
            SeatId(0),
            fixture_vampire(|c| c.sect == Some(Sect::Anarch), 0),
            5,
            false,
        );
        let defender = e.add_minion(SeatId(1), textless(|_| true, 0), 5, false);
        let cs = in_play(&mut e, 0, "Crypt's Sons", Some(anarch));
        e.state.cards[cs.index()].counters = 3;
        start_combat(&mut e, anarch, defender);
        let req = until(&mut e, SeatId(0), WindowLabel::ActionBlocked);
        assert!(
            !uses(&req, cs.0).is_empty(),
            "Anarch bearer must be offered Crypt's Sons' continue-unblocked ability"
        );
    }
}

#[test]
fn wave1a_blood_tears_carvers_hostage_and_powerbase_luanda() {
    // 1. Blood Tears of Kephran: ally bearer cannot burn it for blood/life.
    {
        let mut e = game(2);
        let ally = e.add_ally(SeatId(0), find_library("Bima"));
        e.add_minion(SeatId(0), textless(|_| true, 1), 4, false);
        e.add_minion(SeatId(1), textless(|_| true, 0), 4, false);
        let bt = in_play(&mut e, 0, "Blood Tears of Kephran", Some(ally));
        let req = until(&mut e, SeatId(0), WindowLabel::MinionPhase);
        assert!(
            uses(&req, bt.0).is_empty(),
            "Ally bearing Blood Tears of Kephran must not be offered its vampire-only ability"
        );
    }

    // 2. Carver's hostage vampire cannot play Rapid Healing to leave torpor.
    {
        let mut e = game(2);
        let torpid = e.add_minion(SeatId(0), vampire_with("for", 0), 4, true);
        in_play(&mut e, 1, "Carver's Meat Packing and Storage", None);
        e.state.minions[torpid.index()].hostage = 1;
        e.add_minion(SeatId(0), textless(|_| true, 0), 4, false);
        e.add_minion(SeatId(1), textless(|_| true, 1), 4, false);
        hand(&mut e, 0, &["Rapid Healing"]);
        let req = until(&mut e, SeatId(0), WindowLabel::MinionPhase);
        assert!(
            !req.options
                .iter()
                .any(|o| matches!(o, Choice::Play { actor: Some(m), .. } if *m == torpid)),
            "Hostage vampire must not be offered Rapid Healing to leave torpor"
        );
    }

    // 3. Powerbase: Luanda clears its chosen vampire at end of turn.
    {
        let mut e = game(2);
        let v = e.add_minion(SeatId(0), textless(|_| true, 0), 5, false);
        e.add_minion(SeatId(1), textless(|_| true, 1), 5, false);
        for seat in &mut e.state.seats {
            seat.library.extend([find_library("Soak"); 6]);
        }
        let luanda = in_play(&mut e, 0, "Powerbase: Luanda", None);
        until(&mut e, SeatId(0), WindowLabel::MasterPhase);
        pick(
            &mut e,
            Choice::UseAbility {
                source: AbilitySource::Card(luanda),
                ability: 0,
                actor: None,
                target: Target::Minion(v),
            },
        );
        assert_eq!(e.state.cards[luanda.index()].chosen, vec![v]);
        until(&mut e, SeatId(1), WindowLabel::MinionPhase);
        assert!(
            e.state.cards[luanda.index()].chosen.is_empty(),
            "Powerbase: Luanda must clear chosen vampire at end of turn"
        );
    }
}

#[test]
fn wave1c_opikun_zizi_grimgroth_marcellus_and_maldavis() {
    // 1. Zizi unlocked in torpor with ready Viri can lock to unlock another circle Blood Brother.
    {
        let mut e = game(2);
        let zizi = e.add_minion(SeatId(0), find_crypt("Zizi"), 3, true);
        let viri = e.add_minion(SeatId(0), find_crypt("Viri"), 3, false);
        e.state.minions[viri.index()].locked = true;
        e.add_minion(SeatId(0), textless(|_| true, 1), 4, false);
        e.add_minion(SeatId(1), textless(|_| true, 0), 4, false);
        let req = until(&mut e, SeatId(0), WindowLabel::MinionPhase);
        let zizi_use = Choice::UseAbility {
            source: AbilitySource::Vampire(zizi),
            ability: 0,
            actor: None,
            target: Target::Minion(viri),
        };
        assert!(
            req.options.contains(&zizi_use),
            "Unlocked Zizi in torpor with ready Viri must be offered her unlock ability"
        );
    }

    // 2. Grimgroth changed away from Tremere no longer gets his own -2 pool mage ally discount.
    {
        let mut e = game(2);
        let grim = e.add_minion(SeatId(0), find_crypt("Grimgroth"), 10, false);
        e.add_minion(SeatId(1), textless(|_| true, 0), 4, false);
        for seat in &mut e.state.seats {
            seat.library.extend([find_library("Soak"); 6]);
        }
        hand(&mut e, 0, &["Thadius Zho"]);
        // While Tremere: Thadius Zho (3-pool Mage ally) discounted by 2 -> playable at 1 pool.
        e.state.seats[0].pool = 1;
        let req = until(&mut e, SeatId(0), WindowLabel::MinionPhase);
        assert!(req.options.contains(&play(0, 0, grim)));
        // Change Grimgroth's clan away from Tremere -> no longer discounted!
        e.state.minions[grim.index()]
            .clan_overrides
            .0
            .push(("Brujah", zvtes::state::CardId(u32::MAX)));
        until(&mut e, SeatId(1), WindowLabel::MinionPhase);
        let req2 = until(&mut e, SeatId(0), WindowLabel::MinionPhase);
        assert!(
            !req2.options.contains(&play(0, 0, grim)),
            "Non-Tremere Grimgroth must not get the Tremere mage ally discount"
        );
    }

    // 3. Opikun: ally bleeding prey cannot burn Opikun's blood for +1 stealth.
    {
        let mut e = game(2);
        let opikun = e.add_minion(SeatId(0), find_crypt("Opikun"), 6, false);
        let ally = e.add_ally(SeatId(0), find_library("Political Ally"));
        e.state.minions[ally.index()].entered_at = 0;
        e.add_minion(SeatId(1), textless(|_| true, 0), 4, false);
        until(&mut e, SeatId(0), WindowLabel::MinionPhase);
        pick(&mut e, bleed(ally));
        let req = request(&mut e);
        assert!(
            !req.options.iter().any(|o| matches!(
                o,
                Choice::UseAbility {
                    source: AbilitySource::Vampire(v),
                    ..
                } if *v == opikun
            )),
            "Opikun must not offer +1 stealth on an ally's bleed"
        );
    }

    // 4. Marcellus: pays +1 blood himself when calling a political action as a Nosferatu.
    {
        let mut e = game(2);
        let marc = e.add_minion(SeatId(0), find_crypt("Marcellus"), 3, false);
        e.state.minions[marc.index()]
            .clan_overrides
            .0
            .push(("Nosferatu", zvtes::state::CardId(u32::MAX)));
        e.add_minion(SeatId(1), textless(|_| true, 0), 4, false);
        for seat in &mut e.state.seats {
            seat.library.extend([find_library("Soak"); 6]);
        }
        hand(&mut e, 0, &["Kine Resources Contested"]);
        until(&mut e, SeatId(0), WindowLabel::MinionPhase);
        pick(&mut e, play(0, 0, marc));
        to_referendum(&mut e);
        assert_eq!(
            blood(&e, marc),
            2,
            "Nosferatu Marcellus must pay his own +1 blood political surcharge (3 -> 2)"
        );
    }

    // 5. Maldavis (adv): gets +1 vote herself in a referendum she calls if she has Primogen.
    {
        let mut e = game(2);
        let mal_adv = CRYPT
            .iter()
            .position(|c| c.name == "Maldavis" && c.adv)
            .expect("Maldavis adv") as u16;
        let mal = e.add_minion(SeatId(0), mal_adv, 5, false);
        e.state.minions[mal.index()].sect_override = Some(Sect::Camarilla);
        e.state.minions[mal.index()].granted_title = Some(Title::Primogen);
        e.add_minion(SeatId(1), textless(|_| true, 0), 4, false);
        for seat in &mut e.state.seats {
            seat.library.extend([find_library("Soak"); 6]);
        }
        hand(&mut e, 0, &["Kine Resources Contested"]);
        until(&mut e, SeatId(0), WindowLabel::MinionPhase);
        pick(&mut e, play(0, 0, mal));
        to_referendum(&mut e);
        assert_eq!(
            e.referendum().expect("ref").votes_of(&e.state, mal),
            2,
            "Primogen Maldavis (adv) must get +1 vote in her own referendum (1 Primogen + 1 printed = 2)"
        );
    }
}

#[test]
fn wave1b_restricted_vitae_louvre_faerie_wards_razor_bat_and_textbook() {
    // 1. Restricted Vitae hunt action has 0 base stealth (not +1).
    {
        let mut e = game(2);
        let starving = e.add_minion(SeatId(0), textless(|c| c.capacity >= 6, 0), 0, false);
        let prey_v = e.add_minion(SeatId(1), textless(|c| c.capacity <= 4, 0), 4, false);
        let rv = in_play(&mut e, 0, "Restricted Vitae", None);
        until(&mut e, SeatId(0), WindowLabel::MinionPhase);
        pick(
            &mut e,
            Choice::UseAbility {
                source: AbilitySource::Card(rv),
                ability: 0,
                actor: Some(starving),
                target: Target::Minion(prey_v),
            },
        );
        assert_eq!(
            e.action().expect("action").stealth(&e.state),
            0,
            "Restricted Vitae's directed hunt action must have 0 base stealth"
        );
    }

    // 2. The Louvre, Paris can lock a Toreador in torpor.
    {
        let mut e = game(2);
        e.add_minion(SeatId(0), textless(|_| true, 0), 4, false);
        let torpid_tor = e.add_minion(SeatId(1), textless(|c| c.clan == "Toreador", 0), 4, true);
        let louvre = in_play(&mut e, 0, "Louvre, Paris, The", None);
        let req = until(&mut e, SeatId(0), WindowLabel::MinionPhase);
        let lock_tor = Choice::UseAbility {
            source: AbilitySource::Card(louvre),
            ability: 0,
            actor: None,
            target: Target::Minion(torpid_tor),
        };
        assert!(
            req.options.contains(&lock_tor),
            "The Louvre must allow locking an unlocked Toreador in torpor"
        );
    }

    // 3. Faerie Wards [myt] is NOT usable by a locked unwoken vampire.
    {
        let mut e = game(2);
        let acting = e.add_minion(SeatId(0), textless(|c| c.capacity <= 4, 0), 4, false);
        let locked_myt = e.add_minion(SeatId(1), textless(|c| c.capacity >= 6, 0), 6, false);
        e.state.minions[locked_myt.index()]
            .gained_levels
            .push("myt");
        e.state.minions[locked_myt.index()].locked = true;
        e.add_minion(SeatId(1), textless(|_| true, 2), 4, false);
        hand(&mut e, 1, &["Faerie Wards"]);
        until(&mut e, SeatId(0), WindowLabel::MinionPhase);
        pick(&mut e, bleed(acting));
        never_offered_where(
            &mut e,
            SeatId(1),
            WindowLabel::MinionPhase,
            |o| matches!(o, Choice::Play { actor: Some(m), mode, .. } if *m == locked_myt && *mode >= 1),
        );
    }

    // 4. Razor Bat deals 0 retainer damage on a non-Gargoyle bearer, 1 on a Gargoyle.
    {
        let mut e = game(2);
        let non_garg = e.add_minion(SeatId(0), textless(|c| c.clan != "Gargoyle", 0), 4, false);
        let garg = e.add_minion(SeatId(0), textless(|c| c.clan == "Gargoyle", 0), 4, false);
        e.add_minion(SeatId(1), textless(|_| true, 0), 4, false);
        in_play(&mut e, 0, "Razor Bat", Some(non_garg));
        in_play(&mut e, 0, "Razor Bat", Some(garg));
        assert_eq!(e.state.retainer_damage(non_garg), 0);
        assert_eq!(e.state.retainer_damage(garg), 1);
    }

    // 5. The Textbook Damnation does NOT burn during master phase when borne by a locked ally.
    {
        let mut e = game(2);
        let ally = e.add_ally(SeatId(0), find_library("Political Ally"));
        e.add_minion(SeatId(0), textless(|_| true, 0), 4, false);
        e.add_minion(SeatId(1), textless(|_| true, 1), 4, false);
        for seat in &mut e.state.seats {
            seat.library.extend([find_library("Soak"); 6]);
        }
        let tb = in_play(&mut e, 0, "Textbook Damnation, The", Some(ally));
        hand(&mut e, 0, &["Blood Doll"]);
        until(&mut e, SeatId(1), WindowLabel::DiscardPhase);
        e.state.minions[ally.index()].locked = true;
        e.state.minions[ally.index()].skip_unlock = true;
        until(&mut e, SeatId(0), WindowLabel::MasterPhase);
        assert!(
            e.state.minions[ally.index()].locked,
            "ally should still be locked in master phase"
        );
        assert!(
            e.state.cards[tb.index()].in_play,
            "The Textbook Damnation must not burn on a locked ally host (ally in_play={})",
            e.state.minions[ally.index()].in_play
        );
    }
}

#[test]
fn wave1_combat_indomitability_death_of_drum_glancing_blow_death_seeker_patagia_and_target_retainer(
) {
    // 1. Indomitability [FOR] stays playable as a press in Step::Press after a
    //    Fortitude-proof strike (Blood Rage), while barred in Step::Prevent.
    {
        let mut e = game(2);
        let atk = e.add_minion(SeatId(0), vampire_with("THA", 0), 6, false);
        let def = e.add_minion(SeatId(1), vampire_with("FOR", 0), 6, false);
        for seat in &mut e.state.seats {
            seat.library.extend([find_library("Soak"); 6]);
        }
        hand(&mut e, 0, &["Blood Rage"]);
        hand(&mut e, 1, &["Indomitability"]);
        start_combat(&mut e, atk, def);
        until(&mut e, SeatId(0), WindowLabel::CombatStrike);
        pick(&mut e, play(0, 0, atk));
        let req_press = until(&mut e, SeatId(1), WindowLabel::CombatPress);
        assert!(
            req_press
                .options
                .iter()
                .any(|o| matches!(o, Choice::Play { actor: Some(m), mode: 1, .. } if *m == def)),
            "Indomitability [FOR] must be offered as a press in Step::Press after Blood Rage"
        );
    }

    // 2. Death of the Drum [MEL] bars Apparition (Window::CombatUntimed prevention)
    //    even outside Step::Prevent (LSJ 20050628).
    {
        let mut e = game(2);
        let atk = e.add_minion(SeatId(0), vampire_with("MEL", 0), 6, false);
        let def = e.add_minion(SeatId(1), vampire_with("CHI", 0), 6, false);
        e.state.minions[atk.index()].gained_levels.push("cel");
        for seat in &mut e.state.seats {
            seat.library.extend([find_library("Blood Doll"); 6]);
        }
        hand(&mut e, 0, &["Death of the Drum", "Flash"]);
        hand(&mut e, 1, &["Apparition"]);
        start_combat(&mut e, atk, def);
        let req = until(&mut e, SeatId(0), WindowLabel::CombatDetermineRange);
        let flash = req
            .options
            .iter()
            .find(|o| matches!(o, Choice::Play { card, .. } if *card == 1))
            .copied()
            .expect("Flash maneuver to long");
        pick(&mut e, flash);
        until(&mut e, SeatId(0), WindowLabel::CombatStrike);
        pick(&mut e, play(0, 1, atk));
        // Pass CombatBeforeResolution (before Death of the Drum lands).
        let req_br = until(&mut e, SeatId(1), WindowLabel::CombatBeforeResolution);
        pick(&mut e, Choice::Pass);
        let _ = req_br;
        // Once Death of the Drum [MEL] lands, Apparition (CHI, not in DRUM) must never be offered
        // in Step::Prevent OR Step::AdditionalStrikes / subsequent steps (LSJ 20050628).
        never_offered_where(
            &mut e,
            SeatId(0),
            WindowLabel::DiscardPhase,
            |o| matches!(o, Choice::Play { actor: Some(m), .. } if *m == def),
        );
    }

    // 3. Glancing Blow prevents 1 aggravated strike damage.
    {
        let mut e = game(2);
        let atk = e.add_minion(SeatId(0), vampire_with("NEC", 0), 6, false);
        let def = e.add_minion(SeatId(1), textless(|_| true, 0), 6, false);
        for seat in &mut e.state.seats {
            seat.library.extend([find_library("Soak"); 6]);
        }
        hand(&mut e, 0, &["Breath of Thanatos"]);
        hand(&mut e, 1, &["Glancing Blow"]);
        start_combat(&mut e, atk, def);
        until(&mut e, SeatId(0), WindowLabel::CombatStrike);
        pick(&mut e, play(0, 1, atk));
        let req = until(&mut e, SeatId(1), WindowLabel::CombatPrevention);
        let gb = req
            .options
            .iter()
            .find(|o| matches!(o, Choice::Play { actor: Some(m), .. } if *m == def))
            .copied()
            .expect("Glancing Blow offered against aggravated strike damage");
        pick(&mut e, gb);
        until(&mut e, SeatId(0), WindowLabel::DiscardPhase);
        assert!(
            !e.state.minions[def.index()].in_torpor,
            "Glancing Blow must prevent 1 aggravated strike damage (Breath of Thanatos 1 agg -> 0)"
        );
    }

    // 4. Death Seeker is only playable when the opposing minion plays a combat card,
    //    not when your own minion plays one.
    {
        let mut e = game(2);
        let atk = e.add_minion(
            SeatId(0),
            fixture_vampire(|c| c.clan == "Salubri antitribu", 0),
            6,
            false,
        );
        let def = e.add_minion(
            SeatId(1),
            fixture_vampire(|c| c.clan == "Salubri antitribu", 1),
            6,
            false,
        );
        e.state.minions[atk.index()].gained_levels.push("cel");
        for seat in &mut e.state.seats {
            seat.library.extend([find_library("Soak"); 6]);
        }
        hand(&mut e, 0, &["Flash", "Death Seeker"]);
        hand(&mut e, 1, &["Death Seeker"]);
        start_combat(&mut e, atk, def);
        until(&mut e, SeatId(0), WindowLabel::CombatDetermineRange);
        pick(&mut e, play(0, 0, atk));
        // Seat 0 must NOT be offered its own Death Seeker on its own Flash; Seat 1 MUST be.
        let req = request(&mut e);
        assert_eq!(req.seat, SeatId(1));
        assert!(
            req.options
                .iter()
                .any(|o| matches!(o, Choice::Play { actor: Some(m), .. } if *m == def)),
            "Opponent must be offered Death Seeker on opposing combat card"
        );
    }

    // 5. Patagia is playable in Window::CombatPress (Step::Press).
    {
        let mut e = game(2);
        let atk = e.add_minion(SeatId(0), textless(|_| true, 0), 6, false);
        let def = e.add_minion(SeatId(1), textless(|_| true, 1), 6, false);
        let pat = in_play(
            &mut e,
            0,
            "Patagia: Flaps Allowing Limited Flight",
            Some(atk),
        );
        start_combat(&mut e, atk, def);
        let req = until(&mut e, SeatId(0), WindowLabel::CombatPress);
        assert!(
            !uses(&req, pat.0).is_empty(),
            "Patagia must be offered in Step::Press"
        );
    }

    // 6. Waxen Poetica cannot be aimed at a retainer via Target Retainer,
    //    while Garrote melee strike CAN be aimed at a retainer.
    {
        let mut e = game(2);
        let atk = e.add_minion(SeatId(0), textless(|_| true, 0), 6, false);
        let def = e.add_minion(SeatId(1), textless(|_| true, 1), 6, false);
        let wp = in_play(&mut e, 0, "Waxen Poetica", Some(atk));
        in_play(&mut e, 1, "Ghoul Retainer", Some(def));
        hand(&mut e, 0, &["Target Retainer"]);
        start_combat(&mut e, atk, def);
        until(&mut e, SeatId(0), WindowLabel::CombatStrike);
        pick(
            &mut e,
            Choice::UseAbility {
                source: AbilitySource::Card(wp),
                ability: 0,
                actor: None,
                target: Target::None,
            },
        );
        never_offered_where(
            &mut e,
            SeatId(1),
            WindowLabel::MinionPhase,
            |o| matches!(o, Choice::Play { actor: Some(m), mode: 0, .. } if *m == atk),
        );
    }
    {
        let mut e = game(2);
        let atk = e.add_minion(SeatId(0), textless(|_| true, 0), 6, false);
        let def = e.add_minion(SeatId(1), textless(|_| true, 1), 6, false);
        let gar = in_play(&mut e, 0, "Garrote", Some(atk));
        let ret = in_play(&mut e, 1, "Ghoul Retainer", Some(def));
        hand(&mut e, 0, &["Target Retainer"]);
        start_combat(&mut e, atk, def);
        until(&mut e, SeatId(0), WindowLabel::CombatStrike);
        pick(
            &mut e,
            Choice::UseAbility {
                source: AbilitySource::Card(gar),
                ability: 0,
                actor: None,
                target: Target::None,
            },
        );
        let aim_ret = Choice::Play {
            card: 0,
            mode: 0,
            actor: Some(atk),
            target: Target::Card(ret),
        };
        let req = offering(&mut e, aim_ret);
        assert_eq!(req.window, WindowLabel::CombatStrike);
    }
}

#[test]
fn wave1_smoke_and_mirrors_emerald_legionnaire_saatet_ta_and_carvers_hostage_paths() {
    // 1. Smoke and Mirrors [obt]: legal no-op against blocking ally (intercept stays 1);
    //    reduces intercept against blocking vampire.
    {
        let mut e = game(2);
        let atk = e.add_minion(SeatId(0), vampire_with("obt", 0), 6, false);
        e.state.minions[atk.index()].sect_override = Some(Sect::Anarch);
        let ally = e.add_ally(SeatId(1), find_library("Political Ally"));
        e.add_minion(SeatId(1), textless(|_| true, 0), 4, false);
        for seat in &mut e.state.seats {
            seat.library.extend([find_library("Soak"); 6]);
        }
        in_play(&mut e, 1, "KRCG News Radio", None);
        hand(&mut e, 0, &["Smoke and Mirrors"]);
        until(&mut e, SeatId(0), WindowLabel::MinionPhase);
        pick(&mut e, bleed(atk));
        pick_when(&mut e, block(ally));
        let sm = play(0, 2, atk);
        let req = offering(&mut e, sm);
        assert_eq!(req.seat, SeatId(0));
        let before = e.action().expect("action").attempt_intercept(&e.state);
        pick(&mut e, sm);
        assert_eq!(
            e.action().expect("action").attempt_intercept(&e.state),
            before,
            "Smoke and Mirrors [obt] must not reduce an ally blocker's intercept"
        );
    }

    // 2. Emerald Legionnaire: non-unique Harbinger (Created vampire) does NOT count toward
    //    ready unique Harbingers of Skulls.
    {
        let mut e = game(2);
        let harb = e.add_minion(
            SeatId(0),
            fixture_vampire(|c| c.clan == "Harbinger of Skulls", 0),
            6,
            false,
        );
        e.add_minion(SeatId(1), textless(|_| true, 0), 4, false);
        for seat in &mut e.state.seats {
            seat.library.extend([find_library("Soak"); 6]);
        }
        hand(&mut e, 0, &["Embrace, The"]);
        until(&mut e, SeatId(0), WindowLabel::MinionPhase);
        pick(&mut e, play(0, 0, harb));
        until(&mut e, SeatId(0), WindowLabel::MinionPhase);
        in_play(&mut e, 0, "Emerald Legionnaire", None);
        e.state.seats[0]
            .ash
            .push(find_library("Emerald Legionnaire"));
        until(&mut e, SeatId(1), WindowLabel::MinionPhase);
        never_offered_where(&mut e, SeatId(0), WindowLabel::MinionPhase, |o| {
            matches!(o, Choice::UseAbility { .. })
        });
    }

    // 3. Saatet-ta: limited to once per action even if unlocked mid-action.
    {
        let mut e = game(2);
        let atk = e.add_minion(SeatId(0), vampire_with("OBF", 0), 4, false);
        let def = e.add_minion(SeatId(1), textless(|c| c.clan == "Ministry", 0), 4, false);
        let st_ally = e.add_ally(SeatId(1), find_library("Saatet-ta"));
        let st_card = zvtes::state::CardId(
            e.state
                .cards
                .iter()
                .position(|c| c.body == Some(st_ally))
                .expect("Saatet-ta card") as u32,
        );
        for seat in &mut e.state.seats {
            seat.library.extend([find_library("Soak"); 6]);
        }
        hand(&mut e, 0, &["Lost in Crowds"]);
        until(&mut e, SeatId(0), WindowLabel::MinionPhase);
        pick(&mut e, bleed(atk));
        pick_when(&mut e, block(def));
        pick(&mut e, play(0, 1, atk));
        let lock_once = Choice::UseAbility {
            source: AbilitySource::Card(st_card),
            ability: 1,
            actor: None,
            target: Target::None,
        };
        let req = offering(&mut e, lock_once);
        assert!(req.options.contains(&lock_once));
        pick(&mut e, lock_once);
        e.state.cards[st_card.index()].locked = false;
        e.state.minions[st_ally.index()].locked = false;
        let req2 = request(&mut e);
        assert!(
            !req2.options.contains(&lock_once),
            "Saatet-ta must not activate a second time in the same action even if unlocked"
        );
    }

    // 4. Carver's hostage blocks HostLeavesTorpor abilities (Venere Carboni) and
    //    blocks diablerie in TorporBlock.
    {
        let mut e = game(2);
        let venere = e.add_minion(SeatId(0), find_crypt("Venere Carboni"), 4, true);
        in_play(&mut e, 1, "Carver's Meat Packing and Storage", None);
        e.state.minions[venere.index()].hostage = 1;
        e.add_minion(SeatId(0), textless(|_| true, 0), 4, false);
        e.add_minion(SeatId(1), textless(|_| true, 1), 4, false);
        until(&mut e, SeatId(1), WindowLabel::MinionPhase);
        never_offered_where(
            &mut e,
            SeatId(0),
            WindowLabel::MinionPhase,
            |o| matches!(o, Choice::UseAbility { source: AbilitySource::Vampire(v), .. } if *v == venere),
        );
    }
    {
        let mut e = game(2);
        let hostage = e.add_minion(SeatId(0), textless(|_| true, 1), 4, true);
        let blocker = e.add_minion(SeatId(1), textless(|_| true, 2), 4, false);
        in_play(&mut e, 1, "Carver's Meat Packing and Storage", None);
        until(&mut e, SeatId(0), WindowLabel::MinionPhase);
        pick(&mut e, action(hostage, ActionKind::LeaveTorpor));
        // Mark hostage before block resolves so torpor_block_request guard is exercised directly.
        e.state.minions[hostage.index()].hostage = 1;
        pick_when(&mut e, block(blocker));
        never_offered_where(&mut e, SeatId(1), WindowLabel::MinionPhase, |o| {
            matches!(o, Choice::Diablerise)
        });
    }
}

#[test]
fn wave1_waters_of_duat_concoction_lost_in_translation_and_path_of_tears() {
    // 1. Waters of Duat: sterile vampire cannot play it.
    {
        let mut e = game(2);
        let sterile = e.add_minion(SeatId(0), vampire_with("ser", 0), 6, false);
        e.state.minions[sterile.index()].made_sterile = zvtes::state::Sparse(1);
        e.add_minion(SeatId(1), textless(|_| true, 0), 4, false);
        hand(&mut e, 0, &["Waters of Duat"]);
        let req = until(&mut e, SeatId(0), WindowLabel::MinionPhase);
        assert!(
            !req.options
                .iter()
                .any(|o| matches!(o, Choice::Play { actor: Some(m), .. } if *m == sterile)),
            "Sterile vampire must not be offered Waters of Duat"
        );
    }

    // 2. Concoction of Vitality: ally bearer cannot burn it for blood.
    {
        let mut e = game(2);
        let ally = e.add_ally(SeatId(0), find_library("Bima"));
        e.add_minion(SeatId(0), textless(|_| true, 0), 4, false);
        e.add_minion(SeatId(1), textless(|_| true, 1), 4, false);
        let cv = in_play(&mut e, 0, "Concoction of Vitality", Some(ally));
        let req = until(&mut e, SeatId(0), WindowLabel::MinionPhase);
        assert!(
            uses(&req, cv.0).is_empty(),
            "Ally bearing Concoction of Vitality must not be offered its vampire-only burn ability"
        );
    }

    // 3. Lost in Translation: ally cannot play it even with Shard + Edge reducing 1-blood cost to 0.
    {
        let mut e = game(2);
        let acting = e.add_minion(SeatId(0), textless(|_| true, 0), 4, false);
        let ally = e.add_ally(SeatId(1), find_library("Bima"));
        e.add_minion(SeatId(1), textless(|_| true, 1), 4, false);
        in_play(&mut e, 1, "Shard, London, The", None);
        e.state.seats[1].has_edge = true;
        hand(&mut e, 1, &["Lost in Translation"]);
        until(&mut e, SeatId(0), WindowLabel::MinionPhase);
        pick(&mut e, bleed(acting));
        never_offered_where(
            &mut e,
            SeatId(1),
            WindowLabel::MinionPhase,
            |o| matches!(o, Choice::Play { actor: Some(m), .. } if *m == ally),
        );
    }

    // 4. The Path of Tears: cannot target a Salubri already following a path.
    {
        let mut e = game(2);
        let sal_card = textless(|c| c.clan == "Salubri", 0);
        let cap = CRYPT[sal_card as usize].capacity;
        e.add_minion(SeatId(0), textless(|c| c.clan == "Salubri", 1), 5, false);
        e.add_minion(SeatId(1), textless(|_| true, 0), 4, false);
        for seat in &mut e.state.seats {
            seat.library.extend([find_library("Soak"); 6]);
        }
        e.state.seats[0].uncontrolled.push(UncontrolledSlot {
            card: sal_card,
            copy: Default::default(),
            counters: cap,
            banished: None,
        });
        hand(&mut e, 0, &["Path of Tears, The", "Path of Tears, The"]);
        until(&mut e, SeatId(0), WindowLabel::InfluenceTransfers);
        pick(&mut e, Choice::InfluenceOut { slot: 0 });
        let req = request(&mut e);
        let first = req
            .options
            .iter()
            .find(|o| matches!(o, Choice::Play { .. }))
            .copied()
            .expect("First Path of Tears offered");
        pick(&mut e, first);
        // Second Path of Tears must NOT be offered on the same Salubri (already follows a path).
        never_offered_where(&mut e, SeatId(0), WindowLabel::DiscardPhase, |o| {
            matches!(o, Choice::Play { .. })
        });
    }
}

#[test]
fn wave2_rush_ready_and_not_controlled() {
    // 1. Hunting the Quarry: cannot rush a torpid host or a controlled host.
    {
        let mut e = game(2);
        let hunter = e.add_minion(SeatId(0), textless(|_| true, 0), 4, false);
        let torpid_enemy = e.add_minion(SeatId(1), textless(|_| true, 1), 4, true);
        let own_host = e.add_minion(SeatId(0), textless(|_| true, 2), 4, false);
        let hq1 = in_play(&mut e, 0, "Hunting the Quarry", Some(torpid_enemy));
        let hq2 = in_play(&mut e, 0, "Hunting the Quarry", Some(own_host));
        let req = until(&mut e, SeatId(0), WindowLabel::MinionPhase);
        assert!(uses(&req, hq1.0).is_empty(), "cannot rush torpid host");
        assert!(uses(&req, hq2.0).is_empty(), "cannot rush controlled host");
        let _ = hunter;
    }

    // 2. Unacceptable Appearance / Vendetta: cannot rush a torpid host.
    {
        let mut e = game(2);
        let _nos = e.add_minion(
            SeatId(0),
            textless(|c| c.clan == "Nosferatu antitribu", 0),
            4,
            false,
        );
        let _bru = e.add_minion(
            SeatId(0),
            textless(|c| c.clan == "Brujah antitribu", 0),
            4,
            false,
        );
        let torpid = e.add_minion(SeatId(1), textless(|_| true, 0), 4, true);
        let ua = in_play(&mut e, 0, "Unacceptable Appearance", Some(torpid));
        let vd = in_play(&mut e, 0, "Vendetta", Some(torpid));
        let req = until(&mut e, SeatId(0), WindowLabel::MinionPhase);
        assert!(uses(&req, ua.0).is_empty());
        assert!(uses(&req, vd.0).is_empty());
    }
}

#[test]
fn wave2_vampire_only_actors_and_live_clan_sect() {
    // 1. Abomination / The Becoming / Surprise Influence / Pack Tactics / Minor
    // Irritation:
    //    allies cannot play them even with Shard + Edge.
    {
        let mut e = game(2);
        let ally = e.add_ally(SeatId(0), find_library("Political Ally"));
        e.state.minions[ally.index()].entered_at = 0;
        let wolf = e.add_ally(SeatId(0), find_library("Black Spiral Buddy"));
        e.state.minions[wolf.index()].entered_at = 0;
        e.add_minion(SeatId(1), textless(|_| true, 0), 4, false);
        in_play(&mut e, 0, "Shard, London, The", None);
        e.state.seats[0].has_edge = true;
        hand(&mut e, 0, &["Abomination", "Becoming, The"]);
        let req = until(&mut e, SeatId(0), WindowLabel::MinionPhase);
        assert!(
            !req.options.iter().any(
                |o| matches!(o, Choice::Play { actor: Some(m), .. } if *m == ally || *m == wolf)
            ),
            "Allies must not be offered Abomination or The Becoming"
        );
    }
    {
        let mut e = game(2);
        let caller = e.add_minion(SeatId(0), textless(|_| true, 0), 4, false);
        let ally = e.add_ally(SeatId(1), find_library("Political Ally"));
        in_play(&mut e, 1, "Shard, London, The", None);
        e.state.seats[1].has_edge = true;
        hand(&mut e, 0, &["Kine Resources Contested"]);
        hand(&mut e, 1, &["Surprise Influence", "Irregular Protocol"]);
        until(&mut e, SeatId(0), WindowLabel::MinionPhase);
        pick(&mut e, play(0, 0, caller));
        to_referendum(&mut e);
        never_offered_where(
            &mut e,
            SeatId(1),
            WindowLabel::MinionPhase,
            |o| matches!(o, Choice::Play { actor: Some(m), .. } if *m == ally),
        );
    }

    // 2. Visionquest: no +1 capacity, +1 spi lost when clan changes away from
    // Ahrimane.
    {
        let mut e = game(2);
        let ahr = e.add_minion(
            SeatId(0),
            fixture_vampire(|c| c.clan == "Ahrimane", 0),
            5,
            false,
        );
        e.add_minion(SeatId(1), textless(|_| true, 0), 4, false);
        let base_cap = e.state.capacity_of(ahr).expect("cap");
        let base_spi = e.state.discipline_level(ahr, "spi");
        in_play(&mut e, 0, "Visionquest", Some(ahr));
        assert_eq!(
            e.state.capacity_of(ahr).expect("cap"),
            base_cap,
            "Visionquest must not increase capacity"
        );
        assert_eq!(e.state.discipline_level(ahr, "spi"), (base_spi + 1).min(2));
        e.state.minions[ahr.index()]
            .clan_overrides
            .0
            .push(("Brujah", zvtes::state::CardId(u32::MAX)));
        assert_eq!(
            e.state.discipline_level(ahr, "spi"),
            base_spi,
            "Visionquest +1 spi must stop when clan ceases to be Ahrimane"
        );
    }

    // 3. Transcendent Laibon: stops granting blood & tolls when host ceases to
    // be Laibon.
    {
        let mut e = game(2);
        let laib = e.add_minion(
            SeatId(0),
            fixture_vampire(|c| c.sect == Some(Sect::Laibon), 0),
            4,
            false,
        );
        let ally = e.add_ally(SeatId(1), find_library("Political Ally"));
        for _ in 0..3 {
            in_play(&mut e, 0, "Aye", Some(laib));
            in_play(&mut e, 0, "Orun", Some(laib));
        }
        in_play(&mut e, 0, "Transcendent Laibon", Some(laib));
        assert_eq!(e.state.small_blockers_of_burn(laib, ally), 1);
        assert_eq!(e.state.small_targeters_cost(laib, ally), 1);
        e.state.minions[laib.index()].sect_override = Some(Sect::Anarch);
        assert_eq!(e.state.small_blockers_of_burn(laib, ally), 0);
        assert_eq!(e.state.small_targeters_cost(laib, ally), 0);
    }

    // 4. Anarch Manifesto, An: does not carry Label::RequiresAnarch.
    {
        let card = find_library("Anarch Manifesto, An");
        assert!(
            !zvtes::library::LIBRARY[card as usize]
                .labels
                .contains(&zvtes::library::Label::RequiresAnarch),
            "Anarch Manifesto, An must not have Label::RequiresAnarch"
        );
    }
}

#[test]
fn wave2_targets_locks_limits_and_unique_bestial() {
    // 1. Powerbase: Madrid usable at 0 counters (legal no-op, D14).
    {
        let mut e = game(2);
        let caller = e.add_minion(
            SeatId(0),
            fixture_vampire(
                |c| c.sect == Some(Sect::Sabbat) && c.title != Title::None,
                0,
            ),
            6,
            false,
        );
        e.add_minion(SeatId(1), textless(|_| true, 0), 4, false);
        let pm = in_play(&mut e, 0, "Powerbase: Madrid", None);
        hand(&mut e, 0, &["Kine Resources Contested"]);
        until(&mut e, SeatId(0), WindowLabel::MinionPhase);
        pick(&mut e, play(0, 0, caller));
        let use_zero = Choice::UseAbility {
            source: AbilitySource::Card(pm),
            ability: 1,
            actor: None,
            target: Target::Minion(caller),
        };
        let req = offering(&mut e, use_zero);
        assert_eq!(req.window, WindowLabel::ReferendumPolling);
    }

    // 2. The Art of Pain & Joseph Pander: unaddressed targets include opposing
    // vampires (D11).
    {
        let mut e = game(2);
        e.add_minion(
            SeatId(0),
            textless(|c| c.clan == "Toreador antitribu", 0),
            4,
            false,
        );
        let opp_tor = e.add_minion(
            SeatId(1),
            textless(|c| c.clan == "Toreador antitribu", 1),
            4,
            false,
        );
        let opp_pan = e.add_minion(SeatId(1), textless(|c| c.clan == "Pander", 0), 4, false);
        let jp = in_play(&mut e, 0, "Joseph Pander", None);
        hand(&mut e, 0, &["Art of Pain, The"]);
        let req = until(&mut e, SeatId(0), WindowLabel::MasterPhase);
        assert!(
            req.options.contains(&Choice::Play {
                card: 0,
                mode: 0,
                actor: None,
                target: Target::Minion(opp_tor),
            }),
            "The Art of Pain must allow targeting opposing Toreador antitribu"
        );
        assert!(
            req.options.contains(&Choice::UseAbility {
                source: AbilitySource::Card(jp),
                ability: 1,
                actor: None,
                target: Target::Minion(opp_pan),
            }),
            "Joseph Pander must allow choosing an opposing Pander"
        );
    }

    // 3. Salt of Thoth: usable by an UNLOCKED Tremere (MayBeLocked, not
    // LockedActor).
    {
        let mut e = game(2);
        let atk = e.add_minion(SeatId(0), textless(|_| true, 0), 4, false);
        let trem = e.add_minion(SeatId(1), textless(|c| c.clan == "Tremere", 0), 4, false);
        let loc = in_play(&mut e, 1, "Haven Uncovered", None);
        let _ = loc;
        // Direct an action at Seat 1's location (Powerbase: Montreal steal
        // action).
        let pb = in_play(&mut e, 1, "Powerbase: Montreal", None);
        hand(&mut e, 1, &["Salt of Thoth"]);
        until(&mut e, SeatId(0), WindowLabel::MinionPhase);
        pick(
            &mut e,
            Choice::UseAbility {
                source: AbilitySource::Card(pb),
                ability: 1,
                actor: Some(atk),
                target: Target::None,
            },
        );
        let salt = play(0, 0, trem);
        let req = offering(&mut e, salt);
        assert_eq!(req.seat, SeatId(1));
    }

    // 4. Vivienne Géroux: non-controller cannot activate her give-away ability.
    {
        let mut e = game(2);
        let _v0 = e.add_minion(SeatId(0), textless(|_| true, 0), 4, false);
        let viv = e.add_ally(SeatId(1), find_library("Vivienne Géroux"));
        let viv_card = zvtes::state::CardId(
            e.state
                .cards
                .iter()
                .position(|c| c.body == Some(viv))
                .expect("viv card") as u32,
        );
        let req = until(&mut e, SeatId(0), WindowLabel::MinionPhase);
        assert!(
            !req.options.iter().any(|o| matches!(
                o,
                Choice::UseAbility {
                    source: AbilitySource::Card(c),
                    ability: 0,
                    ..
                } if *c == viv_card
            )),
            "Non-controller must not be offered Vivienne Géroux's give-away ability"
        );
    }

    // 5. Nosferatu Bestial: created vampire is unique (is_unique_minion ==
    // true).
    {
        let mut e = game(2);
        let nos = e.add_minion(SeatId(0), textless(|c| c.clan == "Nosferatu", 0), 5, false);
        e.add_minion(SeatId(1), textless(|_| true, 0), 4, false);
        for seat in &mut e.state.seats {
            seat.library.extend([find_library("Blood Doll"); 6]);
        }
        hand(&mut e, 0, &["Nosferatu Bestial"]);
        until(&mut e, SeatId(0), WindowLabel::MinionPhase);
        pick(&mut e, play(0, 0, nos));
        until(&mut e, SeatId(0), WindowLabel::DiscardPhase);
        let bestial = e
            .state
            .minions_of(SeatId(0))
            .find(|&m| m != nos)
            .expect("Nosferatu Bestial in play");
        assert!(
            e.state.is_unique_minion(bestial),
            "Nosferatu Bestial must be a unique minion"
        );
    }
}

#[test]
fn wave2_spontaneous_power_servitor_victim_pere_lachaise_and_mta() {
    // 1. Spontaneous Power matches CardFilter::Labeled(Master, Discipline) in
    // play.
    {
        let mut e = game(2);
        let v = e.add_minion(SeatId(0), textless(|_| true, 0), 4, false);
        e.add_minion(SeatId(1), textless(|_| true, 1), 4, false);
        let sp = in_play(&mut e, 0, "Spontaneous Power", Some(v));
        assert!(
            e.state.card_in_play_matches(
                sp,
                zvtes::cards::CardFilter::Labeled(
                    zvtes::library::CardType::Master,
                    zvtes::library::Label::Discipline,
                ),
            ),
            "In-play Spontaneous Power must match CardFilter::Labeled(Master, Discipline)"
        );
    }

    // 2. Servitor of Irad: declining Choice::Pass draws 0 cards.
    {
        let mut e = game(2);
        let a = e.add_minion(SeatId(0), textless(|_| true, 0), 4, false);
        e.add_minion(SeatId(1), textless(|_| true, 1), 4, false);
        in_play(&mut e, 0, "Servitor of Irad", Some(a));
        for _ in 0..10 {
            e.state.seats[0].library.push(find_library("Blood Doll"));
        }
        hand(&mut e, 0, &["Fueled by Heart's Blood"]);
        until(&mut e, SeatId(0), WindowLabel::DiscardPhase);
        let lib_before = e.state.seats[0].library.len();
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
        assert_eq!(req.window, WindowLabel::Draw);
        assert!(req.options.contains(&Choice::Pass));
        assert!(req.options.contains(&Choice::DrawLibrary));
        pick(&mut e, Choice::Pass);
        assert_eq!(
            e.state.seats[0].library.len(),
            lib_before,
            "Declining Servitor of Irad must draw 0 cards"
        );
    }

    // 3. Victim of Habit: can name and remove a burned crypt card from prey's
    // ash_crypt.
    {
        let mut e = game(2);
        let act = e.add_minion(SeatId(0), textless(|_| true, 0), 5, false);
        e.add_minion(SeatId(1), textless(|_| true, 1), 5, false);
        let crypt_c = textless(|_| true, 2);
        let crypt_other = textless(|_| true, 3);
        for _ in 0..3 {
            e.state.seats[1].ash_crypt.push(crypt_c);
        }
        e.state.seats[1].ash_crypt.push(crypt_other);
        hand(&mut e, 0, &["Victim of Habit"]);
        until(&mut e, SeatId(0), WindowLabel::MinionPhase);
        pick(&mut e, play(0, 0, act));
        let req = request(&mut e);
        assert!(
            req.options.contains(&Choice::AshVampire(crypt_c)),
            "Victim of Habit must offer burned crypt cards in prey's ash heap"
        );
        pick(&mut e, Choice::AshVampire(crypt_c));
        let pool_before = e.state.seats[1].pool;
        let vh = until(&mut e, SeatId(0), WindowLabel::UnlockAbilities);
        let use_vh = vh
            .options
            .iter()
            .find(|o| matches!(o, Choice::UseAbility { .. }))
            .copied()
            .expect("Victim of Habit unlock ability");
        pick(&mut e, use_vh);
        assert_eq!(e.state.seats[1].ash_crypt.to_cards(), [crypt_other]);
        assert_eq!(e.state.seats[1].pool, pool_before - 1);
    }

    // 4. Père Lachaise, France: empty card stays a legal no-op without adding
    // phantom counters.
    {
        let mut e = game(2);
        e.add_minion(SeatId(0), textless(|_| true, 0), 4, false);
        e.add_minion(SeatId(1), textless(|_| true, 1), 4, false);
        let pl = in_play(&mut e, 0, "Père Lachaise, France", None);
        until(&mut e, SeatId(0), WindowLabel::MasterPhase);
        pick(
            &mut e,
            Choice::UseAbility {
                source: AbilitySource::Card(pl),
                ability: 0,
                actor: None,
                target: Target::None,
            },
        );
        assert_eq!(
            e.state.cards[pl.index()].counters,
            0,
            "Empty Père Lachaise must not gain phantom counters"
        );
    }

    // 5. Malkavian Time Auction: can choose a controlled Imbued.
    {
        let mut e = game(2);
        e.add_minion(SeatId(0), textless(|c| c.clan == "Malkavian", 0), 4, false);
        let imb_card = CRYPT.iter().position(|c| c.imbued).expect("imbued") as u16;
        let imb = e.add_minion(SeatId(0), imb_card, 3, false);
        e.add_minion(SeatId(1), textless(|_| true, 0), 4, false);
        hand(&mut e, 0, &["Malkavian Time Auction"]);
        let req = until(&mut e, SeatId(0), WindowLabel::MasterPhase);
        assert!(
            req.options.contains(&Choice::Play {
                card: 0,
                mode: 0,
                actor: None,
                target: Target::Minion(imb),
            }),
            "Malkavian Time Auction must allow choosing a controlled Imbued"
        );
    }
}

#[test]
fn wave2_invoke_poison_glands_burns_imbued_and_mundane_cancels_virtue() {
    // 1. Invoke Poison Glands [ABO]: burns an opposing Imbued (ash_crypt), not
    // incapacitates.
    {
        let mut e = game(2);
        let atk = e.add_minion(SeatId(0), vampire_with("ABO", 0), 6, false);
        let imb_card = CRYPT.iter().position(|c| c.imbued).expect("imbued") as u16;
        let imb = e.add_minion(SeatId(1), imb_card, 3, false);
        for seat in &mut e.state.seats {
            seat.library.extend([find_library("Blood Doll"); 6]);
        }
        hand(&mut e, 0, &["Invoke Poison Glands"]);
        start_combat(&mut e, atk, imb);
        until(&mut e, SeatId(0), WindowLabel::CombatStrike);
        pick(&mut e, play(0, 2, atk));
        until(&mut e, SeatId(0), WindowLabel::DiscardPhase);
        assert!(
            !e.state.minions[imb.index()].in_play,
            "Invoke Poison Glands [ABO] must burn the opposing Imbued, not incapacitate it"
        );
        assert!(e.state.seats[1].ash_crypt.contains(&imb_card));
    }

    // 2. Mundane: can cancel a Virtue action card (Bond [inn]) and a Discipline
    // PoliticalAction.
    {
        let mut e = game(2);
        let imb_card = CRYPT
            .iter()
            .position(|c| c.imbued && c.disciplines.iter().any(|d| d.eq_ignore_ascii_case("inn")))
            .expect("inn imbued") as u16;
        let imb = e.add_minion(SeatId(0), imb_card, 3, false);
        e.add_minion(SeatId(1), textless(|_| true, 0), 4, false);
        hand(&mut e, 0, &["Hide"]);
        hand(&mut e, 1, &["Mundane"]);
        until(&mut e, SeatId(0), WindowLabel::MinionPhase);
        pick(&mut e, play(0, 0, imb));
        let req = request(&mut e);
        assert_eq!(req.seat, SeatId(1));
        assert_eq!(req.window, WindowLabel::CardAsPlayed);
        assert!(
            req.options
                .iter()
                .any(|o| matches!(o, Choice::Play { mode: 1, .. })),
            "Mundane must cancel an Imbued Virtue Power action card (Hide)"
        );
    }

    // 3. Dirty Little Secrets: not offered before bleed resolves, offered in
    // ActionAfterResolution.
    {
        let mut e = game(2);
        let nos = e.add_minion(
            SeatId(0),
            textless(|c| c.clan == "Nosferatu antitribu", 0),
            4,
            false,
        );
        e.add_minion(SeatId(1), textless(|_| true, 0), 4, false);
        for _ in 0..5 {
            e.state.seats[1].library.push(find_library("Blood Doll"));
        }
        hand(&mut e, 0, &["Dirty Little Secrets"]);
        until(&mut e, SeatId(0), WindowLabel::MinionPhase);
        pick(&mut e, bleed(nos));
        let req = offering(&mut e, play(0, 0, nos));
        assert_eq!(
            req.window,
            WindowLabel::ActionAfterResolution,
            "Dirty Little Secrets must open only in ActionAfterResolution"
        );
    }
}

#[test]
fn crypt_self_inclusive_printed_bonuses() {
    // 1. Brunhilde (adv): Become Anarch costs 0 blood for Brunhilde herself.
    {
        let mut e = game(2);
        let br_id = CRYPT
            .iter()
            .position(|c| c.name == "Brunhilde" && c.adv)
            .expect("Brunhilde adv") as u16;
        let br = e.add_minion(SeatId(0), br_id, 2, false);
        e.state.minions[br.index()].sect_override = Some(Sect::Camarilla);
        e.add_minion(SeatId(1), textless(|_| true, 0), 4, false);
        until(&mut e, SeatId(0), WindowLabel::MinionPhase);
        pick(&mut e, action(br, ActionKind::BecomeAnarch));
        until(&mut e, SeatId(1), WindowLabel::MinionPhase);
        assert_eq!(e.state.sect_of(br), Some(Sect::Anarch));
        assert_eq!(
            e.state.minions[br.index()].blood,
            2,
            "Brunhilde (adv) goes Anarch for 0 blood herself"
        );
    }

    // 2. Brunhilde (merged): other controlled vampires also go Anarch for free.
    {
        let mut e = game(2);
        let br_id = CRYPT
            .iter()
            .position(|c| c.name == "Brunhilde" && c.adv)
            .expect("Brunhilde adv") as u16;
        let br = e.add_minion(SeatId(0), br_id, 4, false);
        e.state.minions[br.index()].merged = Some(find_crypt("Brunhilde"));
        let ally_v = e.add_minion(
            SeatId(0),
            textless(|c| c.sect == Some(Sect::Camarilla), 0),
            2,
            false,
        );
        e.add_minion(SeatId(1), textless(|_| true, 1), 4, false);
        until(&mut e, SeatId(0), WindowLabel::MinionPhase);
        pick(&mut e, action(ally_v, ActionKind::BecomeAnarch));
        until(&mut e, SeatId(1), WindowLabel::MinionPhase);
        assert_eq!(e.state.sect_of(ally_v), Some(Sect::Anarch));
        assert_eq!(
            e.state.minions[ally_v.index()].blood,
            2,
            "Brunhilde (merged) grants free Go Anarch to other vampires"
        );
    }

    // 3. Weirich Waldburg: gets +1 stealth himself if he gains Primogen.
    {
        let mut e = game(2);
        let w = e.add_minion(SeatId(0), find_crypt("Weirich Waldburg"), 4, false);
        e.state.minions[w.index()].granted_title = Some(Title::Primogen);
        e.add_minion(SeatId(1), textless(|_| true, 0), 4, false);
        until(&mut e, SeatId(0), WindowLabel::MinionPhase);
        pick(&mut e, bleed(w));
        let a = e.action().expect("active bleed");
        assert_eq!(
            a.stealth(&e.state),
            1,
            "Weirich Waldburg must get +1 stealth himself when Primogen"
        );
    }

    // 4. Vasilis: gets +1 bleed himself when made Giovanni against a Brujah.
    {
        let mut e = game(2);
        let v = e.add_minion(
            SeatId(0),
            find_crypt("Vasilis, The Traitor of Don Cruez"),
            4,
            false,
        );
        e.state.minions[v.index()]
            .clan_overrides
            .0
            .push(("Giovanni", zvtes::state::CardId(u32::MAX)));
        e.add_minion(SeatId(1), textless(|c| c.clan == "Brujah", 0), 4, false);
        until(&mut e, SeatId(0), WindowLabel::MinionPhase);
        pick(&mut e, bleed(v));
        until(&mut e, SeatId(1), WindowLabel::MinionPhase);
        assert_eq!(
            e.state.seats[1].pool, 8,
            "Vasilis must get +1 bleed himself when Giovanni against a Brujah"
        );
    }

    // 5. Angelique: loses her -1 [nec] discount if her clan is changed.
    {
        let mut e = game(2);
        let ang = e.add_minion(SeatId(0), find_crypt("Angelique"), 4, false);
        e.state.minions[ang.index()]
            .clan_overrides
            .0
            .push(("Ventrue", zvtes::state::CardId(u32::MAX)));
        let def = e.add_minion(SeatId(1), textless(|_| true, 0), 4, false);
        for seat in &mut e.state.seats {
            seat.library.extend([find_library("Blood Doll"); 6]);
        }
        hand(&mut e, 0, &["Cold Aura"]);
        start_combat(&mut e, ang, def);
        // Cold Aura costs 1 blood; Angelique as Ventrue pays the full 1.
        pick_when(&mut e, play(0, 0, ang));
        request(&mut e);
        assert_eq!(
            e.state.minions[ang.index()].blood,
            3,
            "Angelique must not discount [nec] cards when not Harbinger"
        );
    }
}

#[test]
fn crypt_torpor_abilities_and_attempting_vampire_intercept() {
    // 1. Aisata Swanou: MasterPhase ability works in torpor (D25).
    {
        let mut e = game(2);
        let a = e.add_minion(SeatId(0), find_crypt("Aisata Swanou"), 4, true);
        e.add_minion(SeatId(1), textless(|_| true, 0), 4, false);
        e.state.seats[0]
            .library
            .extend([find_library("Blood Doll"); 10]);
        let req = until(&mut e, SeatId(0), WindowLabel::MasterPhase);
        assert!(
            req.options.contains(&Choice::UseAbility {
                source: AbilitySource::Vampire(a),
                ability: 0,
                actor: None,
                target: Target::None,
            }),
            "Aisata Swanou's MasterPhase ability must work in torpor"
        );
    }

    // 2. Jara Drory: UnlockPhaseOwn ability works in torpor (D25).
    {
        let mut e = game(2);
        let j = e.add_minion(SeatId(0), find_crypt("Jara Drory"), 4, true);
        e.add_minion(SeatId(1), textless(|_| true, 0), 4, false);
        hand(&mut e, 1, &["Blood Doll"]);
        e.state.seats[1].ash.push(find_library("Soak"));
        let req = until(&mut e, SeatId(0), WindowLabel::UnlockAbilities);
        assert!(
            req.options.contains(&Choice::UseAbility {
                source: AbilitySource::Vampire(j),
                ability: 0,
                actor: None,
                target: Target::None,
            }),
            "Jara Drory's UnlockPhaseOwn ability must work in torpor"
        );
    }

    // 3. Gwenllian Arwyn: -1 intercept against vampires only, not allies.
    {
        let mut e = game(2);
        let g = e.add_minion(SeatId(0), find_crypt("Gwenllian Arwyn"), 4, false);
        let ally = e.add_ally(SeatId(1), find_library("Nephandus"));
        until(&mut e, SeatId(0), WindowLabel::MinionPhase);
        pick(&mut e, bleed(g));
        // Ally blocks: Gwenllian's ability must NOT be offered.
        pick_when(&mut e, block(ally));
        let req = request(&mut e);
        let gwen_ab = Choice::UseAbility {
            source: AbilitySource::Vampire(g),
            ability: 0,
            actor: None,
            target: Target::None,
        };
        assert!(
            !req.options.contains(&gwen_ab),
            "Gwenllian Arwyn must not reduce an ally's intercept"
        );
        // Fresh game: vampire blocks -> offered.
        let mut e2 = game(2);
        let g2 = e2.add_minion(SeatId(0), find_crypt("Gwenllian Arwyn"), 4, false);
        let v2 = e2.add_minion(SeatId(1), textless(|_| true, 0), 4, false);
        until(&mut e2, SeatId(0), WindowLabel::MinionPhase);
        pick(&mut e2, bleed(g2));
        pick_when(&mut e2, block(v2));
        let req2 = offering(
            &mut e2,
            Choice::UseAbility {
                source: AbilitySource::Vampire(g2),
                ability: 0,
                actor: None,
                target: Target::None,
            },
        );
        assert_eq!(req2.seat, SeatId(0));
    }

    // 4. Oskar Anasov: +1 intercept to blocking vampires only, not allies.
    {
        let mut e2 = game(2);
        let act2 = e2.add_minion(SeatId(0), vampire_with("nec", 0), 4, false);
        let osk2 = e2.add_minion(SeatId(1), find_crypt("Oskar Anasov"), 4, false);
        e2.state.minions[osk2.index()].locked = true;
        let ally2 = e2.add_ally(SeatId(1), find_library("Nephandus"));
        let vamp2 = e2.add_minion(SeatId(1), textless(|_| true, 1), 4, false);
        hand(&mut e2, 0, &["Jar the Soul"]);
        until(&mut e2, SeatId(0), WindowLabel::MinionPhase);
        // Jar the Soul [nec] is a +1 stealth action directed at Seat 1.
        pick(
            &mut e2,
            Choice::Play {
                card: 0,
                mode: 0,
                actor: Some(act2),
                target: Target::Minion(vamp2),
            },
        );
        let osk_ab = Choice::UseAbility {
            source: AbilitySource::Vampire(osk2),
            ability: 0,
            actor: None,
            target: Target::None,
        };
        // Ally attempts to block at 1 stealth: Oskar must NOT be offered.
        pick_when(&mut e2, block(ally2));
        let req_ally = request(&mut e2);
        assert!(
            !req_ally.options.contains(&osk_ab),
            "Oskar Anasov must not give +1 intercept to an ally"
        );
        // After ally's attempt fails, vampire blocks: Oskar IS offered.
        pick_when(&mut e2, block(vamp2));
        let req_vamp = offering(&mut e2, osk_ab);
        assert_eq!(req_vamp.seat, SeatId(1));
    }
}

#[test]
fn crypt_ready_target_restrictions() {
    // 1. Faruq: cannot rush a torpid Banu Haqim.
    {
        let mut e = game(2);
        let f = e.add_minion(SeatId(0), find_crypt("Faruq"), 4, false);
        let torp = e.add_minion(SeatId(1), textless(|c| c.clan == "Banu Haqim", 0), 4, true);
        let rdy = e.add_minion(SeatId(1), textless(|c| c.clan == "Banu Haqim", 1), 4, false);
        let req = until(&mut e, SeatId(0), WindowLabel::MinionPhase);
        assert!(!req.options.contains(&Choice::UseAbility {
            source: AbilitySource::Vampire(f),
            ability: 0,
            actor: Some(f),
            target: Target::Minion(torp),
        }));
        assert!(req.options.contains(&Choice::UseAbility {
            source: AbilitySource::Vampire(f),
            ability: 0,
            actor: Some(f),
            target: Target::Minion(rdy),
        }));
    }

    // 2. Kyoko Shinsegawa: cannot target a torpid vampire.
    {
        let mut e = game(2);
        let k = e.add_minion(SeatId(0), find_crypt("Kyoko Shinsegawa"), 4, false);
        let torp = e.add_minion(SeatId(1), textless(|_| true, 0), 4, true);
        let rdy = e.add_minion(SeatId(1), textless(|_| true, 1), 4, false);
        let req = until(&mut e, SeatId(0), WindowLabel::MinionPhase);
        assert!(!req.options.contains(&Choice::UseAbility {
            source: AbilitySource::Vampire(k),
            ability: 0,
            actor: Some(k),
            target: Target::Minion(torp),
        }));
        assert!(req.options.contains(&Choice::UseAbility {
            source: AbilitySource::Vampire(k),
            ability: 0,
            actor: Some(k),
            target: Target::Minion(rdy),
        }));
    }

    // 3. Jeremy MacNeil (adv): cannot rush a torpid younger vampire.
    {
        let mut e = game(2);
        let jm_id = CRYPT
            .iter()
            .position(|c| c.name == "Jeremy MacNeil" && c.adv)
            .expect("Jeremy MacNeil adv") as u16;
        let jm = e.add_minion(SeatId(0), jm_id, 6, false);
        let torp = e.add_minion(SeatId(1), textless(|c| c.capacity <= 4, 0), 4, true);
        let rdy = e.add_minion(SeatId(1), textless(|c| c.capacity <= 4, 1), 4, false);
        let req = until(&mut e, SeatId(0), WindowLabel::MinionPhase);
        assert!(!req.options.contains(&Choice::UseAbility {
            source: AbilitySource::Vampire(jm),
            ability: 0,
            actor: Some(jm),
            target: Target::Minion(torp),
        }));
        assert!(req.options.contains(&Choice::UseAbility {
            source: AbilitySource::Vampire(jm),
            ability: 0,
            actor: Some(jm),
            target: Target::Minion(rdy),
        }));
    }

    // 4. Karsh & Brunhilde (merged): cannot rush torpid targets.
    {
        let mut e = game(2);
        let k = e.add_minion(SeatId(0), find_crypt("Karsh"), 6, false);
        let br_id = CRYPT
            .iter()
            .position(|c| c.name == "Brunhilde" && c.adv)
            .expect("Brunhilde adv") as u16;
        let br = e.add_minion(SeatId(0), br_id, 6, false);
        e.state.minions[br.index()].merged = Some(find_crypt("Brunhilde"));
        let torp = e.add_minion(
            SeatId(1),
            textless(|c| c.sect == Some(Sect::Sabbat), 0),
            4,
            true,
        );
        e.state.minions[torp.index()].locked = true;
        let rdy = e.add_minion(
            SeatId(1),
            textless(|c| c.sect == Some(Sect::Sabbat), 1),
            4,
            false,
        );
        e.state.minions[rdy.index()].locked = true;
        let req = until(&mut e, SeatId(0), WindowLabel::MinionPhase);
        assert!(!req.options.contains(&Choice::UseAbility {
            source: AbilitySource::Vampire(k),
            ability: 0,
            actor: Some(k),
            target: Target::Minion(torp),
        }));
        assert!(req.options.contains(&Choice::UseAbility {
            source: AbilitySource::Vampire(k),
            ability: 0,
            actor: Some(k),
            target: Target::Minion(rdy),
        }));
        assert!(!req.options.contains(&Choice::UseAbility {
            source: AbilitySource::Vampire(br),
            ability: 0,
            actor: Some(br),
            target: Target::Minion(torp),
        }));
        assert!(req.options.contains(&Choice::UseAbility {
            source: AbilitySource::Vampire(br),
            ability: 0,
            actor: Some(br),
            target: Target::Minion(rdy),
        }));
    }

    // 5. Pieter van Dorn: cannot target a torpid Tremere.
    {
        let mut e = game(2);
        let p = e.add_minion(SeatId(0), find_crypt("Pieter van Dorn"), 4, false);
        let torp = e.add_minion(SeatId(1), textless(|c| c.clan == "Tremere", 0), 4, true);
        let rdy = e.add_minion(SeatId(1), textless(|c| c.clan == "Tremere", 1), 4, false);
        let req = until(&mut e, SeatId(0), WindowLabel::MinionPhase);
        assert!(!req.options.contains(&Choice::UseAbility {
            source: AbilitySource::Vampire(p),
            ability: 0,
            actor: Some(p),
            target: Target::Minion(torp),
        }));
        assert!(req.options.contains(&Choice::UseAbility {
            source: AbilitySource::Vampire(p),
            ability: 0,
            actor: Some(p),
            target: Target::Minion(rdy),
        }));
    }

    // 6. Umdava: cannot target a torpid Laibon in MasterPhase.
    {
        let mut e = game(2);
        let u = e.add_minion(SeatId(0), find_crypt("Umdava"), 6, false);
        let torp = e.add_minion(
            SeatId(1),
            textless(|c| c.sect == Some(Sect::Laibon), 0),
            4,
            true,
        );
        let rdy = e.add_minion(
            SeatId(1),
            textless(|c| c.sect == Some(Sect::Laibon), 1),
            4,
            false,
        );
        e.state.seats[0].ash.push(find_library("Orun"));
        let req = until(&mut e, SeatId(0), WindowLabel::MasterPhase);
        assert!(!req.options.contains(&Choice::UseAbility {
            source: AbilitySource::Vampire(u),
            ability: 0,
            actor: None,
            target: Target::Minion(torp),
        }));
        assert!(req.options.contains(&Choice::UseAbility {
            source: AbilitySource::Vampire(u),
            ability: 0,
            actor: None,
            target: Target::Minion(rdy),
        }));
    }
}

#[test]
fn crypt_optional_triggers_and_action_limits() {
    // 1. Marcel de Breau: pool gain on Gehenna is optional (can Pass).
    {
        let mut e = game(2);
        let m = e.add_minion(SeatId(1), find_crypt("Marcel de Breau"), 4, false);
        e.add_minion(SeatId(0), textless(|_| true, 0), 4, false);
        e.state.seats[1].has_edge = true;
        hand(&mut e, 0, &["Fueled by Heart's Blood"]);
        until(&mut e, SeatId(0), WindowLabel::DiscardPhase);
        pick(
            &mut e,
            Choice::Play {
                card: 0,
                mode: 0,
                actor: None,
                target: Target::None,
            },
        );
        let req = offering(&mut e, Choice::ResolvePrinted { minion: m });
        assert!(req.options.contains(&Choice::Pass));
        pick(&mut e, Choice::Pass);
        request(&mut e);
        assert_eq!(
            e.state.seats[1].pool, 10,
            "Marcel de Breau may decline the Gehenna pool gain"
        );
    }

    // 2. Michael Luther: combat-entry draw is optional (can Pass).
    {
        let mut e = game(2);
        let m = e.add_minion(SeatId(0), find_crypt("Michael Luther"), 4, false);
        let b = e.add_minion(SeatId(1), textless(|_| true, 0), 4, false);
        hand(&mut e, 0, &["Blood Doll"; 7]);
        for _ in 0..5 {
            e.state.seats[0].library.push(find_library("Blood Doll"));
        }
        start_combat(&mut e, m, b);
        let req = offering(&mut e, Choice::DrawLibrary);
        assert!(req.options.contains(&Choice::Pass));
        pick(&mut e, Choice::Pass);
        request(&mut e);
        assert_eq!(
            e.state.seats[0].library.len(),
            5,
            "Michael Luther may decline the combat-entry draw"
        );
    }

    // 3. Sheela Na Gig: Limit::PerAction + ActingClan (own Tremere antitribu).
    {
        let mut e = game(2);
        let s = e.add_minion(SeatId(0), find_crypt("Sheela Na Gig"), 4, false);
        let t = e.add_minion(
            SeatId(0),
            textless(|c| c.clan == "Tremere antitribu", 0),
            4,
            false,
        );
        e.add_minion(SeatId(1), textless(|_| true, 0), 4, false);
        until(&mut e, SeatId(0), WindowLabel::MinionPhase);
        pick(&mut e, bleed(t));
        let ab = Choice::UseAbility {
            source: AbilitySource::Vampire(s),
            ability: 0,
            actor: None,
            target: Target::None,
        };
        let req = offering(&mut e, ab);
        assert!(req.options.contains(&ab));
        pick(&mut e, ab);
        // Even if unlocked mid-action, Limit::PerAction bars a second use.
        e.state.minions[s.index()].locked = false;
        let req2 = request(&mut e);
        assert!(
            !req2.options.contains(&ab),
            "Sheela Na Gig's bleed boost is Limit::PerAction"
        );

        // ActingClan (not OtherActingClan): if Sheela herself is made
        // Tremere antitribu and unlocked mid-bleed, she may boost herself.
        let mut e2 = game(2);
        let s2 = e2.add_minion(SeatId(0), find_crypt("Sheela Na Gig"), 4, false);
        e2.state.minions[s2.index()]
            .clan_overrides
            .0
            .push(("Tremere antitribu", zvtes::state::CardId(u32::MAX)));
        e2.add_minion(SeatId(1), textless(|_| true, 0), 4, false);
        until(&mut e2, SeatId(0), WindowLabel::MinionPhase);
        pick(&mut e2, bleed(s2));
        e2.state.minions[s2.index()].locked = false;
        let ab2 = Choice::UseAbility {
            source: AbilitySource::Vampire(s2),
            ability: 0,
            actor: None,
            target: Target::None,
        };
        let req_self = offering(&mut e2, ab2);
        assert!(req_self.options.contains(&ab2));
    }

    // 4. Gualtiero Ghiberti: +1 blood burned on Jar the Soul [NEC] targeting
    // a vampire, shares Limit::PerTurnCard with stealth, skipped on an ally.
    {
        let mut e = game(2);
        let gual = e.add_minion(SeatId(0), find_crypt("Gualtiero Ghiberti"), 6, false);
        let gio = e.add_minion(
            SeatId(0),
            textless(
                |c| c.clan == "Giovanni" && c.disciplines.contains(&"NEC"),
                0,
            ),
            6,
            false,
        );
        let tgt = e.add_minion(SeatId(1), textless(|c| c.capacity >= 5, 0), 4, false);
        for seat in &mut e.state.seats {
            seat.library.extend([find_library("Blood Doll"); 6]);
        }
        hand(&mut e, 0, &["Jar the Soul"]);
        until(&mut e, SeatId(0), WindowLabel::MinionPhase);
        pick(
            &mut e,
            Choice::Play {
                card: 0,
                mode: 1,
                actor: Some(gio),
                target: Target::Minion(tgt),
            },
        );
        let burn_ab = Choice::UseAbility {
            source: AbilitySource::Vampire(gual),
            ability: 2,
            actor: None,
            target: Target::None,
        };
        let stealth_ab = Choice::UseAbility {
            source: AbilitySource::Vampire(gual),
            ability: 0,
            actor: None,
            target: Target::None,
        };
        let req = offering(&mut e, burn_ab);
        assert!(req.options.contains(&stealth_ab));
        pick(&mut e, burn_ab);
        // Limit::PerTurnCard shared: stealth branch no longer offered.
        let req2 = request(&mut e);
        assert!(
            !req2.options.contains(&stealth_ab),
            "Gualtiero's action branches must share Limit::PerTurnCard"
        );
        until(&mut e, SeatId(1), WindowLabel::MinionPhase);
        assert_eq!(
            e.state.minions[tgt.index()].blood,
            2,
            "Jar the Soul [NEC] with Gualtiero must burn 2 blood (4 -> 2)"
        );
        assert_eq!(e.state.minions[gual.index()].blood, 5);

        // Against an ally, Jar the Soul [NEC] burns life (not blood):
        // Gualtiero's burn branch must not be offered (only stealth).
        let mut e2 = game(2);
        let gual2 = e2.add_minion(SeatId(0), find_crypt("Gualtiero Ghiberti"), 6, false);
        let gio2 = e2.add_minion(
            SeatId(0),
            textless(
                |c| c.clan == "Giovanni" && c.disciplines.contains(&"NEC"),
                0,
            ),
            6,
            false,
        );
        let ally = e2.add_ally(SeatId(1), find_library("Vagabond Mystic"));
        hand(&mut e2, 0, &["Jar the Soul"]);
        until(&mut e2, SeatId(0), WindowLabel::MinionPhase);
        pick(
            &mut e2,
            Choice::Play {
                card: 0,
                mode: 1,
                actor: Some(gio2),
                target: Target::Minion(ally),
            },
        );
        let req_ally = request(&mut e2);
        assert!(req_ally.options.contains(&Choice::UseAbility {
            source: AbilitySource::Vampire(gual2),
            ability: 0,
            actor: None,
            target: Target::None,
        }));
        assert!(!req_ally.options.contains(&Choice::UseAbility {
            source: AbilitySource::Vampire(gual2),
            ability: 2,
            actor: None,
            target: Target::None,
        }));
    }
}

#[test]
fn surge_prevents_preventable_out_of_combat_damage_only() {
    // 1. Nostoket (2 preventable damage) vs Imbued with Surge counters:
    // Imbued reacts with Surge (+3 counters), then burns 2 to take 0 damage.
    {
        let mut e = game(2);
        let nos = e.add_minion(SeatId(0), find_crypt("Nostoket"), 6, false);
        let imb_id = CRYPT.iter().position(|c| c.imbued).expect("imbued") as u16;
        let imb = e.add_minion(SeatId(1), imb_id, 3, false);
        let conv = in_play(&mut e, 1, "React with Conviction", Some(imb));
        let surge = in_play(&mut e, 1, "Surge", Some(imb));
        let _ = conv;
        until(&mut e, SeatId(0), WindowLabel::MinionPhase);
        pick(
            &mut e,
            Choice::UseAbility {
                source: AbilitySource::Vampire(nos),
                ability: 0,
                actor: Some(nos),
                target: Target::Minion(imb),
            },
        );
        // Seat 1 reacts with Surge (ability 1) to gain 3 surge counters.
        pick_when(
            &mut e,
            Choice::UseAbility {
                source: AbilitySource::Card(surge),
                ability: 1,
                actor: None,
                target: Target::None,
            },
        );
        assert_eq!(e.state.cards[surge.index()].counters, 3);
        let req = offering(&mut e, Choice::SetX(2));
        assert_eq!(req.seat, SeatId(1));
        assert_eq!(req.window, WindowLabel::ResolutionChoice);
        assert_eq!(
            req.options,
            vec![Choice::SetX(0), Choice::SetX(1), Choice::SetX(2)]
        );
        pick(&mut e, Choice::SetX(2));
        until(&mut e, SeatId(1), WindowLabel::MinionPhase);
        assert_eq!(
            e.state.minions[imb.index()].blood,
            3,
            "Surge must prevent Nostoket's 2 out-of-combat damage"
        );
        assert_eq!(
            e.state.cards[surge.index()].counters,
            0,
            "Remaining Surge counter clears at end of action"
        );
    }

    // 2. Kamiri wa Itherero (adv): 2 UNPREVENTABLE damage skips Surge.
    {
        let mut e = game(2);
        let kam_id = CRYPT
            .iter()
            .position(|c| c.name == "Kamiri wa Itherero" && c.adv)
            .expect("Kamiri adv") as u16;
        let kam = e.add_minion(SeatId(0), kam_id, 6, false);
        let imb_id = CRYPT.iter().position(|c| c.imbued).expect("imbued") as u16;
        let imb = e.add_minion(SeatId(1), imb_id, 3, false);
        in_play(&mut e, 1, "React with Conviction", Some(imb));
        let surge = in_play(&mut e, 1, "Surge", Some(imb));
        until(&mut e, SeatId(0), WindowLabel::MinionPhase);
        pick(
            &mut e,
            Choice::UseAbility {
                source: AbilitySource::Vampire(kam),
                ability: 0,
                actor: Some(kam),
                target: Target::Minion(imb),
            },
        );
        pick_when(
            &mut e,
            Choice::UseAbility {
                source: AbilitySource::Card(surge),
                ability: 1,
                actor: None,
                target: Target::None,
            },
        );
        until(&mut e, SeatId(1), WindowLabel::MinionPhase);
        assert_eq!(
            e.state.minions[imb.index()].blood,
            1,
            "Kamiri's 2 unpreventable damage must bypass Surge counters"
        );
    }

    // 3. The Crocodile Temple: 1 preventable damage in ActionAfterResolution
    // is prevented by Surge counters remaining on the acting Imbued.
    {
        let mut e = game(2);
        let imb_id = CRYPT.iter().position(|c| c.imbued).expect("imbued") as u16;
        let imb = e.add_minion(SeatId(0), imb_id, 3, false);
        let surge = in_play(&mut e, 0, "Surge", Some(imb));
        e.state.cards[surge.index()].counters = 2;
        let temple = in_play(&mut e, 1, "Crocodile Temple, The", None);
        e.add_minion(SeatId(1), textless(|_| true, 0), 4, false);
        until(&mut e, SeatId(0), WindowLabel::MinionPhase);
        pick(&mut e, bleed(imb));
        pick_when(
            &mut e,
            Choice::UseAbility {
                source: AbilitySource::Card(temple),
                ability: 0,
                actor: None,
                target: Target::None,
            },
        );
        let req = offering(&mut e, Choice::SetX(1));
        assert_eq!(req.seat, SeatId(0));
        assert_eq!(req.options, vec![Choice::SetX(0), Choice::SetX(1)]);
        pick(&mut e, Choice::SetX(1));
        until(&mut e, SeatId(1), WindowLabel::MinionPhase);
        assert_eq!(
            e.state.minions[imb.index()].blood,
            3,
            "Surge must prevent The Crocodile Temple's out-of-combat damage"
        );
    }

    // 4. Partial prevention (SetX(1) of 2): burns 1 counter, takes 1 damage.
    {
        let mut e = game(2);
        let nos = e.add_minion(SeatId(0), find_crypt("Nostoket"), 6, false);
        let imb_id = CRYPT.iter().position(|c| c.imbued).expect("imbued") as u16;
        let imb = e.add_minion(SeatId(1), imb_id, 3, false);
        let surge = in_play(&mut e, 1, "Surge", Some(imb));
        e.state.cards[surge.index()].counters = 3;
        until(&mut e, SeatId(0), WindowLabel::MinionPhase);
        pick(
            &mut e,
            Choice::UseAbility {
                source: AbilitySource::Vampire(nos),
                ability: 0,
                actor: Some(nos),
                target: Target::Minion(imb),
            },
        );
        let req = offering(&mut e, Choice::SetX(1));
        assert_eq!(
            req.options,
            vec![Choice::SetX(0), Choice::SetX(1), Choice::SetX(2)]
        );
        pick(&mut e, Choice::SetX(1));
        until(&mut e, SeatId(1), WindowLabel::MinionPhase);
        assert_eq!(
            e.state.minions[imb.index()].blood,
            2,
            "Burning 1 Surge counter against 2 damage must leave 1 damage"
        );
    }

    // 5. Shemti's preventable 1 environmental damage after resolution is
    // preventable by Surge counters, while an incapacitated Imbued is not
    // offered Surge prevention.
    {
        let mut e = game(2);
        let imb_id = CRYPT.iter().position(|c| c.imbued).expect("imbued") as u16;
        let imb = e.add_minion(SeatId(0), imb_id, 3, false);
        let surge = in_play(&mut e, 0, "Surge", Some(imb));
        e.state.cards[surge.index()].counters = 2;
        e.add_minion(SeatId(1), find_crypt("Shemti"), 6, false);
        until(&mut e, SeatId(0), WindowLabel::MinionPhase);
        pick(&mut e, bleed(imb));
        let req = offering(&mut e, Choice::SetX(1));
        assert_eq!(req.seat, SeatId(0));
        pick(&mut e, Choice::SetX(1));
        until(&mut e, SeatId(1), WindowLabel::MinionPhase);
        assert_eq!(
            e.state.minions[imb.index()].blood,
            3,
            "Surge must prevent Shemti's after-resolution damage"
        );

        // Incapacitated Imbued with Surge counters: Tangine's 1 damage
        // must NOT offer Surge prevention.
        let mut e2 = game(2);
        let tan = e2.add_minion(SeatId(0), find_crypt("Tanginé"), 4, false);
        let imb2 = e2.add_minion(SeatId(1), imb_id, 2, true);
        let surge2 = in_play(&mut e2, 1, "Surge", Some(imb2));
        e2.state.cards[surge2.index()].counters = 3;
        e2.add_minion(SeatId(1), textless(|_| true, 0), 4, false);
        until(&mut e2, SeatId(0), WindowLabel::MinionPhase);
        pick(
            &mut e2,
            Choice::UseAbility {
                source: AbilitySource::Vampire(tan),
                ability: 0,
                actor: Some(tan),
                target: Target::Minion(imb2),
            },
        );
        until(&mut e2, SeatId(1), WindowLabel::MinionPhase);
        assert_eq!(
            e2.state.minions[imb2.index()].blood,
            1,
            "Incapacitated Imbued must not be offered Surge prevention"
        );
    }
}

#[test]
fn self_targeting_as_undirected_and_gualtiero_in_combat() {
    // 1. Sleep of Reason [DEM]: self-target allowed as undirected when
    // actor has <= 1 blood and The Line covers 1 of the 2-blood cost.
    {
        let mut e = game(2);
        let a = e.add_minion(SeatId(0), vampire_with("DEM", 0), 1, false);
        e.add_minion(SeatId(1), textless(|_| true, 0), 4, false);
        let _line = in_play(&mut e, 0, "Line, The", None);
        hand(&mut e, 0, &["Sleep of Reason"]);
        let req = until(&mut e, SeatId(0), WindowLabel::MinionPhase);
        assert!(
            req.options.contains(&Choice::Play {
                card: 0,
                mode: 1,
                actor: Some(a),
                target: Target::Minion(a),
            }),
            "Sleep of Reason [DEM] must offer self-targeting"
        );
        pick(
            &mut e,
            Choice::Play {
                card: 0,
                mode: 1,
                actor: Some(a),
                target: Target::Minion(a),
            },
        );
        // The Line is auto-used (sole way to pay 2 blood from 1 blood).
        let _ = request(&mut e);
        assert!(
            e.action()
                .expect("action")
                .directed_seat(&e.state)
                .is_none(),
            "Self-targeted Sleep of Reason [DEM] must be undirected"
        );
        until(&mut e, SeatId(1), WindowLabel::MinionPhase);
        assert!(e.state.minions[a.index()].in_torpor);
    }

    // 2. Songs of the Distant Vitae [qui]: actor who diablerized this turn
    // can target self as undirected, sending self to torpor + burning 2 blood.
    {
        let mut e = game(2);
        let a = e.add_minion(SeatId(0), vampire_with("qui", 0), 4, false);
        e.add_minion(SeatId(1), find_crypt("Jaroslav Pascek"), 4, false);
        e.state.seats[0].previous_turn = e.state.turn - 2;
        e.state.minions[a.index()]
            .diableries
            .0
            .push((e.state.turn, None));
        hand(&mut e, 0, &["Songs of the Distant Vitae"]);
        until(&mut e, SeatId(0), WindowLabel::MinionPhase);
        pick(
            &mut e,
            Choice::Play {
                card: 0,
                mode: 0,
                actor: Some(a),
                target: Target::Minion(a),
            },
        );
        let _ = request(&mut e);
        assert!(
            e.action()
                .expect("action")
                .directed_seat(&e.state)
                .is_none(),
            "Self-targeted Songs of the Distant Vitae [qui] must be undirected"
        );
        until(&mut e, SeatId(1), WindowLabel::MinionPhase);
        assert!(e.state.minions[a.index()].in_torpor);
        // 1 blood card cost + 2 blood burned by the effect (4 -> 1).
        assert_eq!(e.state.minions[a.index()].blood, 1);
    }

    // 3. Tangine & Kamiri (adv): can target self as undirected.
    {
        let mut e = game(2);
        let t = e.add_minion(SeatId(0), find_crypt("Tanginé"), 4, false);
        e.add_minion(SeatId(1), textless(|_| true, 0), 4, false);
        until(&mut e, SeatId(0), WindowLabel::MinionPhase);
        pick(
            &mut e,
            Choice::UseAbility {
                source: AbilitySource::Vampire(t),
                ability: 0,
                actor: Some(t),
                target: Target::Minion(t),
            },
        );
        assert!(e
            .action()
            .expect("action")
            .directed_seat(&e.state)
            .is_none());
        until(&mut e, SeatId(1), WindowLabel::MinionPhase);
        assert_eq!(e.state.minions[t.index()].blood, 3);

        let mut e2 = game(2);
        let kam_id = CRYPT
            .iter()
            .position(|c| c.name == "Kamiri wa Itherero" && c.adv)
            .expect("Kamiri adv") as u16;
        let k = e2.add_minion(SeatId(0), kam_id, 4, false);
        e2.add_minion(SeatId(1), textless(|_| true, 0), 4, false);
        until(&mut e2, SeatId(0), WindowLabel::MinionPhase);
        pick(
            &mut e2,
            Choice::UseAbility {
                source: AbilitySource::Vampire(k),
                ability: 0,
                actor: Some(k),
                target: Target::Minion(k),
            },
        );
        assert!(e2
            .action()
            .expect("action")
            .directed_seat(&e2.state)
            .is_none());
        until(&mut e2, SeatId(1), WindowLabel::MinionPhase);
        assert_eq!(e2.state.minions[k.index()].blood, 2);
    }

    // 4. Gualtiero Ghiberti: strike branch offered even when Gualtiero
    // himself is fighting the other Giovanni.
    {
        let mut e = game(2);
        let gio = e.add_minion(
            SeatId(0),
            textless(
                |c| c.clan == "Giovanni" && c.disciplines.contains(&"NEC"),
                0,
            ),
            6,
            false,
        );
        let gual = e.add_minion(SeatId(1), find_crypt("Gualtiero Ghiberti"), 6, false);
        e.add_minion(SeatId(1), textless(|_| true, 0), 4, false);
        for seat in &mut e.state.seats {
            seat.library.extend([find_library("Blood Doll"); 6]);
        }
        hand(&mut e, 0, &["Breath of Thanatos"]);
        start_combat(&mut e, gio, gual);
        until(&mut e, SeatId(0), WindowLabel::CombatStrike);
        pick(&mut e, play(0, 1, gio));
        let boost = Choice::UseAbility {
            source: AbilitySource::Vampire(gual),
            ability: 1,
            actor: None,
            target: Target::Minion(gio),
        };
        let req = offering(&mut e, boost);
        assert_eq!(req.seat, SeatId(1));
        pick(&mut e, boost);
        // Breath of Thanatos [NEC] (1 agg) + Gualtiero (+1 agg) = 2 agg on
        // Gualtiero -> burns 1 blood for ability + sends Gualtiero to torpor!
        until(&mut e, SeatId(1), WindowLabel::MinionPhase);
        assert!(e.state.minions[gual.index()].in_torpor);
    }
}
