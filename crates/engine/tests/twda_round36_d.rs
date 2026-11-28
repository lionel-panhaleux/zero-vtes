//! Round 36 (`ADDED_BATCHES`): the 1994–2000 sets completed, their 64 Sabbat
//! vampires (Aaron Duggan to Zachary). Windows with a single option are
//! elided, so the scripts only stop where a real decision exists.

use zvtes::cards::{AbilitySource, Stat, Target};
use zvtes::crypt::{Sect, Title, CRYPT};
use zvtes::decision::{ActionKind, Choice, WindowLabel};
use zvtes::game::Engine;
use zvtes::ids::{MinionId, SeatId};
use zvtes::state::{find_card, find_library, CardId, PrintedCtx, UncontrolledSlot};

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

/// The `nth` untitled fixture vampire of capacity 4 or more.
fn plain4(nth: usize) -> u16 {
    textless(|c| c.capacity >= 4, nth)
}

/// The crypt card `name`, its base card (`adv` false) or its advanced one.
#[track_caller]
fn card_of(name: &str, adv: bool) -> u16 {
    CRYPT
        .iter()
        .position(|c| c.name == name && c.adv == adv)
        .unwrap_or_else(|| panic!("no {name} (adv {adv})")) as u16
}

/// Vampire `m`'s printed ability `ability`, used by `actor` at `target`.
fn vuse(m: MinionId, ability: u8, actor: Option<MinionId>, target: Target) -> Choice {
    Choice::UseAbility {
        source: AbilitySource::Vampire(m),
        ability,
        actor,
        target,
    }
}

/// Whether `o` uses vampire `m`'s printed ability `ability`.
fn uses(o: &Choice, m: MinionId, ability: u8) -> bool {
    matches!(o, Choice::UseAbility { source: AbilitySource::Vampire(v), ability: i, .. }
        if *v == m && *i == ability)
}

/// `a` bleeds and `z` blocks.
fn bleed_blocked(e: &mut Engine, a: MinionId, z: MinionId) {
    pick(e, bleed(a));
    pick_when(e, block(z));
}

/// The damage pending on combat side `side`: (normal, aggravated).
fn pending(e: &Engine, side: usize) -> (u8, u8) {
    let p = e.combat().expect("combat").sides[side].pending;
    (p.normal, p.aggravated)
}

/// An uncontrolled vampire `card` of `seat` with `counters`: its slot.
fn uncontrolled(e: &mut Engine, seat: usize, card: u16, counters: u8) -> u8 {
    let region = &mut e.state.seats[seat].uncontrolled;
    region.push(UncontrolledSlot {
        card,
        copy: Default::default(),
        counters,
        banished: None,
    });
    (region.len() - 1) as u8
}

/// The printed `stat` of `m` in a context with no action.
fn stat(e: &Engine, m: MinionId, s: Stat) -> i32 {
    e.state.printed_mod(m, s, PrintedCtx::default())
}

// ---- Traits -----------------------------------------------------------------

/// The round's text-only vampires ("Sabbat.", Caitlin's "Sabbat bishop."):
/// no definition, Sabbat, their title generated; the titles and plain
/// bonuses of the others (Anton's intercept, Blaise's, Corine Marcón's and
/// Muriel Foucade's strength).
#[test]
fn the_round_36_vampires_carry_their_printed_traits() {
    let mut e = game(2);
    for name in [
        "Aaron Duggan, Cameron's Toady",
        "Billy",
        "Caliban",
        "Claven",
        "Darrell Boyce, Consul",
        "Dodd",
        "Evangeline",
        "Frederick the Weak",
        "Gerard",
        "Guido Lucciano",
        "Horatio",
        "Ingrid Russo",
        "Jacob Bragg",
        "Juan Cali",
        "Lolita Houston",
        "Marlene, The Infernalist",
        "Nigel the Shunned",
        "Ox, Viceroy of the Hollows",
        "Sadie",
        "Shannon Price, the Whisperer",
        "Terrence",
        "Tommy",
        "Vanessa",
        "Victor Revell, Loyalist",
        "Victor Tolliver",
        "Wendy Wade",
        "Wren",
        "Yorik",
        "Zachary",
        "Caitlin",
    ] {
        let card = find_card(name);
        assert!(zvtes::cards::vampire(card).is_none(), "{name}: no text");
        let m = e.add_minion(SeatId(0), card, 1, false);
        assert_eq!(e.state.sect_of(m), Some(Sect::Sabbat), "{name}");
        let title = if name == "Caitlin" {
            Title::Bishop
        } else {
            Title::None
        };
        assert_eq!(e.state.title_of(m), title, "{name}");
    }
    for (name, title) in [
        ("Amelia", Title::Bishop),
        ("Cicatriz", Title::Bishop),
        ("Bronwen", Title::Priscus),
        ("Ellen Fence, the Tracker", Title::Bishop),
        ("Meshenka", Title::Priscus),
        ("Salinger", Title::Archbishop("Philadelphia")),
        ("Samantha", Title::Bishop),
        ("Stravinsky", Title::Archbishop("Mexico City")),
        ("Violet Tremain", Title::Bishop),
    ] {
        let m = e.add_minion(SeatId(1), find_card(name), 1, false);
        assert_eq!(e.state.title_of(m), title, "{name}");
    }
    let lambach = e.add_minion(SeatId(1), card_of("Lambach", false), 1, false);
    assert_eq!(e.state.title_of(lambach), Title::Cardinal);
    let sela = e.add_minion(SeatId(1), card_of("Sela", false), 1, false);
    assert_eq!(e.state.title_of(sela), Title::Bishop);
    let anton = e.add_minion(SeatId(0), find_card("Anton"), 1, false);
    assert_eq!(stat(&e, anton, Stat::Intercept), 1);
    for name in ["Blaise", "Corine Marcón", "Muriel Foucade"] {
        let m = e.add_minion(SeatId(0), find_card(name), 1, false);
        assert_eq!(stat(&e, m, Stat::Strength), 1, "{name}");
    }
}

// ---- Combat abilities -------------------------------------------------------

/// Bronwen: "Sabbat priscus: Once each combat, Bronwen can strike: dodge."
/// Chosen as her strike (rules-qa 14.2), the bleeder's hand strike dodged:
/// her blood unchanged; the bleeder's Fade from View press continues the
/// combat, and in round 2 her dodge is not offered again: the hand strike
/// lands.
#[test]
fn bronwen_dodges_once_a_combat() {
    let mut e = game(2);
    let a = e.add_minion(SeatId(0), plain4(0), 4, false);
    e.state.minions[a.index()].gained_levels = vec!["obf"];
    e.add_minion(SeatId(0), plain4(1), 4, false);
    let b = e.add_minion(SeatId(1), find_card("Bronwen"), 6, false);
    hand(&mut e, 0, &["Fade from View"]);
    bleed_blocked(&mut e, a, b);
    let req = until(&mut e, SeatId(1), WindowLabel::CombatStrike);
    let dodge = *req.options.iter().find(|o| uses(o, b, 0)).expect("dodge");
    pick(&mut e, dodge);
    pick_when(&mut e, play(0, 0, a));
    assert_eq!(blood(&e, b), 6);
    never_offered_until(&mut e, SeatId(0), WindowLabel::MinionPhase, dodge);
    assert!(blood(&e, b) < 6, "round 2's hand strike not dodged");
}

/// Aurora Van Brande, Paladin: "Sabbat: Aurora can strike: 1R damage." Her
/// strike offered and dealing 1 to the bleeder she blocks.
#[test]
fn aurora_strikes_for_one_ranged() {
    let mut e = game(2);
    let a = e.add_minion(SeatId(0), plain4(0), 4, false);
    e.add_minion(SeatId(0), plain4(1), 4, false);
    let au = e.add_minion(SeatId(1), find_card("Aurora Van Brande, Paladin"), 6, false);
    bleed_blocked(&mut e, a, au);
    let req = until(&mut e, SeatId(1), WindowLabel::CombatStrike);
    let strike = *req.options.iter().find(|o| uses(o, au, 0)).expect("1R");
    pick(&mut e, strike);
    until(&mut e, SeatId(0), WindowLabel::MinionPhase);
    assert_eq!(blood(&e, a), 4 - 1);
}

/// The damage a bleeder `card` (capacity 4 or more) puts on Basil, blocking
/// with Relentless Reaper in hand, read as he may prevent it.
fn on_basil(attacker: u16) -> (u8, u8) {
    let mut e = game(2);
    let x = e.add_minion(SeatId(0), attacker, 4, false);
    e.add_minion(SeatId(0), plain4(2), 4, false);
    let b = e.add_minion(SeatId(1), find_card("Basil"), 1, false);
    e.state.minions[b.index()].gained_levels = vec!["for"];
    e.add_minion(SeatId(1), plain4(3), 4, false);
    hand(&mut e, 1, &["Relentless Reaper"]);
    bleed_blocked(&mut e, x, b);
    offering(&mut e, play(0, 0, b));
    pending(&e, 1)
}

