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

#[test]
fn masochism_pays_freak_drive_on_zero_blood_vampire_including_canceled() {
    // Vampire starts at 1 blood, bleeds, spends its last blood on Conditioning
    // (now at 0 blood), then pays Freak Drive (1 blood) with Masochism's 1
    // counter: counter is spent, vampire stays at 0 blood and unlocks (entering
    // its mandatory hunt, paused at seat 1's block window).
    {
        let mut e = game(2);
        let a = e.add_minion(SeatId(0), plain("Ventrue", 0), 1, false);
        superior(&mut e, a, "for");
        superior(&mut e, a, "dom");
        e.add_minion(SeatId(0), plain("Ventrue", 1), 4, false);
        e.add_minion(SeatId(1), plain("Brujah", 0), 4, false);
        let maso = in_play_mode(&mut e, 0, "Masochism", Some(a), 0);
        e.state.cards[maso.index()].counters = 1;
        hand(&mut e, 0, &["Conditioning", "Freak Drive"]);
        pick(&mut e, bleed(a));
        // Play Conditioning [dom] (1 blood) without Masochism so vampire hits
        // 0 blood.
        pick_when(&mut e, play(0, 0, a));
        pick_when(&mut e, Choice::Pass);
        // After resolution, 0-blood vampire plays Freak Drive (Masochism
        // auto-pays).
        pick_when(&mut e, play(0, 0, a));
        let req = request(&mut e);
        assert_eq!(req.window, WindowLabel::ActionBlock);
        assert_eq!(blood(&e, a), 0);
        assert_eq!(e.state.cards[maso.index()].counters, 0);
        assert_eq!(
            e.action().map(|act| (act.acting, act.kind)),
            Some((a, ActionKind::Hunt))
        );
    }

    // Same play canceled by Power of All (cost still paid, ANK 20260216):
    // Masochism spends 1 counter instead of vampire blood; vampire stays at 0
    // blood and locked.
    {
        let mut e = game(2);
        let a = e.add_minion(SeatId(0), plain("Ventrue", 0), 1, false);
        superior(&mut e, a, "for");
        superior(&mut e, a, "dom");
        e.add_minion(SeatId(0), plain("Ventrue", 1), 4, false);
        let x1 = e.add_minion(SeatId(1), plain("Brujah", 0), 4, false);
        let x2 = e.add_minion(SeatId(1), plain("Brujah", 1), 4, false);
        e.state.minions[x1.index()].sect_override = Some(Sect::Anarch);
        e.state.minions[x2.index()].sect_override = Some(Sect::Anarch);
        let maso = in_play_mode(&mut e, 0, "Masochism", Some(a), 0);
        e.state.cards[maso.index()].counters = 1;
        hand(&mut e, 0, &["Conditioning", "Freak Drive"]);
        hand(&mut e, 1, &["Power of All"]);
        pick(&mut e, bleed(a));
        pick_when(&mut e, play(0, 0, a));
        pick_when(&mut e, Choice::Pass);
        pick_when(&mut e, play(0, 0, a));
        pick_when(&mut e, play(0, 0, x1));
        until(&mut e, SeatId(0), WindowLabel::MinionPhase);
        assert_eq!(blood(&e, a), 0);
        assert_eq!(e.state.cards[maso.index()].counters, 0);
        assert!(e.state.minions[a.index()].locked);
    }
}

