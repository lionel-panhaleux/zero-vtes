//! Round 36 (`ADDED_BATCHES`), implementer C: the 1994–2000 sets completed,
//! political and action cards. Windows with a single option are elided, so
//! the scripts only stop where a real decision exists.
#![allow(dead_code)]

use zvtes::cards::{AbilitySource, Target};
use zvtes::crypt::{Sect, Title, CRYPT};
use zvtes::decision::{ActionKind, Choice, WindowLabel};
use zvtes::game::Engine;
use zvtes::ids::{MinionId, SeatId};
use zvtes::state::{find_library, CardId, UncontrolledSlot};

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

/// The effect-only stand-ins of `name` in play.
fn stand_ins(e: &Engine, name: &str) -> Vec<CardId> {
    let card = find_library(name);
    (0..e.state.cards.len())
        .filter(|&i| {
            let c = &e.state.cards[i];
            c.card == card && c.present() && c.effect_only
        })
        .map(|i| CardId(i as u32))
        .collect()
}

/// Pick the first option matching `want`, the fallback until then.
fn pick_matching(e: &mut Engine, want: impl Fn(&Choice) -> bool) {
    for _ in 0..200 {
        let req = request(e);
        if let Some(i) = req.options.iter().position(&want) {
            e.choose(i);
            return;
        }
        let i = fallback(&req);
        e.choose(i);
    }
    panic!("never offered");
}

/// Seat 0's `a` plays the political action card in hand slot 0, chooses
/// `terms` once the action succeeds (a term with one option elided), and
/// wins its referendum.
fn pass_referendum(e: &mut Engine, a: MinionId, terms: &[Choice]) {
    pick(e, play(0, 0, a));
    for &t in terms {
        loop {
            let req = request(e);
            if req.window == WindowLabel::ReferendumTerms && req.options.contains(&t) {
                e.choose(index_of(&req, t));
                break;
            }
            if req.window == WindowLabel::ReferendumPolling {
                break;
            }
            e.choose(fallback(&req));
        }
    }
    pick_matching(e, |o| {
        *o == Choice::CastCardVote { favor: true } || *o == votes(a, true)
    });
    close_polling(e);
}

/// Seat 0's `a` plays the political action card in hand slot 0 with these
/// `terms`, and its referendum fails, no vote cast.
fn fail_referendum(e: &mut Engine, a: MinionId, terms: &[Choice]) {
    pick(e, play(0, 0, a));
    for &t in terms {
        pick_when(e, t);
    }
    to_referendum(e);
    close_polling(e);
}

/// A seat-0 Camarilla vampire holding `title`, beside another seat-0
/// vampire (the minion phase not elided).
fn titled_caller(e: &mut Engine, title: Title) -> MinionId {
    let a = e.add_minion(SeatId(0), of_sect(Sect::Camarilla, 4..=8, 0), 4, false);
    e.state.minions[a.index()].granted_title = Some(title);
    e.add_minion(SeatId(0), of_sect(Sect::Camarilla, 4..=8, 1), 4, false);
    a
}

/// A slot of `card` in `seat`'s uncontrolled region with `counters`.
fn uncontrolled(e: &mut Engine, seat: u8, card: u16, counters: u8) {
    e.state.seats[seat as usize]
        .uncontrolled
        .push(UncontrolledSlot {
            card,
            copy: Default::default(),
            counters,
            banished: None,
        });
}

fn ash_crypt_has(e: &Engine, seat: usize, card: u16) -> bool {
    e.state.seats[seat].ash_crypt.contains(&card)
}

// ---- Political actions ----------------------------------------------------

/// The `nth` textless Sabbat vampire of capacity 7 or less.
fn sabbat(nth: usize) -> u16 {
    textless(|c| c.sect == Some(Sect::Sabbat) && c.capacity <= 7, nth)
}

/// The `nth` untitled fixture Pander, its votes none of its own.
fn pander(nth: usize) -> u16 {
    CRYPT
        .iter()
        .enumerate()
        .filter(|(_, c)| c.clan == "Pander" && c.title == Title::None && !c.adv)
        .nth(nth)
        .expect("a Pander")
        .0 as u16
}

/// The votes `m` casts in the referendum under way.
fn cast_votes(e: &Engine, m: MinionId) -> u8 {
    e.referendum().expect("a referendum").votes_of(&e.state, m)
}

// ---- Political actions -----------------------------------------------------

/// A seat-1 primogen beside another seat-1 vampire.
fn primogen(e: &mut Engine) -> MinionId {
    let p = e.add_minion(SeatId(1), of_sect(Sect::Camarilla, 4..=8, 2), 4, false);
    e.state.minions[p.index()].granted_title = Some(Title::Primogen);
    e.add_minion(SeatId(1), of_sect(Sect::Camarilla, 4..=8, 3), 4, false);
    p
}

/// Beyond Reproach passed by a prince: the card in play; a primogen has
/// its vote outside political referendums (LSJ 20040518), none in a
/// political one, and no political action to take.
#[test]
fn beyond_reproach_bars_primogen_politics_and_costs_them_a_vote() {
    let mut e = game(2);
    let a = titled_caller(&mut e, Title::Prince("Chicago"));
    let b = e.add_minion(SeatId(0), of_sect(Sect::Camarilla, 4..=8, 4), 4, false);
    let p = primogen(&mut e);
    hand(&mut e, 0, &["Beyond Reproach", "Ancilla Empowerment"]);
    pass_referendum(&mut e, a, &[]);
    request(&mut e);
    placed_on(&e, "Beyond Reproach", None);
    assert_eq!(e.state.votes_held(p), 1);
    pick(&mut e, play(0, 0, b));
    to_referendum(&mut e);
    assert_eq!(cast_votes(&e, p), 0);
    close_polling(&mut e);
    hand(&mut e, 1, &["Ancilla Empowerment"]);
    let req = to_minion_phase(&mut e, SeatId(1));
    assert!(!plays(&req).iter().any(|o| matches!(o,
        Choice::Play { actor: Some(x), .. } if *x == p)));
    assert!(!req
        .options
        .iter()
        .any(|o| matches!(o, Choice::UseAbility { actor: Some(x), .. } if *x == p)));
}

/// Two Beyond Reproach: -2 for a primogen with a lasting +1 vote, netted
/// with its title's (LSJ 20020507): it casts 0, not 1.
#[test]
fn beyond_reproach_nets_a_primogens_votes_below_zero() {
    let mut e = game(2);
    let a = titled_caller(&mut e, Title::Prince("Chicago"));
    let p = primogen(&mut e);
    in_play(&mut e, 0, "Beyond Reproach", None);
    in_play(&mut e, 0, "Beyond Reproach", None);
    e.state.minions[p.index()].timed.push((
        zvtes::cards::Lasting::Votes(1),
        zvtes::state::Expiry::Never,
        SeatId(1),
    ));
    assert_eq!(e.state.votes_held(p), 2);
    hand(&mut e, 0, &["Ancilla Empowerment"]);
    pick(&mut e, play(0, 0, a));
    to_referendum(&mut e);
    assert_eq!(cast_votes(&e, p), 0);
}

/// Beyond Reproach burned by any vampire's +1 stealth referendum.
#[test]
fn beyond_reproach_burned_by_any_vampires_referendum() {
    let mut e = game(2);
    let a = titled_caller(&mut e, Title::Prince("Chicago"));
    e.add_minion(SeatId(1), of_sect(Sect::Sabbat, 4..=8, 0), 4, false);
    let c = in_play(&mut e, 1, "Beyond Reproach", None);
    pick(&mut e, granted(c.0, a));
    pick_matching(&mut e, |o| *o == votes(a, true));
    close_polling(&mut e);
    request(&mut e);
    assert!(e.state.seats[1]
        .ash
        .contains(&find_library("Beyond Reproach")));
}

/// Blood Siege's two choices and passage: seat 1's prince of Chicago loses
/// its title, the card itself on the ready Sabbat vampire as Archbishop of
/// Chicago.
#[test]
fn blood_siege_takes_a_princes_city_for_a_sabbat_vampire() {
    let mut e = game(2);
    let a = e.add_minion(SeatId(0), sabbat(0), 4, false);
    e.state.minions[a.index()].granted_title = Some(Title::Archbishop("Miami"));
    let s = e.add_minion(SeatId(0), sabbat(1), 4, false);
    let p = e.add_minion(SeatId(1), of_sect(Sect::Camarilla, 4..=8, 0), 4, false);
    e.state.minions[p.index()].granted_title = Some(Title::Prince("Chicago"));
    e.add_minion(SeatId(1), of_sect(Sect::Camarilla, 4..=8, 1), 4, false);
    hand(&mut e, 0, &["Blood Siege"]);
    pass_referendum(
        &mut e,
        a,
        &[Choice::ChooseMinion(s), Choice::ChooseMinion(p)],
    );
    request(&mut e);
    assert_eq!(e.state.title_of(p), Title::None);
    placed_on(&e, "Blood Siege", Some(s));
    assert_eq!(e.state.title_of(s), Title::Archbishop("Chicago"));
}

/// The Blood Siege game up to its polling: archbishop `a` and Sabbat
/// vampire `s` of seat 0, prince `p` and `l` of seat 1.
fn blood_siege_polling(card: &str) -> (Engine, MinionId, MinionId) {
    let mut e = game(2);
    let a = e.add_minion(SeatId(0), sabbat(0), 4, false);
    e.state.minions[a.index()].granted_title = Some(Title::Archbishop("Miami"));
    e.add_minion(SeatId(0), sabbat(1), 4, false);
    let p = e.add_minion(SeatId(1), of_sect(Sect::Camarilla, 4..=8, 0), 4, false);
    e.state.minions[p.index()].granted_title = Some(Title::Prince("Chicago"));
    let l = e.add_minion(SeatId(1), of_sect(Sect::Camarilla, 4..=8, 1), 3, false);
    e.state.minions[l.index()].locked = true;
    hand(&mut e, 0, &[card, "Bribes"]);
    pick(&mut e, play(0, 0, a));
    to_referendum(&mut e);
    for _ in 0..20 {
        let req = request(&mut e);
        if e.referendum().unwrap().step == zvtes::referendum::RefStep::Polling {
            break;
        }
        e.choose(fallback(&req));
    }
    (e, a, l)
}

/// No action modifier in Blood Siege's referendum: Bribes, offered in
/// Ancilla Empowerment's, is not (LSJ 20001109).
#[test]
fn blood_siege_bars_action_modifiers_from_its_referendum() {
    for (card, offered) in [("Ancilla Empowerment", true), ("Blood Siege", false)] {
        let (mut e, a, _) = blood_siege_polling(card);
        let bribes = Choice::Play {
            card: 0,
            mode: 0,
            actor: Some(a),
            target: Target::None,
        };
        let req = expect(&mut e, SeatId(0), WindowLabel::ReferendumPolling);
        assert_eq!(req.options.contains(&bribes), offered, "{card}");
    }
}