/// Basil: "Sabbat: Older vampires get +1 strength in combat with Basil."
/// An older bleeder's hand strike deals him 2; one of his capacity 1.
#[test]
fn basil_gives_older_vampires_strength() {
    assert_eq!(on_basil(plain4(0)), (2, 0));
    assert_eq!(on_basil(textless(|c| c.capacity == 1, 0)), (1, 0));
}

/// Cicatriz: "Sabbat bishop: If Cicatriz is ready during your discard
/// phase, you get an additional discard phase action." Ulugh Beg's: two
/// discards while he is ready, one in torpor.
#[test]
fn cicatriz_gives_a_discard_phase_action_while_ready() {
    for (torpor, n) in [(false, 2), (true, 1)] {
        let mut e = game(2);
        e.add_minion(SeatId(0), find_card("Cicatriz"), 4, torpor);
        e.add_minion(SeatId(0), plain4(0), 4, false);
        e.add_minion(SeatId(1), plain4(1), 4, false);
        fill_hand(&mut e, 0);
        let mut discards = 0;
        loop {
            let req = request(&mut e);
            if (req.seat, req.window) == (SeatId(1), WindowLabel::MinionPhase) {
                break;
            }
            if req.seat == SeatId(0) && req.options.contains(&Choice::Discard(0)) {
                discards += 1;
                pick(&mut e, Choice::Discard(0));
            } else {
                e.choose(fallback(&req));
            }
        }
        assert_eq!(discards, n, "torpor {torpor}");
    }
}

/// Amelia: "Sabbat bishop: Amelia can enter combat with a vampire with
/// capacity 3 or less as a +1 stealth Ⓓ action." Any other Methuselah's
/// ready vampire of capacity 3 or less (rules-qa 17.3), the cross-table one
/// too; not a capacity 4, not her own Methuselah's, not a torpid one; +1
/// stealth, directed at its controller, the combat with it.
#[test]
fn amelia_rushes_a_small_vampire_with_stealth() {
    let mut e = game(4);
    let am = e.add_minion(SeatId(0), find_card("Amelia"), 4, false);
    let own = e.add_minion(SeatId(0), textless(|c| c.capacity == 2, 1), 2, false);
    let small = e.add_minion(SeatId(1), textless(|c| c.capacity == 3, 0), 3, false);
    let big = e.add_minion(SeatId(1), textless(|c| c.capacity == 4, 0), 4, false);
    let far = e.add_minion(SeatId(2), textless(|c| c.capacity == 2, 0), 2, false);
    e.state.minions[far.index()].gained_levels = vec!["cel"];
    hand(&mut e, 2, &["Side Strike"]);
    let torpid = e.add_minion(SeatId(3), textless(|c| c.capacity == 2, 2), 2, true);
    e.add_minion(SeatId(3), plain4(1), 4, false);
    let req = request(&mut e);
    let at = |m| vuse(am, 0, Some(am), Target::Minion(m));
    assert!(req.options.contains(&at(small)));
    assert!(req.options.contains(&at(far)), "any Methuselah's");
    assert!(!req.options.contains(&at(big)), "capacity 4");
    assert!(!req.options.contains(&at(own)), "her own Methuselah's");
    assert!(!req.options.contains(&at(torpid)), "in torpor");
    pick(&mut e, at(far));
    request(&mut e);
    let a = e.action().expect("action");
    assert_eq!(a.stealth(&e.state), 1);
    assert_eq!(a.directed_seat(&e.state), Some(SeatId(2)));
    until(&mut e, SeatId(2), WindowLabel::CombatStrike);
    let c = e.combat().expect("combat");
    assert_eq!([c.sides[0].minion, c.sides[1].minion], [am, far]);
}

// ---- Angela Decker ----------------------------------------------------------

/// Angela Decker (1 blood) of seat `s` blocks seat 1's Kali's Fang bearer
/// bleeding her Methuselah (seat 0 of two, seat 2 of three), the Fang strike
/// burning her; `pool` her Methuselah's pool.
fn angela_burned_in_combat(seats: usize, pool: i32) -> (Engine, MinionId) {
    let mut e = game(seats);
    let s = if seats == 2 { 0 } else { 2 };
    e.state.seats[s].pool = pool;
    let n = e.add_minion(SeatId(s as u8), find_card("Angela Decker"), 1, false);
    e.add_minion(SeatId(s as u8), plain4(0), 4, false);
    let z = e.add_minion(SeatId(1), find_card("Matata"), 4, false);
    e.add_minion(SeatId(1), plain4(1), 4, false);
    if seats > 2 {
        e.add_minion(SeatId(0), plain4(2), 4, false);
    }
    let fang = in_play(&mut e, 1, "Kali's Fang", Some(z));
    pick(&mut e, Choice::Pass);
    until(&mut e, SeatId(1), WindowLabel::MinionPhase);
    pick(&mut e, bleed(z));
    pick_when(&mut e, block(n));
    let fang_strike = |o: &Choice| matches!(o, Choice::UseAbility { source: AbilitySource::Card(c), .. } if *c == fang);
    let req = loop {
        let req = request(&mut e);
        if req.options.iter().any(fang_strike) {
            break req;
        }
        e.choose(fallback(&req));
    };
    e.choose(req.options.iter().position(fang_strike).expect("the Fang"));
    (e, n)
}

/// Angela Decker: "Sabbat: After Angela is burned in combat, burn 2 pool."
/// Mr. Noir's reading (rules-qa 124.145): her controller burns 2 as she
/// burns in the combat; at 2 pool, ousted at once (Sandra White's burn).
#[test]
fn angela_decker_costs_her_controller_two_pool_when_burned_in_combat() {
    let (mut e, n) = angela_burned_in_combat(2, 10);
    until(&mut e, SeatId(0), WindowLabel::MinionPhase);
    assert!(!e.state.minions[n.index()].in_play, "burned");
    assert_eq!(pool(&e), vec![10 - 2, 10]);
    let (mut e, _) = angela_burned_in_combat(3, 2);
    until(&mut e, SeatId(0), WindowLabel::MinionPhase);
    assert!(e.state.seats[2].ousted, "ousted at 0");
}

/// Angela Decker burned out of combat (her contest yielded): no pool.
#[test]
fn angela_decker_burned_out_of_combat_costs_nothing() {
    let mut e = game(2);
    let card = find_card("Angela Decker");
    let n = e.add_minion(SeatId(0), card, 1, false);
    let rival = e.add_minion(SeatId(1), card, 1, false);
    e.add_minion(SeatId(0), plain4(0), 4, false);
    e.state.minions[n.index()].contested = true;
    e.state.minions[rival.index()].contested = true;
    pick(&mut e, Choice::Pass);
    until(&mut e, SeatId(0), WindowLabel::UnlockAbilities);
    let before = e.state.seats[0].pool;
    pick(&mut e, Choice::YieldContest(zvtes::game::Contest::Card(n)));
    assert!(!e.state.minions[n.index()].in_play, "burned");
    assert_eq!(e.state.seats[0].pool, before);
}

// ---- Dominique --------------------------------------------------------------

/// The cause of card `c` leaving play, from the notes kept since.
fn left_play_cause(e: &mut Engine, c: CardId) -> Option<zvtes::notes::Cause> {
    let mut was = true;
    for n in e.take_notes().expect("noting") {
        if let zvtes::notes::Note::Ledger { ledger, cause } = n {
            let now = ledger.cards.get(c.index()).copied().flatten().is_some();
            if was && !now {
                return cause;
            }
            was = now;
        }
    }
    None
}

/// Seat 0's Dominique G2 and another vampire, seat 1's two vampires.
fn dominique() -> (Engine, MinionId) {
    let mut e = game(2);
    let d = e.add_minion(SeatId(0), card_of("Dominique", false), 4, false);
    e.add_minion(SeatId(0), plain4(0), 4, false);
    e.add_minion(SeatId(1), plain4(1), 4, false);
    e.add_minion(SeatId(1), plain4(2), 4, false);
    (e, d)
}

/// Dominique's vandal action at card `c`, taken, and played on to seat 0's
/// next minion phase.
fn vandalize(e: &mut Engine, d: MinionId, c: CardId) {
    pick(e, vuse(d, 0, Some(d), Target::Card(c)));
    until(e, SeatId(1), WindowLabel::MinionPhase);
    until(e, SeatId(0), WindowLabel::MinionPhase);
}

