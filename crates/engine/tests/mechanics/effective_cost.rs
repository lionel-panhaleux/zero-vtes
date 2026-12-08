//! Regression tests for `GameState::effective_card_cost` across cost-checking
//! and cost-reading effects (LSJ 20040701, ANK 20181215, RTR 19941109,
//! LSJ 20091124).

use crate::common::*;
use zvtes::cards::{AbilitySource, Target};
use zvtes::crypt::Sect;
use zvtes::decision::{ActionKind, Choice, WindowLabel, Zone};
use zvtes::game::Engine;
use zvtes::ids::{MinionId, SeatId};
use zvtes::state::{find_card, find_library, CardId};

fn game(seats: usize) -> Engine {
    let mut e = Engine::bare(seats);
    for s in &mut e.state.seats {
        s.pool = 10;
    }
    e
}

fn superior(e: &mut Engine, m: MinionId, d: &'static str) {
    e.state.minions[m.index()].gained_levels.extend([d, d]);
}

fn play_on(card: u8, mode: u8, actor: MinionId, target: Target) -> Choice {
    Choice::Play {
        card,
        mode,
        actor: Some(actor),
        target,
    }
}

fn master_on(card: u8, target: Target) -> Choice {
    Choice::Play {
        card,
        mode: 0,
        actor: None,
        target,
    }
}

fn use_at(card: CardId, ability: u8, actor: Option<MinionId>, target: Target) -> Choice {
    Choice::UseAbility {
        source: AbilitySource::Card(card),
        ability,
        actor,
        target,
    }
}

fn summon_history_search(e: &mut Engine, actor: MinionId, x: u8) -> Vec<Choice> {
    hand(e, 0, &["Summon History"]);
    fill_hand(e, 0);
    pick(e, play(0, 0, actor));
    pick_when(e, set_x(x));
    let req = request(e);
    if req.window == WindowLabel::LibrarySearch {
        return req.options;
    }
    Vec::new()
}

fn fight(e: &mut Engine, a: MinionId, x: MinionId) {
    pick(
        e,
        Choice::TakeAction {
            minion: a,
            action: ActionKind::Bleed,
            target: None,
        },
    );
    pick_when(e, Choice::DeclareBlock { minion: x });
    pick_when(e, Choice::Pass);
}