/// Blood Siege: a locked ready vampire of another Methuselah burns X = 2
/// blood for 2 votes, once this referendum.
#[test]
fn blood_siege_lets_any_ready_vampire_buy_votes_once() {
    let (mut e, a, l) = blood_siege_polling("Blood Siege");
    let g = stand_ins(&e, "Blood Siege")[0];
    let buy = Choice::UseAbility {
        source: AbilitySource::Card(g),
        ability: 0,
        actor: Some(l),
        target: Target::None,
    };
    pick_matching(&mut e, |o| *o == votes(a, true));
    pick(&mut e, buy);
    pick(&mut e, set_x(2));
    assert_eq!(blood(&e, l), 1);
    assert_eq!(cast_votes(&e, l), 2);
    let req = request(&mut e);
    assert!(!req.options.contains(&buy));
}

/// Blood Siege with no ready prince: not offered.
/// [LSJ 20100129] [ANK 20191228]
#[test]
fn blood_siege_needs_a_ready_prince() {
    let mut e = game(2);
    let a = e.add_minion(SeatId(0), sabbat(0), 4, false);
    e.state.minions[a.index()].granted_title = Some(Title::Archbishop("Miami"));
    e.add_minion(SeatId(0), sabbat(1), 4, false);
    let p = e.add_minion(SeatId(1), of_sect(Sect::Camarilla, 4..=8, 0), 4, false);
    e.state.minions[p.index()].granted_title = Some(Title::Prince("Chicago"));
    e.state.minions[p.index()].in_torpor = true;
    hand(&mut e, 0, &["Blood Siege"]);
    assert!(!request(&mut e).options.contains(&play(0, 0, a)));
    e.state.minions[p.index()].in_torpor = false;
    hand(&mut e, 0, &["Blood Siege"]);
    e.add_minion(SeatId(0), sabbat(2), 4, false);
    assert!(request(&mut e).options.contains(&play(0, 0, a)));
}

/// Code of Milan Suspended: the Edge holder burns 1 pool.
#[test]
fn code_of_milan_suspended_burns_the_edge_holders_pool() {
    let mut e = game(2);
    let a = e.add_minion(SeatId(0), sabbat(0), 4, false);
    e.state.minions[a.index()].granted_title = Some(Title::Cardinal);
    e.add_minion(SeatId(0), sabbat(1), 4, false);
    e.add_minion(SeatId(1), of_sect(Sect::Camarilla, 4..=8, 0), 4, false);
    e.state.seats[1].has_edge = true;
    hand(&mut e, 0, &["Code of Milan Suspended"]);
    pass_referendum(&mut e, a, &[]);
    request(&mut e);
    assert_eq!(pool(&e), vec![10, 9]);
}

/// Code of Milan Suspended: the holder burns the Edge for a vote against;
/// still selected, it burns 1 pool (LSJ 19980623).
#[test]
fn code_of_milan_suspended_holds_its_holder_once_the_edge_burns() {
    let mut e = game(2);
    let a = e.add_minion(SeatId(0), sabbat(0), 4, false);
    e.state.minions[a.index()].granted_title = Some(Title::Cardinal);
    e.add_minion(SeatId(0), sabbat(1), 4, false);
    e.add_minion(SeatId(1), of_sect(Sect::Camarilla, 4..=8, 0), 4, false);
    e.state.seats[1].has_edge = true;
    hand(&mut e, 0, &["Code of Milan Suspended"]);
    pick(&mut e, play(0, 0, a));
    pick_matching(&mut e, |o| *o == votes(a, true));
    pick_matching(&mut e, |o| *o == Choice::CastEdge { favor: false });
    close_polling(&mut e);
    request(&mut e);
    assert!(!e.state.seats[1].has_edge);
    assert_eq!(pool(&e), vec![10, 9]);
}

/// Code of Milan Suspended with nobody holding the Edge: not offered.
/// [LSJ 20100129] [ANK 20191228]
#[test]
fn code_of_milan_suspended_needs_an_edge_holder() {
    let mut e = game(2);
    let a = e.add_minion(SeatId(0), sabbat(0), 4, false);
    e.add_minion(SeatId(0), sabbat(1), 4, false);
    e.add_minion(SeatId(1), of_sect(Sect::Camarilla, 4..=8, 0), 4, false);
    hand(&mut e, 0, &["Code of Milan Suspended"]);
    assert!(!request(&mut e).options.contains(&play(0, 0, a)));
    e.state.seats[0].has_edge = true;
    e.add_minion(SeatId(0), sabbat(2), 4, false);
    assert!(request(&mut e).options.contains(&play(0, 0, a)));
}

/// Consanguineous Condemnation on Brujah: every Brujah in play locked,
/// both Methuselahs', a torpid one too (rules-qa 59.9); a Ventrue not.
#[test]
fn consanguineous_condemnation_locks_every_vampire_of_the_clan() {
    let mut e = game(2);
    let a = titled_caller(&mut e, Title::Prince("Chicago"));
    let b0 = e.add_minion(SeatId(0), of_clan("Brujah", 3..=8, 0), 4, false);
    let b1 = e.add_minion(SeatId(1), of_clan("Brujah", 3..=8, 1), 4, false);
    let bt = e.add_minion(SeatId(1), of_clan("Brujah", 3..=8, 2), 4, false);
    e.state.minions[bt.index()].in_torpor = true;
    let v = e.add_minion(SeatId(1), of_clan("Ventrue", 3..=8, 0), 4, false);
    hand(&mut e, 0, &["Consanguineous Condemnation"]);
    pass_referendum(&mut e, a, &[Choice::ChooseClan("Brujah")]);
    request(&mut e);
    for m in [b0, b1, bt] {
        assert!(e.state.minions[m.index()].locked, "{m:?}");
    }
    assert!(!e.state.minions[v.index()].locked);
    assert!(e.state.seats[0]
        .ash
        .contains(&find_library("Consanguineous Condemnation")));
}

/// Corruption's Purge: each Ministry burns 2, torpor too; the ready ones
/// left empty, one empty before too, go to torpor; a Ventrue untouched; a
/// primogen cannot call it.
#[test]
fn corruptions_purge_burns_ministry_and_torpors_the_empty() {
    let mut e = game(2);
    let a = titled_caller(&mut e, Title::Prince("Chicago"));
    let m3 = e.add_minion(SeatId(1), of_clan("Ministry", 3..=8, 0), 3, false);
    let m2 = e.add_minion(SeatId(1), of_clan("Ministry", 3..=8, 1), 2, false);
    let m0 = e.add_minion(SeatId(0), of_clan("Ministry", 3..=8, 2), 0, false);
    let mt = e.add_minion(SeatId(1), of_clan("Ministry", 3..=8, 3), 3, false);
    e.state.minions[mt.index()].in_torpor = true;
    let v = e.add_minion(SeatId(1), of_clan("Ventrue", 3..=8, 0), 3, false);
    hand(&mut e, 0, &["Corruption's Purge"]);
    pass_referendum(&mut e, a, &[]);
    request(&mut e);
    let st = &e.state.minions;
    assert_eq!((st[m3.index()].blood, st[m3.index()].in_torpor), (1, false));
    assert_eq!((st[m2.index()].blood, st[m2.index()].in_torpor), (0, true));
    assert!(st[m0.index()].in_torpor);
    assert_eq!(st[mt.index()].blood, 1);
    assert_eq!((st[v.index()].blood, st[v.index()].in_torpor), (3, false));
    let mut e = game(2);
    let a = titled_caller(&mut e, Title::Primogen);
    hand(&mut e, 0, &["Corruption's Purge"]);
    assert!(!request(&mut e).options.contains(&play(0, 0, a)));
}

/// Crusade: Atlanta, Houston, Mexico City: the card on its Sabbat caller as
/// the city's archbishop; a crypt Archbishop of Houston entering contests
/// it.
#[test]
fn crusades_atlanta_houston_mexico_city_title_their_callers() {
    for (card, city) in [
        ("Crusade: Atlanta", "Atlanta"),
        ("Crusade: Houston", "Houston"),
        ("Crusade: Mexico City", "Mexico City"),
    ] {
        let mut e = game(2);
        let a = e.add_minion(SeatId(0), sabbat(0), 4, false);
        e.add_minion(SeatId(0), sabbat(1), 4, false);
        e.add_minion(SeatId(1), plain("Ventrue", 0), 4, false);
        hand(&mut e, 0, &[card]);
        pass_referendum(&mut e, a, &[]);
        request(&mut e);
        assert_eq!(e.state.title_of(a), Title::Archbishop(city), "{card}");
        placed_on(&e, card, Some(a));
        if city == "Houston" {
            let h = CRYPT
                .iter()
                .position(|c| c.title == Title::Archbishop("Houston") && !c.adv)
                .expect("a printed Archbishop of Houston") as u16;
            let m = e.add_minion(SeatId(1), h, 4, false);
            e.stage_contests(m);
            assert_eq!(e.state.title_of(a), Title::None, "contested");
        }
    }
}

/// Investiture: each ready cardinal +1 vote (seat 1's casts 4), a
/// Camarilla prince none; passed, the card on the chosen Sabbat vampire as
/// priscus.
#[test]
fn investiture_makes_a_priscus_with_cardinal_votes() {
    let mut e = game(2);
    let a = e.add_minion(SeatId(0), sabbat(0), 4, false);
    e.state.minions[a.index()].granted_title = Some(Title::Cardinal);
    let s = e.add_minion(SeatId(0), sabbat(1), 4, false);
    let c = e.add_minion(SeatId(1), sabbat(2), 4, false);
    e.state.minions[c.index()].granted_title = Some(Title::Cardinal);
    let p = e.add_minion(SeatId(1), of_sect(Sect::Camarilla, 4..=8, 0), 4, false);
    e.state.minions[p.index()].granted_title = Some(Title::Prince("Chicago"));
    hand(&mut e, 0, &["Investiture"]);
    pick(&mut e, play(0, 0, a));
    pick_when(&mut e, Choice::ChooseMinion(s));
    expect(&mut e, SeatId(0), WindowLabel::ReferendumPolling);
    assert_eq!(cast_votes(&e, c), 4);
    assert_eq!(cast_votes(&e, p), 0);
    pick_matching(&mut e, |o| *o == votes(a, true));
    close_polling(&mut e);
    request(&mut e);
    placed_on(&e, "Investiture", Some(s));
    assert_eq!(e.state.title_of(s), Title::Priscus);
}

/// Two Legacy of Pander: an untitled Pander has 1 vote in total, still
/// untitled; a bishop Pander only its title's. [LSJ 20010819] [PIB
/// 20130723]
#[test]
fn legacy_of_pander_gives_one_vote_however_many_copies() {
    let mut e = game(2);
    e.add_minion(SeatId(0), sabbat(0), 4, false);
    let u = e.add_minion(SeatId(1), pander(0), 4, false);
    let b = e.add_minion(SeatId(1), pander(1), 4, false);
    e.state.minions[b.index()].granted_title = Some(Title::Bishop);
    in_play(&mut e, 0, "Legacy of Pander", None);
    in_play(&mut e, 0, "Legacy of Pander", None);
    assert_eq!(e.state.votes_held(u), 1);
    assert_eq!(e.state.title_of(u), Title::None);
    assert_eq!(e.state.votes_held(b), 1);
}