/// Dominique: "Sabbat: As a Ⓓ action, Dominique may put a vandal counter on
/// a location. If a location has a number of vandal counters equal to its
/// cost (or 1 vandal counter if it has no cost), burn it." Seat 1's 2-pool
/// hunting ground: the action directed at seat 1; one vandal counter (not
/// one of its own), still in play; at the second, burned by her.
#[test]
fn dominique_vandalizes_a_location_until_it_burns() {
    let (mut e, d) = dominique();
    let hg = in_play(&mut e, 1, "Zoo Hunting Ground", None);
    pick(&mut e, vuse(d, 0, Some(d), Target::Card(hg)));
    request(&mut e);
    assert_eq!(
        e.action().expect("action").directed_seat(&e.state),
        Some(SeatId(1))
    );
    until(&mut e, SeatId(1), WindowLabel::MinionPhase);
    until(&mut e, SeatId(0), WindowLabel::MinionPhase);
    let card = &e.state.cards[hg.index()];
    assert_eq!((card.vandal.0, card.counters, card.in_play), (1, 0, true));
    e.notes = Some(Vec::new());
    vandalize(&mut e, d, hg);
    assert!(!e.state.cards[hg.index()].in_play);
    assert!(e.state.seats[1]
        .ash
        .contains(&find_library("Zoo Hunting Ground")));
    assert_eq!(
        left_play_cause(&mut e, hg),
        Some(zvtes::notes::Cause::Effect(zvtes::notes::Source::Minion(d)))
    );
}

/// Her vandal burn is her controller's card burning seat 1's location:
/// seat 1 is offered its Guardian Ghoul. Passed, the hunting ground burns;
/// taken, the ghoul burns, and the hunting ground, still at its cost with
/// no ghoul left, burns again at once (rules-qa 128.43).
#[test]
fn guardian_ghoul_offered_against_dominiques_vandal_burn() {
    for save in [true, false] {
        let (mut e, d) = dominique();
        let ghoul = e.add_ally(SeatId(1), find_library("Guardian Ghoul"));
        let ghoul_card = e.state.minions[ghoul.index()].ally_id().expect("ally");
        let hg = in_play(&mut e, 1, "Zoo Hunting Ground", None);
        e.state.cards[hg.index()].vandal.0 = 1;
        pick(&mut e, vuse(d, 0, Some(d), Target::Card(hg)));
        let req = offering(&mut e, Choice::BurnInPlay { card: ghoul_card.0 });
        assert_eq!(req.seat, SeatId(1));
        let answer = if save {
            Choice::BurnInPlay { card: ghoul_card.0 }
        } else {
            Choice::Pass
        };
        e.choose(index_of(&req, answer));
        let next = request(&mut e);
        assert_eq!(
            (next.seat, next.window),
            (SeatId(0), WindowLabel::MinionPhase)
        );
        assert!(!e.state.cards[hg.index()].in_play, "save {save}");
        assert_eq!(e.state.minions[ghoul.index()].in_play, !save);
    }
}

/// "If a location costs X blood, it would take X vandal counters to burn
/// it." [LSJ 20001118] Palatial Estate (2 blood), a locquipment on seat 1's
/// vampire: in play at one counter, burned at the second.
#[test]
fn dominique_burns_palatial_estate_with_two_vandal_counters() {
    let (mut e, d) = dominique();
    let host = e.state.minions_of(SeatId(1)).next().expect("a vampire");
    let pe = in_play(&mut e, 1, "Palatial Estate", Some(host));
    vandalize(&mut e, d, pe);
    assert!(e.state.cards[pe.index()].in_play, "one counter");
    vandalize(&mut e, d, pe);
    assert!(!e.state.cards[pe.index()].in_play, "two counters");
}

/// A location with no cost burns at one vandal counter: Dominique's own
/// Barrens, her action at it undirected.
#[test]
fn dominique_burns_a_costless_location_with_one_counter() {
    let (mut e, d) = dominique();
    let barrens = in_play(&mut e, 0, "Barrens, The", None);
    pick(&mut e, vuse(d, 0, Some(d), Target::Card(barrens)));
    request(&mut e);
    assert_eq!(e.action().expect("action").directed_seat(&e.state), None);
    until(&mut e, SeatId(0), WindowLabel::MinionPhase);
    assert!(!e.state.cards[barrens.index()].in_play);
}

/// Its cost read live, Therbold Realty's reduction counted (rules-qa
/// 126.7): seat 1's 2-pool hunting ground with one vandal counter stays,
/// then burns once seat 1 controls a Therbold Realty (cost 1 now).
#[test]
fn dominique_vandal_burn_reads_therbold_realty_live() {
    let (mut e, d) = dominique();
    let hg = in_play(&mut e, 1, "Zoo Hunting Ground", None);
    vandalize(&mut e, d, hg);
    assert!(e.state.cards[hg.index()].in_play);
    in_play(&mut e, 1, "Therbold Realty", None);
    request(&mut e);
    assert!(!e.state.cards[hg.index()].in_play, "cost 1 now");
}

/// Her burn is her text: with no Dominique in play the vandal counters
/// burn nothing, even at its cost; a Dominique in torpor burns it (no "if
/// ready", D25).
#[test]
fn dominique_vandal_counters_burn_nothing_once_she_is_gone() {
    let mut e = game(2);
    e.add_minion(SeatId(0), plain4(0), 4, false);
    e.add_minion(SeatId(1), plain4(1), 4, false);
    let hg = in_play(&mut e, 1, "Zoo Hunting Ground", None);
    e.state.cards[hg.index()].vandal = zvtes::state::Sparse(2);
    request(&mut e);
    assert!(e.state.cards[hg.index()].in_play, "no Dominique");
    e.add_minion(SeatId(0), card_of("Dominique", false), 2, true);
    request(&mut e);
    assert!(!e.state.cards[hg.index()].in_play, "Dominique in torpor");
}

/// Merged Dominique: the base card's vandal action and the advanced card's
/// unlock-phase burn for pool, Anarch Baron of Paris.
#[test]
fn dominique_merged_vandalizes_and_burns_for_pool_as_anarch_baron_of_paris() {
    let mut e = game(2);
    let d = e.add_minion(SeatId(0), card_of("Dominique", true), 4, false);
    e.state.minions[d.index()].merged = Some(card_of("Dominique", false));
    e.add_minion(SeatId(0), plain4(0), 4, false);
    e.add_minion(SeatId(1), plain4(1), 4, false);
    let hg = in_play(&mut e, 1, "Zoo Hunting Ground", None);
    let own = in_play(&mut e, 0, "Park Hunting Ground", None);
    assert_eq!(e.state.sect_of(d), Some(Sect::Anarch));
    assert_eq!(e.state.title_of(d), Title::Baron("Paris"));
    let req = request(&mut e);
    assert!(req.options.contains(&vuse(d, 0, Some(d), Target::Card(hg))));
    pick(&mut e, Choice::Pass);
    let req = until(&mut e, SeatId(0), WindowLabel::UnlockAbilities);
    assert!(req.options.iter().any(|o| matches!(o,
        Choice::UseAbility { source: AbilitySource::Vampire(v), ability: 1, target: Target::Card(c), .. }
            if *v == d && *c == own)));
}

// ---- Dragos -----------------------------------------------------------------

/// Seat 1's `v` (6 blood, capacity 6 or more) blocks seat 0's bleeder,
/// holding the cards named, and plays `plays` as its actor; the hand strikes
/// chosen otherwise: `v`'s blood once seat 0's next minion phase begins.
fn fight(v_card: u16, gained: Vec<&'static str>, cards: &[&str], plays: &[Choice]) -> u8 {
    let mut e = game(2);
    let x = e.add_minion(SeatId(0), plain4(0), 4, false);
    e.add_minion(SeatId(0), plain4(1), 4, false);
    let v = e.add_minion(SeatId(1), v_card, 6, false);
    e.state.minions[v.index()].gained_levels = gained;
    e.add_minion(SeatId(1), plain4(2), 4, false);
    hand(&mut e, 1, cards);
    bleed_blocked(&mut e, x, v);
    for &p in plays {
        let p = match p {
            Choice::Play {
                card, mode, target, ..
            } => Choice::Play {
                card,
                mode,
                actor: Some(v),
                target,
            },
            p => p,
        };
        pick_when(&mut e, p);
    }
    until(&mut e, SeatId(0), WindowLabel::MinionPhase);
    blood(&e, v)
}

/// Dragos and Terror Frenzy [ANI] ("combat cards cost the opposing vampire
/// +1 blood"): "It's cost." [LSJ 20091118] (rules-qa 128.131) Under the
/// bleeder's Terror Frenzy, Dragos's Song in the Dark [ANI] costs him
/// nothing (the hand strike his only loss), a plain vampire 2 + 1.
#[test]
fn dragos_waives_terror_frenzys_surcharge() {
    let song = |card| {
        let mut e = game(2);
        let x = e.add_minion(SeatId(0), plain4(0), 4, false);
        e.state.minions[x.index()].gained_levels = vec!["ani", "ani"];
        e.add_minion(SeatId(0), plain4(1), 4, false);
        let v = e.add_minion(SeatId(1), card, 6, false);
        e.state.minions[v.index()].gained_levels = vec!["ani", "ani"];
        e.add_minion(SeatId(1), plain4(2), 4, false);
        hand(&mut e, 0, &["Terror Frenzy"]);
        hand(&mut e, 1, &["Song in the Dark"]);
        bleed_blocked(&mut e, x, v);
        pick_when(&mut e, play(0, 1, x));
        pick_when(&mut e, play(0, 1, v));
        until(&mut e, SeatId(0), WindowLabel::MinionPhase);
        assert!(e.state.seats[0]
            .ash
            .contains(&find_library("Terror Frenzy")));
        blood(&e, v)
    };
    assert_eq!(song(find_card("Dragos")), 6 - 1);
    assert_eq!(song(textless(|c| c.capacity >= 6, 0)), 6 - 3 - 1);
}