#[test]
fn summon_history_applies_unconditional_cost_modifiers_and_excludes_play_or_recruit_discounts() {
    let shotgun = find_library("Combat Shotgun");
    let magnum = find_library(".44 Magnum");
    let raptor = find_library("Raptor");
    let carlton = find_library("Carlton Van Wyk");

    // Black Cat (-1 pool on equipment): 3-pool Combat Shotgun is found at X = 2.
    {
        let mut e = game(2);
        let bc = e.add_minion(SeatId(0), find_card("Black Cat"), 5, false);
        superior(&mut e, bc, "tem");
        e.add_minion(SeatId(0), plain("Brujah", 0), 4, false);
        e.add_minion(SeatId(1), plain("Ventrue", 0), 4, true);
        e.state.seats[0].library = vec![shotgun, find_library("Blood Doll")].into();
        let opts = summon_history_search(&mut e, bc, 2);
        assert!(opts.contains(&Choice::TakeFrom {
            zone: Zone::Library,
            card: shotgun,
        }));
    }

    // Izhim abd Azrael (-1 blood or pool on weapons): 2-pool .44 Magnum is found at X = 1.
    {
        let mut e = game(2);
        let izhim = e.add_minion(SeatId(0), find_card("Izhim abd Azrael"), 5, false);
        superior(&mut e, izhim, "tem");
        e.add_minion(SeatId(0), plain("Brujah", 0), 4, false);
        e.add_minion(SeatId(1), plain("Ventrue", 0), 4, true);
        e.state.seats[0].library = vec![magnum, find_library("Blood Doll")].into();
        let opts = summon_history_search(&mut e, izhim, 1);
        assert!(opts.contains(&Choice::TakeFrom {
            zone: Zone::Library,
            card: magnum,
        }));
    }

    // Centralized Background Check (+1 pool on weapons): .44 Magnum (2 -> 3)
    // is excluded at X = 2 and found at X = 3.
    for (x, expected) in [(2, false), (3, true)] {
        let mut e = game(2);
        let a = e.add_minion(SeatId(0), plain("Brujah", 0), 5, false);
        superior(&mut e, a, "tem");
        e.add_minion(SeatId(0), plain("Brujah", 1), 4, false);
        e.add_minion(SeatId(1), plain("Ventrue", 0), 4, true);
        in_play(&mut e, 1, "Centralized Background Check", None);
        e.state.seats[0].library = vec![magnum, find_library("Blood Doll")].into();
        let opts = summon_history_search(&mut e, a, x);
        assert_eq!(
            opts.contains(&Choice::TakeFrom {
                zone: Zone::Library,
                card: magnum,
            }),
            expected,
            "X={x}"
        );
    }

    // Excluded: The Ankara Citadel, Turkey (halves blood costs *to play* only):
    // 2-blood Raptor is NOT found at X = 1.
    {
        let mut e = game(2);
        let a = e.add_minion(SeatId(0), plain("Brujah", 0), 5, false);
        superior(&mut e, a, "tem");
        e.add_minion(SeatId(0), plain("Brujah", 1), 4, false);
        e.add_minion(SeatId(1), plain("Ventrue", 0), 4, true);
        in_play(&mut e, 0, "Ankara Citadel, Turkey, The", Some(a));
        e.state.seats[0].library = vec![raptor, find_library("Blood Doll")].into();
        let opts = summon_history_search(&mut e, a, 1);
        assert!(!opts.contains(&Choice::TakeFrom {
            zone: Zone::Library,
            card: raptor,
        }));
    }

    // Excluded: Charisma (recruit ally actions only):
    // 2-pool Carlton Van Wyk is NOT found at X = 1.
    {
        let mut e = game(2);
        let a = e.add_minion(SeatId(0), plain("Brujah", 0), 5, false);
        superior(&mut e, a, "tem");
        e.add_minion(SeatId(0), plain("Brujah", 1), 4, false);
        e.add_minion(SeatId(1), plain("Ventrue", 0), 4, true);
        in_play(&mut e, 0, "Charisma", Some(a));
        e.state.seats[0].library = vec![carlton, find_library("Blood Doll")].into();
        let opts = summon_history_search(&mut e, a, 1);
        assert!(!opts.contains(&Choice::TakeFrom {
            zone: Zone::Library,
            card: carlton,
        }));
    }
}

#[test]
fn dark_web_procurer_applies_centralized_background_check() {
    let bat = find_library("Baseball Bat");
    let vest = find_library("Kevlar Vest");
    for cbc in [false, true] {
        let mut e = game(2);
        let p = e.add_ally(SeatId(0), find_library("Dark Web Procurer"));
        e.add_minion(SeatId(0), plain("Brujah", 0), 4, false);
        e.add_minion(SeatId(1), plain("Ventrue", 0), 4, true);
        if cbc {
            in_play(&mut e, 1, "Centralized Background Check", None);
        }
        e.state.seats[0].library = vec![bat, vest].into();
        fill_hand(&mut e, 0);
        let card = e
            .state
            .cards
            .iter()
            .position(|c| c.body == Some(p))
            .expect("its card") as u32;
        pick(&mut e, granted(card, p));
        let req = until(&mut e, SeatId(0), WindowLabel::LibrarySearch);
        assert!(req.options.contains(&Choice::FindCard(vest)));
        assert_eq!(req.options.contains(&Choice::FindCard(bat)), !cbc);
    }
}