/// Legacy of Pander's burn: offered to a Sabbat vampire, not a Camarilla
/// one; passed, the card in the ash heap. [LSJ 20080604]
#[test]
fn legacy_of_pander_is_burned_by_a_sabbat_vampires_referendum() {
    let mut e = game(2);
    let a = e.add_minion(SeatId(0), sabbat(0), 4, false);
    e.state.minions[a.index()].granted_title = Some(Title::Cardinal);
    let k = titled_caller(&mut e, Title::Prince("Chicago"));
    e.add_minion(SeatId(1), of_sect(Sect::Camarilla, 4..=8, 2), 4, false);
    let c = in_play(&mut e, 1, "Legacy of Pander", None);
    let req = request(&mut e);
    assert!(!req.options.contains(&granted(c.0, k)));
    pick(&mut e, granted(c.0, a));
    pick_matching(&mut e, |o| *o == votes(a, true));
    close_polling(&mut e);
    request(&mut e);
    assert!(e.state.seats[1]
        .ash
        .contains(&find_library("Legacy of Pander")));
}

/// Mark of the Damned: each burns its prey's ash heap vampires, an imbued
/// not: seat 0 (prey 1: two vampires and an imbued) 2, seat 1 (prey 2:
/// none) 0, seat 2 (prey 0: one) 1.
#[test]
fn mark_of_the_damned_burns_by_the_preys_ash_vampires() {
    let mut e = game(3);
    let a = titled_caller(&mut e, Title::Prince("Chicago"));
    e.add_minion(SeatId(1), of_sect(Sect::Sabbat, 4..=8, 0), 4, false);
    e.add_minion(SeatId(2), of_sect(Sect::Sabbat, 4..=8, 1), 4, false);
    let imbued = CRYPT.iter().position(|c| c.imbued).unwrap() as u16;
    for c in [plain("Ventrue", 0), plain("Ventrue", 1), imbued] {
        e.state.seats[1].ash_crypt.push(c);
    }
    e.state.seats[0].ash_crypt.push(plain("Brujah", 0));
    hand(&mut e, 0, &["Mark of the Damned"]);
    pass_referendum(&mut e, a, &[]);
    request(&mut e);
    assert_eq!(pool(&e), vec![8, 10, 9]);
}

/// Praxis Seizure: Amsterdam to Cairo: the card on its Camarilla caller as
/// the city's prince.
#[test]
fn praxis_seizures_amsterdam_to_cairo_title_their_callers() {
    for city in ["Amsterdam", "Athens", "Berlin", "Brussels", "Cairo"] {
        let card = format!("Praxis Seizure: {city}");
        let mut e = game(2);
        let a = e.add_minion(SeatId(0), of_sect(Sect::Camarilla, 4..=8, 0), 4, false);
        e.add_minion(SeatId(0), of_sect(Sect::Camarilla, 4..=8, 1), 4, false);
        e.add_minion(SeatId(1), of_sect(Sect::Sabbat, 4..=8, 0), 4, false);
        hand(&mut e, 0, &[&card]);
        pass_referendum(&mut e, a, &[]);
        request(&mut e);
        placed_on(&e, &card, Some(a));
        assert_eq!(e.state.title_of(a), Title::Prince(city), "{card}");
    }
}

/// The capacity Praxis Seizures give their clan's prince, +0 another's,
/// lost as the title is contested by a printed prince of the city.
/// [TOM 19960210]
#[test]
fn praxis_seizures_raise_their_clans_capacity() {
    for (city, clan) in [
        ("Athens", "Tremere"),
        ("Berlin", "Ventrue"),
        ("Brussels", "Nosferatu"),
        ("Cairo", "Ventrue"),
        ("Geneva", "Ventrue"),
        ("Glasgow", "Gangrel"),
        ("Monaco", "Toreador"),
        ("Paris", "Toreador"),
        ("Stockholm", "Malkavian"),
    ] {
        for of in [true, false] {
            let card = format!("Praxis Seizure: {city}");
            let mut e = game(2);
            let v = textless(
                |c| {
                    (c.clan == clan) == of
                        && c.sect == Some(Sect::Camarilla)
                        && (4..=8).contains(&c.capacity)
                },
                0,
            );
            let a = e.add_minion(SeatId(0), v, 4, false);
            e.add_minion(SeatId(0), of_sect(Sect::Camarilla, 4..=8, 5), 4, false);
            e.add_minion(SeatId(1), of_sect(Sect::Sabbat, 4..=8, 0), 4, false);
            let printed = CRYPT[v as usize].capacity;
            hand(&mut e, 0, &[&card]);
            pass_referendum(&mut e, a, &[]);
            request(&mut e);
            placed_on(&e, &card, Some(a));
            assert_eq!(e.state.title_of(a), Title::Prince(city), "{card}");
            assert_eq!(
                e.state.capacity_of(a),
                Some(printed + u8::from(of)),
                "{card} {of}"
            );
            if of {
                let rival = CRYPT
                    .iter()
                    .position(|c| c.title == Title::Prince(city) && !c.adv)
                    .unwrap_or_else(|| panic!("a printed Prince of {city}"))
                    as u16;
                let m = e.add_minion(SeatId(1), rival, 4, false);
                e.stage_contests(m);
                assert_eq!(e.state.title_of(a), Title::None, "{card} contested");
                assert_eq!(e.state.capacity_of(a), Some(printed), "{card} contested");
            }
        }
    }
}

/// Praxis Seizure: Cairo on Damaskenos fires his rider: each ready
/// Ministry burns 1 blood (rules-qa 76.3).
#[test]
fn praxis_seizure_cairo_fires_damaskenos_rider() {
    let mut e = game(2);
    let d = e.add_minion(
        SeatId(0),
        find_card("Damaskenos, Herald of Leandro"),
        4,
        false,
    );
    e.add_minion(SeatId(0), of_sect(Sect::Camarilla, 4..=8, 1), 4, false);
    let m = e.add_minion(SeatId(1), of_clan("Ministry", 3..=8, 0), 3, false);
    hand(&mut e, 0, &["Praxis Seizure: Cairo"]);
    pass_referendum(&mut e, d, &[]);
    request(&mut e);
    assert_eq!(e.state.title_of(d), Title::Prince("Cairo"));
    assert_eq!(blood(&e, m), 2);
}

/// Snipe Hunt's "lock all vampires with a capacity less than 4", read as
/// Consanguineous Condemnation's: a torpid one locks too (rules-qa 59.9).
#[test]
fn snipe_hunt_locks_a_torpid_small_vampire_too() {
    let mut e = game(2);
    let a = titled_caller(&mut e, Title::Prince("Chicago"));
    let small = e.add_minion(SeatId(1), textless(|c| c.capacity <= 3, 0), 2, true);
    e.add_minion(SeatId(1), plain("Ventrue", 0), 4, false);
    hand(&mut e, 0, &["Snipe Hunt"]);
    pass_referendum(&mut e, a, &[]);
    request(&mut e);
    assert!(e.state.minions[small.index()].locked);
}

/// The first printed (base) crypt card holding `title`.
#[track_caller]
fn holder_of(title: Title) -> u16 {
    CRYPT
        .iter()
        .position(|c| c.title == title && !c.adv)
        .unwrap_or_else(|| panic!("no printed {title:?}")) as u16
}

/// Praxis Seizure: London on its caller, contested by a printed Prince of
/// London entering; Dublin and Frankfurt title theirs.
#[test]
fn praxis_seizure_london_contests_queen_annes_title() {
    for city in ["London", "Dublin", "Frankfurt"] {
        let card = format!("Praxis Seizure: {city}");
        let mut e = game(2);
        let a = e.add_minion(SeatId(0), of_sect(Sect::Camarilla, 4..=8, 0), 4, false);
        e.add_minion(SeatId(0), of_sect(Sect::Camarilla, 4..=8, 1), 4, false);
        e.add_minion(SeatId(1), of_sect(Sect::Sabbat, 4..=8, 0), 4, false);
        hand(&mut e, 0, &[&card]);
        pass_referendum(&mut e, a, &[]);
        request(&mut e);
        placed_on(&e, &card, Some(a));
        assert_eq!(e.state.title_of(a), Title::Prince(city));
        if city == "London" {
            let q = e.add_minion(SeatId(1), holder_of(Title::Prince("London")), 4, false);
            e.stage_contests(q);
            assert_eq!(e.state.title_of(a), Title::None, "contested");
        }
    }
}

/// Praxis Seizure: Istanbul by a non-Banu Haqim: the card on it, every
/// Banu Haqim locked, both Methuselahs', a torpid one too; by a Banu
/// Haqim, none locked.
#[test]
fn praxis_seizure_istanbul_locks_every_banu_haqim_unless_one_takes_it() {
    for haqim in [false, true] {
        let mut e = game(2);
        let caller = textless(
            |c| {
                (c.clan == "Banu Haqim") == haqim
                    && c.sect == Some(Sect::Camarilla)
                    && (4..=8).contains(&c.capacity)
            },
            0,
        );
        let a = e.add_minion(SeatId(0), caller, 4, false);
        e.add_minion(SeatId(0), of_sect(Sect::Camarilla, 4..=8, 4), 4, false);
        let h0 = e.add_minion(SeatId(0), of_clan("Banu Haqim", 3..=8, 1), 4, false);
        let h1 = e.add_minion(SeatId(1), of_clan("Banu Haqim", 3..=8, 2), 4, false);
        let ht = e.add_minion(SeatId(1), of_clan("Banu Haqim", 3..=8, 3), 4, true);
        hand(&mut e, 0, &["Praxis Seizure: Istanbul"]);
        pass_referendum(&mut e, a, &[]);
        request(&mut e);
        placed_on(&e, "Praxis Seizure: Istanbul", Some(a));
        for m in [h0, h1, ht] {
            assert_eq!(e.state.minions[m.index()].locked, !haqim, "{m:?} {haqim}");
        }
    }
}