/// Dragos: "Sabbat: Dragos does not burn blood to pay the cost of combat
/// cards he plays." Song in the Dark [ANI] (2 blood) as his strike costs
/// him nothing: the bleeder's hand strike his only loss, a plain vampire
/// paying the 2; a card of several types only as a combat card (rules-qa
/// 62.2): Plasmic Form [vic] as his bleed's action modifier (Anton's +1
/// intercept to meet) costs its blood.
#[test]
fn dragos_plays_combat_cards_without_their_blood_cost() {
    let song = |card| {
        fight(
            card,
            vec!["ani", "ani"],
            &["Song in the Dark"],
            &[play(0, 1, MinionId(0))],
        )
    };
    assert_eq!(song(find_card("Dragos")), 6 - 1);
    assert_eq!(song(textless(|c| c.capacity >= 6, 0)), 6 - 2 - 1);
    let plasmic = |card, gained| {
        let mut e = game(2);
        let d = e.add_minion(SeatId(0), card, 6, false);
        e.state.minions[d.index()].gained_levels = gained;
        e.add_minion(SeatId(0), plain4(0), 4, false);
        let anton = e.add_minion(SeatId(1), find_card("Anton"), 4, false);
        e.add_minion(SeatId(1), plain4(2), 4, false);
        hand(&mut e, 0, &["Plasmic Form"]);
        pick(&mut e, bleed(d));
        pick_when(&mut e, block(anton));
        pick_when(&mut e, play(0, 0, d));
        until(&mut e, SeatId(1), WindowLabel::MinionPhase);
        blood(&e, d)
    };
    let dragos = plasmic(find_card("Dragos"), vec![]);
    assert_eq!(
        plasmic(textless(|c| c.capacity >= 6, 0), vec!["vic"]),
        dragos
    );
}

/// "A "burn blood" effect on a combat card (eg. Chiropteran Marauder) is
/// not a card cost, but an effect cost, and is thus unaffected by his
/// ability." [LSJ 20090107] [LSJ 20070829-3] "The burn blood effect is not
/// reduced by effects that reduce the cost of the card (eg. Dragos)." [ANK
/// 20210226] Chiropteran Marauder [VIC]'s "burn 1 blood": Dragos pays it as
/// a plain vampire does.
#[test]
fn dragos_still_burns_a_combat_cards_burn_blood_effect() {
    let marauder = |card, gained| {
        fight(
            card,
            gained,
            &["Chiropteran Marauder"],
            &[play(0, 1, MinionId(0))],
        )
    };
    let dragos = marauder(find_card("Dragos"), vec!["vic"]);
    assert_eq!(dragos, 6 - 1 - 1);
    assert_eq!(
        marauder(textless(|c| c.capacity >= 6, 0), vec!["vic", "vic"]),
        dragos
    );
}

// ---- Dylan ------------------------------------------------------------------

/// The pool seat 1 loses to `card`'s unblocked bleed, its stealth.
fn bleeds_for(card: u16, merged: Option<u16>) -> (i32, i32) {
    let mut e = game(2);
    let d = e.add_minion(SeatId(0), card, 4, false);
    e.state.minions[d.index()].merged = merged;
    e.add_minion(SeatId(0), plain4(0), 4, false);
    e.add_minion(SeatId(1), plain4(1), 4, false);
    pick(&mut e, bleed(d));
    request(&mut e);
    let stealth = e.action().expect("bleed").stealth(&e.state);
    until(&mut e, SeatId(1), WindowLabel::MinionPhase);
    (10 - e.state.seats[1].pool, stealth)
}

/// Dylan: "Sabbat: +1 bleed." His bleed of 2, no stealth.
#[test]
fn dylan_bleeds_for_two() {
    assert_eq!(bleeds_for(card_of("Dylan", false), None), (2, 0));
}

/// Merged Dylan: the base card's +1 bleed, the advanced card's +1 stealth
/// when bleeding and +1 strength; Red List and infernal (the advanced
/// card's).
#[test]
fn dylan_merged_bleeds_for_two_with_stealth_and_strikes_for_two() {
    let (adv, base) = (card_of("Dylan", true), card_of("Dylan", false));
    assert_eq!(bleeds_for(adv, Some(base)), (2, 1));
    let mut e = game(2);
    let d = e.add_minion(SeatId(0), adv, 4, false);
    e.state.minions[d.index()].merged = Some(base);
    assert_eq!(stat(&e, d, Stat::Strength), 1);
    assert!(e.state.is_red_list(d) && e.state.is_infernal(d));
}

// ---- Ellen Fence, Huang, Hugo -----------------------------------------------

/// Ellen Fence, the Tracker: "Sabbat bishop: Ellen can enter combat with
/// any locked minion controlled by your predator or prey as a Ⓓ action."
/// At 4 seats the prey's and the predator's locked vampires offered, not
/// the prey's unlocked one nor the cross-table locked one; taken, the
/// combat with it.
#[test]
fn ellen_fence_rushes_a_locked_minion_of_her_prey() {
    let mut e = game(4);
    let el = e.add_minion(SeatId(0), find_card("Ellen Fence, the Tracker"), 4, false);
    e.add_minion(SeatId(0), plain4(0), 4, false);
    let prey = e.add_minion(SeatId(1), plain4(1), 4, false);
    e.state.minions[prey.index()].gained_levels = vec!["cel"];
    hand(&mut e, 1, &["Side Strike"]);
    let free = e.add_minion(SeatId(1), plain4(2), 4, false);
    let far = e.add_minion(SeatId(2), plain4(3), 4, false);
    let pred = e.add_minion(SeatId(3), plain4(4), 4, false);
    for m in [prey, far, pred] {
        e.state.minions[m.index()].locked = true;
    }
    let req = request(&mut e);
    let at = |m| vuse(el, 0, Some(el), Target::Minion(m));
    assert!(req.options.contains(&at(prey)));
    assert!(req.options.contains(&at(pred)));
    assert!(!req.options.contains(&at(free)), "unlocked");
    assert!(!req.options.contains(&at(far)), "not a neighbour");
    pick(&mut e, at(prey));
    until(&mut e, SeatId(1), WindowLabel::CombatStrike);
    let c = e.combat().expect("combat");
    assert_eq!([c.sides[0].minion, c.sides[1].minion], [el, prey]);
}

/// "If the action is unblocked when it resolves and the target is unlocked,
/// the action "fizzles" (cost, if any, is paid, and it is considered
/// successful, but has no effect)." [ANK 20210124] [LSJ 20070411] [LSJ
/// 20090514] Ellen's target unlocked before resolution: no combat; still
/// locked, combat.
#[test]
fn ellen_fence_fizzles_on_a_target_unlocked_before_resolution() {
    for unlock in [false, true] {
        let mut e = game(2);
        let el = e.add_minion(SeatId(0), find_card("Ellen Fence, the Tracker"), 4, false);
        e.add_minion(SeatId(0), plain4(0), 4, false);
        let l = e.add_minion(SeatId(1), plain4(1), 4, false);
        e.state.minions[l.index()].locked = true;
        e.add_minion(SeatId(1), plain4(2), 4, false);
        pick(&mut e, vuse(el, 0, Some(el), Target::Minion(l)));
        request(&mut e);
        if unlock {
            e.state.minions[l.index()].locked = false;
        }
        until(&mut e, SeatId(0), WindowLabel::MinionPhase);
        assert_eq!(blood(&e, l) < 4, !unlock, "unlocked: {unlock}");
        let outcome = if unlock {
            zvtes::actions::Outcome::Fizzled
        } else {
            zvtes::actions::Outcome::Successful
        };
        assert_eq!(e.last_outcome, Some(outcome));
    }
}