#[test]
fn illegal_search_applies_centralized_background_check_and_bearer_discounts() {
    for (use_black_cat, expected) in [(false, true), (true, false)] {
        let mut e = game(2);
        e.add_minion(SeatId(0), plain("Brujah", 0), 4, false);
        let bearer = if use_black_cat {
            e.add_minion(SeatId(1), find_card("Black Cat"), 4, false)
        } else {
            e.add_minion(SeatId(1), plain("Ventrue", 0), 4, false)
        };
        let magnum = in_play(&mut e, 1, ".44 Magnum", Some(bearer));
        in_play(&mut e, 1, "Centralized Background Check", None);
        hand(&mut e, 0, &["Illegal Search and Seizure"]);
        e.at_master_phase();
        let req = request(&mut e);
        assert_eq!(
            req.options.contains(&master_on(0, Target::Card(magnum))),
            expected
        );
    }
}

#[test]
fn up_yours_reads_effective_weapon_pool_cost() {
    // Black Cat bears .44 Magnum (2 - 1 = 1 pool): Up Yours! hits for 1.
    {
        let mut e = game(2);
        let a = e.add_minion(SeatId(0), plain("Brujah", 0), 6, false);
        e.add_minion(SeatId(0), plain("Brujah", 1), 4, false);
        let bc = e.add_minion(SeatId(1), find_card("Black Cat"), 5, false);
        let magnum = in_play(&mut e, 1, ".44 Magnum", Some(bc));
        hand(&mut e, 0, &["Up Yours!"]);
        fight(&mut e, a, bc);
        pick_when(&mut e, play_on(0, 0, a, Target::Card(magnum)));
        let req = until(&mut e, SeatId(1), WindowLabel::CombatStrike);
        e.choose(index_of(&req, Choice::HandStrike));
        until(&mut e, SeatId(0), WindowLabel::MinionPhase);
        assert_eq!(blood(&e, bc), 5 - 1, "Black Cat's Magnum is 1 pool");
    }

    // Plain vampire bears .44 Magnum with Centralized Background Check (2 + 1 = 3):
    // Up Yours! hits for 3.
    {
        let mut e = game(2);
        let a = e.add_minion(SeatId(0), plain("Brujah", 0), 6, false);
        e.add_minion(SeatId(0), plain("Brujah", 1), 4, false);
        let x = e.add_minion(SeatId(1), plain("Ventrue", 0), 6, false);
        let magnum = in_play(&mut e, 1, ".44 Magnum", Some(x));
        in_play(&mut e, 0, "Centralized Background Check", None);
        hand(&mut e, 0, &["Up Yours!"]);
        fight(&mut e, a, x);
        pick_when(&mut e, play_on(0, 0, a, Target::Card(magnum)));
        let req = until(&mut e, SeatId(1), WindowLabel::CombatStrike);
        e.choose(index_of(&req, Choice::HandStrike));
        until(&mut e, SeatId(0), WindowLabel::MinionPhase);
        assert_eq!(blood(&e, x), 6 - 3, "CBC raises Magnum to 3 pool");
    }
}