#[test]
fn fatuus_mastery_pays_chimerstry_modifier_including_canceled() {
    // 1-blood vampire plays Fata Morgana ([CHI], 1 blood) using Fatuus
    // Mastery's counter: counter is spent, vampire keeps its 1 blood, and
    // bleed rises to 2.
    {
        let mut e = game(2);
        let a = e.add_minion(SeatId(0), plain("Ravnos", 0), 1, false);
        superior(&mut e, a, "chi");
        e.add_minion(SeatId(0), plain("Ravnos", 1), 4, false);
        e.add_minion(SeatId(1), plain("Brujah", 0), 4, true);
        let fatuus = in_play_mode(&mut e, 0, "Fatuus Mastery", Some(a), 1);
        e.state.cards[fatuus.index()].counters = 1;
        hand(&mut e, 0, &["Fata Morgana"]);
        pick(&mut e, bleed(a));
        pick_when(&mut e, play(0, 1, a));
        pick_when(&mut e, Choice::ResolveRider { card: fatuus.0 });
        until(&mut e, SeatId(0), WindowLabel::MinionPhase);
        assert_eq!(blood(&e, a), 1);
        assert_eq!(e.state.cards[fatuus.index()].counters, 0);
        assert_eq!(pool(&e)[1], 8);
    }

    // Same play canceled by Power of All (cost paid): Fatuus Mastery spends
    // its counter, vampire keeps its 1 blood, and bleed stays at 1.
    {
        let mut e = game(2);
        let a = e.add_minion(SeatId(0), plain("Ravnos", 0), 1, false);
        superior(&mut e, a, "chi");
        e.add_minion(SeatId(0), plain("Ravnos", 1), 4, false);
        let x1 = e.add_minion(SeatId(1), plain("Brujah", 0), 4, false);
        let x2 = e.add_minion(SeatId(1), plain("Brujah", 1), 4, false);
        e.state.minions[x1.index()].sect_override = Some(Sect::Anarch);
        e.state.minions[x2.index()].sect_override = Some(Sect::Anarch);
        let fatuus = in_play_mode(&mut e, 0, "Fatuus Mastery", Some(a), 1);
        e.state.cards[fatuus.index()].counters = 1;
        hand(&mut e, 0, &["Fata Morgana"]);
        hand(&mut e, 1, &["Power of All"]);
        pick(&mut e, bleed(a));
        pick_when(&mut e, play(0, 1, a));
        pick_when(&mut e, Choice::ResolveRider { card: fatuus.0 });
        pick_when(&mut e, play(0, 0, x1));
        until(&mut e, SeatId(0), WindowLabel::MinionPhase);
        assert_eq!(blood(&e, a), 1);
        assert_eq!(e.state.cards[fatuus.index()].counters, 0);
        assert_eq!(pool(&e)[1], 9);
    }
}