/// Huang, Blood Cultist: "Sabbat: Any Gangrel antitribu can enter combat
/// with Huang as a Ⓓ action." "The action provided by this card is
/// considered to be an action requiring the listed clan/sect/capacity/
/// title" [LSJ 20080604]: another Methuselah's Gangrel antitribu offered
/// (it enters combat with her), a Gangrel not, Huang's own Methuselah's
/// Gangrel antitribu not; Huang in torpor, never (rules-qa 122.118).
#[test]
fn huang_is_rushed_by_another_methuselahs_gangrel_antitribu() {
    for torpid in [false, true] {
        let mut e = game(2);
        let ga = e.add_minion(SeatId(0), plain("Gangrel antitribu", 0), 4, false);
        let g = e.add_minion(SeatId(0), plain("Gangrel", 0), 4, false);
        let h = e.add_minion(SeatId(1), find_card("Huang, Blood Cultist"), 1, torpid);
        let own = e.add_minion(SeatId(1), plain("Gangrel antitribu", 1), 4, false);
        let rush = |a| vuse(h, 0, Some(a), Target::Minion(h));
        let req = request(&mut e);
        assert_eq!(req.options.contains(&rush(ga)), !torpid, "torpid {torpid}");
        assert!(!req.options.contains(&rush(g)), "a Gangrel");
        assert!(!req.options.contains(&rush(own)), "her own Methuselah's");
        if !torpid {
            pick(&mut e, rush(ga));
            until(&mut e, SeatId(1), WindowLabel::MinionPhase);
            assert_eq!(blood(&e, ga), 3, "in combat with her");
        }
    }
}

/// Hugo: "Sabbat: Hugo gets -1 intercept against Lasombra and Tzimisce."
/// Richard Tauber's (rules-qa 80.2): his attempt cannot reach a Lasombra's
/// bleed of no stealth; he blocks a Brujah's.
#[test]
fn hugo_blocks_lasombra_with_less_intercept() {
    for (clan, reach) in [("Lasombra", false), ("Brujah", true)] {
        let mut e = game(2);
        let a = e.add_minion(SeatId(0), plain(clan, 0), 4, false);
        e.add_minion(SeatId(0), plain4(0), 4, false);
        let h = e.add_minion(SeatId(1), find_card("Hugo"), 4, false);
        e.add_minion(SeatId(1), plain4(1), 4, false);
        pick(&mut e, bleed(a));
        if reach {
            pick_when(&mut e, block(h));
            until(&mut e, SeatId(1), WindowLabel::MinionPhase);
            assert_eq!(e.state.seats[1].pool, 10, "blocked");
        } else {
            never_reaching_until(&mut e, SeatId(1), WindowLabel::MinionPhase, h);
        }
    }
}

// ---- Idalia, Jacko ----------------------------------------------------------

/// Idalia, Prophet of Guadalajara: "Sabbat: If Idalia performs a successful
/// equip action, she can unlock during the next discard phase." Her equip
/// action (a .44 Magnum played): the unlock offered in that turn's discard
/// phase, taken; a bleed instead: never offered.
#[test]
fn idalia_unlocks_after_a_successful_equip_action() {
    for equip in [true, false] {
        let mut e = game(2);
        let i = e.add_minion(
            SeatId(0),
            find_card("Idalia, Prophet of Guadalajara"),
            4,
            false,
        );
        e.add_minion(SeatId(0), plain4(0), 4, false);
        e.add_minion(SeatId(1), plain4(1), 4, false);
        hand(&mut e, 0, &[".44 Magnum"]);
        fill_hand(&mut e, 0);
        pick(&mut e, if equip { play(0, 0, i) } else { bleed(i) });
        let mut seen = false;
        for _ in 0..100 {
            let req = request(&mut e);
            if (req.seat, req.window) == (SeatId(1), WindowLabel::MinionPhase) {
                break;
            }
            if req.window == WindowLabel::DiscardPhase && req.options.iter().any(|o| uses(o, i, 0))
            {
                seen = true;
                let k = req
                    .options
                    .iter()
                    .position(|o| uses(o, i, 0))
                    .expect("offered");
                e.choose(k);
                assert!(!e.state.minions[i.index()].locked, "unlocked");
                continue;
            }
            e.choose(fallback(&req));
        }
        assert_eq!(seen, equip, "equip {equip}");
    }
}

/// Jacko: "Sabbat: During the first round of each combat, Jacko gets 1
/// optional additional strike not counting against the limit." Offered in
/// the first round; used, a Quickness [cel] (limited) still offered.
#[test]
fn jacko_strikes_again_in_the_first_round_beside_a_limited_strike() {
    let mut e = game(2);
    let a = e.add_minion(SeatId(0), plain4(0), 4, false);
    e.add_minion(SeatId(0), plain4(1), 4, false);
    let j = e.add_minion(SeatId(1), find_card("Jacko"), 8, false);
    hand(&mut e, 1, &["Quickness"]);
    bleed_blocked(&mut e, a, j);
    let req = loop {
        let req = request(&mut e);
        if req.options.iter().any(|o| uses(o, j, 0)) {
            break req;
        }
        e.choose(fallback(&req));
    };
    assert_eq!(e.combat().expect("combat").round, 1);
    e.choose(
        req.options
            .iter()
            .position(|o| uses(o, j, 0))
            .expect("offered"),
    );
    offering(&mut e, play(0, 0, j));
}

// ---- Lambach ----------------------------------------------------------------

/// Lambach: "Sabbat cardinal: Once each combat, Lambach can burn 1 blood to
/// make the damage from his hand strikes aggravated for the current round.
/// +1 strength." "Must be used before strike resolution and damage
/// prevention in order to affect the current strike. Can be played after
/// both strikes have been chosen." [RTR 19960112] Used then, 1 blood: his
/// hand strike's 2 aggravated, the bleeder in torpor and a blood burned;
/// once.
#[test]
fn lambach_aggravates_his_hand_strikes_once_each_combat() {
    let mut e = game(2);
    let l = e.add_minion(SeatId(0), card_of("Lambach", false), 4, false);
    e.add_minion(SeatId(0), plain4(0), 4, false);
    let x = e.add_minion(SeatId(1), plain4(1), 4, false);
    e.add_minion(SeatId(1), plain4(2), 4, false);
    pick(&mut e, bleed(l));
    pick_when(&mut e, block(x));
    loop {
        let req = request(&mut e);
        if req.window == WindowLabel::CombatBeforeResolution
            && req.options.iter().any(|o| uses(o, l, 0))
        {
            e.choose(
                req.options
                    .iter()
                    .position(|o| uses(o, l, 0))
                    .expect("offered"),
            );
            break;
        }
        e.choose(fallback(&req));
    }
    assert_eq!(blood(&e, l), 3);
    let req = request(&mut e);
    assert!(!req.options.iter().any(|o| uses(o, l, 0)), "once");
    until(&mut e, SeatId(1), WindowLabel::MinionPhase);
    assert!(e.state.minions[x.index()].in_torpor);
    assert_eq!(blood(&e, x), 3, "2 aggravated: torpor, then a blood burned");
}

/// "[MERGED] Is Independent. If the base version was the one in play, it
/// changes sect as it is merged. If it had an anarch token, it is burned."
/// [ANK 20180524] Base Lambach in play merged with his advanced card: an
/// Independent with 2 votes, his Eye search offered; The Embrace performed,
/// locked, the [MERGED] unlock offered after resolution and taken.
#[test]
fn lambach_merged_unlocks_after_an_embrace() {
    let mut e = game(2);
    let l = e.add_minion(SeatId(0), card_of("Lambach", false), 8, false);
    e.add_minion(SeatId(0), plain4(0), 4, false);
    e.add_minion(SeatId(1), plain4(1), 4, false);
    e.add_minion(SeatId(1), plain4(2), 4, false);
    uncontrolled(&mut e, 0, card_of("Lambach", true), 3);
    let req = to_window(&mut e, SeatId(0), WindowLabel::InfluenceTransfers);
    e.choose(index_of(&req, Choice::Merge { slot: 0 }));
    assert_eq!(e.state.sect_of(l), Some(Sect::Independent));
    assert_eq!(e.state.title_of(l), Title::Votes(2));
    hand(&mut e, 0, &["Embrace, The"]);
    let req = to_minion_phase(&mut e, SeatId(0));
    assert!(
        req.options.contains(&vuse(l, 0, Some(l), Target::None)),
        "the Eye"
    );
    pick(&mut e, play(0, 0, l));
    let req = loop {
        let req = request(&mut e);
        if req.window == WindowLabel::ActionAfterResolution {
            break req;
        }
        e.choose(fallback(&req));
    };
    assert!(e.state.minions[l.index()].locked);
    e.choose(
        req.options
            .iter()
            .position(|o| uses(o, l, 2))
            .expect("[MERGED] unlock"),
    );
    assert!(!e.state.minions[l.index()].locked);
}

// ---- Little Tailor, Luther, Peter Blaine, March Halcyon, Meshenka -----------

/// What the Tailor's controller pays (pool, blood) for `card` employed or
/// recruited by him.
fn tailor_pays(card: &str) -> (i32, u8) {
    let mut e = game(2);
    let t = e.add_minion(SeatId(0), find_card("Little Tailor of Prague"), 6, false);
    e.add_minion(SeatId(0), plain4(0), 4, false);
    e.add_minion(SeatId(1), plain4(1), 4, false);
    hand(&mut e, 0, &[card]);
    pick(&mut e, play(0, 0, t));
    until(&mut e, SeatId(1), WindowLabel::MinionPhase);
    (10 - e.state.seats[0].pool, 6 - blood(&e, t))
}