#[test]
fn peace_treaty_and_jericho_founding_use_effective_pool_cost() {
    let anarch = fixture_vampire(|c| c.sect == Some(Sect::Anarch) && c.capacity >= 5, 0);

    // Peace Treaty: keeping .44 Magnum on Black Cat costs 1 pool; with CBC on
    // a plain vampire it costs 3 pool.
    for (use_black_cat, cbc, expected_cost) in [(true, false, 1), (false, true, 3)] {
        let mut e = game(2);
        let a = e.add_minion(SeatId(0), anarch, 5, false);
        let holder = if use_black_cat {
            e.add_minion(SeatId(0), find_card("Black Cat"), 5, false)
        } else {
            e.add_minion(SeatId(0), plain("Brujah", 0), 4, false)
        };
        e.add_minion(SeatId(1), plain("Ventrue", 0), 4, true);
        let magnum = in_play(&mut e, 0, ".44 Magnum", Some(holder));
        if cbc {
            in_play(&mut e, 1, "Centralized Background Check", None);
        }
        hand(&mut e, 0, &["Peace Treaty"]);
        pick(&mut e, play(0, 0, a));
        pick_when(&mut e, Choice::CastCardVote { favor: true });
        close_polling(&mut e);
        pick_when(&mut e, Choice::ChooseCard(magnum.0));
        pick_when(&mut e, Choice::Pass);
        to_window(&mut e, SeatId(0), WindowLabel::MinionPhase);
        assert!(e.state.cards[magnum.index()].in_play, "kept");
        assert_eq!(pool(&e)[0], 10 - expected_cost);
    }

    // Jericho Founding: keeping KRCG News Radio (2 pool) with Therbold Realty
    // (-1 location discount) costs 1 pool.
    {
        let mut e = game(2);
        let a = e.add_minion(SeatId(0), anarch, 5, false);
        e.add_minion(SeatId(0), plain("Brujah", 0), 4, false);
        e.add_minion(SeatId(1), plain("Ventrue", 0), 4, true);
        in_play(&mut e, 0, "Therbold Realty", None);
        let radio = in_play(&mut e, 0, "KRCG News Radio", None);
        hand(&mut e, 0, &["Jericho Founding"]);
        pick(&mut e, play(0, 0, a));
        pick_when(&mut e, Choice::CastCardVote { favor: true });
        close_polling(&mut e);
        pick_when(&mut e, Choice::ChooseCard(radio.0));
        pick_when(&mut e, Choice::Pass);
        to_window(&mut e, SeatId(0), WindowLabel::MinionPhase);
        assert!(e.state.cards[radio.index()].in_play, "kept");
        assert_eq!(pool(&e)[0], 10 - 1, "2 pool less Therbold Realty's 1");
    }
}

#[test]
fn zoning_board_and_tara_read_effective_card_cost() {
    // Zoning Board: returning KRCG News Radio (2 pool) whose controller has
    // Therbold Realty grants 1 pool (2 - 1).
    {
        let mut e = game(2);
        let a = e.add_minion(SeatId(0), plain("Toreador", 0), 4, false);
        e.add_minion(SeatId(0), plain("Toreador", 1), 4, false);
        e.add_minion(SeatId(1), plain("Ventrue", 0), 4, true);
        let zb = in_play(&mut e, 0, "Zoning Board", None);
        in_play(&mut e, 1, "Therbold Realty", None);
        let radio = in_play(&mut e, 1, "KRCG News Radio", None);
        fill_hand(&mut e, 1);
        let mark = use_at(zb, 0, None, Target::Card(radio));
        let mv = use_at(zb, 1, Some(a), Target::Card(radio));
        pick(&mut e, Choice::Pass);
        pick_when(&mut e, mark);
        to_minion_phase(&mut e, SeatId(0));
        pick(&mut e, mv);
        until(&mut e, SeatId(0), WindowLabel::MinionPhase);
        assert!(!e.state.cards[radio.index()].in_play);
        assert_eq!(
            e.state.seats[1].pool,
            10 + 1,
            "2 pool less Therbold Realty's 1"
        );
    }

    // Tara, The Hollow One: burning .44 Magnum (2 pool) on a Ravnos with
    // Centralized Background Check (+1 pool) grants 3 blood.
    {
        let mut e = game(2);
        let tara = e.add_ally(SeatId(0), find_library("Tara, The Hollow One"));
        let ravnos = e.add_minion(SeatId(0), plain("Ravnos", 0), 1, false);
        e.add_minion(SeatId(1), plain("Ventrue", 0), 4, true);
        let magnum = in_play(&mut e, 0, ".44 Magnum", Some(ravnos));
        in_play(&mut e, 1, "Centralized Background Check", None);
        let tara_card = e
            .state
            .cards
            .iter()
            .position(|c| c.body == Some(tara))
            .expect("Tara's card") as u32;
        pick(
            &mut e,
            use_at(CardId(tara_card), 1, Some(tara), Target::Card(magnum)),
        );
        until(&mut e, SeatId(0), WindowLabel::MinionPhase);
        assert!(!e.state.cards[magnum.index()].in_play);
        assert_eq!(blood(&e, ravnos), 1 + 3, "Magnum's 2 + CBC's 1");
    }
}