#[test]
fn sibling_counter_cost_sources_pay_and_respect_cancels() {
    // Ravnos Carnival (Off::Counters, Taken::Kept): pays Sensory Deprivation's
    // 3 blood cost on a 1-blood Ravnos (ResolveRider elides as sole option)
    // and burns when emptied; action card canceled as played spends none.
    {
        let mut e = game(2);
        let r = e.add_minion(SeatId(0), plain("Ravnos", 0), 1, false);
        superior(&mut e, r, "chi");
        e.add_minion(SeatId(0), plain("Ravnos", 1), 4, false);
        let victim = e.add_minion(SeatId(1), plain("Brujah", 0), 4, false);
        e.state.minions[victim.index()].locked = true;
        let carnival = in_play(&mut e, 0, "Ravnos Carnival", None);
        e.state.cards[carnival.index()].counters = 3;
        hand(&mut e, 0, &["Sensory Deprivation"]);
        pick(&mut e, play_on(0, 3, r, Target::Minion(victim)));
        pick_when(&mut e, set_x(3));
        until(&mut e, SeatId(0), WindowLabel::MinionPhase);
        assert_eq!(blood(&e, r), 1);
        assert!(!e.state.cards[carnival.index()].in_play);
    }
    {
        let mut e = game(2);
        let r = e.add_minion(SeatId(0), plain("Ravnos", 0), 1, false);
        superior(&mut e, r, "chi");
        e.add_minion(SeatId(0), plain("Ravnos", 1), 4, false);
        let victim = e.add_minion(SeatId(1), plain("Brujah", 0), 4, false);
        e.state.minions[victim.index()].locked = true;
        let carnival = in_play(&mut e, 0, "Ravnos Carnival", None);
        e.state.cards[carnival.index()].counters = 3;
        hand(&mut e, 0, &["Sensory Deprivation"]);
        hand(&mut e, 1, &["Direct Intervention"]);
        pick(&mut e, play_on(0, 3, r, Target::Minion(victim)));
        pick_when(&mut e, set_x(3));
        pick_when(&mut e, master_on(0, Target::None));
        until(&mut e, SeatId(0), WindowLabel::MinionPhase);
        assert_eq!(blood(&e, r), 1);
        assert_eq!(e.state.cards[carnival.index()].counters, 3);
    }

    // Ravnos Cache (Off::Counters, Taken::Lock): pays Concealed Weapon's
    // .44 Magnum (2 pool) with 2 counters and locks; canceled as played never
    // locks or spends counters (ANK 20230620).
    for canceled in [false, true] {
        let mut e = game(2);
        let a = e.add_minion(SeatId(0), plain("Brujah", 0), 4, false);
        e.add_minion(SeatId(0), plain("Brujah", 1), 4, false);
        let x = e.add_minion(SeatId(1), plain("Ventrue", 0), 4, false);
        let cache = in_play(&mut e, 0, "Ravnos Cache", None);
        e.state.cards[cache.index()].counters = 2;
        hand(&mut e, 0, &["Concealed Weapon", ".44 Magnum"]);
        if canceled {
            hand(&mut e, 1, &["Direct Intervention"]);
        }
        pick(&mut e, bleed(a));
        pick_when(&mut e, Choice::DeclareBlock { minion: x });
        pick_when(&mut e, play(0, 0, a));
        pick_when(&mut e, Choice::ResolveRider { card: cache.0 });
        pick_when(&mut e, set_x(2));
        if canceled {
            pick_when(&mut e, master_on(0, Target::None));
        }
        until(&mut e, SeatId(0), WindowLabel::MinionPhase);
        assert_eq!(pool(&e)[0], 10);
        assert_eq!(
            e.state.cards[cache.index()].counters,
            if canceled { 2 } else { 0 }
        );
        assert_eq!(e.state.cards[cache.index()].locked, !canceled);
    }

    // Investment (Alan Sovereign ADV): pays equipment pool cost with counters.
    {
        let mut e = game(2);
        let alan_card = zvtes::crypt::CRYPT
            .iter()
            .position(|c| c.name == "Alan Sovereign" && c.adv)
            .expect("Alan Sovereign (ADV)") as u16;
        let alan = e.add_minion(SeatId(0), alan_card, 4, false);
        e.add_minion(SeatId(0), plain("Ventrue", 0), 4, false);
        e.add_minion(SeatId(1), plain("Brujah", 0), 4, true);
        let horde = in_play(&mut e, 0, "Secret Horde", None);
        e.state.cards[horde.index()].counters = 2;
        hand(&mut e, 0, &[".44 Magnum"]);
        pick(&mut e, play(0, 0, alan));
        pick_when(&mut e, Choice::ResolveRider { card: horde.0 });
        pick_when(&mut e, set_x(2));
        until(&mut e, SeatId(0), WindowLabel::MinionPhase);
        assert_eq!(pool(&e)[0], 10);
        assert_eq!(e.state.cards[horde.index()].counters, 0);
    }

    // Hackerspace (Anarch equipment) and Trophy: Wealth (BearerEquip).
    {
        let mut e = game(2);
        let a = e.add_minion(SeatId(0), plain("Brujah", 0), 4, false);
        e.state.minions[a.index()].sect_override = Some(Sect::Anarch);
        e.add_minion(SeatId(0), plain("Brujah", 1), 4, false);
        e.add_minion(SeatId(1), plain("Ventrue", 0), 4, true);
        let hs = in_play(&mut e, 0, "Hackerspace", None);
        e.state.cards[hs.index()].counters = 2;
        hand(&mut e, 0, &[".44 Magnum"]);
        pick(&mut e, play(0, 0, a));
        pick_when(&mut e, Choice::ResolveRider { card: hs.0 });
        pick_when(&mut e, set_x(2));
        until(&mut e, SeatId(0), WindowLabel::MinionPhase);
        assert_eq!(pool(&e)[0], 10);
        assert_eq!(e.state.cards[hs.index()].counters, 0);
    }

    {
        let mut e = game(2);
        let a = e.add_minion(SeatId(0), plain("Brujah", 0), 4, false);
        e.add_minion(SeatId(0), plain("Brujah", 1), 4, false);
        e.add_minion(SeatId(1), plain("Ventrue", 0), 4, true);
        let wealth = in_play(&mut e, 0, "Trophy: Wealth", Some(a));
        e.state.cards[wealth.index()].counters = 2;
        hand(&mut e, 0, &[".44 Magnum"]);
        pick(&mut e, play(0, 0, a));
        pick_when(&mut e, Choice::ResolveRider { card: wealth.0 });
        pick_when(&mut e, set_x(2));
        until(&mut e, SeatId(0), WindowLabel::MinionPhase);
        assert_eq!(pool(&e)[0], 10);
        assert!(!e.state.cards[wealth.index()].in_play);
    }
}