/// Little Tailor of Prague: "Sabbat: Allies and retainers requiring a
/// Tzimisce or Vicissitude [vic] cost the Tailor -1 blood or pool. +1
/// bleed." Szlachta Bodyguard (Tzimisce, 1 blood) free, Corrupt
/// Construction ([vic], 1 pool) free, a Ghoul Retainer (2 pool) full; his
/// bleed of 2. "His ability works on allies recruited in a non-standard way
/// (eg. Piper)." [ANK 20210913] [LSJ 20090116]: Corrupt Construction by
/// Piper (the Tailor made Anarch), its pool off too.
#[test]
fn little_tailor_recruits_tzimisce_allies_for_less() {
    assert_eq!(tailor_pays("Szlachta Bodyguard"), (0, 0));
    assert_eq!(tailor_pays("Corrupt Construction"), (0, 0));
    assert_eq!(tailor_pays("Ghoul Retainer"), (2, 0));
    assert_eq!(bleeds_for(find_card("Little Tailor of Prague"), None).0, 2);
    let mut e = game(2);
    let t = e.add_minion(SeatId(0), find_card("Little Tailor of Prague"), 6, false);
    e.state.minions[t.index()].sect_override = Some(Sect::Anarch);
    e.add_minion(SeatId(0), plain4(0), 4, false);
    e.add_minion(SeatId(1), plain4(1), 4, false);
    hand(&mut e, 0, &["Piper", "Corrupt Construction"]);
    let piper = match zvtes::library::LIBRARY[find_library("Piper") as usize].pool_cost {
        zvtes::library::Cost::Fixed(n) => n as i32,
        _ => 0,
    };
    e.at_master_phase();
    pick(&mut e, play(0, 0, t));
    until(&mut e, SeatId(0), WindowLabel::MinionPhase);
    let ally = find_library("Corrupt Construction");
    assert!(e
        .state
        .minions
        .iter()
        .any(|m| m.in_play && m.kind.ally_card() == Some(ally)));
    assert_eq!(e.state.seats[0].pool, 10 - piper);
}

/// Luther: "+1 bleed when bleeding a Methuselah who controls a ready
/// Pander"; Peter Blaine: "... a ready Ventrue." Read as the bleed resolves
/// (rules-qa 50.3): 2 pool with one ready (Basil a Pander), 1 with it in
/// torpor; a Ventrue antitribu is no Ventrue.
#[test]
fn luther_and_peter_blaine_bleed_more_at_a_clan() {
    for (bleeder, victim, torpid, n) in [
        ("Luther", find_card("Basil"), false, 2),
        ("Luther", find_card("Basil"), true, 1),
        ("Peter Blaine", plain("Ventrue", 0), false, 2),
        ("Peter Blaine", plain("Ventrue antitribu", 0), false, 1),
    ] {
        let clan = CRYPT[victim as usize].clan;
        let mut e = game(2);
        let b = e.add_minion(SeatId(0), find_card(bleeder), 4, false);
        e.add_minion(SeatId(0), plain4(0), 4, false);
        e.add_minion(SeatId(1), victim, 1, torpid);
        e.add_minion(SeatId(1), plain4(1), 4, false);
        pick(&mut e, bleed(b));
        until(&mut e, SeatId(1), WindowLabel::MinionPhase);
        assert_eq!(
            10 - e.state.seats[1].pool,
            n,
            "{bleeder} at {clan}, torpid {torpid}"
        );
    }
}

/// March Halcyon: "Sabbat: If March is diablerized, no blood hunt can be
/// called." Harlan Graves's (rules-qa 113.18): his diablerie opens no
/// referendum, a plain victim's does.
#[test]
fn march_halcyon_diablerized_calls_no_blood_hunt() {
    for march in [true, false] {
        let mut e = game(2);
        let d = e.add_minion(SeatId(0), plain4(0), 2, false);
        e.add_minion(SeatId(0), plain4(1), 4, false);
        let victim = if march {
            find_card("March Halcyon")
        } else {
            textless(|c| c.capacity == 1, 0)
        };
        let h = e.add_minion(SeatId(1), victim, 1, true);
        let voter = e.add_minion(SeatId(1), plain4(2), 4, false);
        e.state.minions[voter.index()].granted_title = Some(Title::Primogen);
        pick(
            &mut e,
            Choice::TakeAction {
                minion: d,
                action: ActionKind::Diablerie,
                target: Some(h),
            },
        );
        let mut hunted = false;
        loop {
            let req = request(&mut e);
            hunted |= e.referendum().is_some();
            if (req.seat, req.window) == (SeatId(0), WindowLabel::MinionPhase) {
                break;
            }
            e.choose(fallback(&req));
        }
        assert_eq!(hunted, !march, "March {march}");
    }
}

/// Meshenka: "Sabbat priscus: Cards requiring Vicissitude [vic] cost
/// Meshenka -1 blood." Horrid Form [vic] (1 blood) free, a plain vampire
/// paying it; Song in the Dark [ANI] full (2).
#[test]
fn meshenka_pays_a_blood_less_for_vicissitude() {
    let horrid = |card, gained| fight(card, gained, &["Horrid Form"], &[play(0, 0, MinionId(0))]);
    let meshenka = horrid(find_card("Meshenka"), vec![]);
    assert_eq!(
        horrid(textless(|c| c.capacity >= 6, 0), vec!["vic"]),
        meshenka - 1
    );
    let song = |card, gained| {
        fight(
            card,
            gained,
            &["Song in the Dark"],
            &[play(0, 1, MinionId(0))],
        )
    };
    assert_eq!(
        song(find_card("Meshenka"), vec![]),
        song(textless(|c| c.capacity >= 6, 0), vec!["ani", "ani"])
    );
}

// ---- Rigby, Crusade Vanguard ------------------------------------------------

/// Seat 0's acting Vasantasena (+1 stealth bleeding seat 1, untitled) and
/// the bishops given (their blood, at most their capacity); seat 1's Rigby
/// (4 blood) and another vampire.
fn rigby_table(bishops: &[(Title, u8)]) -> (Engine, MinionId, MinionId, Vec<MinionId>, MinionId) {
    let mut e = game(2);
    let v = e.add_minion(SeatId(0), find_card("Vasantasena"), 6, false);
    let mut fed = Vec::new();
    for (i, &(t, b)) in bishops.iter().enumerate() {
        let card = plain("Brujah antitribu", i);
        let full = CRYPT[card as usize].capacity;
        let m = e.add_minion(SeatId(0), card, b.min(full), false);
        e.state.minions[m.index()].granted_title = Some(t);
        fed.push(m);
    }
    let r = e.add_minion(SeatId(1), find_card("Rigby, Crusade Vanguard"), 4, false);
    let other = e.add_minion(SeatId(1), plain4(0), 4, false);
    (e, v, r, fed, other)
}

/// Rigby: "Sabbat: If Rigby attempts to block a Sabbat vampire and fails,
/// move 1 blood from Rigby to one of your predator's bishops who is not at
/// full capacity (if any)." "Ribgy would only "fail to block" when her
/// controller annouced "no more block attempts"" [LSJ 20001219]: her
/// attempt short of the stealth, blocks declined, her controller chooses
/// between the predator's two hungry bishops before the bleed resolves (the
/// pool still whole); 1 blood moves. A full bishop and an archbishop take
/// none; a non-Sabbat bleeder's: nothing.
#[test]
fn rigby_feeds_her_predators_bishop_after_a_failed_block() {
    let (mut e, v, r, fed, _) = rigby_table(&[(Title::Bishop, 1), (Title::Bishop, 2)]);
    pick(&mut e, bleed(v));
    pick_when(&mut e, block(r));
    let req = loop {
        let req = request(&mut e);
        if req.options.contains(&Choice::ChooseMinion(fed[1])) {
            break req;
        }
        e.choose(fallback(&req));
    };
    assert_eq!(req.seat, SeatId(1));
    assert!(req.options.contains(&Choice::ChooseMinion(fed[0])));
    assert_eq!(e.state.seats[1].pool, 10, "before resolution");
    e.choose(index_of(&req, Choice::ChooseMinion(fed[1])));
    assert_eq!((blood(&e, r), blood(&e, fed[1])), (3, 3));
    until(&mut e, SeatId(1), WindowLabel::MinionPhase);
    assert_eq!(e.state.seats[1].pool, 10 - 2);
    for (bishops, sabbat) in [
        (
            vec![(Title::Bishop, u8::MAX), (Title::Archbishop("Rome"), 1)],
            true,
        ),
        (vec![(Title::Bishop, 1)], false),
    ] {
        let (mut e, v, r, fed, _) = rigby_table(&bishops);
        let before: Vec<u8> = fed.iter().map(|&m| blood(&e, m)).collect();
        if !sabbat {
            e.state.minions[v.index()].sect_override = Some(Sect::Camarilla);
        }
        pick(&mut e, bleed(v));
        pick_when(&mut e, block(r));
        until(&mut e, SeatId(1), WindowLabel::MinionPhase);
        assert_eq!(blood(&e, r), 4, "sabbat {sabbat}");
        let after: Vec<u8> = fed.iter().map(|&m| blood(&e, m)).collect();
        assert_eq!(after, before);
    }
}