/// The lock is the referendum's effect, not its terms (ANK 2026,
/// https://usenet.krcg.org/t/vekn-82798/#m6; rules-qa 128.98): the caller
/// gone (out of play) once it voted, the referendum passing, the card is
/// not put on it (to the ash heap), and every Banu Haqim is locked by a
/// non-Banu Haqim caller's last clan; a Banu Haqim caller's locks none.
#[test]
fn praxis_seizure_istanbul_locks_on_a_gone_callers_last_clan() {
    for haqim in [false, true] {
        let mut e = game(2);
        let caller = textless(
            |c| {
                (c.clan == "Banu Haqim") == haqim
                    && c.sect == Some(Sect::Camarilla)
                    && (4..=8).contains(&c.capacity)
            },
            0,
        );
        let a = e.add_minion(SeatId(0), caller, 4, false);
        e.add_minion(SeatId(0), of_sect(Sect::Camarilla, 4..=8, 4), 4, false);
        let h = e.add_minion(SeatId(1), of_clan("Banu Haqim", 3..=8, 2), 4, false);
        hand(&mut e, 0, &["Praxis Seizure: Istanbul"]);
        pick(&mut e, play(0, 0, a));
        pick_matching(&mut e, |o| {
            *o == Choice::CastCardVote { favor: true } || *o == votes(a, true)
        });
        e.state.minions[a.index()].in_play = false;
        close_polling(&mut e);
        request(&mut e);
        let card = find_library("Praxis Seizure: Istanbul");
        assert!(e.state.seats[0].ash.contains(&card), "not put on");
        assert_eq!(e.state.minions[h.index()].locked, !haqim, "{haqim}");
    }
}

/// Praxis Seizure: Istanbul: each ready Banu Haqim +1 vote, an untitled
/// one of another Methuselah's too.
#[test]
fn praxis_seizure_istanbul_gives_each_banu_haqim_a_vote() {
    let mut e = game(2);
    let a = titled_caller(&mut e, Title::Primogen);
    let h = e.add_minion(SeatId(1), of_clan("Banu Haqim", 3..=8, 0), 4, false);
    hand(&mut e, 0, &["Praxis Seizure: Istanbul"]);
    pick(&mut e, play(0, 0, a));
    to_referendum(&mut e);
    assert_eq!(cast_votes(&e, h), 1);
}

/// Praxis Seizure: Venice by a non-Giovanni: a Giovanni locked, a Hecata
/// not (the clan named Giovanni); the Giovanni's vote counted.
#[test]
fn praxis_seizure_venice_locks_giovanni_but_not_hecata() {
    let mut e = game(2);
    let a = titled_caller(&mut e, Title::Primogen);
    let g = e.add_minion(SeatId(1), of_clan("Giovanni", 3..=8, 0), 4, false);
    let h = e.add_minion(SeatId(1), of_clan("Hecata", 3..=8, 0), 4, false);
    hand(&mut e, 0, &["Praxis Seizure: Venice"]);
    pick(&mut e, play(0, 0, a));
    to_referendum(&mut e);
    assert_eq!(cast_votes(&e, g), 1);
    assert_eq!(cast_votes(&e, h), 0);
    pick_matching(&mut e, |o| *o == votes(a, true));
    close_polling(&mut e);
    request(&mut e);
    placed_on(&e, "Praxis Seizure: Venice", Some(a));
    assert!(e.state.minions[g.index()].locked);
    assert!(!e.state.minions[h.index()].locked);
}

/// Barrens, The in play for seats 1 and 2, contested.
fn contested_barrens(e: &mut Engine) -> (CardId, CardId) {
    let b1 = in_play(e, 1, "Barrens, The", None);
    let b2 = in_play(e, 2, "Barrens, The", None);
    e.state.cards[b1.index()].contested = true;
    e.state.cards[b2.index()].contested = true;
    (b1, b2)
}

/// Praxis Solomon: seat 0 chooses seat 1 to yield the Barrens; passed, it
/// goes to the ash heap at once (LSJ 20011003); seat 2's copy stays
/// contested until seat 2's unlock phase, then returns (LSJ 20051105).
#[test]
fn praxis_solomon_makes_the_chosen_methuselah_yield_at_once() {
    let mut e = game(3);
    let a = titled_caller(&mut e, Title::Prince("Chicago"));
    e.add_minion(SeatId(1), of_sect(Sect::Sabbat, 4..=8, 0), 4, false);
    e.add_minion(SeatId(2), of_sect(Sect::Sabbat, 4..=8, 1), 4, false);
    let (b1, b2) = contested_barrens(&mut e);
    hand(&mut e, 0, &["Praxis Solomon"]);
    pass_referendum(&mut e, a, &[Choice::ChooseSeat(SeatId(1))]);
    request(&mut e);
    assert!(!e.state.cards[b1.index()].present());
    assert!(e.state.seats[1].ash.contains(&find_library("Barrens, The")));
    assert_eq!(e.state.active, SeatId(0));
    assert!(e.state.cards[b2.index()].contested);
    until(&mut e, SeatId(2), WindowLabel::MinionPhase);
    assert!(!e.state.cards[b2.index()].contested);
    assert!(e.state.cards[b2.index()].present());
}

/// Praxis Solomon with no contested card, or a contested title only: not
/// offered.
#[test]
fn praxis_solomon_needs_a_contested_card() {
    let mut e = game(3);
    let a = titled_caller(&mut e, Title::Prince("Chicago"));
    let p1 = e.add_minion(SeatId(1), holder_of(Title::Prince("London")), 4, false);
    let first = CRYPT[holder_of(Title::Prince("London")) as usize].name;
    let p2 = CRYPT
        .iter()
        .position(|c| c.title == Title::Prince("London") && !c.adv && c.name != first)
        .unwrap() as u16;
    let p2 = e.add_minion(SeatId(2), p2, 4, false);
    e.stage_contests(p2);
    assert!(e.state.minions[p1.index()].title_contested);
    hand(&mut e, 0, &["Praxis Solomon"]);
    assert!(!request(&mut e).options.contains(&play(0, 0, a)));
    contested_barrens(&mut e);
    hand(&mut e, 0, &["Praxis Solomon"]);
    e.add_minion(SeatId(0), of_sect(Sect::Camarilla, 4..=8, 5), 4, false);
    assert!(request(&mut e).options.contains(&play(0, 0, a)));
}

/// Praxis Solomon on a contested vampire: the chosen seat's copy burned.
#[test]
fn praxis_solomon_yields_a_contested_vampire() {
    let mut e = game(3);
    let a = titled_caller(&mut e, Title::Prince("Chicago"));
    let v = plain("Ventrue", 0);
    let v1 = e.add_minion(SeatId(1), v, 4, false);
    let v2 = e.add_minion(SeatId(2), v, 4, false);
    e.add_minion(SeatId(1), of_sect(Sect::Sabbat, 4..=8, 0), 4, false);
    e.add_minion(SeatId(2), of_sect(Sect::Sabbat, 4..=8, 1), 4, false);
    e.stage_contests(v2);
    assert!(e.state.minions[v1.index()].contested);
    hand(&mut e, 0, &["Praxis Solomon"]);
    pass_referendum(&mut e, a, &[Choice::ChooseSeat(SeatId(2))]);
    request(&mut e);
    assert!(!e.state.minions[v2.index()].in_play);
    assert!(ash_crypt_has(&e, 2, v));
    assert!(e.state.minions[v1.index()].contested, "back at its unlock");
}

/// Regaining the Upper Hand: the chosen seat 1 takes the Edge from seat 2;
/// chosen again, it keeps it.
#[test]
fn regaining_the_upper_hand_takes_the_edge_for_the_chosen() {
    let mut e = game(3);
    let a = titled_caller(&mut e, Title::Prince("Chicago"));
    let b = e.add_minion(SeatId(0), of_sect(Sect::Camarilla, 4..=8, 4), 4, false);
    e.state.minions[b.index()].granted_title = Some(Title::Prince("Miami"));
    e.add_minion(SeatId(1), of_sect(Sect::Sabbat, 4..=8, 0), 4, false);
    e.add_minion(SeatId(2), of_sect(Sect::Sabbat, 4..=8, 1), 4, false);
    e.state.seats[2].has_edge = true;
    hand(
        &mut e,
        0,
        &["Regaining the Upper Hand", "Regaining the Upper Hand"],
    );
    pass_referendum(&mut e, a, &[Choice::ChooseSeat(SeatId(1))]);
    request(&mut e);
    assert!(e.state.seats[1].has_edge);
    assert!(!e.state.seats[2].has_edge);
    pass_referendum(&mut e, b, &[Choice::ChooseSeat(SeatId(1))]);
    request(&mut e);
    assert!(e.state.seats[1].has_edge);
    assert!(e.state.seats.iter().filter(|s| s.has_edge).count() == 1);
}

/// Screw the Masquerade!: each burns 1, the chosen seat 2 another.
#[test]
fn screw_the_masquerade_burns_each_one_and_the_chosen_two() {
    let mut e = game(3);
    let a = titled_caller(&mut e, Title::Prince("Chicago"));
    e.add_minion(SeatId(1), of_sect(Sect::Sabbat, 4..=8, 0), 4, false);
    e.add_minion(SeatId(2), of_sect(Sect::Sabbat, 4..=8, 1), 4, false);
    hand(&mut e, 0, &["Screw the Masquerade!"]);
    pass_referendum(&mut e, a, &[Choice::ChooseSeat(SeatId(2))]);
    request(&mut e);
    assert_eq!(pool(&e), vec![9, 9, 8]);
}

/// The first base Caitiff of capacity 2 or more (none is a fixture one).
fn caitiff() -> u16 {
    CRYPT
        .iter()
        .position(|c| c.clan == "Caitiff" && !c.adv && c.capacity >= 2 && c.title == Title::None)
        .expect("a Caitiff") as u16
}

/// Tradition Upheld: seat 1's ready Caitiff burned.
#[test]
fn tradition_upheld_burns_a_ready_caitiff() {
    let mut e = game(2);
    let a = titled_caller(&mut e, Title::Prince("Chicago"));
    let k = caitiff();
    let c = e.add_minion(SeatId(1), k, 4, false);
    hand(&mut e, 0, &["Tradition Upheld"]);
    pass_referendum(&mut e, a, &[]);
    request(&mut e);
    assert!(!e.state.minions[c.index()].in_play);
    assert!(ash_crypt_has(&e, 1, k));
}

/// Tradition Upheld with a Caitiff only in torpor: not offered.
/// [LSJ 20100129] [ANK 20191228]
#[test]
fn tradition_upheld_needs_a_ready_caitiff() {
    let mut e = game(2);
    let a = titled_caller(&mut e, Title::Prince("Chicago"));
    let c = e.add_minion(SeatId(1), caitiff(), 4, true);
    hand(&mut e, 0, &["Tradition Upheld"]);
    assert!(!request(&mut e).options.contains(&play(0, 0, a)));
    e.state.minions[c.index()].in_torpor = false;
    hand(&mut e, 0, &["Tradition Upheld"]);
    e.add_minion(SeatId(0), of_sect(Sect::Camarilla, 4..=8, 5), 4, false);
    assert!(request(&mut e).options.contains(&play(0, 0, a)));
}

