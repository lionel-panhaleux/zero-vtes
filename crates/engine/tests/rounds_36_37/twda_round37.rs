//! Round 37: the promo-only cards, the last of the pool. Windows with a
//! single option are elided, so the scripts only stop where a real decision
//! exists.

use zvtes::cards::{AbilitySource, Target};
use zvtes::crypt::{Sect, Title, CRYPT};
use zvtes::decision::{ActionKind, Choice, WindowLabel};
use zvtes::game::Engine;
use zvtes::ids::{MinionId, SeatId};
use zvtes::state::{find_library, CardId};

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

/// The `nth` textless vampire of `clan` with a capacity in `caps`.
#[track_caller]
fn of_clan(clan: &str, caps: std::ops::RangeInclusive<u8>, nth: usize) -> u16 {
    textless(|c| c.clan == clan && caps.contains(&c.capacity), nth)
}

/// The `nth` textless vampire of `sect` with a capacity in `caps`.
#[track_caller]
fn of_sect(sect: Sect, caps: std::ops::RangeInclusive<u8>, nth: usize) -> u16 {
    textless(|c| c.sect == Some(sect) && caps.contains(&c.capacity), nth)
}

/// The crypt card `name` (not advanced).
#[track_caller]
fn find_card(name: &str) -> u16 {
    CRYPT
        .iter()
        .position(|c| c.name == name && !c.adv)
        .unwrap_or_else(|| panic!("no {name}")) as u16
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

/// The card `name` entered play (itself, not a stand-in) on `host`, out of
/// every ash heap: its id.
#[track_caller]
fn placed_on(e: &Engine, name: &str, host: Option<MinionId>) -> CardId {
    let card = find_library(name);
    assert!(
        e.state.seats.iter().all(|s| !s.ash.contains(&card)),
        "{name} in an ash heap"
    );
    let i = e
        .state
        .cards
        .iter()
        .position(|c| c.card == card && c.in_play && !c.effect_only && c.host == host)
        .unwrap_or_else(|| panic!("{name} not in play on {host:?}"));
    CardId(i as u32)
}

/// The stealth of the action under way.
fn stealth(e: &Engine) -> i32 {
    e.action().expect("an action").stealth(&e.state)
}

// ---- Cloak of the Abalone -----------------------------------------------------

/// Cloak of the Abalone: equipped, its bearer's bleed is blocked by no
/// Toreador nor Toreador antitribu; a Ventrue still may.
#[test]
fn cloak_of_the_abalone_bars_toreador_blocks() {
    let mut e = game(2);
    let b = e.add_minion(SeatId(0), of_clan("Brujah", 4..=11, 0), 4, false);
    e.add_minion(SeatId(0), of_clan("Brujah", 4..=11, 1), 4, false);
    let t = e.add_minion(SeatId(1), of_clan("Toreador", 4..=11, 0), 4, false);
    let ta = e.add_minion(
        SeatId(1),
        of_clan("Toreador antitribu", 4..=11, 0),
        4,
        false,
    );
    let v = e.add_minion(SeatId(1), of_clan("Ventrue", 4..=11, 0), 4, false);
    hand(&mut e, 0, &["Cloak of the Abalone"]);
    pick(&mut e, play(0, 0, b));
    until(&mut e, SeatId(0), WindowLabel::MinionPhase);
    placed_on(&e, "Cloak of the Abalone", Some(b));
    e.state.minions[b.index()].locked = false;
    pick(&mut e, bleed(b));
    let req = offering(&mut e, block(v));
    assert!(!req.options.contains(&block(t)), "Toreador");
    assert!(!req.options.contains(&block(ta)), "Toreador antitribu");
}

// ---- Rogue --------------------------------------------------------------------

/// Rogue: played (a trifle) only on a vampire that committed diablerie since
/// its player's last turn [LSJ 20020429]; any other Methuselah's vampire
/// then enters combat with the bearer as a Ⓓ action, +1 stealth with
/// Auspex; never the bearer's controller's own (rules-qa 17.3).
#[test]
fn rogue_lets_others_hunt_a_diablerist() {
    let mut e = game(2);
    let d = e.add_minion(SeatId(1), of_clan("Brujah", 4..=11, 0), 4, false);
    let clean = e.add_minion(SeatId(1), of_clan("Brujah", 4..=11, 1), 4, false);
    let mine = e.add_minion(SeatId(1), of_clan("Ventrue", 4..=11, 0), 4, false);
    let a = e.add_minion(SeatId(0), vampire_with("aus", 0), 4, false);
    let n = e.add_minion(SeatId(0), of_clan("Ventrue", 4..=11, 1), 4, false);
    e.state.seats[0].previous_turn = 3;
    e.state.minions[d.index()].diableries.0.push((4, None));
    hand(&mut e, 0, &["Rogue"]);
    e.at_master_phase();
    let req = request(&mut e);
    assert!(!req.options.contains(&master_at(0, Target::Minion(clean))));
    e.choose(index_of(&req, master_at(0, Target::Minion(d))));
    request(&mut e);
    let rogue = placed_on(&e, "Rogue", Some(d));
    let req = until(&mut e, SeatId(0), WindowLabel::MinionPhase);
    assert!(req
        .options
        .contains(&use_at(rogue, 0, Some(n), Target::Minion(d))));
    e.choose(index_of(&req, use_at(rogue, 0, Some(a), Target::Minion(d))));
    request(&mut e);
    assert_eq!(stealth(&e), 1, "Auspex");
    let req = until(&mut e, SeatId(1), WindowLabel::MinionPhase);
    assert!(!req
        .options
        .contains(&use_at(rogue, 0, Some(mine), Target::Minion(d))));
}

// ---- Rubicon ------------------------------------------------------------------

/// Rubicon: a titled vampire burns a younger untitled vampire that burned
/// one of its Methuselah's non-Red List vampires since that Methuselah's
/// last turn [LSJ 20020429]; the diablerist of one of them qualifies (its
/// diablerie recorded), one burned before the last turn does not.
#[test]
fn rubicon_burns_the_burner_of_your_vampire() {
    let mut e = game(2);
    let p = e.add_minion(SeatId(0), of_sect(Sect::Camarilla, 7..=11, 0), 4, false);
    e.state.minions[p.index()].granted_title = Some(Title::Prince("Chicago"));
    e.add_minion(SeatId(0), of_sect(Sect::Camarilla, 4..=8, 0), 4, false);
    let victim = e.add_minion(SeatId(0), of_sect(Sect::Camarilla, 4..=8, 1), 0, true);
    let d = e.add_minion(SeatId(1), of_clan("Brujah", 4..=6, 0), 4, false);
    let old = e.add_minion(SeatId(1), of_clan("Brujah", 4..=6, 1), 4, false);
    e.state.seats[0].previous_turn = 3;
    e.state.active = SeatId(1);
    e.state.turn = 5;
    hand(&mut e, 1, &[]);
    let req = until(&mut e, SeatId(1), WindowLabel::MinionPhase);
    e.choose(index_of(
        &req,
        Choice::TakeAction {
            minion: d,
            action: ActionKind::Diablerie,
            target: Some(victim),
        },
    ));
    let _ = until(&mut e, SeatId(0), WindowLabel::MinionPhase);
    assert!(!e.state.minions[victim.index()].in_play, "diablerized");
    assert_eq!(e.state.minions[d.index()].burned_vampires.0.len(), 1);
    let last = e.state.seats[0].previous_turn;
    e.state.minions[old.index()]
        .burned_vampires
        .0
        .push((last, SeatId(0)));
    hand(&mut e, 0, &["Rubicon"]);
    let req = request(&mut e);
    assert!(
        !req.options.contains(&play_at(0, 0, p, Target::Minion(old))),
        "before the last turn"
    );
    e.choose(index_of(&req, play_at(0, 0, p, Target::Minion(d))));
    until(&mut e, SeatId(0), WindowLabel::MinionPhase);
    assert!(!e.state.minions[d.index()].in_play, "burned");
}

// ---- The Marrakesh Codex -------------------------------------------------------

/// The Marrakesh Codex: put in play; locked to reorder the top 4 of its
/// controller's library; another Methuselah's vampire steals it, never one
/// of its own controller's (rules-qa 90.4).
#[test]
fn the_marrakesh_codex_reorders_and_is_stolen() {
    let mut e = game(2);
    let own = e.add_minion(SeatId(0), of_clan("Brujah", 4..=11, 0), 4, false);
    e.add_minion(SeatId(0), of_clan("Brujah", 4..=11, 1), 4, false);
    let thief = e.add_minion(SeatId(1), of_clan("Ventrue", 4..=11, 0), 4, false);
    e.add_minion(SeatId(1), of_clan("Ventrue", 4..=11, 1), 4, false);
    for _ in 0..3 {
        for name in [
            "Deflection",
            "Bonding",
            "Conditioning",
            "Dominate Kine",
            "Seduction",
        ] {
            e.state.seats[0].library.push(find_library(name));
        }
    }
    hand(&mut e, 0, &["Marrakesh Codex, The"]);
    e.at_master_phase();
    pick(&mut e, master_play(0));
    request(&mut e);
    let codex = placed_on(&e, "Marrakesh Codex, The", None);
    pick(&mut e, use_at(codex, 0, None, Target::None));
    let req = request(&mut e);
    assert_eq!(req.window, WindowLabel::ResolutionChoice, "the reorder");
    assert!(e.state.cards[codex.index()].locked);
    let req = until(&mut e, SeatId(0), WindowLabel::MinionPhase);
    assert!(!req
        .options
        .contains(&use_at(codex, 1, Some(own), Target::None)));
    let req = until(&mut e, SeatId(1), WindowLabel::MinionPhase);
    e.choose(index_of(&req, use_at(codex, 1, Some(thief), Target::None)));
    until(&mut e, SeatId(1), WindowLabel::MinionPhase);
    assert_eq!(e.state.card_controller(codex), SeatId(1));
}

// ---- Crusade: Aragon ----------------------------------------------------------

/// The `nth` textless Sabbat vampire of capacity 4 to 7.
fn sabbat(nth: usize) -> u16 {
    textless(
        |c| c.sect == Some(Sect::Sabbat) && (4..=7).contains(&c.capacity),
        nth,
    )
}

/// Seat 0's `a` plays the political action card in hand slot 0, chooses
/// `terms` once the action succeeds, and wins its referendum.
fn pass_referendum(e: &mut Engine, a: MinionId, terms: &[Choice]) {
    pick(e, play(0, 0, a));
    for &t in terms {
        pick_when(e, t);
    }
    to_referendum(e);
    for _ in 0..50 {
        let req = request(e);
        if req.window != WindowLabel::ReferendumPolling {
            break;
        }
        let card_vote = Choice::CastCardVote { favor: true };
        if let Some(i) = req
            .options
            .iter()
            .position(|o| *o == card_vote || *o == votes(a, true))
        {
            e.choose(i);
            continue;
        }
        e.choose(fallback(&req));
    }
}

/// Crusade: Aragon: passed, on its Sabbat caller as Archbishop of Aragon;
/// with Lucita in play and Sabbat (another Methuselah's, in torpor), on her
/// instead; a Lucita not Sabbat leaves it to the caller.
#[test]
fn crusade_aragon_goes_to_a_sabbat_lucita() {
    for (lucita_sabbat, to_lucita) in [(None, false), (Some(false), false), (Some(true), true)] {
        let mut e = game(2);
        let a = e.add_minion(SeatId(0), sabbat(0), 4, false);
        e.add_minion(SeatId(0), sabbat(1), 4, false);
        e.add_minion(SeatId(1), plain("Ventrue", 0), 4, false);
        let lucita = lucita_sabbat.map(|sabbat| {
            let l = e.add_minion(SeatId(1), find_card("Lucita"), 4, true);
            if sabbat {
                e.state.minions[l.index()].sect_override = Some(Sect::Sabbat);
            }
            l
        });
        hand(&mut e, 0, &["Crusade: Aragon"]);
        pass_referendum(&mut e, a, &[]);
        request(&mut e);
        let on = if to_lucita { lucita.unwrap() } else { a };
        placed_on(&e, "Crusade: Aragon", Some(on));
        assert_eq!(
            e.state.title_of(on),
            Title::Archbishop("Aragon"),
            "{lucita_sabbat:?}"
        );
    }
}

// ---- Imperator ----------------------------------------------------------------

/// Imperator: not played with no Camarilla vampire of capacity 8 or more
/// [LSJ 20100129] [ANK 20191228]; passed, on the chosen one as the 3-vote
/// Imperator, merged Karsh's title [ANK 20190407].
#[test]
fn imperator_titles_a_big_camarilla_vampire() {
    let mut e = game(2);
    let a = e.add_minion(SeatId(0), of_sect(Sect::Camarilla, 4..=7, 0), 4, false);
    e.add_minion(SeatId(0), of_sect(Sect::Camarilla, 4..=7, 1), 4, false);
    e.add_minion(SeatId(1), of_sect(Sect::Camarilla, 4..=7, 2), 4, false);
    hand(&mut e, 0, &["Imperator"]);
    assert!(
        !request(&mut e).options.contains(&play(0, 0, a)),
        "no one to choose"
    );
    let big = e.add_minion(SeatId(1), find_card("Lazarus James"), 4, false);
    pass_referendum(&mut e, a, &[]);
    request(&mut e);
    placed_on(&e, "Imperator", Some(big));
    assert_eq!(
        e.state.title_of(big),
        Title::Camarilla {
            name: "Imperator",
            votes: 3
        }
    );
}

/// Imperator: its bearer casts its title's 3 votes and the card's 3 more in
/// a blood hunt referendum (Veles' Hunt's, a blood hunt for its readers:
/// round 29's red, as Karsh's +3).
#[test]
fn imperator_adds_three_votes_in_blood_hunts() {
    let mut e = game(2);
    let big = e.add_minion(SeatId(0), find_card("Lazarus James"), 4, false);
    let g = e.add_minion(SeatId(0), of_clan("Gangrel", 6..=6, 0), 4, false);
    let y = e.add_minion(SeatId(1), of_sect(Sect::Camarilla, 4..=4, 0), 4, false);
    e.add_minion(SeatId(1), of_sect(Sect::Camarilla, 4..=7, 1), 4, false);
    in_play(&mut e, 0, "Imperator", Some(big));
    hand(&mut e, 0, &["Veles' Hunt"]);
    pick(&mut e, play(0, 0, g));
    pick_when(&mut e, Choice::CastCardVote { favor: true });
    let r = e.referendum().expect("referendum");
    assert_eq!(r.terms.minions, vec![y]);
    assert!(r.is_blood_hunt());
    assert_eq!(
        r.votes_cast(&e.state, big, true),
        6,
        "3 + 3 in a blood hunt"
    );
}

/// Imperator: its bearer plays Blood Hunt from his player's ash heap as a
/// prince, as Karsh's text does; another untitled vampire does not.
#[test]
fn imperator_plays_blood_hunt_from_the_ash_heap() {
    let mut e = game(2);
    let big = e.add_minion(SeatId(0), find_card("Lazarus James"), 4, false);
    let other = e.add_minion(SeatId(0), of_sect(Sect::Camarilla, 4..=7, 0), 4, false);
    let v = e.add_minion(SeatId(1), of_sect(Sect::Camarilla, 4..=7, 1), 4, false);
    e.add_minion(SeatId(1), of_sect(Sect::Camarilla, 4..=7, 2), 4, false);
    in_play(&mut e, 0, "Imperator", Some(big));
    e.state.seats[0].ash.push(find_library("Blood Hunt"));
    for _ in 0..3 {
        e.state.seats[0].library.push(find_library("Form of Mist"));
    }
    hand(&mut e, 0, &["Form of Mist"]);
    fill_hand(&mut e, 0);
    let req = expect(&mut e, SeatId(0), WindowLabel::MinionPhase);
    let ash = e.state.seats[0].hand.len() as u8;
    assert!(!req
        .options
        .contains(&play_at(ash, 0, other, Target::Minion(v))));
    e.choose(index_of(&req, play_at(ash, 0, big, Target::Minion(v))));
    until(&mut e, SeatId(0), WindowLabel::MinionPhase);
    placed_on(&e, "Blood Hunt", Some(v));
}

// ---- House of Sorrow ----------------------------------------------------------

/// House of Sorrow: locked to unlock a locked non-minion card its controller
/// controls (never itself, never an ally); both then skip the next unlock
/// phase, unlocking the one after.
#[test]
fn house_of_sorrow_unlocks_a_card_both_skipping_the_next_unlock() {
    let mut e = game(2);
    let m = e.add_minion(SeatId(0), of_clan("Brujah", 4..=11, 0), 4, false);
    e.add_minion(SeatId(1), of_clan("Ventrue", 4..=11, 0), 4, false);
    let house = in_play(&mut e, 0, "House of Sorrow", None);
    let gun = in_play(&mut e, 0, ".44 Magnum", Some(m));
    e.state.cards[gun.index()].locked = true;
    let req = request(&mut e);
    assert!(!req
        .options
        .contains(&use_at(house, 0, None, Target::Card(house))));
    e.choose(index_of(&req, use_at(house, 0, None, Target::Card(gun))));
    request(&mut e);
    assert!(!e.state.cards[gun.index()].locked);
    assert!(e.state.cards[house.index()].locked);
    e.state.cards[gun.index()].locked = true;
    until(&mut e, SeatId(1), WindowLabel::UnlockAbilities);
    until(&mut e, SeatId(0), WindowLabel::UnlockAbilities);
    assert!(e.state.cards[gun.index()].locked, "the next unlock skipped");
    assert!(e.state.cards[house.index()].locked);
    until(&mut e, SeatId(1), WindowLabel::UnlockAbilities);
    until(&mut e, SeatId(0), WindowLabel::UnlockAbilities);
    assert!(!e.state.cards[gun.index()].locked, "the one after");
    assert!(!e.state.cards[house.index()].locked);
}

// ---- Path of the Void ---------------------------------------------------------

/// Path of the Void: on a vampire of its player following no path (a Sabbat
/// path counting: RTR 20250612, owner 2026-11-28); +1 stealth, -1 bleed; a
/// Ⓓ action for 1 damage on any minion.
#[test]
fn path_of_the_void_on_a_pathless_vampire() {
    let mut e = game(2);
    let v = e.add_minion(SeatId(0), of_clan("Brujah", 5..=11, 0), 4, false);
    let pathed = e.add_minion(SeatId(0), sabbat(0), 4, false);
    e.state.minions[pathed.index()].path_override = Some("Caine");
    let t = e.add_minion(SeatId(1), of_clan("Ventrue", 4..=11, 0), 4, false);
    e.add_minion(SeatId(1), of_clan("Ventrue", 4..=11, 1), 4, false);
    hand(&mut e, 0, &["Path of the Void"]);
    e.at_master_phase();
    let req = request(&mut e);
    assert!(
        !req.options.contains(&master_at(0, Target::Minion(pathed))),
        "a Sabbat path"
    );
    assert!(
        !req.options.contains(&master_at(0, Target::Minion(t))),
        "not yours"
    );
    e.choose(index_of(&req, master_at(0, Target::Minion(v))));
    request(&mut e);
    let path = placed_on(&e, "Path of the Void", Some(v));
    assert!(e.state.follows_a_path(v));
    assert_eq!(e.state.current_bleed(v), 0);
    let req = until(&mut e, SeatId(0), WindowLabel::MinionPhase);
    e.choose(index_of(&req, use_at(path, 0, Some(v), Target::Minion(t))));
    request(&mut e);
    assert_eq!(stealth(&e), 1);
    until(&mut e, SeatId(0), WindowLabel::MinionPhase);
    assert_eq!(blood(&e, t), 3, "1 damage");
}

/// Path of the Void: at its vampire's unlock phase its controller discards a
/// master card or locks it — a choice with one in hand (PIB 20140313),
/// locked with none.
#[test]
fn path_of_the_void_takes_a_master_or_the_unlock() {
    for master in [true, false] {
        let mut e = game(2);
        let v = e.add_minion(SeatId(0), of_clan("Brujah", 5..=11, 0), 4, false);
        e.add_minion(SeatId(1), of_clan("Ventrue", 4..=11, 0), 4, false);
        in_play(&mut e, 0, "Path of the Void", Some(v));
        if master {
            hand(&mut e, 0, &["Minion Tap"]);
        }
        e.state.minions[v.index()].locked = true;
        until(&mut e, SeatId(1), WindowLabel::UnlockAbilities);
        let mut discarded = false;
        loop {
            let req = request(&mut e);
            if let Some(i) = req
                .options
                .iter()
                .position(|o| matches!(o, Choice::Discard(_)))
                .filter(|_| req.seat == SeatId(0))
            {
                e.choose(i);
                discarded = true;
                continue;
            }
            if let Some(i) = req
                .options
                .iter()
                .position(|o| matches!(o, Choice::ResolveRider { .. }))
            {
                e.choose(i);
                continue;
            }
            if (req.seat, req.window) == (SeatId(0), WindowLabel::UnlockAbilities) {
                break;
            }
            e.choose(fallback(&req));
        }
        assert_eq!(discarded, master);
        assert_eq!(e.state.minions[v.index()].locked, !master, "{master}");
        if master {
            assert!(ash_has(&e, 0, "Minion Tap"));
        }
    }
}

// ---- Salt of Thoth ------------------------------------------------------------

/// Salt of Thoth: a locked Tremere of the location's controller fails an
/// action directed at it, no block attempted [ANK 20260316] [LSJ 20041022],
/// the card then on the location (itself in play); burned later by that
/// controller, no Tremere needed, it fails another. The failure is
/// `Effect::ActionFails`, the group's: after-action cards still played,
/// NRA, no block [ANK 20221205] [ANK 20220118] [RTR 20180719] [LSJ
/// 20041022]; [ANK 20211015] [RTR 20180719]; [LSJ 20070219] (Hay Ride,
/// Secret Passage, Yoruba Shrine show them).
#[test]
fn salt_of_thoth_guards_a_location() {
    let mut e = game(2);
    let t = e.add_minion(SeatId(0), of_clan("Tremere", 4..=11, 0), 4, false);
    e.state.minions[t.index()].locked = true;
    e.add_minion(SeatId(0), of_clan("Brujah", 4..=11, 0), 4, false);
    let a = e.add_minion(SeatId(1), of_clan("Ventrue", 4..=11, 0), 4, false);
    let b = e.add_minion(SeatId(1), of_clan("Ventrue", 4..=11, 1), 4, false);
    let pb = in_play(&mut e, 0, "Powerbase: Montreal", None);
    hand(&mut e, 0, &["Salt of Thoth"]);
    let req = until(&mut e, SeatId(1), WindowLabel::MinionPhase);
    e.choose(index_of(&req, use_at(pb, 1, Some(a), Target::None)));
    pick_when(&mut e, play(0, 0, t));
    until(&mut e, SeatId(1), WindowLabel::MinionPhase);
    assert_eq!(e.state.card_controller(pb), SeatId(0), "failed");
    assert_eq!(blood(&e, t), 2, "2 blood");
    let salt = find_library("Salt of Thoth");
    let i = e
        .state
        .cards
        .iter()
        .position(|c| c.card == salt && c.in_play && !c.effect_only && c.on_card == Some(pb))
        .expect("on the location");
    let salt = CardId(i as u32);
    let req = request(&mut e);
    e.choose(index_of(&req, use_at(pb, 1, Some(b), Target::None)));
    pick_when(&mut e, use_at(salt, 0, None, Target::None));
    until(&mut e, SeatId(1), WindowLabel::MinionPhase);
    assert_eq!(e.state.card_controller(pb), SeatId(0), "failed again");
    assert!(ash_has(&e, 0, "Salt of Thoth"));
}

// ---- Lay Low ------------------------------------------------------------------

/// The `nth` textless anarch of capacity 4 or more.
fn anarch(nth: usize) -> u16 {
    textless(|c| c.sect == Some(Sect::Anarch) && c.capacity >= 4, nth)
}

/// Lay Low: a blood hunt passed on an anarch for its diablerie in its own
/// action (an action modifier, ANK 20170531): it plays Lay Low, to its
/// Methuselah's uncontrolled region instead of burned, its cards and
/// counters with it (RTR 20000501, ANK 20210630).
#[test]
fn lay_low_saves_a_hunted_anarch() {
    let mut e = game(2);
    let a = e.add_minion(SeatId(0), anarch(0), 2, false);
    e.add_minion(SeatId(0), anarch(1), 4, false);
    let v = e.add_minion(SeatId(1), of_sect(Sect::Camarilla, 4..=7, 0), 1, true);
    let p = e.add_minion(SeatId(1), of_sect(Sect::Camarilla, 4..=7, 1), 4, false);
    e.state.minions[p.index()].granted_title = Some(Title::Prince("Atlanta"));
    in_play(&mut e, 0, ".44 Magnum", Some(a));
    hand(&mut e, 0, &["Lay Low"]);
    pick(
        &mut e,
        Choice::TakeAction {
            minion: a,
            action: ActionKind::Diablerie,
            target: Some(v),
        },
    );
    pick_when(&mut e, votes(p, true));
    pick_when(&mut e, play_at(0, 0, a, Target::Minion(a)));
    until(&mut e, SeatId(0), WindowLabel::MinionPhase);
    assert!(!e.state.minions[a.index()].in_play, "out of play");
    let slot = e.state.seats[0].uncontrolled.last().expect("uncontrolled");
    assert!(slot.banished.is_some(), "with its cards");
    assert!(ash_has(&e, 0, "Lay Low"));
    assert!(!ash_has(&e, 0, ".44 Magnum"), "its equipment with it");
}

/// Lay Low: "She cannot play Lay Low" [ANK 20220810]: a blood hunt sends
/// Genina to torpor, never burns her: no burn to answer.
#[test]
fn genina_cannot_play_lay_low() {
    let mut e = game(2);
    let g = e.add_minion(SeatId(0), find_card("Genina, The Red Poet"), 2, false);
    e.add_minion(SeatId(0), anarch(1), 4, false);
    let v = e.add_minion(SeatId(1), of_sect(Sect::Camarilla, 4..=7, 0), 1, true);
    let p = e.add_minion(SeatId(1), of_sect(Sect::Camarilla, 4..=7, 1), 4, false);
    e.state.minions[p.index()].granted_title = Some(Title::Prince("Atlanta"));
    hand(&mut e, 0, &["Lay Low"]);
    pick(
        &mut e,
        Choice::TakeAction {
            minion: g,
            action: ActionKind::Diablerie,
            target: Some(v),
        },
    );
    pick_when(&mut e, votes(p, true));
    never_offered_until(
        &mut e,
        SeatId(0),
        WindowLabel::MinionPhase,
        play_at(0, 0, g, Target::Minion(g)),
    );
    assert!(e.state.minions[g.index()].in_torpor, "to torpor");
}

// ---- Inceptor -----------------------------------------------------------------

/// Inceptor: on a capacity-1 vampire, three cards chosen as it resolves
/// from hand (replaced), ash heap and library, none skipped while there are
/// some; its bearer then plays other copies as if with the Discipline at
/// either level [LSJ 20090508], not having it [LSJ 19980303]; another
/// vampire not.
#[test]
fn inceptor_teaches_its_three_cards() {
    let mut e = game(2);
    let small = e.add_minion(SeatId(0), textless(|c| c.capacity == 1, 0), 4, false);
    let other = e.add_minion(SeatId(0), of_clan("Brujah", 4..=11, 0), 4, false);
    e.add_minion(SeatId(1), of_clan("Brujah", 4..=11, 1), 4, false);
    let govern = find_library("Govern the Unaligned");
    let conditioning = find_library("Conditioning");
    e.state.seats[0].library.push(govern);
    for _ in 0..6 {
        e.state.seats[0].library.push(find_library("Form of Mist"));
    }
    e.state.seats[0].ash.push(conditioning);
    hand(&mut e, 0, &["Inceptor", "Bonding"]);
    e.at_master_phase();
    pick(&mut e, master_at(0, Target::Minion(small)));
    let req = request(&mut e);
    assert!(!req.options.contains(&Choice::Pass), "three cards");
    pick_when(
        &mut e,
        Choice::TakeFrom {
            zone: zvtes::decision::Zone::Hand,
            card: find_library("Bonding"),
        },
    );
    pick_when(&mut e, Choice::FindCard(govern));
    pick_when(
        &mut e,
        Choice::TakeFrom {
            zone: zvtes::decision::Zone::AshHeap,
            card: conditioning,
        },
    );
    request(&mut e);
    let inceptor = placed_on(&e, "Inceptor", Some(small));
    assert_eq!(e.state.cards[inceptor.index()].stored.len(), 3);
    assert!(!e.state.has_discipline(small, "dom"), "LSJ 19980303");
    e.state.seats[0].hand.push(conditioning);
    let k = (e.state.seats[0].hand.len() - 1) as u8;
    let req = until(&mut e, SeatId(0), WindowLabel::MinionPhase);
    assert!(!req.options.iter().any(
        |o| matches!(o, Choice::Play { card, actor: Some(a), .. } if *card == k && *a == other)
    ));
    e.choose(index_of(&req, bleed(small)));
    let req = request(&mut e);
    assert!(
        req.options.contains(&play(k, 0, small)),
        "{:?}",
        req.options
    );
    assert!(req.options.contains(&play(k, 1, small)), "superior");
}

// ---- Sound of a Breaking Oath ---------------------------------------------------

/// Sound of a Breaking Oath: on an ally of its player, a steal of it by an
/// action (Entrancement) burns it instead, control never changing (LSJ
/// 20080205), the acting vampire taking 1 unpreventable damage.
#[test]
fn sound_of_a_breaking_oath_burns_the_stolen_minion() {
    let mut e = game(2);
    e.add_minion(SeatId(0), of_clan("Brujah", 4..=11, 0), 4, false);
    let ally = e.add_ally(SeatId(0), find_library("Outcast Mage"));
    in_play(&mut e, 0, "Sound of a Breaking Oath", Some(ally));
    let thief = e.add_minion(SeatId(1), of_clan("Toreador", 4..=11, 0), 4, false);
    e.state.minions[thief.index()].gained_levels = vec!["pre", "pre"];
    e.add_minion(SeatId(1), of_clan("Toreador", 4..=11, 1), 4, false);
    hand(&mut e, 1, &["Entrancement"]);
    let req = until(&mut e, SeatId(1), WindowLabel::MinionPhase);
    e.choose(index_of(&req, play_at(0, 1, thief, Target::Minion(ally))));
    until(&mut e, SeatId(1), WindowLabel::MinionPhase);
    assert!(!e.state.minions[ally.index()].in_play, "burned");
    assert_eq!(
        e.state.minions[ally.index()].owner,
        SeatId(0),
        "never stolen"
    );
    assert_eq!(blood(&e, thief), 3, "1 damage");
}

/// Sound of a Breaking Oath's [AUS][DOM] reaction: played as the steal
/// succeeds, on the stolen ally, the same replacement.
#[test]
fn sound_of_a_breaking_oath_answers_a_steal() {
    let mut e = game(2);
    let r = e.add_minion(SeatId(0), of_clan("Brujah", 4..=11, 0), 4, false);
    e.state.minions[r.index()].gained_levels = vec!["aus", "aus", "dom", "dom"];
    let ally = e.add_ally(SeatId(0), find_library("Outcast Mage"));
    let thief = e.add_minion(SeatId(1), of_clan("Toreador", 4..=11, 0), 4, false);
    e.state.minions[thief.index()].gained_levels = vec!["pre", "pre"];
    e.add_minion(SeatId(1), of_clan("Toreador", 4..=11, 1), 4, false);
    hand(&mut e, 0, &["Sound of a Breaking Oath"]);
    hand(&mut e, 1, &["Entrancement"]);
    let req = until(&mut e, SeatId(1), WindowLabel::MinionPhase);
    e.choose(index_of(&req, play_at(0, 1, thief, Target::Minion(ally))));
    pick_when(&mut e, play_at(0, 1, r, Target::Minion(ally)));
    until(&mut e, SeatId(1), WindowLabel::MinionPhase);
    assert!(!e.state.minions[ally.index()].in_play, "burned");
    assert_eq!(blood(&e, thief), 3, "1 damage");
}

// ---- Subdued by the Blood -------------------------------------------------------

/// Subdued by the Blood: a vampire diablerizes one of more than twice its
/// capacity (read before the diablerie, LSJ 20090415): another Methuselah
/// plays it out of turn before the blood hunt; the victim back in its
/// owner's ready region with all the diablerist's blood, the diablerist
/// removed from the game, no blood hunt (a prince there to vote polled
/// none).
#[test]
fn subdued_by_the_blood_undoes_a_diablerie() {
    let mut e = game(2);
    let small = textless(|c| c.capacity == 2, 0);
    let d = e.add_minion(SeatId(0), small, 2, false);
    e.add_minion(SeatId(0), of_clan("Brujah", 4..=11, 0), 4, false);
    let big = of_sect(Sect::Camarilla, 5..=7, 0);
    let v = e.add_minion(SeatId(1), big, 3, true);
    e.add_minion(SeatId(1), of_sect(Sect::Camarilla, 4..=7, 1), 4, false);
    let p = e.add_minion(SeatId(1), of_sect(Sect::Camarilla, 4..=7, 2), 4, false);
    e.state.minions[p.index()].granted_title = Some(Title::Prince("Atlanta"));
    hand(&mut e, 1, &["Subdued by the Blood"]);
    pick(
        &mut e,
        Choice::TakeAction {
            minion: d,
            action: ActionKind::Diablerie,
            target: Some(v),
        },
    );
    pick_when(&mut e, master_at(0, Target::None));
    loop {
        let req = request(&mut e);
        assert_ne!(req.window, WindowLabel::BloodHuntPolling, "no blood hunt");
        if (req.seat, req.window) == (SeatId(0), WindowLabel::MinionPhase) {
            break;
        }
        e.choose(fallback(&req));
    }
    assert!(!e.state.minions[d.index()].in_play, "removed");
    assert!(!e.state.seats[0].ash_crypt.contains(&small), "not burned");
    let back = (0..e.state.minions.len())
        .map(|i| MinionId(i as u32))
        .find(|&m| {
            let x = &e.state.minions[m.index()];
            x.in_play && x.crypt_card() == Some(big) && x.owner == SeatId(1)
        })
        .expect("the victim back");
    assert_eq!(blood(&e, back), 2, "the diablerist's, at its capacity 2");
}

// ---- Defects met on the way -----------------------------------------------------

/// "Vampires can steal this card": never one's own (rules-qa 90.4), the
/// Fragment of the Book of Nod's steal offered to another Methuselah's
/// vampire only (the mask was missing for every "steal this card").
#[test]
fn no_vampire_steals_its_own_methuselahs_card() {
    let mut e = game(2);
    let own = e.add_minion(SeatId(0), of_clan("Brujah", 4..=11, 0), 4, false);
    e.add_minion(SeatId(0), of_clan("Brujah", 4..=11, 1), 4, false);
    let other = e.add_minion(SeatId(1), of_clan("Ventrue", 4..=11, 0), 4, false);
    e.add_minion(SeatId(1), of_clan("Ventrue", 4..=11, 1), 4, false);
    let f = in_play(&mut e, 0, "Fragment of the Book of Nod", None);
    let req = request(&mut e);
    assert!(!req.options.contains(&use_at(f, 1, Some(own), Target::None)));
    let req = until(&mut e, SeatId(1), WindowLabel::MinionPhase);
    assert!(req
        .options
        .contains(&use_at(f, 1, Some(other), Target::None)));
}

/// Detect Authority: "an action directed at a … location you control" — a
/// steal of the location by its own "Vampires can steal this location" is
/// one (the action's target its card: `ActionCtx::target_card`).
#[test]
fn detect_authority_answers_the_steal_of_a_location() {
    let mut e = game(2);
    let r = e.add_minion(SeatId(0), anarch(0), 4, false);
    e.state.minions[r.index()].gained_levels = vec!["ani"];
    e.add_minion(SeatId(0), anarch(1), 4, false);
    let a = e.add_minion(SeatId(1), of_clan("Ventrue", 4..=11, 0), 1, false);
    e.add_minion(SeatId(1), of_clan("Ventrue", 4..=11, 1), 4, false);
    let pb = in_play(&mut e, 0, "Powerbase: Montreal", None);
    hand(&mut e, 0, &["Detect Authority"]);
    let req = until(&mut e, SeatId(1), WindowLabel::MinionPhase);
    e.choose(index_of(&req, use_at(pb, 1, Some(a), Target::None)));
    pick_when(&mut e, play(0, 0, r));
    until(&mut e, SeatId(1), WindowLabel::MinionPhase);
    assert_eq!(
        e.state.card_controller(pb),
        SeatId(0),
        "failed: 1 blood short"
    );
}

// ---- Further readings, by card ----------------------------------------------

/// Lay Low: a blood hunt on an anarch outside its own action and any combat
/// (Veles' Hunt's, called by another): it is neither an action modifier nor
/// a combat card then, never played (ANK 20170531, 20261125).
#[test]
fn lay_low_not_played_outside_its_own_action_or_combat() {
    let mut e = game(2);
    let g = e.add_minion(SeatId(0), of_clan("Gangrel", 6..=6, 0), 4, false);
    e.add_minion(SeatId(0), of_clan("Gangrel", 4..=11, 1), 4, false);
    let y = e.add_minion(
        SeatId(1),
        textless(|c| c.sect == Some(Sect::Anarch) && c.capacity == 4, 0),
        4,
        false,
    );
    e.add_minion(SeatId(1), anarch(1), 4, false);
    hand(&mut e, 0, &["Veles' Hunt"]);
    hand(&mut e, 1, &["Lay Low"]);
    pick(&mut e, play(0, 0, g));
    pick_when(&mut e, Choice::CastCardVote { favor: true });
    never_offered_until(
        &mut e,
        SeatId(0),
        WindowLabel::MinionPhase,
        play_at(0, 0, y, Target::Minion(y)),
    );
    assert!(!e.state.minions[y.index()].in_play, "burned");
}

/// Subdued by the Blood: a victim of twice the diablerist's capacity or
/// less ("more than twice"): not offered.
#[test]
fn subdued_by_the_blood_needs_more_than_twice() {
    let mut e = game(2);
    let d = e.add_minion(SeatId(0), textless(|c| c.capacity == 2, 0), 2, false);
    e.add_minion(SeatId(0), of_clan("Brujah", 4..=11, 0), 4, false);
    let v = e.add_minion(SeatId(1), textless(|c| c.capacity == 4, 0), 3, true);
    let p = e.add_minion(SeatId(1), of_sect(Sect::Camarilla, 4..=7, 1), 4, false);
    e.state.minions[p.index()].granted_title = Some(Title::Prince("Atlanta"));
    hand(&mut e, 1, &["Subdued by the Blood"]);
    pick(
        &mut e,
        Choice::TakeAction {
            minion: d,
            action: ActionKind::Diablerie,
            target: Some(v),
        },
    );
    never_offered_until(
        &mut e,
        SeatId(0),
        WindowLabel::MinionPhase,
        master_at(0, Target::None),
    );
}

/// Lay Low: Abactor's blood hunt "is still a Blood Hunt: Lay Low can be
/// used" [LSJ 20091026] [LSJ 20100112]: inside the anarch's own action, an
/// action modifier.
#[test]
fn lay_low_answers_an_abactor_blood_hunt() {
    let mut e = game(2);
    let a = e.add_minion(SeatId(0), anarch(0), 1, false);
    e.state.minions[a.index()].gained_levels = vec!["cel"];
    e.add_minion(SeatId(0), anarch(1), 4, false);
    let p = e.add_minion(SeatId(1), of_sect(Sect::Camarilla, 4..=7, 0), 4, false);
    e.state.minions[p.index()].granted_title = Some(Title::Prince("Atlanta"));
    for _ in 0..3 {
        e.state.seats[0].library.push(find_library("Form of Mist"));
    }
    hand(&mut e, 0, &["Abactor", "Lay Low"]);
    pick(&mut e, play(0, 0, a));
    pick_when(&mut e, votes(p, true));
    let lay_low = find_library("Lay Low");
    let k = e.state.seats[0]
        .hand
        .iter()
        .position(|&c| c == lay_low)
        .expect("in hand") as u8;
    pick_when(&mut e, play_at(k, 0, a, Target::Minion(a)));
    until(&mut e, SeatId(0), WindowLabel::MinionPhase);
    assert!(!e.state.minions[a.index()].in_play, "laid low");
    assert!(e.state.seats[0]
        .uncontrolled
        .last()
        .is_some_and(|s| s.banished.is_some()));
}

/// Inceptor: "If it leaves play, the card on it is burned" [LSJ
/// 20021128]: burned, its three cards to its player's ash heap.
#[test]
fn inceptor_burns_its_cards_leaving_play() {
    let mut e = game(2);
    let small = e.add_minion(SeatId(0), textless(|c| c.capacity == 1, 0), 4, false);
    e.add_minion(SeatId(1), of_clan("Brujah", 4..=11, 0), 4, false);
    let inc = in_play(&mut e, 0, "Inceptor", Some(small));
    e.state.cards[inc.index()]
        .stored
        .push(find_library("Bonding"));
    e.burn_card(inc);
    assert!(ash_has(&e, 0, "Bonding"));
    assert!(ash_has(&e, 0, "Inceptor"));
}

/// Inceptor: meets one Discipline of a combo card [LSJ 20011217] [LSJ
/// 20090508]: Sound of a Breaking Oath [aus][dom] played by a bearer with
/// Auspex alone; with neither, not (one grant) [LSJ 20020218].
#[test]
fn inceptor_meets_one_requirement_of_a_combo() {
    for (levels, offered) in [(vec!["aus"], true), (vec![], false)] {
        let mut e = game(2);
        let small = e.add_minion(SeatId(0), textless(|c| c.capacity == 1, 0), 4, false);
        e.state.minions[small.index()].gained_levels = levels.clone();
        e.add_minion(SeatId(1), of_clan("Brujah", 4..=11, 0), 4, false);
        let inc = in_play(&mut e, 0, "Inceptor", Some(small));
        e.state.cards[inc.index()]
            .stored
            .push(find_library("Sound of a Breaking Oath"));
        hand(&mut e, 0, &["Sound of a Breaking Oath"]);
        let req = request(&mut e);
        let any = req.options.iter().any(
            |o| matches!(o, Choice::Play { card: 0, mode: 0, actor: Some(a), .. } if *a == small),
        );
        assert_eq!(any, offered, "{levels:?}");
    }
}

/// Inceptor: Pack Alpha played through it as if with Animalism, the Raven
/// Spy it employs meets Animalism too [LSJ 20080205-2] [LSJ 20060417].
#[test]
fn inceptor_pack_alpha_employs_a_raven_spy() {
    let mut e = game(2);
    let small = e.add_minion(SeatId(0), textless(|c| c.capacity == 1, 0), 4, false);
    e.add_minion(SeatId(0), of_clan("Brujah", 4..=11, 0), 4, false);
    let b = e.add_minion(SeatId(1), of_clan("Ventrue", 4..=11, 0), 4, false);
    e.add_minion(SeatId(1), of_clan("Ventrue", 4..=11, 1), 4, false);
    let inc = in_play(&mut e, 0, "Inceptor", Some(small));
    e.state.cards[inc.index()]
        .stored
        .push(find_library("Pack Alpha"));
    hand(&mut e, 0, &["Pack Alpha", "Raven Spy"]);
    pick(&mut e, bleed(small));
    pick_when(&mut e, block(b));
    pick_when(&mut e, play(0, 0, small));
    let spy = find_library("Raven Spy");
    let req = request(&mut e);
    assert!(
        req.options
            .iter()
            .any(|o| matches!(o, Choice::EmployFromHand { card, .. } if *card == spy)),
        "{:?}",
        req.options
    );
}

/// Lay Low: "breaking any temporary control effects" — the anarch to its
/// last permanent controller's uncontrolled region [RTR 20000501] [ANK
/// 20210630]: seat 0 holds seat 1's anarch for the turn, lays it low, and
/// it goes to seat 1's region.
#[test]
fn lay_low_breaks_a_temporary_control() {
    let mut e = game(2);
    let a = e.add_minion(SeatId(0), anarch(0), 2, false);
    e.state.minions[a.index()].temp = Some(zvtes::state::TempControl {
        from: SeatId(1),
        until: zvtes::state::TempUntil::EndOfTurn(0),
    });
    e.add_minion(SeatId(0), anarch(1), 4, false);
    let v = e.add_minion(SeatId(1), of_sect(Sect::Camarilla, 4..=7, 0), 1, true);
    let p = e.add_minion(SeatId(1), of_sect(Sect::Camarilla, 4..=7, 1), 4, false);
    e.state.minions[p.index()].granted_title = Some(Title::Prince("Atlanta"));
    hand(&mut e, 0, &["Lay Low"]);
    pick(
        &mut e,
        Choice::TakeAction {
            minion: a,
            action: ActionKind::Diablerie,
            target: Some(v),
        },
    );
    pick_when(&mut e, votes(p, true));
    pick_when(&mut e, play_at(0, 0, a, Target::Minion(a)));
    until(&mut e, SeatId(0), WindowLabel::MinionPhase);
    assert!(e.state.seats[0]
        .uncontrolled
        .iter()
        .all(|s| s.banished.is_none()));
    assert!(e.state.seats[1]
        .uncontrolled
        .last()
        .is_some_and(|s| s.banished.is_some()));
}

/// Path of the Void: "Burn this card if this vampire commits diablerie":
/// burned as its vampire diablerizes.
#[test]
fn path_of_the_void_burns_on_diablerie() {
    let mut e = game(2);
    let v = e.add_minion(SeatId(0), of_clan("Brujah", 5..=11, 0), 4, false);
    e.add_minion(SeatId(0), of_clan("Brujah", 4..=11, 1), 4, false);
    let t = e.add_minion(SeatId(1), of_clan("Ventrue", 4..=11, 0), 1, true);
    e.add_minion(SeatId(1), of_clan("Ventrue", 4..=11, 1), 4, false);
    in_play(&mut e, 0, "Path of the Void", Some(v));
    pick(
        &mut e,
        Choice::TakeAction {
            minion: v,
            action: ActionKind::Diablerie,
            target: Some(t),
        },
    );
    until(&mut e, SeatId(0), WindowLabel::MinionPhase);
    assert!(!e.state.minions[t.index()].in_play);
    assert!(ash_has(&e, 0, "Path of the Void"));
}

/// Imperator: the card's title and merged Karsh's are one unique title
/// [ANK 20190407]: passed on another vampire while merged Karsh is in play,
/// it is contested.
#[test]
fn imperator_contests_merged_karsh() {
    let mut e = game(2);
    let a = e.add_minion(SeatId(0), of_sect(Sect::Camarilla, 4..=7, 0), 4, false);
    e.add_minion(SeatId(0), of_sect(Sect::Camarilla, 4..=7, 1), 4, false);
    let big = e.add_minion(SeatId(0), find_card("Lazarus James"), 4, false);
    let k = e.add_minion(
        SeatId(1),
        CRYPT
            .iter()
            .position(|c| c.name == "Karsh" && c.adv)
            .expect("Karsh (ADV)") as u16,
        4,
        false,
    );
    e.state.minions[k.index()].merged = Some(find_card("Karsh"));
    hand(&mut e, 0, &["Imperator"]);
    pass_referendum(&mut e, a, &[Choice::ChooseMinion(big)]);
    request(&mut e);
    placed_on(&e, "Imperator", Some(big));
    assert!(
        e.state.minions[big.index()].title_contested || e.state.minions[k.index()].title_contested,
        "contested"
    );
}

/// Salt of Thoth: "Cannot be used while a block is being attempted, or has
/// already been successful" [ANK 20260316] [LSJ 20041022]: a block
/// attempted, neither the card from hand nor the burn of the one in play
/// is offered.
#[test]
fn salt_of_thoth_not_during_a_block_attempt() {
    let mut e = game(2);
    let t = e.add_minion(SeatId(0), of_clan("Tremere", 4..=11, 0), 4, false);
    e.state.minions[t.index()].locked = true;
    let b = e.add_minion(SeatId(0), of_clan("Brujah", 4..=11, 0), 4, false);
    let a = e.add_minion(SeatId(1), of_clan("Ventrue", 4..=11, 0), 1, false);
    e.add_minion(SeatId(1), of_clan("Ventrue", 4..=11, 1), 4, false);
    let pb = in_play(&mut e, 0, "Powerbase: Montreal", None);
    let salt = in_play(&mut e, 0, "Salt of Thoth", None);
    e.state.cards[salt.index()].on_card = Some(pb);
    hand(&mut e, 0, &["Salt of Thoth"]);
    let req = until(&mut e, SeatId(1), WindowLabel::MinionPhase);
    e.choose(index_of(&req, use_at(pb, 1, Some(a), Target::None)));
    pick_when(&mut e, block(b));
    loop {
        let req = request(&mut e);
        assert!(
            !req.options.contains(&play(0, 0, t)),
            "the card, a block attempted"
        );
        assert!(
            !req.options.contains(&use_at(salt, 0, None, Target::None)),
            "its burn, a block attempted"
        );
        if (req.seat, req.window) == (SeatId(1), WindowLabel::MinionPhase) {
            break;
        }
        e.choose(fallback(&req));
    }
}

/// Sound of a Breaking Oath's [aus][dom] action: the card itself on a
/// vampire of its player (not a stand-in); a torpid one stolen by
/// Graverobbing then burned instead, its thief 1 damage, and the burn not
/// the thief's (owner, rules-qa 129.16: no Rubicon record).
#[test]
fn sound_of_a_breaking_oath_burn_is_not_the_thiefs() {
    let mut e = game(2);
    let r = e.add_minion(SeatId(0), of_clan("Brujah", 4..=11, 0), 4, false);
    e.state.minions[r.index()].gained_levels = vec!["aus", "dom"];
    let v = e.add_minion(SeatId(0), of_clan("Brujah", 4..=11, 1), 4, false);
    let thief = e.add_minion(SeatId(1), of_clan("Ventrue", 4..=11, 0), 4, false);
    e.state.minions[thief.index()].gained_levels = vec!["dom"];
    e.add_minion(SeatId(1), of_clan("Ventrue", 4..=11, 1), 4, false);
    hand(&mut e, 0, &["Sound of a Breaking Oath"]);
    hand(&mut e, 1, &["Graverobbing"]);
    pick(&mut e, play_at(0, 0, r, Target::Minion(v)));
    until(&mut e, SeatId(0), WindowLabel::MinionPhase);
    placed_on(&e, "Sound of a Breaking Oath", Some(v));
    e.state.minions[v.index()].in_torpor = true;
    let req = until(&mut e, SeatId(1), WindowLabel::MinionPhase);
    e.choose(index_of(&req, play_at(0, 0, thief, Target::Minion(v))));
    until(&mut e, SeatId(1), WindowLabel::MinionPhase);
    assert!(!e.state.minions[v.index()].in_play, "burned");
    assert_eq!(blood(&e, thief), 3, "1 damage");
    assert!(e.state.minions[thief.index()].burned_vampires.0.is_empty());
}

/// Lay Low: after an Amaranth, the blood hunt in the combat, a combat card
/// [ANK 20261125]: the anarch plays its combat mode.
#[test]
fn lay_low_after_an_amaranth_is_a_combat_card() {
    let mut e = game(2);
    let a = e.add_minion(SeatId(0), anarch(0), 4, false);
    e.add_minion(SeatId(0), anarch(1), 4, false);
    let b = e.add_minion(SeatId(1), of_sect(Sect::Camarilla, 4..=7, 0), 0, false);
    let p = e.add_minion(SeatId(1), of_sect(Sect::Camarilla, 4..=7, 1), 4, false);
    e.state.minions[p.index()].granted_title = Some(Title::Prince("Paris"));
    hand(&mut e, 0, &["Amaranth", "Lay Low"]);
    pick_when(&mut e, bleed(a));
    pick_when(&mut e, block(b));
    pick_when(&mut e, play_at(0, 0, a, Target::None));
    pick_when(&mut e, votes(p, true));
    let lay_low = find_library("Lay Low");
    let k = e.state.seats[0]
        .hand
        .iter()
        .position(|&c| c == lay_low)
        .expect("in hand") as u8;
    let req = offering(&mut e, play_at(k, 1, a, Target::Minion(a)));
    assert!(
        !req.options.contains(&play_at(k, 0, a, Target::Minion(a))),
        "no modifier in combat"
    );
    e.choose(index_of(&req, play_at(k, 1, a, Target::Minion(a))));
    until(&mut e, SeatId(0), WindowLabel::MinionPhase);
    assert!(!e.state.minions[a.index()].in_play, "laid low");
}

/// Two copies of Sound of a Breaking Oath on one minion replace a steal only
/// once: the first burns the minion, averting the second (1 damage, not 2;
/// rules-qa 129.16).
#[test]
fn two_sound_of_a_breaking_oath_copies_replace_once() {
    let mut e = game(2);
    e.add_minion(SeatId(0), of_clan("Brujah", 4..=11, 0), 4, false);
    let ally = e.add_ally(SeatId(0), find_library("Outcast Mage"));
    in_play(&mut e, 0, "Sound of a Breaking Oath", Some(ally));
    in_play(&mut e, 0, "Sound of a Breaking Oath", Some(ally));
    let thief = e.add_minion(SeatId(1), of_clan("Toreador", 4..=11, 0), 4, false);
    e.state.minions[thief.index()].gained_levels = vec!["pre", "pre"];
    e.add_minion(SeatId(1), of_clan("Toreador", 4..=11, 1), 4, false);
    hand(&mut e, 1, &["Entrancement"]);
    let req = until(&mut e, SeatId(1), WindowLabel::MinionPhase);
    e.choose(index_of(&req, play_at(0, 1, thief, Target::Minion(ally))));
    until(&mut e, SeatId(1), WindowLabel::MinionPhase);
    assert!(!e.state.minions[ally.index()].in_play, "burned");
    assert_eq!(blood(&e, thief), 3, "1 damage, not 2");
}

/// Abandoning the Flesh is not playable against a blood hunt's burn
/// [LSJ 20070417] (rules-qa 122.1).
#[test]
fn abandoning_the_flesh_not_offered_against_blood_hunt() {
    let mut e = game(2);
    let a = e.add_minion(SeatId(0), of_sect(Sect::Camarilla, 4..=7, 0), 4, false);
    e.state.minions[a.index()].gained_levels = vec!["dem"];
    e.add_minion(SeatId(0), of_sect(Sect::Camarilla, 4..=7, 1), 4, false);
    let victim = e.add_minion(SeatId(1), of_sect(Sect::Camarilla, 4..=7, 0), 1, true);
    let prince = e.add_minion(SeatId(1), of_sect(Sect::Camarilla, 4..=7, 1), 4, false);
    e.state.minions[prince.index()].granted_title = Some(Title::Prince("Paris"));
    hand(&mut e, 0, &["Abandoning the Flesh"]);
    pick_when(
        &mut e,
        Choice::TakeAction {
            minion: a,
            action: ActionKind::Diablerie,
            target: Some(victim),
        },
    );
    pick_when(&mut e, votes(prince, true));
    let atf = find_library("Abandoning the Flesh");
    never_offered_until(&mut e, SeatId(0), WindowLabel::MinionPhase, play(0, 0, a));
    assert!(!e.state.minions[a.index()].in_play, "burned by blood hunt");
    assert!(e.state.seats[0].hand.contains(&atf), "never played");
}

/// Armin Brenner gains pool after all referendum effects, including an oust
/// and its 6 pool [LSJ 20090115-2] (rules-qa 122.6).
#[test]
fn armin_brenner_gains_pool_after_referendum_oust() {
    let mut e = game(3);
    let armin = e.add_minion(SeatId(0), find_card("Armin Brenner"), 6, false);
    let prince = e.add_minion(SeatId(0), of_sect(Sect::Camarilla, 4..=7, 0), 4, false);
    e.state.minions[prince.index()].granted_title = Some(Title::Prince("Paris"));
    e.add_minion(SeatId(1), of_sect(Sect::Camarilla, 4..=7, 1), 4, false);
    e.add_minion(SeatId(2), of_sect(Sect::Camarilla, 4..=7, 2), 4, false);
    e.state.seats[0].pool = 10;
    e.state.seats[1].pool = 2;
    e.state.seats[2].pool = 10;
    hand(&mut e, 0, &["Kine Resources Contested"]);
    pick_when(&mut e, play_at(0, 0, armin, Target::None));
    pick_when(
        &mut e,
        Choice::AllocateTo {
            seat: SeatId(0),
            n: 0,
        },
    );
    pick_when(
        &mut e,
        Choice::AllocateTo {
            seat: SeatId(1),
            n: 2,
        },
    );
    pick_when(&mut e, votes(prince, true));
    let armin_gain = Choice::UseAbility {
        source: zvtes::cards::AbilitySource::Vampire(armin),
        ability: 0,
        actor: None,
        target: Target::None,
    };
    let req = offering(&mut e, armin_gain);
    assert!(
        e.state.seats[1].ousted,
        "prey already ousted before Armin's gain"
    );
    assert_eq!(pool(&e)[0], 16, "10 + 6 oust already applied before Armin");
    e.choose(index_of(&req, armin_gain));
    until(&mut e, SeatId(0), WindowLabel::MinionPhase);
    assert_eq!(pool(&e)[0], 17, "10 + 6 oust + 1 Armin Brenner");
}