/// Her failure is read as blocks end: another vampire of her Methuselah's
/// (Anton, +1 intercept) blocking after her failed attempt (LSJ 20001219:
/// "Right"), one blood moved; Rigby's own block (no stealth to beat), none.
#[test]
fn rigby_fails_as_blocks_end() {
    let (mut e, v, r, fed, _) = rigby_table(&[(Title::Bishop, 1)]);
    let anton = e.add_minion(SeatId(1), find_card("Anton"), 4, false);
    pick(&mut e, bleed(v));
    pick_when(&mut e, block(r));
    pick_when(&mut e, block(anton));
    until(&mut e, SeatId(1), WindowLabel::MinionPhase);
    assert_eq!((blood(&e, r), blood(&e, fed[0])), (3, 2));
    let (mut e, _, r, fed, _) = rigby_table(&[(Title::Bishop, 1)]);
    let plain_bleeder = e.add_minion(SeatId(0), plain("Brujah antitribu", 3), 4, false);
    pick(&mut e, bleed(plain_bleeder));
    pick_when(&mut e, block(r));
    until(&mut e, SeatId(1), WindowLabel::MinionPhase);
    assert_eq!(blood(&e, fed[0]), 1, "she blocked");
}

// ---- Salinger, Samantha, Sarah Brando ---------------------------------------

/// Salinger: "Sabbat Archbishop of Philadelphia: Salinger can enter combat
/// with a Lasombra or Tzimisce as a Ⓓ action. +1 bleed." Another
/// Methuselah's ready Lasombra and Tzimisce offered, a Brujah not; his
/// bleed of 2.
#[test]
fn salinger_rushes_a_lasombra_or_tzimisce() {
    let mut e = game(2);
    let s = e.add_minion(SeatId(0), find_card("Salinger"), 4, false);
    e.add_minion(SeatId(0), plain4(0), 4, false);
    let l = e.add_minion(SeatId(1), plain("Lasombra", 0), 4, false);
    let t = e.add_minion(SeatId(1), plain("Tzimisce", 0), 4, false);
    let b = e.add_minion(SeatId(1), plain("Brujah", 0), 4, false);
    let req = request(&mut e);
    let at = |m| vuse(s, 0, Some(s), Target::Minion(m));
    assert!(req.options.contains(&at(l)) && req.options.contains(&at(t)));
    assert!(!req.options.contains(&at(b)));
    pick(&mut e, at(t));
    until(&mut e, SeatId(1), WindowLabel::MinionPhase);
    assert!(blood(&e, t) < 4, "in combat");
    assert_eq!(bleeds_for(find_card("Salinger"), None).0, 2);
}

/// Samantha: "Sabbat bishop: Damage from Samantha's hand strikes is
/// aggravated. She gets +1 intercept against Lasombra." Her hand strike's
/// damage on the bleeder she blocks aggravated; +1 intercept against a
/// Lasombra, none against a Tzimisce.
#[test]
fn samantha_aggravates_and_intercepts_lasombra() {
    let mut e = game(2);
    let x = e.add_minion(SeatId(0), plain4(0), 4, false);
    e.state.minions[x.index()].gained_levels = vec!["for"];
    e.add_minion(SeatId(0), plain4(1), 4, false);
    let sam = e.add_minion(SeatId(1), find_card("Samantha"), 4, false);
    e.add_minion(SeatId(1), plain4(2), 4, false);
    hand(&mut e, 0, &["Relentless Reaper"]);
    bleed_blocked(&mut e, x, sam);
    offering(&mut e, play(0, 0, x));
    assert_eq!(pending(&e, 0), (0, 1));
    for (clan, n) in [("Lasombra", 1), ("Tzimisce", 0)] {
        let a = e.add_minion(SeatId(0), plain(clan, 0), 4, false);
        let ctx = PrintedCtx {
            opponent: Some(a),
            ..PrintedCtx::default()
        };
        assert_eq!(e.state.printed_mod(sam, Stat::Intercept, ctx), n, "{clan}");
    }
}

/// Sarah Brando: "Sabbat: Sarah gets -1 stealth during actions directed at
/// a Methuselah (or a card they control) controlling a ready bishop or
/// archbishop." Her bleed at a Methuselah with a ready archbishop at -1
/// stealth; with a ready bishop, -1; with only a torpid bishop, 0.
#[test]
fn sarah_brando_sneaks_less_at_a_bishops_methuselah() {
    for (title, torpid, n) in [
        (Title::Archbishop("Rome"), false, -1),
        (Title::Bishop, false, -1),
        (Title::Bishop, true, 0),
    ] {
        let mut e = game(2);
        let s = e.add_minion(SeatId(0), find_card("Sarah Brando"), 3, false);
        e.add_minion(SeatId(0), plain4(0), 4, false);
        let t = e.add_minion(SeatId(1), plain("Brujah antitribu", 0), 4, torpid);
        e.state.minions[t.index()].granted_title = Some(title);
        e.add_minion(SeatId(1), plain4(1), 4, false);
        pick(&mut e, bleed(s));
        request(&mut e);
        assert_eq!(
            e.action().expect("bleed").stealth(&e.state),
            n,
            "{title:?} torpid {torpid}"
        );
    }
}

// ---- Sela -------------------------------------------------------------------

/// Seat 0's Sela (`adv` in play, the other card uncontrolled), seat 1's
/// ready bishop, torpid bishop and ready archbishop (3 blood each).
fn sela_table(adv: bool) -> (Engine, MinionId, [MinionId; 3]) {
    let mut e = game(2);
    let sela = e.add_minion(SeatId(0), card_of("Sela", adv), 5, false);
    e.add_minion(SeatId(0), plain4(0), 4, false);
    uncontrolled(&mut e, 0, card_of("Sela", !adv), 3);
    let prey = [
        (Title::Bishop, false),
        (Title::Bishop, true),
        (Title::Archbishop("Berlin"), false),
    ]
    .iter()
    .enumerate()
    .map(|(i, &(t, torpid))| {
        let m = e.add_minion(SeatId(1), plain("Brujah antitribu", i), 3, torpid);
        e.state.minions[m.index()].granted_title = Some(t);
        m
    })
    .collect::<Vec<_>>();
    (e, sela, [prey[0], prey[1], prey[2]])
}

/// Sela: "Sabbat bishop: After Sela becomes an archbishop, each ready bishop
/// controlled by your prey burns 1 blood. +1 bleed." "if you have basic
/// Sela in play, and then you merge her, her ability triggers ... But if
/// you have Advanced Sela in play, and then you merge her, her ability does
/// not trigger" (LSJ 20031117: "Correct."). "[MERGED] Is Sabbat Archbishop
/// of Rome." [ANK 20180524] Her base card merged: Archbishop of Rome, the
/// prey's ready bishop -1, its torpid bishop and archbishop not; the
/// advanced card merged with her base: nothing.
#[test]
fn sela_merged_from_her_base_burns_the_preys_ready_bishops() {
    let (mut e, sela, [b, torpid, arch]) = sela_table(false);
    let req = to_window(&mut e, SeatId(0), WindowLabel::InfluenceTransfers);
    e.choose(index_of(&req, Choice::Merge { slot: 0 }));
    assert_eq!(e.state.title_of(sela), Title::Archbishop("Rome"));
    assert_eq!(
        [blood(&e, b), blood(&e, torpid), blood(&e, arch)],
        [2, 3, 3]
    );
    assert_eq!(stat(&e, sela, Stat::Bleed), 1);
    let (mut e, _, [b, _, _]) = sela_table(true);
    let req = to_window(&mut e, SeatId(0), WindowLabel::InfluenceTransfers);
    e.choose(index_of(&req, Choice::Merge { slot: 0 }));
    assert_eq!(blood(&e, b), 3, "already an archbishop");
}

/// A merge into a unique title another vampire claims contests it (rulebook
/// "Contested Titles"): base Sela merged while seat 1's Malabranca is
/// Archbishop of Rome, both contested, no bishop burned; Malabranca yields,
/// Sela the archbishop at her next unlock: the prey's ready bishop -1.
#[test]
fn a_merge_into_a_claimed_title_contests_it() {
    let (mut e, sela, [b, _, _]) = sela_table(false);
    let mala = e.add_minion(SeatId(1), find_card("Malabranca"), 4, false);
    let req = to_window(&mut e, SeatId(0), WindowLabel::InfluenceTransfers);
    e.choose(index_of(&req, Choice::Merge { slot: 0 }));
    assert!(e.state.minions[sela.index()].title_contested);
    assert!(e.state.minions[mala.index()].title_contested);
    assert_eq!(blood(&e, b), 3, "contested: no burn");
    pick_when(
        &mut e,
        Choice::YieldContest(zvtes::game::Contest::Title(mala)),
    );
    until(&mut e, SeatId(0), WindowLabel::MinionPhase);
    assert!(!e.state.minions[sela.index()].title_contested);
    assert_eq!(blood(&e, b), 2);
}