/// Treaty of Tyre Enforced: seat 0 (no Banu Haqim) burns 1, seat 1 (two,
/// one torpid) 3.
#[test]
fn treaty_of_tyre_enforced_burns_one_more_per_banu_haqim() {
    let mut e = game(2);
    let a = titled_caller(&mut e, Title::Prince("Chicago"));
    e.add_minion(SeatId(1), of_clan("Banu Haqim", 3..=8, 0), 4, false);
    e.add_minion(SeatId(1), of_clan("Banu Haqim", 3..=8, 1), 4, true);
    hand(&mut e, 0, &["Treaty of Tyre Enforced"]);
    pass_referendum(&mut e, a, &[]);
    request(&mut e);
    assert_eq!(pool(&e), vec![9, 7]);
}

/// Wrath of the Inner Circle on seat 1's justicar at capacity: the card on
/// it, its title lost, its capacity -1, its blood drained to it.
#[test]
fn wrath_of_the_inner_circle_untitles_a_justicar_and_lowers_its_capacity() {
    let mut e = game(2);
    let a = titled_caller(&mut e, Title::InnerCircle("Ventrue"));
    let card = of_sect(Sect::Camarilla, 4..=8, 2);
    let cap = CRYPT[card as usize].capacity;
    let j = e.add_minion(SeatId(1), card, cap, false);
    e.state.minions[j.index()].granted_title = Some(Title::Justicar("Brujah"));
    hand(&mut e, 0, &["Wrath of the Inner Circle"]);
    pass_referendum(&mut e, a, &[]);
    request(&mut e);
    placed_on(&e, "Wrath of the Inner Circle", Some(j));
    assert_eq!(e.state.title_of(j), Title::None);
    assert_eq!(e.state.capacity_of(j), Some(cap - 1));
    assert_eq!(blood(&e, j), cap - 1);
}

/// Wrath of the Inner Circle with no ready justicar: not offered.
/// [LSJ 20100129] [ANK 20191228]
#[test]
fn wrath_of_the_inner_circle_needs_a_ready_justicar() {
    let mut e = game(2);
    let a = titled_caller(&mut e, Title::InnerCircle("Ventrue"));
    let j = e.add_minion(SeatId(1), of_sect(Sect::Camarilla, 4..=8, 2), 4, true);
    e.state.minions[j.index()].granted_title = Some(Title::Justicar("Brujah"));
    hand(&mut e, 0, &["Wrath of the Inner Circle"]);
    assert!(!request(&mut e).options.contains(&play(0, 0, a)));
    e.state.minions[j.index()].in_torpor = false;
    hand(&mut e, 0, &["Wrath of the Inner Circle"]);
    e.add_minion(SeatId(0), of_sect(Sect::Camarilla, 4..=8, 5), 4, false);
    assert!(request(&mut e).options.contains(&play(0, 0, a)));
}

// ---- Action cards -----------------------------------------------------------

/// A card from hand at `t`.
fn play_t(card: u8, mode: u8, actor: MinionId, t: Target) -> Choice {
    Choice::Play {
        card,
        mode,
        actor: Some(actor),
        target: t,
    }
}