#[test]
fn split_mode_discipline_blood_discounts_read_played_line() {
    // Both ClanDisciplineBloodOff (The Path of Paradox) and
    // HostDisciplineBloodOff (Karavalanisha Vrana) map split-mode play indices
    // through `cards::library_mode` (spec §1.12.2):
    // - Fata Morgana mode 2 (`lines: &[0, 1, 1]`, mode >= lib.modes.len()):
    //   [CHI] 1 -> 0 blood.
    // - Mirror's Visage mode 2 (`lines: &[0, 1, 1]`, mode >= lib.modes.len()):
    //   [CHI] 1 -> 0 blood.
    // - Sensory Deprivation mode 1 (`lines[1] == 0 != 1`, [chi]) and mode 3
    //   (`lines[3] == 1`, mode >= lib.modes.len(), [CHI]): 3 -> 2 blood.
    for discount in ["Path of Paradox, The", "Karavalanisha Vrana"] {
        // Fata Morgana mode 2 (stealth + bleed, [CHI]): 0 blood on a 1-blood
        // Ravnos.
        {
            let mut e = game(2);
            let r = e.add_minion(SeatId(0), plain("Ravnos", 0), 1, false);
            superior(&mut e, r, "chi");
            e.add_minion(SeatId(0), plain("Ravnos", 1), 4, false);
            let x = e.add_minion(SeatId(1), plain("Brujah", 0), 4, false);
            let host = (discount == "Karavalanisha Vrana").then_some(r);
            in_play(&mut e, 0, discount, host);
            assert_eq!(
                e.state
                    .effective_card_cost(SeatId(0), Some(r), find_library("Fata Morgana"), 2),
                (0, 0),
                "{discount} on Fata Morgana mode 2"
            );
            hand(&mut e, 0, &["Fata Morgana"]);
            pick(&mut e, bleed(r));
            pick_when(&mut e, Choice::DeclareBlock { minion: x });
            pick_when(&mut e, play(0, 2, r));
            until(&mut e, SeatId(0), WindowLabel::MinionPhase);
            assert_eq!(
                blood(&e, r),
                1,
                "{discount} discounts Fata Morgana mode 2 to 0"
            );
            assert_eq!(pool(&e)[1], 8, "bleed +1 resolved unblocked");
        }

        // Mirror's Visage mode 2 (directed +2 stealth, [CHI]): 0 blood on a
        // 1-blood Ravnos.
        {
            let mut e = game(2);
            let r = e.add_minion(SeatId(0), plain("Ravnos", 0), 1, false);
            superior(&mut e, r, "chi");
            e.add_minion(SeatId(0), plain("Ravnos", 1), 4, false);
            let x = e.add_minion(SeatId(1), plain("Brujah", 0), 4, false);
            let host = (discount == "Karavalanisha Vrana").then_some(r);
            in_play(&mut e, 0, discount, host);
            assert_eq!(
                e.state
                    .effective_card_cost(SeatId(0), Some(r), find_library("Mirror's Visage"), 2),
                (0, 0),
                "{discount} on Mirror's Visage mode 2"
            );
            hand(&mut e, 0, &["Mirror's Visage"]);
            pick(&mut e, bleed(r));
            pick_when(&mut e, Choice::DeclareBlock { minion: x });
            pick_when(&mut e, play(0, 2, r));
            until(&mut e, SeatId(0), WindowLabel::MinionPhase);
            assert_eq!(
                blood(&e, r),
                1,
                "{discount} discounts Mirror's Visage mode 2 to 0"
            );
            assert_eq!(pool(&e)[1], 9, "bleed resolved unblocked");
        }

        // Sensory Deprivation (3 blood -> 2 blood): mode 3 (vampire target,
        // `mode >= lib.modes.len()`, [CHI]) and mode 1 (ally target,
        // `lines[1] == 0 != 1`, [chi]) are payable by a 2-blood Ravnos only
        // with the discount.
        for (mode, ally) in [(3, false), (1, true)] {
            let mut e = game(2);
            let r = e.add_minion(SeatId(0), plain("Ravnos", 0), 2, false);
            superior(&mut e, r, "chi");
            e.add_minion(SeatId(0), plain("Ravnos", 1), 4, false);
            let target = if ally {
                let a = e.add_ally(SeatId(1), find_library("Carlton Van Wyk"));
                e.state.minions[a.index()].locked = true;
                a
            } else {
                let v = e.add_minion(SeatId(1), plain("Brujah", 0), 4, false);
                e.state.minions[v.index()].locked = true;
                v
            };
            let host = (discount == "Karavalanisha Vrana").then_some(r);
            in_play(&mut e, 0, discount, host);
            assert_eq!(
                e.state.effective_card_cost(
                    SeatId(0),
                    Some(r),
                    find_library("Sensory Deprivation"),
                    mode
                ),
                (0, 2),
                "{discount} on Sensory Deprivation mode {mode}"
            );
            hand(&mut e, 0, &["Sensory Deprivation"]);
            pick(&mut e, play_on(0, mode, r, Target::Minion(target)));
            until(&mut e, SeatId(0), WindowLabel::MinionPhase);
            assert_eq!(
                blood(&e, r),
                0,
                "{discount} discounts Sensory Deprivation mode {mode} from 3 to 2"
            );
            assert!(
                e.state
                    .cards
                    .iter()
                    .any(|c| c.in_play && c.host == Some(target)),
                "Sensory Deprivation mode {mode} resolved onto target"
            );
        }
    }

    // Non-identity `lines[mode] != mode` where `mode < lib.modes.len()` has
    // different Discipline tags at `lib.modes[mode]` vs
    // `lib.modes[lines[mode]]`:
    // 1. Steely Tenacity (`lines: &[0, 0, 1, 2]`, tags: [ani], [dom], [qui],
    //    1 blood) under The Path of Blood (Banu Haqim -1 blood on [qui]):
    //    - mode 2 (`lines[2] == 1`, [dom]) gets no [qui] discount (1 blood);
    //    - mode 3 (`lines[3] == 2`, [qui], mode >= len) gets it (0 blood).
    {
        let mut e = game(2);
        let bh = e.add_minion(SeatId(0), plain("Banu Haqim", 0), 4, false);
        e.state.minions[bh.index()].sect_override = Some(Sect::Anarch);
        superior(&mut e, bh, "dom");
        superior(&mut e, bh, "qui");
        e.add_minion(SeatId(0), plain("Banu Haqim", 1), 4, false);
        e.add_minion(SeatId(1), plain("Brujah", 0), 4, true);
        in_play(&mut e, 0, "Path of Blood, The", None);
        let st = find_library("Steely Tenacity");
        assert_eq!(
            e.state.effective_card_cost(SeatId(0), Some(bh), st, 2),
            (0, 1),
            "Steely Tenacity mode 2 is [dom], not [qui]"
        );
        assert_eq!(
            e.state.effective_card_cost(SeatId(0), Some(bh), st, 3),
            (0, 0),
            "Steely Tenacity mode 3 is [qui] and gets The Path of Blood discount"
        );
        // Play mode 2 ([dom]) and mode 3 ([qui]) in real play to verify actual
        // blood spent.
        hand(&mut e, 0, &["Steely Tenacity"]);
        pick(&mut e, play(0, 2, bh));
        until(&mut e, SeatId(0), WindowLabel::MinionPhase);
        assert_eq!(blood(&e, bh), 3, "mode 2 ([dom]) paid 1 blood");
    }
    {
        let mut e = game(2);
        let bh = e.add_minion(SeatId(0), plain("Banu Haqim", 0), 4, false);
        e.state.minions[bh.index()].sect_override = Some(Sect::Anarch);
        superior(&mut e, bh, "qui");
        superior(&mut e, bh, "pre");
        e.add_minion(SeatId(0), plain("Banu Haqim", 1), 4, false);
        let v = e.add_minion(SeatId(1), plain("Brujah", 0), 4, false);
        e.state.minions[v.index()].locked = true;
        in_play(&mut e, 0, "Path of Blood, The", None);
        hand(&mut e, 0, &["Steely Tenacity", "Majesty"]);
        pick(&mut e, play_on(0, 3, bh, Target::Minion(v)));
        until(&mut e, SeatId(0), WindowLabel::CombatStrike);
        assert_eq!(blood(&e, bh), 4, "mode 3 ([qui]) discounted to 0 blood");
    }

    // 2. Shattering Crescendo (`lines: &[0, 0, 1, 2]`, tags: [pro], [mel],
    //    [MEL], 1 blood) under The Path of the Feral Heart (Gangrel antitribu
    //    -1 blood on [pro]): mode 1 (`lines[1] == 0 != 1`, [pro], while raw
    //    `lib.modes[1]` is [mel]) MUST get the [pro] discount (0 blood).
    {
        let mut e = game(2);
        let ga = e.add_minion(SeatId(0), plain("Gangrel antitribu", 0), 4, false);
        superior(&mut e, ga, "pro");
        e.add_minion(SeatId(0), plain("Gangrel antitribu", 1), 4, false);
        let v = e.add_minion(SeatId(1), plain("Brujah", 0), 4, true);
        let retainer = in_play(&mut e, 1, "Raven Spy", Some(v));
        in_play(&mut e, 0, "Path of the Feral Heart, The", None);
        assert_eq!(
            e.state.effective_card_cost(
                SeatId(0),
                Some(ga),
                find_library("Shattering Crescendo"),
                1
            ),
            (0, 0),
            "Shattering Crescendo mode 1 is [pro] via lines[1]=0"
        );
        hand(&mut e, 0, &["Shattering Crescendo"]);
        pick(&mut e, play_on(0, 1, ga, Target::Card(retainer)));
        until(&mut e, SeatId(0), WindowLabel::MinionPhase);
        assert_eq!(
            blood(&e, ga),
            4,
            "Shattering Crescendo mode 1 discounted to 0"
        );
    }
}