// ---- Stravinsky, Talley, Vasantasena, Vincent Day ---------------------------

/// Stravinsky: "Sabbat Archbishop of Mexico City: Stravinsky gets an
/// additional +1 bleed against a Methuselah who controls a younger ready
/// Tzimisce. +1 bleed." 3 pool at a Methuselah with a ready capacity-4
/// Tzimisce; 2 with it in torpor, or only an older one (Lambach).
#[test]
fn stravinsky_bleeds_more_against_a_younger_ready_tzimisce() {
    for (victim, torpid, n) in [
        (plain("Tzimisce", 0), false, 3),
        (plain("Tzimisce", 0), true, 2),
        (card_of("Lambach", false), false, 2),
    ] {
        let mut e = game(2);
        let s = e.add_minion(SeatId(0), find_card("Stravinsky"), 4, false);
        e.add_minion(SeatId(0), plain4(0), 4, false);
        e.add_minion(SeatId(1), victim, 1, torpid);
        e.add_minion(SeatId(1), plain4(1), 4, false);
        pick(&mut e, bleed(s));
        until(&mut e, SeatId(1), WindowLabel::MinionPhase);
        assert_eq!(10 - e.state.seats[1].pool, n, "torpid {torpid}");
    }
}

/// Talley, The Hound: "Sabbat: Talley gets +1 intercept during actions
/// directed at another minion you control." "Gets his +1 intercept if an
/// action has any one target that would be enough to enable his effect."
/// [RTR 20080808] [RTR 20081119] An action at his controller's other
/// vampire, alone or with Talley as the other target: +1; at Talley alone,
/// or at another Methuselah's minion: 0.
#[test]
fn talley_intercepts_actions_at_his_controllers_other_minions() {
    let mut e = game(2);
    let t = e.add_minion(SeatId(0), find_card("Talley, The Hound"), 4, false);
    let other = e.add_minion(SeatId(0), plain4(0), 4, false);
    let theirs = e.add_minion(SeatId(1), plain4(1), 4, false);
    let at = |targets: [Option<MinionId>; 2]| PrintedCtx {
        directed: Some(true),
        target_minions: targets,
        ..PrintedCtx::default()
    };
    for (targets, n) in [
        ([Some(other), None], 1),
        ([Some(t), Some(other)], 1),
        ([Some(t), None], 0),
        ([Some(theirs), None], 0),
    ] {
        assert_eq!(
            e.state.printed_mod(t, Stat::Intercept, at(targets)),
            n,
            "{targets:?}"
        );
    }
}

/// Vasantasena: "Sabbat: Vasantasena gets +1 stealth during bleed actions
/// directed at a Methuselah controlling no ready titled vampire. +1 bleed."
/// Rain's on her bleeds (rules-qa 122.151): +1 at an untitled table, none
/// with a ready primogen; her bleed of 2; her hunt at no stealth.
#[test]
fn vasantasena_sneaks_on_bleeds_at_untitled_tables() {
    assert_eq!(bleeds_for(find_card("Vasantasena"), None), (2, 1));
    let mut e = game(2);
    let v = e.add_minion(SeatId(0), find_card("Vasantasena"), 4, false);
    e.add_minion(SeatId(0), plain4(0), 4, false);
    let p = e.add_minion(SeatId(1), plain4(1), 4, false);
    e.state.minions[p.index()].granted_title = Some(Title::Primogen);
    e.state.minions[p.index()].sect_override = Some(Sect::Camarilla);
    pick(&mut e, bleed(v));
    request(&mut e);
    assert_eq!(
        e.action().expect("bleed").stealth(&e.state),
        0,
        "a primogen"
    );
    let mut e = game(2);
    let v = e.add_minion(SeatId(0), find_card("Vasantasena"), 4, false);
    e.add_minion(SeatId(0), plain4(0), 4, false);
    e.add_minion(SeatId(1), plain4(1), 4, false);
    pick(&mut e, action(v, ActionKind::Hunt));
    request(&mut e);
    assert_eq!(
        e.action().expect("hunt").stealth(&e.state),
        1,
        "the hunt's own"
    );
}

/// Vincent Day, Paladin and Paragon: "Sabbat: When you burn the Edge for a
/// vote, you gain an additional vote." Fiorenza Savona's, in torpor too
/// (D25): his controller's Edge cast as 2 votes.
#[test]
fn vincent_day_makes_the_edge_worth_two_votes() {
    let mut e = game(2);
    let caller = e.add_minion(SeatId(0), plain("Ventrue", 0), 6, false);
    e.add_minion(SeatId(0), plain4(0), 4, false);
    e.add_minion(
        SeatId(1),
        find_card("Vincent Day, Paladin and Paragon"),
        2,
        true,
    );
    e.add_minion(SeatId(1), plain4(1), 4, false);
    e.state.seats[1].has_edge = true;
    hand(&mut e, 0, &["Praxis Seizure: York"]);
    pick(&mut e, play(0, 0, caller));
    to_referendum(&mut e);
    pick_when(&mut e, Choice::CastEdge { favor: false });
    let r = e.referendum().expect("referendum");
    let theirs: Vec<u8> = r
        .records
        .iter()
        .filter(|v| v.seat == SeatId(1))
        .map(|v| v.n)
        .collect();
    assert_eq!(theirs, vec![2]);
}

// ---- Violet Tremain ---------------------------------------------------------

/// Seat 0's Violet Tremain (bearing Bundi) bleeds; seat 1's capacity-5
/// vampire (5 blood, [for] [CEL]) blocks, holding `cards`. Each request:
/// her Bundi strike taken when offered, the options `want` matches taken,
/// else the fallback; until seat 1's minion phase. The blocker.
fn violet_fight(
    cards: &[&str],
    want: impl Fn(&Choice, MinionId) -> bool,
    mut probe: impl FnMut(&Engine, MinionId),
) -> (Engine, MinionId) {
    let mut e = game(2);
    let v = e.add_minion(SeatId(0), find_card("Violet Tremain"), 6, false);
    e.add_minion(SeatId(0), plain4(0), 4, false);
    let bundi = in_play(&mut e, 0, "Bundi", Some(v));
    let x = e.add_minion(SeatId(1), textless(|c| c.capacity == 5, 0), 5, false);
    e.state.minions[x.index()].gained_levels = vec!["for", "cel", "cel"];
    e.add_minion(SeatId(1), plain4(1), 4, false);
    hand(&mut e, 1, cards);
    bleed_blocked(&mut e, v, x);
    for _ in 0..300 {
        let req = request(&mut e);
        probe(&e, x);
        if (req.seat, req.window) == (SeatId(1), WindowLabel::MinionPhase) {
            return (e, x);
        }
        let k = req
            .options
            .iter()
            .position(|o| matches!(o, Choice::UseAbility { source: AbilitySource::Card(c), .. } if *c == bundi))
            .or_else(|| req.options.iter().position(|o| want(o, x)))
            .unwrap_or_else(|| fallback(&req));
        e.choose(k);
    }
    panic!("no end");
}

/// Violet Tremain: "Sabbat bishop: If Violet successfully inflicts 2 or more
/// damage with a hand strike to an opposing vampire in combat, that vampire
/// gets -1 capacity at the end of combat." "Strikes for 2 or more made with
/// a Bundi are hand strikes and her capacity reduction special applies."
/// [LSJ 20090902] Her Bundi strike's 2 on the capacity-5 blocker: capacity
/// 4 after the combat, its blood drained to 4; 1 of it prevented
/// (Relentless Reaper): capacity 5.
#[test]
fn violet_tremain_shrinks_the_vampire_her_hand_strike_hits_for_two() {
    let (e, x) = violet_fight(&[], |_, _| false, |_, _| {});
    assert_eq!(e.state.capacity_of(x), Some(4));
    assert!(blood(&e, x) <= 4);
    let (e, x) = violet_fight(
        &["Relentless Reaper"],
        |o, x| *o == play(0, 0, x),
        |_, _| {},
    );
    assert_eq!(e.state.capacity_of(x), Some(5), "1 inflicted");
}

/// "Capacity reduction happens at end of combat even if Psyche! Is used"
/// [LSJ 20020915]: the blocker's Psyche! [CEL] queues a new combat: its
/// capacity 4 in it, 3 after her second hit there.
#[test]
fn violet_tremain_shrinks_through_psyche() {
    let mut in_combat = Vec::new();
    let (e, x) = violet_fight(
        &["Psyche!"],
        |o, x| *o == play(0, 1, x),
        |e, x| {
            if e.combat().is_some() {
                in_combat.push(e.state.capacity_of(x));
            }
        },
    );
    assert!(
        in_combat.contains(&Some(4)),
        "lost before the queued combat"
    );
    assert_eq!(e.state.capacity_of(x), Some(3));
}