/// A seat-0 plain vampire with these Discipline levels, beside another.
fn with_levels(e: &mut Engine, levels: &[&'static str]) -> MinionId {
    let a = e.add_minion(SeatId(0), plain("Ventrue", 0), 4, false);
    e.state.minions[a.index()].gained_levels = levels.to_vec();
    e.add_minion(SeatId(0), plain("Ventrue", 1), 4, false);
    a
}

/// Passion: a prey's minion locked, [DEM] too; the predator's not a
/// target.
#[test]
fn passion_locks_a_prey_minion_superior_at_plus_one_stealth() {
    for mode in [0u8, 1] {
        let mut e = game(3);
        let a = with_levels(&mut e, &["dem", "dem"][..mode as usize + 1]);
        let t = e.add_minion(SeatId(1), plain("Brujah", 0), 4, false);
        let p = e.add_minion(SeatId(2), plain("Brujah", 1), 4, false);
        hand(&mut e, 0, &["Passion"]);
        let req = request(&mut e);
        assert!(!req.options.contains(&play_t(0, mode, a, Target::Minion(p))));
        pick(&mut e, play_t(0, mode, a, Target::Minion(t)));
        if mode == 1 {
            request(&mut e);
            assert_eq!(e.action().expect("action").stealth(&e.state), 1);
        }
        until(&mut e, SeatId(0), WindowLabel::MinionPhase);
        assert!(e.state.minions[t.index()].locked, "mode {mode}");
    }
}

/// Regeneration in torpor: 4 blood ([FOR] 5) on a capacity-6 vampire, 3
/// on a capacity-3 one (the excess removed), still in torpor.
#[test]
fn regeneration_gains_blood_in_torpor_excess_removed() {
    for (levels, cap, n) in [
        (&["for"][..], 6u8, 4u8),
        (&["for", "for"][..], 6, 5),
        (&["for"][..], 3, 3),
    ] {
        let mut e = game(2);
        let a = e.add_minion(SeatId(0), textless(|c| c.capacity == cap, 0), 0, true);
        e.state.minions[a.index()].gained_levels = levels.to_vec();
        e.add_minion(SeatId(0), plain("Brujah", 1), 4, false);
        e.add_minion(SeatId(1), plain("Ventrue", 0), 4, false);
        hand(&mut e, 0, &["Regeneration"]);
        pick(&mut e, play(0, levels.len() as u8 - 1, a));
        until(&mut e, SeatId(0), WindowLabel::MinionPhase);
        assert_eq!(blood(&e, a), n, "{levels:?} {cap}");
        assert!(e.state.minions[a.index()].in_torpor);
    }
}

/// Regeneration out of torpor before it resolves: it fizzles, no blood.
/// [ANK 20220218]
#[test]
fn regeneration_fizzles_once_out_of_torpor() {
    let mut e = game(2);
    let a = e.add_minion(SeatId(0), vampire_with("for", 0), 0, true);
    e.add_minion(SeatId(0), plain("Brujah", 1), 4, false);
    e.add_minion(SeatId(1), plain("Ventrue", 0), 4, false);
    hand(&mut e, 0, &["Regeneration"]);
    pick(&mut e, play(0, 0, a));
    request(&mut e);
    e.state.minions[a.index()].in_torpor = false;
    until(&mut e, SeatId(0), WindowLabel::MinionPhase);
    assert_eq!(blood(&e, a), 0);
}

/// Regeneration blocked (the +1 stealth met by Spirit's Touch): no combat,
/// the blocker offered the diablerie.
#[test]
fn regeneration_blocked_has_no_combat_and_offers_diablerie() {
    let mut e = game(2);
    let a = e.add_minion(SeatId(0), vampire_with("for", 0), 1, true);
    e.add_minion(SeatId(0), plain("Brujah", 1), 4, false);
    let b = e.add_minion(SeatId(1), vampire_with("aus", 0), 4, false);
    e.add_minion(SeatId(1), plain("Ventrue", 1), 4, false);
    hand(&mut e, 0, &["Regeneration"]);
    hand(&mut e, 1, &["Spirit's Touch"]);
    pick(&mut e, play(0, 0, a));
    pick_when(&mut e, block(b));
    pick_when(&mut e, play(0, 0, b));
    let req = until(&mut e, SeatId(1), WindowLabel::TorporBlock);
    assert!(req.options.contains(&Choice::Diablerise));
    assert!(e.combat().is_none());
}

/// Release of the Shackled Soul: a prey's ally burned, a prey's retainer
/// burned; the predator's ally no target.
#[test]
fn release_of_the_shackled_soul_burns_a_prey_ally_or_retainer() {
    let mut e = game(3);
    let a = with_levels(&mut e, &["nec"]);
    e.add_minion(SeatId(1), plain("Brujah", 0), 4, false);
    let ally = e.add_ally(SeatId(1), find_library("Rock Cat"));
    let other = e.add_ally(SeatId(2), find_library("Rock Cat"));
    hand(&mut e, 0, &["Release of the Shackled Soul"]);
    let req = request(&mut e);
    assert!(!req
        .options
        .contains(&play_t(0, 0, a, Target::Minion(other))));
    pick(&mut e, play_t(0, 0, a, Target::Minion(ally)));
    until(&mut e, SeatId(0), WindowLabel::MinionPhase);
    assert!(!e.state.minions[ally.index()].in_play);
    let mut e = game(3);
    let a = with_levels(&mut e, &["nec", "nec"]);
    let v2 = e.add_minion(SeatId(1), plain("Brujah", 0), 4, false);
    let r = in_play(&mut e, 1, "Mr. Winthrop", Some(v2));
    hand(&mut e, 0, &["Release of the Shackled Soul"]);
    pick(&mut e, play_t(0, 3, a, Target::Card(r)));
    request(&mut e);
    assert_eq!(e.action().expect("action").stealth(&e.state), 1);
    until(&mut e, SeatId(0), WindowLabel::MinionPhase);
    assert!(!e.state.cards[r.index()].present());
}

/// Summon the Abyss: each ready vampire of the prey burns 1, a torpid one
/// spared; [OBT] +1 stealth.
#[test]
fn summon_the_abyss_burns_a_blood_on_each_ready_prey_vampire() {
    for mode in [0u8, 1] {
        let mut e = game(2);
        let a = with_levels(&mut e, &["obt", "obt"][..mode as usize + 1]);
        let r1 = e.add_minion(SeatId(1), plain("Brujah", 0), 3, false);
        let r2 = e.add_minion(SeatId(1), plain("Brujah", 1), 1, false);
        let t = e.add_minion(SeatId(1), plain("Brujah", 2), 3, true);
        hand(&mut e, 0, &["Summon the Abyss"]);
        pick(&mut e, play_t(0, mode, a, Target::Seat(SeatId(1))));
        request(&mut e);
        assert_eq!(
            e.action().expect("action").stealth(&e.state),
            i32::from(mode)
        );
        until(&mut e, SeatId(0), WindowLabel::MinionPhase);
        assert_eq!((blood(&e, r1), blood(&e, r2), blood(&e, t)), (2, 0, 3));
        assert_eq!(blood(&e, a), 2, "its 2 blood");
    }
}

/// Vaulderie on its archbishop; a Sabbat vampire's block attempt on it may
/// be failed by burning the card, a Camarilla one's not.
#[test]
fn vaulderie_burns_to_fail_a_sabbat_vampires_block() {
    let mut e = game(2);
    let a = e.add_minion(SeatId(0), sabbat(0), 4, false);
    e.state.minions[a.index()].granted_title = Some(Title::Archbishop("Miami"));
    e.add_minion(SeatId(0), sabbat(1), 4, false);
    e.add_minion(SeatId(1), plain("Ventrue", 0), 4, false);
    hand(&mut e, 0, &["Vaulderie"]);
    pick(&mut e, play(0, 0, a));
    until(&mut e, SeatId(0), WindowLabel::MinionPhase);
    placed_on(&e, "Vaulderie", Some(a));
    for (sect, offered) in [(Sect::Sabbat, true), (Sect::Camarilla, false)] {
        let mut e = game(2);
        let a = e.add_minion(SeatId(0), sabbat(0), 4, false);
        e.add_minion(SeatId(0), sabbat(1), 4, false);
        let b = e.add_minion(SeatId(1), of_sect(sect, 4..=8, 2), 4, false);
        e.add_minion(SeatId(1), of_sect(sect, 4..=8, 3), 4, false);
        let v = in_play(&mut e, 0, "Vaulderie", Some(a));
        pick(&mut e, bleed(a));
        pick(&mut e, block(b));
        let req = request(&mut e);
        assert_eq!(!uses(&req, v.0).is_empty(), offered, "{sect:?}");
        if offered {
            e.choose(index_of(&req, uses(&req, v.0)[0]));
            request(&mut e);
            assert!(e.state.seats[0].ash.contains(&find_library("Vaulderie")));
            assert!(e.action().expect("action").blocker.is_none());
        }
    }
}

/// Wave of Insanity [DEM]: every ally locked, the actor's own too; only
/// seat 1, controlling one, is offered a block. [LSJ 20080809-1] [RTR
/// 20081119]
#[test]
fn wave_of_insanity_superior_is_directed_at_every_ally_controller() {
    let mut e = game(3);
    let a = with_levels(&mut e, &["dem", "dem"]);
    let own = e.add_ally(SeatId(0), find_library("Rock Cat"));
    e.add_minion(SeatId(1), plain("Brujah", 0), 4, false);
    let theirs = e.add_ally(SeatId(1), find_library("Rock Cat"));
    e.add_minion(SeatId(2), plain("Brujah", 1), 4, false);
    hand(&mut e, 0, &["Wave of Insanity"]);
    pick(&mut e, play(0, 1, a));
    let mut blockers = Vec::new();
    for _ in 0..50 {
        let req = request(&mut e);
        if req.window == WindowLabel::MinionPhase && req.seat == SeatId(0) {
            break;
        }
        if req.window == WindowLabel::ActionBlock {
            blockers.push(req.seat);
        }
        e.choose(fallback(&req));
    }
    blockers.dedup();
    assert_eq!(blockers, vec![SeatId(1)]);
    assert!(e.state.minions[own.index()].locked);
    assert!(e.state.minions[theirs.index()].locked);
}

/// Wave of Insanity [dem]: an ally locked.
#[test]
fn wave_of_insanity_locks_an_ally() {
    let mut e = game(2);
    let a = with_levels(&mut e, &["dem"]);
    e.add_minion(SeatId(1), plain("Brujah", 0), 4, false);
    let ally = e.add_ally(SeatId(1), find_library("Rock Cat"));
    hand(&mut e, 0, &["Wave of Insanity"]);
    pick(&mut e, play_t(0, 0, a, Target::Minion(ally)));
    until(&mut e, SeatId(0), WindowLabel::MinionPhase);
    assert!(e.state.minions[ally.index()].locked);
}

/// Destructive Secrets on seat 1's vampire: it cannot block a Nosferatu
/// this turn, a Ventrue it can; next turn it can block a Nosferatu.
#[test]
fn destructive_secrets_bars_the_chosen_minion_from_blocking_nosferatu_this_turn() {
    let mut e = game(2);
    let a = e.add_minion(SeatId(0), plain("Nosferatu", 0), 4, false);
    let n = e.add_minion(SeatId(0), plain("Nosferatu", 1), 4, false);
    let v = e.add_minion(SeatId(0), plain("Ventrue", 0), 4, false);
    let t = e.add_minion(SeatId(1), plain("Brujah", 0), 4, false);
    e.add_minion(SeatId(1), plain("Brujah", 1), 4, false);
    hand(&mut e, 0, &["Destructive Secrets"]);
    pick(&mut e, play_t(0, 0, a, Target::Minion(t)));
    until(&mut e, SeatId(0), WindowLabel::MinionPhase);
    assert!(e.state.cannot_block(t, n, true));
    pick(&mut e, bleed(n));
    let req = until(&mut e, SeatId(1), WindowLabel::ActionBlock);
    assert!(!req.options.contains(&block(t)));
    e.choose(index_of(&req, Choice::Pass));
    pick(&mut e, bleed(v));
    let req = until(&mut e, SeatId(1), WindowLabel::ActionBlock);
    assert!(req.options.contains(&block(t)));
    e.choose(index_of(&req, Choice::Pass));
    until(&mut e, SeatId(1), WindowLabel::MinionPhase);
    assert!(!e.state.cannot_block(t, n, true));
}

/// Imperial Decree by a justicar: in play; a Camarilla vampire may enter
/// combat with another Methuselah's non-Camarilla vampire, not a Camarilla
/// one; a non-Camarilla vampire burns it at -1 stealth, a Camarilla one at
/// 0. [LSJ 20080604]
#[test]
fn imperial_decree_lets_camarilla_attack_non_camarilla() {
    let mut e = game(2);
    let j = titled_caller(&mut e, Title::Justicar("Ventrue"));
    let c = e.add_minion(SeatId(0), of_sect(Sect::Camarilla, 4..=8, 4), 4, false);
    let s = e.add_minion(SeatId(1), of_sect(Sect::Sabbat, 4..=8, 0), 4, false);
    let k = e.add_minion(SeatId(1), of_sect(Sect::Camarilla, 4..=8, 5), 4, false);
    hand(&mut e, 0, &["Imperial Decree"]);
    pick(&mut e, play(0, 0, j));
    let req = until(&mut e, SeatId(0), WindowLabel::MinionPhase);
    let d = placed_on(&e, "Imperial Decree", None);
    let attack = |t| Choice::UseAbility {
        source: AbilitySource::Card(d),
        ability: 0,
        actor: Some(c),
        target: Target::Minion(t),
    };
    assert!(req.options.contains(&attack(s)));
    assert!(!req.options.contains(&attack(k)));
    e.choose(index_of(&req, attack(s)));
    request(&mut e);
    assert!(e.combat().is_some() || e.action().is_some());
    for (m, sect, stealth) in [(0usize, Sect::Sabbat, -1), (1, Sect::Camarilla, 0)] {
        let mut e = game(2);
        let b = e.add_minion(SeatId(0), of_sect(sect, 4..=8, m), 4, false);
        e.add_minion(SeatId(0), of_sect(sect, 4..=8, m + 2), 4, false);
        e.add_minion(SeatId(1), of_sect(Sect::Camarilla, 4..=8, 6), 4, false);
        let d = in_play(&mut e, 1, "Imperial Decree", None);
        pick(
            &mut e,
            Choice::UseAbility {
                source: AbilitySource::Card(d),
                ability: 1,
                actor: Some(b),
                target: Target::None,
            },
        );
        request(&mut e);
        assert_eq!(
            e.action().expect("action").stealth(&e.state),
            stealth,
            "{sect:?}"
        );
    }
}

/// A retainer `name` with `life` on `host`, controlled by `seat`.
fn retainer(e: &mut Engine, seat: u8, name: &str, host: MinionId, life: u8) -> CardId {
    let r = in_play(e, seat, name, Some(host));
    e.state.cards[r.index()].counters = life;
    r
}

/// Shadow Twin [OBT] on seat 1's vampire: 1 damage, the card itself on it,
/// still seat 0's, -1 stealth on its actions; seat 1's unlock phase leaves
/// it, seat 0's burns it.
#[test]
fn shadow_twin_superior_damages_and_attaches_minus_one_stealth_until_unlock() {
    let mut e = game(2);
    let a = with_levels(&mut e, &["obt", "obt"]);
    let t = e.add_minion(SeatId(1), plain("Brujah", 0), 4, false);
    e.add_minion(SeatId(1), plain("Brujah", 1), 4, false);
    hand(&mut e, 0, &["Shadow Twin"]);
    pick(&mut e, play_t(0, 2, a, Target::Minion(t)));
    until(&mut e, SeatId(0), WindowLabel::MinionPhase);
    assert_eq!(blood(&e, t), 3);
    let c = placed_on(&e, "Shadow Twin", Some(t));
    assert_eq!(e.state.card_controller(c), SeatId(0));
    let req = until(&mut e, SeatId(1), WindowLabel::MinionPhase);
    assert!(e.state.cards[c.index()].present());
    e.choose(index_of(&req, bleed(t)));
    request(&mut e);
    assert_eq!(e.action().expect("action").stealth(&e.state), -1);
    until(&mut e, SeatId(0), WindowLabel::MinionPhase);
    assert!(!e.state.cards[c.index()].present());
    assert!(e.state.seats[0].ash.contains(&find_library("Shadow Twin")));
}

/// Shadow Twin [OBT] at a retainer: 1 life off, the card to the ash heap,
/// on nothing. [LSJ 20010503]
#[test]
fn shadow_twin_superior_on_a_retainer_only_damages() {
    let mut e = game(2);
    let a = with_levels(&mut e, &["obt", "obt"]);
    let t = e.add_minion(SeatId(1), plain("Brujah", 0), 4, false);
    let r = retainer(&mut e, 1, "Mr. Winthrop", t, 2);
    hand(&mut e, 0, &["Shadow Twin"]);
    pick(&mut e, play_t(0, 3, a, Target::Card(r)));
    until(&mut e, SeatId(0), WindowLabel::MinionPhase);
    assert_eq!(e.state.cards[r.index()].counters, 1);
    assert!(e.state.seats[0].ash.contains(&find_library("Shadow Twin")));
}

/// Shadow Twin [obt] by Charnas the Imp's employer at Charnas: the action
/// succeeds, Charnas takes no damage, unpreventable as it is.
/// [RTR 19941109] [LSJ 20010627] [LSJ 20010629] [LSJ 20090304-1]
#[test]
fn shadow_twin_cannot_damage_charnas_from_its_employer() {
    let mut e = game(2);
    let a = with_levels(&mut e, &["obt"]);
    e.add_minion(SeatId(1), plain("Brujah", 0), 4, false);
    let ch = retainer(&mut e, 0, "Charnas the Imp", a, 1);
    hand(&mut e, 0, &["Shadow Twin"]);
    pick(&mut e, play_t(0, 1, a, Target::Card(ch)));
    until(&mut e, SeatId(0), WindowLabel::MinionPhase);
    assert!(e.state.cards[ch.index()].present());
    assert!(e.state.seats[0].ash.contains(&find_library("Shadow Twin")));
}

/// Carrion Coffin on its vampire, locked in the prey's turn: as that turn
/// ends it burns 1 blood to unlock.
#[test]
fn carrion_coffin_unlocks_its_vampire_for_a_blood_at_another_turns_end() {
    let mut e = game(3);
    let a = with_levels(&mut e, &["pro"]);
    e.add_minion(SeatId(1), plain("Brujah", 0), 4, false);
    e.add_minion(SeatId(2), plain("Brujah", 1), 4, false);
    hand(&mut e, 0, &["Carrion Coffin"]);
    pick(&mut e, play(0, 0, a));
    until(&mut e, SeatId(0), WindowLabel::MinionPhase);
    placed_on(&e, "Carrion Coffin", Some(a));
    until(&mut e, SeatId(1), WindowLabel::MinionPhase);
    e.state.minions[a.index()].locked = true;
    let before = blood(&e, a);
    pick_when(&mut e, Choice::ResolvePrinted { minion: a });
    assert!(!e.state.minions[a.index()].locked);
    assert_eq!(blood(&e, a), before - 1);
    assert_eq!(e.state.active, SeatId(2));
}

/// Carrion Coffin's vampire with no blood: offered nothing through the
/// turn's end.
#[test]
fn carrion_coffin_is_not_offered_without_blood() {
    let mut e = game(2);
    let a = with_levels(&mut e, &["pro"]);
    e.add_minion(SeatId(1), plain("Brujah", 0), 4, false);
    in_play(&mut e, 0, "Carrion Coffin", Some(a));
    e.state.minions[a.index()].locked = true;
    e.state.minions[a.index()].clear_blood();
    never_offered_until(
        &mut e,
        SeatId(1),
        WindowLabel::MinionPhase,
        Choice::ResolvePrinted { minion: a },
    );
}

/// Carrion Coffin burned by another Methuselah's vampire: a directed
/// action, its controller may block.
#[test]
fn carrion_coffin_burns_by_another_vampires_directed_action() {
    let mut e = game(2);
    let b = e.add_minion(SeatId(0), plain("Ventrue", 0), 4, false);
    e.add_minion(SeatId(0), plain("Ventrue", 1), 4, false);
    let h = e.add_minion(SeatId(1), plain("Brujah", 0), 4, false);
    let c = in_play(&mut e, 1, "Carrion Coffin", Some(h));
    pick(&mut e, granted(c.0, b));
    let req = until(&mut e, SeatId(1), WindowLabel::ActionBlock);
    assert!(req.options.contains(&block(h)));
    e.choose(index_of(&req, Choice::Pass));
    until(&mut e, SeatId(0), WindowLabel::MinionPhase);
    assert!(e.state.seats[1]
        .ash
        .contains(&find_library("Carrion Coffin")));
}

/// Death Pact [nec] ([NEC]) on seat 1's ready vampire; that vampire burned,
/// the card itself goes on its player, a wraith retainer with 2 (3) life.
#[test]
fn death_pact_becomes_a_wraith_retainer_of_its_player_when_its_vampire_burns() {
    for (mode, life) in [(0u8, 2u8), (1, 3)] {
        let mut e = game(2);
        let a = with_levels(&mut e, &["nec", "nec"][..mode as usize + 1]);
        let v = e.add_minion(SeatId(1), plain("Brujah", 0), 4, false);
        e.add_minion(SeatId(1), plain("Brujah", 1), 4, false);
        hand(&mut e, 0, &["Death Pact"]);
        pick(&mut e, play_t(0, mode, a, Target::Minion(v)));
        until(&mut e, SeatId(0), WindowLabel::MinionPhase);
        placed_on(&e, "Death Pact", Some(v));
        e.burn(v);
        let c = placed_on(&e, "Death Pact", Some(a));
        let card = &e.state.cards[c.index()];
        assert_eq!(card.counters, life);
        assert_eq!(card.became.0, Some(zvtes::library::Label::Wraith));
        assert_eq!(e.state.card_controller(c), SeatId(0));
    }
}

/// A duel: A's 1 aggravated hand strike (`agg` points) at X bearing
/// `pacts` Death Pacts become retainers, each used if `use_them`.
fn pact_duel(agg: u8, pacts: usize, use_them: bool) -> (Engine, MinionId) {
    let mut e = game(2);
    let mid = |c: &zvtes::crypt::CryptCard| (4..=8).contains(&c.capacity);
    let a = e.add_minion(SeatId(0), textless(mid, 0), 4, false);
    e.add_minion(SeatId(0), textless(mid, 1), 4, false);
    let x = e.add_minion(SeatId(1), textless(mid, 2), 4, false);
    e.add_minion(SeatId(1), textless(mid, 3), 4, false);
    let m = &mut e.state.minions[a.index()];
    m.timed.push((
        zvtes::cards::Lasting::AggravatedHands,
        zvtes::state::Expiry::Combat,
        SeatId(0),
    ));
    if agg > 1 {
        m.timed.push((
            zvtes::cards::Lasting::Strength(agg as i8 - 1),
            zvtes::state::Expiry::Combat,
            SeatId(0),
        ));
    }
    let mut ids = Vec::new();
    for _ in 0..pacts {
        let p = retainer(&mut e, 1, "Death Pact", x, 2);
        e.state.cards[p.index()].became =
            zvtes::state::SparseOption(Some(zvtes::library::Label::Wraith));
        ids.push(p);
    }
    pick(&mut e, bleed(a));
    pick_when(&mut e, block(x));
    if use_them {
        for p in ids {
            pick_matching(
                &mut e,
                |o| matches!(o, Choice::UseAbility { source: AbilitySource::Card(c), .. } if *c == p),
            );
        }
    }
    (e, x)
}

/// Death Pact: one aggravated point treated as normal: X takes 1 normal (a
/// blood), not torpor; unused, the aggravated point sends it to torpor;
/// spent for the combat.
#[test]
fn death_pact_treats_one_aggravated_point_as_normal_once_each_combat() {
    for used in [true, false] {
        let (mut e, x) = pact_duel(1, 1, used);
        until(&mut e, SeatId(0), WindowLabel::MinionPhase);
        let v = &e.state.minions[x.index()];
        assert_eq!(v.in_torpor, !used, "used {used}");
    }
}

/// Two Death Pacts treat 2 aggravated points (LSJ 20020918): X heals both
/// with 2 blood.
#[test]
fn two_death_pacts_treat_two_points() {
    let (mut e, x) = pact_duel(2, 2, true);
    until(&mut e, SeatId(0), WindowLabel::MinionPhase);
    assert!(!e.state.minions[x.index()].in_torpor);
    assert_eq!(blood(&e, x), 2);
}

/// Death Pact on a vampire, not yet a retainer: no ability.
#[test]
fn death_pact_does_nothing_before_it_becomes_a_retainer() {
    let mut e = game(2);
    let mid = |c: &zvtes::crypt::CryptCard| (4..=8).contains(&c.capacity);
    let a = e.add_minion(SeatId(0), textless(mid, 0), 4, false);
    e.add_minion(SeatId(0), textless(mid, 1), 4, false);
    let x = e.add_minion(SeatId(1), textless(mid, 2), 4, false);
    e.add_minion(SeatId(1), textless(mid, 3), 4, false);
    let p = in_play(&mut e, 0, "Death Pact", Some(x));
    pick(&mut e, bleed(a));
    pick_when(&mut e, block(x));
    for _ in 0..30 {
        let req = request(&mut e);
        if e.combat().is_none() {
            break;
        }
        assert!(uses(&req, p.0).is_empty());
        e.choose(fallback(&req));
    }
}

/// Judgment: Death to the Brujah! by a prince: in play; any vampire may
/// enter combat with another Methuselah's ready Brujah, not a Ventrue.
#[test]
fn judgment_death_to_the_brujah_lets_any_vampire_attack_another_methuselahs_brujah() {
    let mut e = game(2);
    let p = titled_caller(&mut e, Title::Prince("Chicago"));
    let c = e.add_minion(SeatId(0), of_sect(Sect::Sabbat, 4..=8, 0), 4, false);
    let b = e.add_minion(SeatId(1), plain("Brujah", 0), 4, false);
    let v = e.add_minion(SeatId(1), plain("Ventrue", 0), 4, false);
    hand(&mut e, 0, &["Judgment: Death to the Brujah!"]);
    pick(&mut e, play(0, 0, p));
    let req = until(&mut e, SeatId(0), WindowLabel::MinionPhase);
    let j = placed_on(&e, "Judgment: Death to the Brujah!", None);
    let attack = |t| Choice::UseAbility {
        source: AbilitySource::Card(j),
        ability: 0,
        actor: Some(c),
        target: Target::Minion(t),
    };
    assert!(req.options.contains(&attack(b)));
    assert!(!req.options.contains(&attack(v)));
}

/// Judgment's burn: in its own minion phase, a Methuselah burns a Brujah
/// of theirs, torpid too, and the card; not without a Brujah.
#[test]
fn judgment_death_to_the_brujah_burns_by_burning_a_brujah_in_the_minion_phase() {
    let mut e = game(2);
    e.add_minion(SeatId(0), plain("Ventrue", 0), 4, false);
    e.add_minion(SeatId(0), plain("Ventrue", 1), 4, false);
    let j = in_play(&mut e, 1, "Judgment: Death to the Brujah!", None);
    let req = request(&mut e);
    assert!(uses(&req, j.0).is_empty(), "no Brujah");
    let b = e.add_minion(SeatId(0), plain("Brujah", 0), 4, true);
    e.add_minion(SeatId(1), plain("Brujah", 1), 4, false);
    let burn = Choice::UseAbility {
        source: AbilitySource::Card(j),
        ability: 1,
        actor: None,
        target: Target::Minion(b),
    };
    pick(&mut e, burn);
    request(&mut e);
    assert!(!e.state.minions[b.index()].in_play);
    assert!(e.state.seats[1]
        .ash
        .contains(&find_library("Judgment: Death to the Brujah!")));
}

/// Only one Death to the Brujah! a game: once played, a second copy is not
/// offered, whoever played the first.
#[test]
fn only_one_death_to_the_brujah_is_played_a_game() {
    let mut e = game(2);
    let p = titled_caller(&mut e, Title::Prince("Chicago"));
    let q = e.add_minion(SeatId(0), of_sect(Sect::Camarilla, 4..=8, 4), 4, false);
    e.state.minions[q.index()].granted_title = Some(Title::Prince("Miami"));
    e.add_minion(SeatId(1), plain("Brujah", 0), 4, false);
    hand(
        &mut e,
        0,
        &[
            "Judgment: Death to the Brujah!",
            "Judgment: Death to the Brujah!",
        ],
    );
    pick(&mut e, play(0, 0, p));
    let req = until(&mut e, SeatId(0), WindowLabel::MinionPhase);
    assert!(!req.options.contains(&play(0, 0, q)));
}

/// A duel: seat 0's A strikes `n` with its hand, X bears Masochism (mode
/// `mode`, its layers) with `counters`.
fn masochism_duel(n: u8, mode: u8, counters: u8) -> (Engine, MinionId, CardId) {
    let mut e = game(2);
    let mid = |c: &zvtes::crypt::CryptCard| (6..=8).contains(&c.capacity);
    let a = e.add_minion(SeatId(0), textless(mid, 0), 4, false);
    e.add_minion(SeatId(0), textless(mid, 1), 4, false);
    let x = e.add_minion(SeatId(1), textless(mid, 2), 6, false);
    e.add_minion(SeatId(1), textless(mid, 3), 4, false);
    if n > 1 {
        e.state.minions[a.index()].timed.push((
            zvtes::cards::Lasting::Strength(n as i8 - 1),
            zvtes::state::Expiry::Combat,
            SeatId(0),
        ));
    }
    let m = in_play_mode(&mut e, 1, "Masochism", Some(x), mode);
    e.state.cards[m.index()].counters = counters;
    pick(&mut e, bleed(a));
    pick_when(&mut e, block(x));
    (e, x, m)
}

/// Masochism: a counter per point landed, out of combat (2) and in combat
/// (2 more), capped at the host's capacity. [LSJ 20030603] [LSJ 20000208]
#[test]
fn masochism_counts_each_point_of_damage_in_and_out_of_combat_capped_at_capacity() {
    let (mut e, x, m) = masochism_duel(2, 0, 0);
    until(&mut e, SeatId(0), WindowLabel::MinionPhase);
    assert_eq!(e.state.cards[m.index()].counters, 2);
    e.damage(x, 1);
    assert_eq!(e.state.cards[m.index()].counters, 3);
    let cap = e.state.capacity_of(x).unwrap();
    e.state.cards[m.index()].counters = cap - 1;
    e.damage(x, 1);
    e.state.minions[x.index()].raise_blood(2);
    e.damage(x, 2);
    assert_eq!(e.state.cards[m.index()].counters, cap);
}

/// Masochism [FOR]: one more counter at the end of a round X took damage
/// in, after the presses. [RTR 20030519]
#[test]
fn masochism_superior_adds_a_counter_at_round_end_after_presses() {
    for (mode, want) in [(0u8, 1u8), (1, 2)] {
        let (mut e, _, m) = masochism_duel(1, mode, 0);
        until(&mut e, SeatId(0), WindowLabel::MinionPhase);
        assert_eq!(e.state.cards[m.index()].counters, want, "mode {mode}");
    }
}

/// Masochism's counters pay a played card's blood cost: Summon the Abyss's
/// 2 blood, by 2 counters.
#[test]
fn masochism_counters_pay_a_played_cards_blood_cost() {
    let mut e = game(2);
    let a = with_levels(&mut e, &["obt"]);
    e.add_minion(SeatId(1), plain("Brujah", 0), 4, false);
    let m = in_play_mode(&mut e, 0, "Masochism", Some(a), 0);
    e.state.cards[m.index()].counters = 2;
    hand(&mut e, 0, &["Summon the Abyss"]);
    pick(&mut e, play_t(0, 0, a, Target::Seat(SeatId(1))));
    pick_when(&mut e, Choice::ResolveRider { card: m.0 });
    let req = request(&mut e);
    if req.options.contains(&set_x(2)) {
        e.choose(index_of(&req, set_x(2)));
    }
    until(&mut e, SeatId(0), WindowLabel::MinionPhase);
    assert_eq!(blood(&e, a), 4);
    assert_eq!(e.state.cards[m.index()].counters, 0);
}

/// Seat 0's Ventrue, at capacity or one below, under seat 1's Triole's
/// Revenge, beside a Brujah; seat 1's [aus] vampire with Spirit's Touch.
fn triole(blood_at_cap: bool) -> (Engine, MinionId, MinionId, MinionId) {
    let mut e = game(2);
    let card = plain("Ventrue", 0);
    let cap = CRYPT[card as usize].capacity;
    let v = e.add_minion(
        SeatId(0),
        card,
        if blood_at_cap { cap } else { cap - 1 },
        false,
    );
    let w = e.add_minion(SeatId(0), plain("Brujah", 0), 4, false);
    let b = e.add_minion(SeatId(1), vampire_with("aus", 0), 4, false);
    hand(&mut e, 1, &["Spirit's Touch"]);
    in_play(&mut e, 1, "Triole's Revenge", Some(v));
    (e, v, w, b)
}

/// Triole's Revenge: its Ventrue at full capacity hunting unblocked is
/// burned; blocked, it is spared. [TOM 19951212-3]
#[test]
fn trioles_revenge_burns_a_full_ventrue_whose_hunt_is_unblocked() {
    for blocked in [false, true] {
        let (mut e, v, _, b) = triole(true);
        pick(&mut e, action(v, ActionKind::Hunt));
        if blocked {
            pick_when(&mut e, block(b));
            pick_when(&mut e, play(0, 0, b));
        }
        until(&mut e, SeatId(0), WindowLabel::MinionPhase);
        assert_eq!(
            e.state.minions[v.index()].in_play,
            blocked,
            "blocked {blocked}"
        );
    }
}

/// Triole's Revenge: its Ventrue offered only its hunt, the other minion
/// its actions, no end of the phase; once it has hunted, free again.
/// (TOM 19951214)
#[test]
fn trioles_revenge_makes_its_ventrue_hunt_first_others_act_freely() {
    let (mut e, v, w, _) = triole(false);
    let req = request(&mut e);
    assert!(req.options.contains(&action(v, ActionKind::Hunt)));
    assert!(!req.options.contains(&bleed(v)));
    assert!(req.options.contains(&bleed(w)));
    assert!(!req.options.contains(&Choice::Pass));
    assert_eq!(e.dues(&req), vec![zvtes::actions::Due::Hunt(v)]);
    pick(&mut e, action(v, ActionKind::Hunt));
    let req = until(&mut e, SeatId(0), WindowLabel::MinionPhase);
    assert!(req.options.contains(&Choice::Pass));
}

/// Triole's Revenge's burn by another Ventrue of its victim's Methuselah:
/// directed at its player (seat 1 of 3), the only one offered a block (RTR
/// 19960112).
#[test]
fn trioles_revenge_burn_is_directed_at_its_player() {
    let mut e = game(3);
    let v = e.add_minion(SeatId(0), plain("Ventrue", 0), 2, false);
    let u = e.add_minion(SeatId(0), plain("Ventrue", 1), 4, false);
    e.add_minion(SeatId(1), plain("Brujah", 1), 4, false);
    e.add_minion(SeatId(2), plain("Brujah", 2), 4, false);
    let c = in_play(&mut e, 1, "Triole's Revenge", Some(v));
    pick(&mut e, granted(c.0, u));
    let mut blockers = Vec::new();
    for _ in 0..50 {
        let req = request(&mut e);
        if req.window == WindowLabel::MinionPhase && req.seat == SeatId(0) {
            break;
        }
        if req.window == WindowLabel::ActionBlock {
            blockers.push(req.seat);
        }
        e.choose(fallback(&req));
    }
    blockers.dedup();
    assert_eq!(blockers, vec![SeatId(1)]);
    assert!(e.state.seats[1]
        .ash
        .contains(&find_library("Triole's Revenge")));
}

/// Seat 0's [dom] vampire contesting the Barrens with seat 2 (its
/// predator); Thanks for the Donation played choosing it.
fn donation() -> (Engine, CardId) {
    let mut e = game(3);
    let a = with_levels(&mut e, &["dom"]);
    e.add_minion(SeatId(1), plain("Brujah", 0), 4, false);
    e.add_minion(SeatId(2), plain("Brujah", 1), 4, false);
    let b0 = in_play(&mut e, 0, "Barrens, The", None);
    let b2 = in_play(&mut e, 2, "Barrens, The", None);
    e.state.cards[b0.index()].contested = true;
    e.state.cards[b2.index()].contested = true;
    hand(&mut e, 0, &["Thanks for the Donation"]);
    pick(&mut e, play(0, 0, a));
    until(&mut e, SeatId(0), WindowLabel::MinionPhase);
    let t = placed_on(&e, "Thanks for the Donation", None);
    assert_eq!(e.state.cards[t.index()].chosen_card.0, Some(b0));
    (e, b0)
}

/// Thanks for the Donation: at seat 0's unlock phase, keeping the Barrens
/// costs seat 1, its prey, the pool, not seat 0.
#[test]
fn thanks_for_the_donation_has_the_prey_pay_the_contest() {
    let (mut e, b0) = donation();
    let item = zvtes::game::Contest::Library(b0);
    let req = offering(&mut e, Choice::PayContest(item));
    let before = pool(&e);
    e.choose(index_of(&req, Choice::PayContest(item)));
    request(&mut e);
    let after = pool(&e);
    assert_eq!(after[0], before[0]);
    assert_eq!(after[1], before[1] - 1);
    assert!(e.state.cards[b0.index()].in_play, "kept, contested still");
}

/// Thanks for the Donation with a prey short of the cost: it pays what it
/// has, is ousted, and the card is yielded anyway. [RTR 20010711]
#[test]
fn thanks_for_the_donation_ousts_a_short_prey_and_still_yields() {
    let (mut e, b0) = donation();
    let item = zvtes::game::Contest::Library(b0);
    let req = offering(&mut e, Choice::PayContest(item));
    e.state.seats[1].pool = 0;
    e.choose(index_of(&req, Choice::PayContest(item)));
    request(&mut e);
    assert!(e.state.seats[1].ousted);
    assert!(!e.state.cards[b0.index()].present());
    assert!(e.state.seats[0].ash.contains(&find_library("Barrens, The")));
}

/// Thanks for the Donation with no card contested: not offered.
#[test]
fn thanks_for_the_donation_needs_a_contested_card() {
    let mut e = game(2);
    let a = with_levels(&mut e, &["dom"]);
    e.add_minion(SeatId(1), plain("Brujah", 0), 4, false);
    in_play(&mut e, 0, "Barrens, The", None);
    hand(&mut e, 0, &["Thanks for the Donation"]);
    assert!(!request(&mut e).options.contains(&play(0, 0, a)));
}

/// Praxis Solomon with a contested card whose rival is gone, its return
/// pending its next unlock phase: no contest to settle, not offered.
#[test]
fn praxis_solomon_counts_no_contest_without_a_rival() {
    let mut e = game(3);
    let a = titled_caller(&mut e, Title::Prince("Chicago"));
    let (_, b2) = contested_barrens(&mut e);
    e.state.cards[b2.index()].in_play = false;
    hand(&mut e, 0, &["Praxis Solomon"]);
    assert!(!request(&mut e).options.contains(&play(0, 0, a)));
}

/// Praxis Seizure: Washington, D.C. beside Emerson Bridges, who prints
/// "Prince of Washington, DC": one city, the two contest the title
/// (rules-qa 3.1).
#[test]
fn praxis_seizure_washington_contests_emerson_bridges() {
    let mut e = game(2);
    let a = e.add_minion(SeatId(0), of_sect(Sect::Camarilla, 4..=8, 0), 4, false);
    e.add_minion(SeatId(0), of_sect(Sect::Camarilla, 4..=8, 1), 4, false);
    let emerson = e.add_minion(SeatId(1), find_card("Emerson Bridges"), 4, false);
    hand(&mut e, 0, &["Praxis Seizure: Washington, D.C."]);
    pass_referendum(&mut e, a, &[]);
    until(&mut e, SeatId(0), WindowLabel::MinionPhase);
    for m in [a, emerson] {
        assert_eq!(e.state.claimed_title(m), Title::Prince("Washington, D.C."));
        assert!(e.state.minions[m.index()].title_contested, "{m:?}");
    }
}
