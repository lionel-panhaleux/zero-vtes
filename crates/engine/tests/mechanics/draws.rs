//! Slice 8c-ii: cards stored on cards and draw alternatives — Black Market
//! Cache's search and burn, Shilmulo Tarot's stored cards, one treatment
//! per replacement beside Visit from the Capuchin, Heart of Nizchetus' draw
//! and bottom move. Windows with a single option are elided, so the scripts
//! only stop where a real decision exists.

use zvtes::cards::AbilitySource;
use zvtes::cards::{self, Effect, Layer, Scope, Target};
use zvtes::crypt::CRYPT;
use zvtes::decision::{Choice, WindowLabel};
use zvtes::game::{Contest, Engine};
use zvtes::ids::{MinionId, SeatId, SeatSet};
use zvtes::state::{find_card, find_library, CardId, CardInPlay, Expiry, Release, TimedStat};

use crate::common;
use common::*;

/// A card already in play on `host` (or hostless), with its layers (no
/// play).
fn put(e: &mut Engine, name: &str, owner: u8, host: Option<MinionId>) -> u32 {
    let card = find_library(name);
    e.state
        .cards
        .push(CardInPlay::new(card, SeatId(owner), host, 0));
    let id = CardId(e.state.cards.len() as u32 - 1);
    for effect in cards::lookup(card).expect("definition").modes[0].effects {
        if let Effect::Layer(modifier) = effect {
            e.state.layers.push(Layer {
                scope: Scope::InPlay,
                modifier: *modifier,
                source: id,
            });
        }
    }
    id.0
}

fn cards(names: &[&str]) -> Vec<u16> {
    names.iter().map(|c| find_library(c)).collect()
}

/// Seat 0's library, bottom first.
fn library(e: &mut Engine, names: &[&str]) {
    e.state.seats[0].library = cards(names).into();
}

fn hand(e: &mut Engine, names: &[&str]) {
    e.state.seats[0].hand = cards(names).into();
}

fn sorted(mut v: Vec<u16>) -> Vec<u16> {
    v.sort_unstable();
    v
}

fn use_ability(card: u32) -> Choice {
    Choice::UseAbility {
        source: AbilitySource::Card(CardId(card)),
        ability: 0,
        actor: None,
        target: Target::None,
    }
}

fn play_on(target: MinionId) -> Choice {
    Choice::Play {
        card: 0,
        mode: 0,
        actor: None,
        target: Target::Minion(target),
    }
}

fn stored(card: u32, name: &str) -> Choice {
    Choice::DrawStored {
        card,
        stored: find_library(name),
    }
}

/// The `nth` V5 vampire of `clan`.
fn of_clan(clan: &str, nth: usize) -> u16 {
    CRYPT
        .iter()
        .enumerate()
        .filter(|(_, c)| c.clan == clan)
        .nth(nth)
        .map(|(i, _)| i as u16)
        .unwrap_or_else(|| panic!("no {clan} vampire"))
}

/// 3 seats, seat 0 active with 10 pool: R (Ravnos) and B (Brujah), 4 blood
/// each; nobody else has a minion.
fn table() -> (Engine, MinionId, MinionId) {
    let mut e = Engine::bare(3);
    let r = e.add_minion(SeatId(0), of_clan("Ravnos", 0), 4, false);
    let b = e.add_minion(SeatId(0), of_clan("Brujah", 0), 4, false);
    e.state.seats[0].pool = 10;
    (e, r, b)
}

// Black Market Cache is replaced first — here by the top Kevlar Vest
// (spec §1.9.1) — then the non-unique equipment left are chosen one at a
// time (a unique one is not offered) and the library shuffled; a later
// draw may take one of them (ANK 20200905).
#[test]
fn black_market_cache_is_replaced_before_storing_non_unique_equipment() {
    let (mut e, _, b) = table();
    e.at_master_phase();
    e.state.seats[0].mpa = 2;
    let mut h = vec!["Black Market Cache", "Vast Wealth"];
    h.extend(["Deflection"; 5]);
    hand(&mut e, &h);
    library(
        &mut e,
        &[
            "Conditioning",
            "Heart of Nizchetus",
            "Sport Bike",
            "Kevlar Vest",
            "Kevlar Vest",
        ],
    );
    pick(
        &mut e,
        Choice::Play {
            card: 0,
            mode: 0,
            actor: None,
            target: Target::None,
        },
    );
    let (kevlar, bike) = (find_library("Kevlar Vest"), find_library("Sport Bike"));
    let req = expect(&mut e, SeatId(0), WindowLabel::LibrarySearch);
    // The replacement already drew one Kevlar Vest.
    assert!(e.state.seats[0].hand.contains(&kevlar));
    let mut found = [Choice::FindCard(kevlar), Choice::FindCard(bike)];
    found.sort_by_key(|c| match c {
        Choice::FindCard(k) => *k,
        _ => unreachable!(),
    });
    assert_eq!(req.options[0], Choice::Pass);
    assert_eq!(req.options[1..], found[..]);
    pick(&mut e, Choice::FindCard(kevlar));
    let req = expect(&mut e, SeatId(0), WindowLabel::LibrarySearch);
    assert_eq!(req.options, vec![Choice::Pass, Choice::FindCard(bike)]);
    pick(&mut e, Choice::Pass);
    let cache = 0;
    assert!(e.state.cards[0].in_play && !e.state.cards[0].contested);
    assert_eq!(e.state.cards[0].stored, vec![kevlar]);
    assert_eq!(e.state.seats[0].hand.len(), 7);
    assert_eq!(e.state.seats[0].library.len(), 5 - 2);
    // Vast Wealth's replacement may be the Cache's card.
    let wealth = e.state.seats[0]
        .hand
        .iter()
        .position(|&c| c == find_library("Vast Wealth"))
        .unwrap() as u8;
    pick(
        &mut e,
        Choice::Play {
            card: wealth,
            mode: 0,
            actor: None,
            target: Target::Minion(b),
        },
    );
    let req = expect(&mut e, SeatId(0), WindowLabel::Draw);
    assert_eq!(
        req.options,
        vec![Choice::DrawLibrary, stored(cache, "Kevlar Vest")]
    );
}

// A hand size risen with a draw alternative in play: one choice a card of
// the rise, none for the card in flight (spec §6.8.1; ANK 20200905).
#[test]
fn a_hand_size_risen_offers_the_rise_alone_as_draw_choices() {
    let (mut e, a, _) = table();
    let cache = put(&mut e, "Black Market Cache", 0, None);
    e.state.cards[cache as usize].stored = cards(&["Kevlar Vest"]).into();
    e.add_minion(SeatId(1), of_clan("Ventrue", 0), 4, false);
    let mut seven = ["Form of Mist"; 7];
    seven[6] = "Minion Tap";
    hand(&mut e, &seven);
    library(&mut e, &["AK-47"; 5]);
    e.state.seats[1].hand.push(find_library("Sudden Reversal"));
    e.at_master_phase();
    pick(
        &mut e,
        Choice::Play {
            card: 6,
            mode: 0,
            actor: None,
            target: Target::Minion(a),
        },
    );
    pick(&mut e, Choice::SetX(1));
    expect(&mut e, SeatId(1), WindowLabel::CardAsPlayed);
    e.state.seats[0]
        .timed
        .add(TimedStat::HandSize, Expiry::EndOfTurn, 1);
    expect(&mut e, SeatId(0), WindowLabel::Draw);
    pick(&mut e, Choice::DrawLibrary);
    expect(&mut e, SeatId(1), WindowLabel::CardAsPlayed);
    assert_eq!(e.state.seats[0].hand.len(), 7);
}

// Each card of a rise is its own choice while a card remains to draw: a
// stored card taken leaves the library's for the next (ANK 20200905).
#[test]
fn a_hand_size_risen_draws_past_a_stored_card_taken() {
    let (mut e, a, _) = table();
    let cache = put(&mut e, "Black Market Cache", 0, None);
    e.state.cards[cache as usize].stored = cards(&["Kevlar Vest"]).into();
    e.add_minion(SeatId(1), of_clan("Ventrue", 0), 4, false);
    let mut seven = ["Form of Mist"; 7];
    seven[6] = "Minion Tap";
    hand(&mut e, &seven);
    library(&mut e, &["AK-47"]);
    e.state.seats[1].hand.push(find_library("Sudden Reversal"));
    e.at_master_phase();
    pick(
        &mut e,
        Choice::Play {
            card: 6,
            mode: 0,
            actor: None,
            target: Target::Minion(a),
        },
    );
    pick(&mut e, Choice::SetX(1));
    expect(&mut e, SeatId(1), WindowLabel::CardAsPlayed);
    e.state.seats[0]
        .timed
        .add(TimedStat::HandSize, Expiry::EndOfTurn, 2);
    expect(&mut e, SeatId(0), WindowLabel::Draw);
    pick(&mut e, stored(cache, "Kevlar Vest"));
    expect(&mut e, SeatId(1), WindowLabel::CardAsPlayed);
    assert_eq!(e.state.seats[0].library.len(), 0, "the library's too");
    assert_eq!(e.state.seats[0].hand.len(), 8);
}

// Black Market Cache: a search finding nothing leaves the location without
// cards — burned at once; the replacement is drawn as usual.
#[test]
fn black_market_cache_finding_nothing_is_burned_at_once() {
    let (mut e, _, _) = table();
    e.at_master_phase();
    let mut h = vec!["Black Market Cache"];
    h.extend(["Deflection"; 6]);
    hand(&mut e, &h);
    library(&mut e, &["Conditioning", "Heart of Nizchetus"]);
    pick(
        &mut e,
        Choice::Play {
            card: 0,
            mode: 0,
            actor: None,
            target: Target::None,
        },
    );
    request(&mut e);
    assert!(!e.state.cards[0].in_play);
    assert!(e.state.seats[0]
        .ash
        .contains(&find_library("Black Market Cache")));
    assert_eq!(e.state.seats[0].hand.len(), 7);
}

// Black Market Cache: its last card drawn, the location is burned.
#[test]
fn black_market_cache_is_burned_as_its_last_card_is_drawn() {
    let (mut e, _, b) = table();
    let cache = put(&mut e, "Black Market Cache", 0, None);
    e.state.cards[cache as usize].stored = cards(&["Kevlar Vest"]).into();
    e.at_master_phase();
    let mut h = vec!["Vast Wealth"];
    h.extend(["Deflection"; 6]);
    hand(&mut e, &h);
    library(&mut e, &["Conditioning"]);
    pick(&mut e, play_on(b));
    let req = expect(&mut e, SeatId(0), WindowLabel::Draw);
    assert_eq!(
        req.options,
        vec![Choice::DrawLibrary, stored(cache, "Kevlar Vest")]
    );
    pick(&mut e, stored(cache, "Kevlar Vest"));
    request(&mut e);
    assert!(!e.state.cards[cache as usize].in_play);
    assert!(e.state.seats[0]
        .ash
        .contains(&find_library("Black Market Cache")));
    assert_eq!(e.state.seats[0].library, cards(&["Conditioning"]));
}

// Beside Visit from the Capuchin, each replacement takes one treatment:
// the Capuchin's counter or a card from a draw alternative — not the top
// card, the Capuchin's "instead" standing otherwise.
// Rulings: [ANK 20200905].
#[test]
fn visit_from_the_capuchin_or_a_draw_alternative_is_one_treatment_per_replacement() {
    let (mut e, _, b) = table();
    let capuchin = put(&mut e, "Visit from the Capuchin", 0, None);
    e.state.cards[capuchin as usize].counters = 2;
    let cache = put(&mut e, "Black Market Cache", 0, None);
    e.state.cards[cache as usize].stored = cards(&["Kevlar Vest"]).into();
    e.at_master_phase();
    // Hand size 9 with two counters: a full hand.
    let mut h = vec!["Vast Wealth"];
    h.extend(["Deflection"; 8]);
    hand(&mut e, &h);
    library(&mut e, &["Conditioning", "Deflection"]);
    pick(&mut e, play_on(b));
    let req = expect(&mut e, SeatId(0), WindowLabel::Draw);
    assert_eq!(
        req.options,
        vec![
            Choice::ResolveRider { card: capuchin },
            stored(cache, "Kevlar Vest")
        ]
    );
    pick(&mut e, Choice::ResolveRider { card: capuchin });
    request(&mut e);
    assert_eq!(e.state.cards[capuchin as usize].counters, 1);
    assert_eq!(e.state.seats[0].hand.len(), 8);
    assert_eq!(e.state.seats[0].library.len(), 2);
    assert_eq!(e.state.cards[cache as usize].stored.len(), 1);
}

// Shilmulo Tarot equipped by an effect (Vast Wealth's find) takes the top
// two cards of the library as it is equipped — before it enters contest
// with another Methuselah's copy.
// Rulings: [LSJ 20090506] [ANK 20221028] [LSJ 20090428-1].
#[test]
fn shilmulo_tarot_equipped_by_a_search_takes_its_cards_before_entering_contest() {
    let (mut e, r, _) = table();
    let y = e.add_minion(SeatId(1), of_clan("Ravnos", 1), 4, false);
    e.state.minions[y.index()].locked = true;
    let theirs = put(&mut e, "Shilmulo Tarot", 1, Some(y));
    let wealth = put(&mut e, "Vast Wealth", 0, Some(r));
    library(&mut e, &["Conditioning", "Deflection", "Shilmulo Tarot"]);
    fill_hand(&mut e, 0);
    pick(
        &mut e,
        Choice::UseAbility {
            source: AbilitySource::Card(CardId(wealth)),
            ability: 0,
            actor: Some(r),
            target: Target::None,
        },
    );
    expect(&mut e, SeatId(0), WindowLabel::MinionPhase);
    let tarot = e.state.cards.len() - 1;
    let c = &e.state.cards[tarot];
    assert_eq!((c.card, c.host), (find_library("Shilmulo Tarot"), Some(r)));
    assert_eq!(
        sorted(c.stored.to_vec()),
        sorted(cards(&["Conditioning", "Deflection"]))
    );
    assert!(c.contested && e.state.cards[theirs as usize].contested);
    assert!(e.state.seats[0].library.is_empty());
}

// Shilmulo Tarot: "while this Ravnos is ready" — its cards are offered for
// a draw while its Ravnos bearer is ready; not while it is in torpor, nor
// once a bearer that is not Ravnos holds it (read on the current bearer).
// Rulings: [ANK 20180719-3].
#[test]
fn shilmulo_tarot_offers_its_cards_only_while_a_ready_ravnos_bears_it() {
    let (mut e, r, b) = table();
    let tarot = put(&mut e, "Shilmulo Tarot", 0, Some(r));
    e.state.cards[tarot as usize].stored = cards(&["Kevlar Vest"]).into();
    e.at_master_phase();
    e.state.seats[0].mpa = 3;
    let mut h = vec!["Vast Wealth", "Vast Wealth", "Vast Wealth"];
    h.extend(["Deflection"; 4]);
    hand(&mut e, &h);
    library(&mut e, &["Assault Rifle", "Conditioning", "Sport Bike"]);
    pick(&mut e, play_on(b));
    let req = expect(&mut e, SeatId(0), WindowLabel::Draw);
    assert_eq!(
        req.options,
        vec![Choice::DrawLibrary, stored(tarot, "Kevlar Vest")]
    );
    pick(&mut e, Choice::DrawLibrary);
    // In torpor: the replacement is drawn from the library.
    e.state.minions[r.index()].in_torpor = true;
    pick(&mut e, play_on(b));
    request(&mut e);
    assert_eq!(e.state.seats[0].library, cards(&["Assault Rifle"]));
    // On a ready Brujah: likewise.
    e.state.minions[r.index()].in_torpor = false;
    e.state.cards[tarot as usize].host = Some(b);
    pick(&mut e, play_on(b));
    request(&mut e);
    assert!(e.state.seats[0].library.is_empty());
    assert_eq!(
        e.state.cards[tarot as usize].stored,
        cards(&["Kevlar Vest"])
    );
}

// Shilmulo Tarot: "during your unlock phase, you can move the top card of
// your library to this equipment" — once per unlock phase, adding to the
// cards already on it (no limit).
// Rulings: [PIB 20110712-2].
#[test]
fn shilmulo_tarot_moves_the_top_card_once_each_unlock_phase() {
    let (mut e, r, _) = table();
    let tarot = put(&mut e, "Shilmulo Tarot", 0, Some(r));
    e.state.cards[tarot as usize].stored = cards(&["Kevlar Vest", "Sport Bike"]).into();
    library(&mut e, &["Conditioning", "Deflection"]);
    // A full hand (no draw on the way round); the Edge keeps the unlock
    // window open once the Tarot is used.
    hand(&mut e, &["Deflection"; 7]);
    e.state.seats[0].has_edge = true;
    to_window(&mut e, SeatId(0), WindowLabel::UnlockAbilities);
    pick(&mut e, use_ability(tarot));
    assert_eq!(
        e.state.cards[tarot as usize].stored,
        cards(&["Kevlar Vest", "Sport Bike", "Deflection"])
    );
    assert_eq!(e.state.seats[0].library, cards(&["Conditioning"]));
    let req = expect(&mut e, SeatId(0), WindowLabel::UnlockAbilities);
    assert!(!req.options.contains(&use_ability(tarot)));
}

// A Shilmulo Tarot leaving play burns the cards on it: yielded in contest,
// it goes to the ash heap with them.
// Rulings: [LSJ 20021128].
#[test]
fn a_shilmulo_tarot_leaving_play_burns_the_cards_on_it() {
    let (mut e, r, _) = table();
    let y = e.add_minion(SeatId(1), of_clan("Ravnos", 1), 4, false);
    let tarot = put(&mut e, "Shilmulo Tarot", 0, Some(r));
    let theirs = put(&mut e, "Shilmulo Tarot", 1, Some(y));
    e.state.cards[tarot as usize].stored = cards(&["Kevlar Vest", "Sport Bike"]).into();
    e.state.cards[tarot as usize].contested = true;
    e.state.cards[theirs as usize].contested = true;
    // Seat 2's turn first: seat 0's unlock phase comes before seat 1's.
    e.state.active = SeatId(2);
    let item = Contest::Library(CardId(tarot));
    to_window(&mut e, SeatId(0), WindowLabel::UnlockAbilities);
    pick(&mut e, Choice::YieldContest(item));
    assert!(!e.state.cards[tarot as usize].in_play);
    assert!(e.state.cards[tarot as usize].stored.is_empty());
    assert_eq!(
        sorted(e.state.seats[0].ash.to_vec()),
        sorted(cards(&["Shilmulo Tarot", "Kevlar Vest", "Sport Bike"]))
    );
}

// Heart of Nizchetus: the number is picked as the ability is used (1 to 3)
// and capped by the library — 3 picked, 2 in the library: 2 drawn, with no
// discard-down before 2 are moved back to the bottom, one at a time, the
// last one chosen the bottom card.
#[test]
fn heart_of_nizchetus_draws_the_number_picked_capped_by_the_library_then_as_many_to_the_bottom() {
    let (mut e, r, _) = table();
    let heart = put(&mut e, "Heart of Nizchetus", 0, Some(r));
    hand(&mut e, &["Deflection"; 7]);
    library(&mut e, &["Kevlar Vest", "Sport Bike"]);
    // The Edge keeps the unlock window open once the Heart is used.
    e.state.seats[0].has_edge = true;
    to_window(&mut e, SeatId(0), WindowLabel::UnlockAbilities);
    pick(&mut e, use_ability(heart));
    let req = expect(&mut e, SeatId(0), WindowLabel::PlayTerms);
    assert_eq!(
        req.options,
        vec![Choice::SetX(1), Choice::SetX(2), Choice::SetX(3)]
    );
    pick(&mut e, Choice::SetX(3));
    let req = expect(&mut e, SeatId(0), WindowLabel::BottomCards);
    // One choice per card: the Deflections, Sport Bike, Kevlar Vest.
    assert_eq!(req.options.len(), 3);
    // Drawn: Sport Bike (the top) then Kevlar Vest, at hand indices 7, 8.
    let h = &e.state.seats[0].hand;
    assert_eq!(h[7..], cards(&["Sport Bike", "Kevlar Vest"])[..]);
    pick(&mut e, Choice::Bottom(8));
    pick(&mut e, Choice::Bottom(7));
    let req = expect(&mut e, SeatId(0), WindowLabel::UnlockAbilities);
    assert!(!req.options.contains(&use_ability(heart)));
    assert_eq!(e.state.seats[0].hand, cards(&["Deflection"; 7]));
    assert_eq!(
        e.state.seats[0].library,
        cards(&["Sport Bike", "Kevlar Vest"])
    );
    assert!(e.state.seats[0].ash.is_empty());
}

// Blood Weakens + Disguised Weapon: EquipNamed replaces only the equipped
// weapon while Disguised Weapon is still resolving; Disguised Weapon itself
// is held until the action ends (ANK 20201015, ANK 20201229, spec §6.8.1).
#[test]
fn blood_weakens_disguised_weapon_replaces_only_the_weapon_until_action_ends() {
    let mut e = Engine::bare(3);
    let a = e.add_minion(SeatId(0), plain("Brujah", 0), 5, false);
    e.add_minion(SeatId(0), plain("Brujah", 1), 5, false);
    e.state.minions[a.index()].gained_levels.push("obf");
    let x = e.add_minion(SeatId(1), plain("Ventrue", 0), 5, false);
    e.state.seats[0].pool = 10;
    put(&mut e, "Blood Weakens", 1, None);
    let mut h = vec!["Disguised Weapon", ".44 Magnum"];
    h.extend(["Deflection"; 5]);
    hand(&mut e, &h);
    library(&mut e, &["Conditioning"; 5]);
    pick(&mut e, bleed(a));
    pick_when(&mut e, block(x));
    pick_when(&mut e, play(0, 0, a));
    let req = request(&mut e);
    assert_ne!(req.window, WindowLabel::DiscardDown);
    assert_eq!(e.state.seats[0].hand.len(), 6);
    assert_eq!(e.state.seats[0].library.len(), 4);
    assert_eq!(e.state.seats[0].held[Release::Weakens], 1);
    assert_eq!(e.state.hand_load(SeatId(0)), 7);
    let gun = find_library(".44 Magnum");
    assert!(e
        .state
        .cards
        .iter()
        .any(|c| c.card == gun && c.present() && c.host == Some(a)));
    until(&mut e, SeatId(0), WindowLabel::MinionPhase);
    assert_eq!(e.state.seats[0].held[Release::Weakens], 0);
    assert_eq!(e.state.seats[0].hand.len(), 7);
    assert_eq!(e.state.seats[0].library.len(), 3);
}

// Meddling of Semsith + Blood Weakens + Disguised Weapon: neither the weapon
// nor Disguised Weapon draws during the minion phase; when the action ends,
// the weakened hold merges into MinionPhaseEnd (LSJ 20070320-1, ANK 20180318).
#[test]
fn meddling_of_semsith_disguised_weapon_holds_both_until_minion_phase_ends() {
    let mut e = Engine::bare(3);
    let a = e.add_minion(SeatId(0), plain("Brujah", 0), 5, false);
    e.add_minion(SeatId(0), plain("Brujah", 1), 5, false);
    e.state.minions[a.index()].gained_levels.push("obf");
    let x = e.add_minion(SeatId(1), plain("Ventrue", 0), 5, false);
    e.state.seats[0].pool = 10;
    put(&mut e, "Blood Weakens", 1, None);
    let meddling = put(&mut e, "Meddling of Semsith, The", 1, None);
    e.state.cards[meddling as usize].against = SeatSet::single(SeatId(0));
    let mut h = vec!["Disguised Weapon", ".44 Magnum"];
    h.extend(["Deflection"; 5]);
    hand(&mut e, &h);
    library(&mut e, &["Conditioning"; 5]);
    pick(&mut e, bleed(a));
    pick_when(&mut e, block(x));
    pick_when(&mut e, play(0, 0, a));
    let req = request(&mut e);
    assert_ne!(req.window, WindowLabel::DiscardDown);
    assert_eq!(e.state.seats[0].hand.len(), 5);
    assert_eq!(e.state.seats[0].library.len(), 5);
    assert_eq!(e.state.seats[0].held[Release::MinionPhaseEnd], 1);
    assert_eq!(e.state.seats[0].held[Release::Weakens], 1);
    assert_eq!(e.state.hand_load(SeatId(0)), 7);
    until(&mut e, SeatId(0), WindowLabel::MinionPhase);
    assert_eq!(e.state.seats[0].held[Release::Weakens], 0);
    assert_eq!(e.state.seats[0].held[Release::MinionPhaseEnd], 2);
    assert_eq!(e.state.seats[0].hand.len(), 5);
    assert_eq!(e.state.seats[0].library.len(), 5);
    until(&mut e, SeatId(0), WindowLabel::DiscardPhase);
    assert_eq!(e.state.seats[0].held[Release::MinionPhaseEnd], 0);
    assert_eq!(e.state.seats[0].hand.len(), 7);
    assert_eq!(e.state.seats[0].library.len(), 3);
}

// Sibling EmployNamed under Blood Weakens: Pack Alpha replaces only the
// employed animal retainer while Pack Alpha itself waits for the action's end.
#[test]
fn blood_weakens_pack_alpha_replaces_only_the_retainer_until_action_ends() {
    let mut e = Engine::bare(3);
    let a = e.add_minion(SeatId(0), plain("Brujah", 0), 5, false);
    e.add_minion(SeatId(0), plain("Brujah", 1), 5, false);
    e.state.minions[a.index()].gained_levels.push("ani");
    let x = e.add_minion(SeatId(1), plain("Ventrue", 0), 5, false);
    put(&mut e, "Blood Weakens", 1, None);
    let mut h = vec!["Pack Alpha", "Raven Spy"];
    h.extend(["Deflection"; 5]);
    hand(&mut e, &h);
    // Keep a strike choice open so combat does not elide past the action's end.
    e.state.seats[1].hand.push(find_library("Dodge"));
    library(&mut e, &["Conditioning"; 5]);
    pick(&mut e, bleed(a));
    pick_when(&mut e, block(x));
    pick_when(&mut e, play(0, 0, a));
    let req = request(&mut e);
    assert_ne!(req.window, WindowLabel::DiscardDown);
    assert_eq!(e.state.seats[0].hand.len(), 6);
    assert_eq!(e.state.seats[0].library.len(), 4);
    assert_eq!(e.state.seats[0].held[Release::Weakens], 1);
    assert_eq!(e.state.hand_load(SeatId(0)), 7);
    let spy = find_library("Raven Spy");
    assert!(e
        .state
        .cards
        .iter()
        .any(|c| c.card == spy && c.present() && c.host == Some(a)));
    until(&mut e, SeatId(0), WindowLabel::MinionPhase);
    assert_eq!(e.state.seats[0].held[Release::Weakens], 0);
    assert_eq!(e.state.seats[0].hand.len(), 7);
    assert_eq!(e.state.seats[0].library.len(), 3);
}

// Sibling DiscardOwnHandReplaced under Hagar Stone: Deal with the Devil
// replaces only the 7 discarded cards while Deal with the Devil itself is held.
#[test]
fn hagar_stone_deal_with_the_devil_replaces_only_discarded_hand() {
    let mut e = Engine::bare(3);
    e.add_minion(SeatId(0), find_card("Hagar Stone"), 5, false);
    e.at_master_phase();
    let mut h = vec!["Deal with the Devil"];
    h.extend(["Deflection"; 7]);
    hand(&mut e, &h);
    library(&mut e, &["Conditioning"; 10]);
    pick(&mut e, master_play(0));
    let req = request(&mut e);
    assert_ne!(req.window, WindowLabel::DiscardDown);
    assert_eq!(e.state.seats[0].hand.len(), 7);
    assert_eq!(e.state.seats[0].library.len(), 3);
    assert_eq!(e.state.seats[0].held[Release::WhileUnlocked], 1);
    assert_eq!(e.state.hand_load(SeatId(0)), 8);
}

// Sibling PlayStrikeFromHandAsRanged under Blood Weakens: emptying the hand
// via the inner strike releases prior holds without drawing for the outer
// Blood of the Cobra.
#[test]
fn blood_weakens_blood_of_the_cobra_empty_hand_does_not_overdraw() {
    let mut e = Engine::bare(3);
    let a = e.add_minion(SeatId(0), plain("Brujah", 0), 6, false);
    e.add_minion(SeatId(0), plain("Brujah", 1), 5, false);
    e.state.minions[a.index()]
        .gained_levels
        .extend(["qui", "qui"]);
    let x = e.add_minion(SeatId(1), plain("Ventrue", 0), 6, false);
    put(&mut e, "Blood Weakens", 1, None);
    e.state.seats[0].held[Release::Weakens] = 5;
    hand(&mut e, &["Blood of the Cobra", "Scorpion's Touch"]);
    // Keep opponent's strike choice open so combat stays active for assertions.
    e.state.seats[1].hand.push(find_library("Dodge"));
    library(&mut e, &["Conditioning"; 10]);
    pick(&mut e, bleed(a));
    pick_when(&mut e, block(x));
    pick_when(&mut e, play(0, 1, a));
    let req = request(&mut e);
    if req.window == WindowLabel::PlayTerms {
        let pick_opt = req.options[0];
        pick(&mut e, pick_opt);
    }
    let req = request(&mut e);
    assert_ne!(req.window, WindowLabel::DiscardDown);
    assert_eq!(e.state.seats[0].hand.len(), 6);
    assert_eq!(e.state.seats[0].held[Release::Weakens], 1);
    assert_eq!(e.state.seats[0].library.len(), 4);
    assert_eq!(e.state.hand_load(SeatId(0)), 7);
}

// Sibling spend_reducer (Kali) inside EquipNamed under Blood Weakens: both the
// random discard and the weapon are replaced once each, while Disguised Weapon
// stays held.
#[test]
fn kali_reducer_with_disguised_weapon_under_blood_weakens_replaces_each_card_once() {
    let mut e = Engine::bare(3);
    let k = e.add_minion(SeatId(0), find_card("Kali"), 5, false);
    let a = e.add_minion(SeatId(0), plain("Brujah", 0), 5, false);
    e.state.minions[a.index()].gained_levels.push("obf");
    let x = e.add_minion(SeatId(1), plain("Ventrue", 0), 5, false);
    e.state.seats[0].pool = 10;
    put(&mut e, "Blood Weakens", 1, None);
    let mut h = vec!["Disguised Weapon", ".44 Magnum"];
    h.extend(["Deflection"; 5]);
    hand(&mut e, &h);
    library(&mut e, &["Conditioning"; 5]);
    pick(&mut e, bleed(a));
    pick_when(&mut e, block(x));
    pick_when(&mut e, play(0, 0, a));
    pick_when(&mut e, Choice::ResolvePrinted { minion: k });
    let req = request(&mut e);
    assert_ne!(req.window, WindowLabel::DiscardDown);
    assert_eq!(e.state.seats[0].pool, 9);
    assert_eq!(e.state.seats[0].hand.len(), 6);
    assert_eq!(e.state.seats[0].library.len(), 3);
    assert_eq!(e.state.seats[0].held[Release::Weakens], 1);
    assert_eq!(e.state.hand_load(SeatId(0)), 7);
}

// Until::NextUnlockPhase with a nested AsPlayedWindow release: releasing seat
// 1's Sudden Reversal when Wake with Evening's Freshness's as-played window
// closes does not draw for Wake before its own delayed replacement is held.
#[test]
fn until_delayed_replacement_with_nested_as_played_does_not_draw_outer_early() {
    let mut e = Engine::bare(3);
    let a = e.add_minion(SeatId(0), plain("Brujah", 0), 5, false);
    e.add_minion(SeatId(0), plain("Brujah", 1), 5, false);
    let x = e.add_minion(SeatId(1), plain("Ventrue", 0), 5, false);
    e.state.minions[x.index()].locked = true;
    e.state.seats[1].pool = 10;
    e.state.seats[2].pool = 10;
    let mut h = vec!["Wake with Evening's Freshness", "Sudden Reversal"];
    h.extend(["Deflection"; 5]);
    e.state.seats[1].hand = cards(&h).into();
    e.state.seats[1].library = cards(&["Conditioning"; 5]).into();
    e.state.seats[2]
        .hand
        .push(find_library("Direct Intervention"));
    pick(&mut e, bleed(a));
    pick_when(&mut e, play(0, 0, x));
    // Seat 2 cancels Wake with Direct Intervention; seat 1 cancels it with
    // Sudden Reversal.
    pick_when(&mut e, master_play(0));
    pick_when(&mut e, master_play(0));
    while !e.in_flight().is_empty() {
        let req = request(&mut e);
        assert_ne!(req.window, WindowLabel::DiscardDown);
        pick(&mut e, Choice::Pass);
    }
    let req = request(&mut e);
    assert_ne!(req.window, WindowLabel::DiscardDown);
    assert_eq!(e.state.seats[1].hand.len(), 6);
    assert_eq!(e.state.seats[1].library.len(), 4);
    assert_eq!(e.state.seats[1].held[Release::NextUnlockPhase], 1);
    assert_eq!(e.state.seats[1].held[Release::AsPlayedWindow], 0);
    assert_eq!(e.state.hand_load(SeatId(1)), 7);
}

// Ashur Tablets #3 replaces before choosing ash heap cards (PIB 20111208):
// top of library is drawn into hand before AshurPicks opens, and shuffled
// cards stay in the library instead of being drawn as replacement.
#[test]
fn ashur_tablets_replaces_before_picking_from_ash_heap() {
    let mut e = Engine::bare(2);
    e.state.turn = 4;
    e.add_minion(SeatId(0), plain("Brujah", 0), 4, false);
    e.add_minion(SeatId(0), plain("Brujah", 1), 4, false);
    put(&mut e, "Ashur Tablets", 0, None);
    put(&mut e, "Ashur Tablets", 0, None);
    let top = find_library("Wake with Evening's Freshness");
    let (bonding, conditioning) = (find_library("Bonding"), find_library("Conditioning"));
    e.state.seats[0].ash = vec![bonding, conditioning].into();
    let mut h = vec!["Ashur Tablets"];
    h.extend(["Deflection"; 6]);
    e.state.seats[0].hand = cards(&h).into();
    e.state.seats[0].library = vec![top].into();
    e.at_master_phase();
    pick(&mut e, master_play(0));
    let req = expect(&mut e, SeatId(0), WindowLabel::ResolutionChoice);
    assert_eq!(
        req.options,
        vec![
            Choice::Pass,
            Choice::FindCard(bonding),
            Choice::FindCard(conditioning),
        ]
    );
    assert!(
        e.state.seats[0].hand.contains(&top),
        "replacement drawn before AshurPicks"
    );
    assert!(e.state.seats[0].library.is_empty());
    assert_eq!(e.state.seats[0].hand.len(), 7);
    e.choose(index_of(&req, Choice::FindCard(conditioning)));
    pick(&mut e, Choice::FindCard(bonding));
    let req = expect(&mut e, SeatId(0), WindowLabel::DiscardDown);
    assert_eq!(e.state.seats[0].hand.len(), 8);
    assert_eq!(e.state.seats[0].library, vec![bonding]);
    assert!(req.options.iter().any(|o| matches!(o, Choice::Discard(_))));
}

// Ashur Tablets #3 with a draw alternative (Shilmulo Tarot): the replacement
// draw choice resolves ahead of AshurPicks (PIB 20111208).
#[test]
fn ashur_tablets_offers_draw_alternative_before_ash_picks() {
    let mut e = Engine::bare(2);
    e.state.turn = 4;
    e.add_minion(SeatId(0), plain("Brujah", 0), 4, false);
    e.add_minion(SeatId(0), plain("Brujah", 1), 4, false);
    put(&mut e, "Ashur Tablets", 0, None);
    put(&mut e, "Ashur Tablets", 0, None);
    let tarot = put(&mut e, "Shilmulo Tarot", 0, None);
    e.state.cards[tarot as usize]
        .stored
        .push(find_library("Dodge"));
    let (bonding, conditioning) = (find_library("Bonding"), find_library("Conditioning"));
    e.state.seats[0].ash = vec![bonding, conditioning].into();
    let mut h = vec!["Ashur Tablets"];
    h.extend(["Deflection"; 6]);
    e.state.seats[0].hand = cards(&h).into();
    library(&mut e, &["Leverage"]);
    e.at_master_phase();
    pick(&mut e, master_play(0));
    let req = expect(&mut e, SeatId(0), WindowLabel::Draw);
    assert_eq!(
        req.options,
        vec![Choice::DrawLibrary, stored(tarot, "Dodge")],
        "draw alternative resolves before AshurPicks"
    );
    e.choose(index_of(&req, stored(tarot, "Dodge")));
    assert!(e.state.seats[0].hand.contains(&find_library("Dodge")));
    let req = expect(&mut e, SeatId(0), WindowLabel::ResolutionChoice);
    assert_eq!(
        req.options,
        vec![
            Choice::Pass,
            Choice::FindCard(bonding),
            Choice::FindCard(conditioning),
        ]
    );
}

// Sibling audit: Drop Point Network (RemoveFromAsh + LibraryToHand) replaces
// ahead of its resolution interrupts, including draw alternatives.
#[test]
fn drop_point_network_replaces_before_ash_removal_and_search() {
    let mut e = Engine::bare(2);
    e.state.turn = 4;
    e.add_minion(SeatId(0), find_card("Nails"), 4, false);
    e.add_minion(SeatId(0), plain("Brujah", 1), 4, false);
    let tarot = put(&mut e, "Shilmulo Tarot", 0, None);
    e.state.cards[tarot as usize]
        .stored
        .push(find_library("Dodge"));
    let vest = find_library("Kevlar Vest");
    e.state.seats[0].ash = vec![vest; 7].into();
    let ghoul = find_library("Saatet-ta");
    let top = find_library("Leverage");
    e.state.seats[0].library = vec![ghoul, top].into();
    let mut h = vec!["Drop Point Network"];
    h.extend(["Deflection"; 6]);
    e.state.seats[0].hand = cards(&h).into();
    e.at_master_phase();
    pick(&mut e, master_play(0));
    let req = expect(&mut e, SeatId(0), WindowLabel::Draw);
    assert_eq!(
        req.options,
        vec![Choice::DrawLibrary, stored(tarot, "Dodge")],
        "replacement precedes RemoveFromAsh and LibraryToHand"
    );
    e.choose(index_of(&req, Choice::DrawLibrary));
    assert!(e.state.seats[0].hand.contains(&top));
    for _ in 0..7 {
        pick(&mut e, Choice::FindCard(vest));
    }
    let req = expect(&mut e, SeatId(0), WindowLabel::ResolutionChoice);
    assert_eq!(req.options, vec![Choice::Pass, Choice::FindCard(ghoul)]);
    e.choose(index_of(&req, Choice::FindCard(ghoul)));
    let req = expect(&mut e, SeatId(0), WindowLabel::DiscardDown);
    assert_eq!(e.state.seats[0].hand.len(), 8);
    assert!(req.options.iter().any(|o| matches!(o, Choice::Discard(_))));
}

// Sibling audit: Storage Annex (StoreOwnHand) chooses the stored hand card
// before replacing Storage Annex (LSJ 20041130), then replaces both cards.
#[test]
fn storage_annex_chooses_card_before_replacing() {
    let mut e = Engine::bare(2);
    e.state.turn = 4;
    e.add_minion(SeatId(0), plain("Brujah", 0), 4, false);
    e.add_minion(SeatId(0), plain("Brujah", 1), 4, false);
    let annex = find_library("Storage Annex");
    let dodge = find_library("Dodge");
    let wake = find_library("Wake with Evening's Freshness");
    let defl = find_library("Deflection");
    let lev = find_library("Leverage");
    let cond = find_library("Conditioning");
    let s = &mut e.state.seats[0];
    s.hand.put(annex, zvtes::copies::CopyId(1));
    s.hand.put(dodge, zvtes::copies::CopyId(2));
    s.hand.put(wake, zvtes::copies::CopyId(3));
    for i in 0..4u16 {
        s.hand.put(defl, zvtes::copies::CopyId(4 + i));
    }
    s.library.put(lev, zvtes::copies::CopyId(8));
    s.library.put(cond, zvtes::copies::CopyId(9));
    e.at_master_phase();
    pick(&mut e, master_play(0));
    let req = expect(&mut e, SeatId(0), WindowLabel::ResolutionChoice);
    assert!(
        !e.state.seats[0].hand.contains(&cond),
        "Storage Annex must not replace before choosing card to store (LSJ 20041130)"
    );
    assert_eq!(e.state.seats[0].library.len(), 2);
    assert!(!req.options.contains(&Choice::FindCard(cond)));
    assert!(req.options.contains(&Choice::FindCard(dodge)));
    assert!(req.options.contains(&Choice::FindCard(wake)));
    e.choose(index_of(&req, Choice::FindCard(dodge)));
    request(&mut e);
    assert!(e.state.seats[0].hand.contains(&cond));
    assert!(e.state.seats[0].hand.contains(&lev));
    assert!(e.state.seats[0].library.is_empty());
}

// Sibling audit: Static Virtue (SearchOnto) replaces before searching hand and
// library, so a top-decked Orun is already in hand rather than the library.
#[test]
fn static_virtue_replaces_before_search_onto() {
    let mut e = Engine::bare(2);
    e.state.turn = 4;
    let laibon = e.add_minion(SeatId(0), find_card("Abiku"), 5, false);
    e.add_minion(SeatId(0), plain("Brujah", 0), 4, false);
    let aye = find_library("Aye");
    let orun = find_library("Orun");
    let mut h = vec!["Static Virtue"];
    h.extend(["Deflection"; 6]);
    e.state.seats[0].hand = cards(&h).into();
    e.state.seats[0].library = vec![aye, orun].into();
    e.at_master_phase();
    pick(
        &mut e,
        Choice::Play {
            card: 0,
            mode: 0,
            actor: None,
            target: Target::Minion(laibon),
        },
    );
    let req = expect(&mut e, SeatId(0), WindowLabel::LibrarySearch);
    assert!(
        e.state.seats[0].hand.contains(&orun),
        "Static Virtue replaced before SearchOnto"
    );
    assert!(req.options.contains(&Choice::TakeFrom {
        zone: zvtes::decision::Zone::Hand,
        card: orun,
    }));
    assert!(req.options.contains(&Choice::TakeFrom {
        zone: zvtes::decision::Zone::Library,
        card: aye,
    }));
    assert!(!req.options.contains(&Choice::TakeFrom {
        zone: zvtes::decision::Zone::Library,
        card: orun,
    }));
}

// Agaitas declining prey replacement on Ashur Tablets #3 still draws the own
// replacement ahead of AshurPicks (PIB 20111208).
#[test]
fn agaitas_declining_prey_replacement_draws_before_ashur_picks() {
    let mut e = Engine::bare(2);
    e.state.turn = 4;
    e.add_minion(
        SeatId(0),
        find_card("Agaitas, The Scholar of Antiquities"),
        6,
        false,
    );
    e.add_minion(SeatId(0), plain("Brujah", 0), 4, false);
    put(&mut e, "Ashur Tablets", 0, None);
    put(&mut e, "Ashur Tablets", 0, None);
    let top = find_library("Wake with Evening's Freshness");
    let (bonding, conditioning) = (find_library("Bonding"), find_library("Conditioning"));
    e.state.seats[0].ash = vec![bonding, conditioning].into();
    let mut h = vec!["Ashur Tablets"];
    h.extend(["Deflection"; 6]);
    e.state.seats[0].hand = cards(&h).into();
    e.state.seats[0].library = vec![top].into();
    e.state.seats[1].library = cards(&["Dodge"; 8]).into();
    e.at_master_phase();
    pick(&mut e, master_play(0));
    let req = expect(&mut e, SeatId(0), WindowLabel::Draw);
    assert_eq!(
        req.options,
        vec![Choice::DrawLibrary, Choice::ChooseSeat(SeatId(1))]
    );
    e.choose(index_of(&req, Choice::DrawLibrary));
    let req = expect(&mut e, SeatId(0), WindowLabel::ResolutionChoice);
    assert!(
        e.state.seats[0].hand.contains(&top),
        "own replacement drawn ahead of AshurPicks after declining prey draw"
    );
    assert!(e.state.seats[0].library.is_empty());
    assert_eq!(
        req.options,
        vec![
            Choice::Pass,
            Choice::FindCard(bonding),
            Choice::FindCard(conditioning),
        ]
    );
}

// Magazine played during combat of a blocked Persistent Echo action continued
// with Form of Mist must not clobber the action's earmarked pre-replacement
// Melpominee copies (PIB 20150428).
#[test]
fn magazine_in_combat_does_not_clobber_continued_action_earmarks() {
    let mut e = Engine::bare(2);
    e.state.turn = 4;
    let a = e.add_minion(SeatId(0), plain("Brujah", 0), 6, false);
    e.state.minions[a.index()].gained_levels = vec!["mel", "pro", "pro"];
    e.add_minion(SeatId(0), plain("Brujah", 1), 4, false);
    let gun = put(&mut e, ".44 Magnum", 0, Some(a));
    let z = e.add_minion(SeatId(1), plain("Ventrue", 0), 5, false);
    e.add_minion(SeatId(1), plain("Ventrue", 1), 4, false);
    put(&mut e, "Sport Bike", 1, Some(z));
    let echo = find_library("Persistent Echo");
    let madrigal = find_library("Madrigal");
    let siren = find_library("Siren's Lure");
    let mag = find_library("Magazine");
    let ammo = find_library("Scattershot");
    let mist = find_library("Form of Mist");
    let defl = find_library("Deflection");
    let s = &mut e.state.seats[0];
    s.hand.put(echo, zvtes::copies::CopyId(1));
    s.hand.put(madrigal, zvtes::copies::CopyId(2));
    s.hand.put(mag, zvtes::copies::CopyId(3));
    s.hand.put(ammo, zvtes::copies::CopyId(4));
    s.hand.put(mist, zvtes::copies::CopyId(5));
    s.hand.put(defl, zvtes::copies::CopyId(6));
    s.hand.put(defl, zvtes::copies::CopyId(7));
    s.library.put(defl, zvtes::copies::CopyId(8));
    s.library.put(defl, zvtes::copies::CopyId(9));
    s.library.put(defl, zvtes::copies::CopyId(10));
    s.library.put(siren, zvtes::copies::CopyId(11));
    pick(
        &mut e,
        Choice::Play {
            card: 0,
            mode: 1,
            actor: Some(a),
            target: Target::None,
        },
    );
    pick_when(&mut e, block(z));
    // Persistent Echo replaced with Siren's Lure; Madrigal is the only
    // earmarked copy.
    assert!(e.state.seats[0].hand.contains(&siren));
    // In combat before range, play Magazine on .44 Magnum storing Scattershot.
    let mag_idx = e.state.seats[0]
        .hand
        .iter()
        .position(|&c| c == mag)
        .expect("Magazine in hand") as u8;
    pick_when(
        &mut e,
        Choice::Play {
            card: mag_idx,
            mode: 0,
            actor: Some(a),
            target: Target::Card(CardId(gun)),
        },
    );
    // Advance through Magazine's resolution and range step so hand indices
    // reflect the stored Scattershot before picking Form of Mist [PRO].
    until(&mut e, SeatId(0), WindowLabel::CombatStrike);
    let mist_idx = e.state.seats[0]
        .hand
        .iter()
        .position(|&c| c == mist)
        .expect("Form of Mist in hand") as u8;
    pick(
        &mut e,
        Choice::Play {
            card: mist_idx,
            mode: 1,
            actor: Some(a),
            target: Target::None,
        },
    );
    pick_when(&mut e, Choice::ContinueAction);
    // Persistent Echo resolves: only Madrigal was earmarked (single candidate
    // elides), so Siren's Lure stays in hand and Persistent Echo stores
    // Madrigal.
    until(&mut e, SeatId(0), WindowLabel::MinionPhase);
    let echo_card = e
        .state
        .cards
        .iter()
        .find(|c| c.in_play && c.card == echo)
        .expect("Persistent Echo in play");
    assert_eq!(echo_card.stored, vec![madrigal]);
    assert!(e.state.seats[0].hand.contains(&siren));
}

// Accepting Learjet's MayDrawExtra ahead of a waiting play-effect interrupt
// resolves a triggered Redraw (Blackhorse Tanner) before that effect interrupt.
#[test]
fn learjet_extra_draw_resolves_redraw_before_waiting_effect_interrupt() {
    let mut e = Engine::bare(2);
    e.state.turn = 4;
    let a = e.add_minion(SeatId(0), plain("Brujah", 0), 6, false);
    e.state.minions[a.index()].gained_levels = vec!["aus", "nec"];
    put(&mut e, "Learjet", 0, Some(a));
    e.add_minion(SeatId(0), find_card("Blackhorse Tanner"), 7, false);
    e.add_minion(SeatId(1), plain("Ventrue", 0), 4, true);
    let (bonding, conditioning) = (find_library("Bonding"), find_library("Conditioning"));
    e.state.seats[1].ash = vec![
        bonding,
        bonding,
        bonding,
        bonding,
        bonding,
        bonding,
        bonding,
        conditioning,
    ]
    .into();
    let mut h0 = vec!["Trochomancy"];
    h0.extend(["Deflection"; 6]);
    e.state.seats[0].hand = cards(&h0).into();
    let (dodge, wake, lev) = (
        find_library("Dodge"),
        find_library("Wake with Evening's Freshness"),
        find_library("Leverage"),
    );
    e.state.seats[0].library = vec![dodge, wake, lev].into();
    pick(&mut e, bleed(a));
    // Play Trochomancy [aus][nec] (queues RemoveFromAsh for 7 cards).
    pick_when(
        &mut e,
        Choice::Play {
            card: 0,
            mode: 1,
            actor: Some(a),
            target: Target::None,
        },
    );
    // Replacement drew Leverage; decline Blackhorse Tanner's Redraw so Tanner
    // stays available for Learjet's extra draw.
    let req = expect(&mut e, SeatId(0), WindowLabel::Draw);
    assert_eq!(req.options, vec![Choice::Pass, Choice::DrawLibrary]);
    e.choose(index_of(&req, Choice::Pass));
    // Learjet offers MayDrawExtra ahead of Trochomancy's RemoveFromAsh.
    let req = expect(&mut e, SeatId(0), WindowLabel::Draw);
    assert_eq!(req.options, vec![Choice::Pass, Choice::DrawLibrary]);
    e.choose(index_of(&req, Choice::DrawLibrary));
    // Accepting Learjet draws Wake; Tanner's Redraw must resolve before
    // Trochomancy's RemoveFromAsh.
    let req = expect(&mut e, SeatId(0), WindowLabel::Draw);
    assert_eq!(req.options, vec![Choice::Pass, Choice::DrawLibrary]);
    e.choose(index_of(&req, Choice::DrawLibrary));
    assert!(e.state.seats[0].hand.contains(&dodge));
    assert_eq!(e.state.seats[0].library, vec![wake]);
    // Discard down from 8 to 7 before RemoveFromAsh opens.
    let req = expect(&mut e, SeatId(0), WindowLabel::DiscardDown);
    e.choose(index_of(&req, Choice::Discard(0)));
    let req = expect(&mut e, SeatId(0), WindowLabel::ResolutionChoice);
    assert_eq!(
        req.options,
        vec![Choice::FindCard(bonding), Choice::FindCard(conditioning)]
    );
}

// "After another Methuselah plays a master card" (Sascha Vykos ADV) fires
// after Ashur Tablets finishes resolving AshurPicks (PIB 20130715).
#[test]
fn sascha_vykos_adv_draws_after_ashur_picks() {
    let mut e = Engine::bare(2);
    e.state.turn = 4;
    e.add_minion(SeatId(0), plain("Brujah", 0), 4, false);
    e.add_minion(SeatId(0), plain("Brujah", 1), 4, false);
    let sascha_adv = CRYPT
        .iter()
        .position(|c| c.name == "Sascha Vykos, The Angel of Caine" && c.adv)
        .expect("Sascha Vykos ADV") as u16;
    e.add_minion(SeatId(1), sascha_adv, 8, false);
    put(&mut e, "Ashur Tablets", 0, None);
    put(&mut e, "Ashur Tablets", 0, None);
    let (bonding, conditioning) = (find_library("Bonding"), find_library("Conditioning"));
    e.state.seats[0].ash = vec![bonding, conditioning].into();
    let mut h0 = vec!["Ashur Tablets"];
    h0.extend(["Deflection"; 6]);
    e.state.seats[0].hand = cards(&h0).into();
    library(&mut e, &["Leverage"]);
    e.state.seats[1].hand = cards(&["Deflection"; 7]).into();
    e.state.seats[1].library = cards(&["Dodge"]).into();
    e.at_master_phase();
    pick(&mut e, master_play(0));
    // Seat 0 replaces Ashur Tablets and resolves AshurPicks first.
    let req = expect(&mut e, SeatId(0), WindowLabel::ResolutionChoice);
    assert_eq!(
        req.options,
        vec![
            Choice::Pass,
            Choice::FindCard(bonding),
            Choice::FindCard(conditioning),
        ]
    );
    e.choose(index_of(&req, Choice::Pass));
    // Only after AshurPicks completes does Sascha Vykos (ADV) offer her draw.
    let req = expect(&mut e, SeatId(1), WindowLabel::Draw);
    assert_eq!(req.options, vec![Choice::Pass, Choice::DrawLibrary]);
}

// Blessing of the Beast chooses its Spiritus cards before replacing
// (LSJ 20100206-2; PIB 20150428).
#[test]
fn blessing_of_the_beast_chooses_spiritus_cards_before_replacing() {
    let mut e = Engine::bare(2);
    e.state.turn = 4;
    let a = e.add_minion(SeatId(0), of_clan("Ahrimane", 0), 4, false);
    e.add_minion(SeatId(0), plain("Brujah", 0), 4, false);
    let nose = find_library("Nose of the Hound");
    let howl = find_library("Speak with Spirits");
    let top = find_library("Leverage");
    let mut h = vec![
        "Blessing of the Beast",
        "Nose of the Hound",
        "Speak with Spirits",
    ];
    h.extend(["Deflection"; 4]);
    e.state.seats[0].hand = cards(&h).into();
    e.state.seats[0].library = vec![top].into();
    e.at_master_phase();
    pick(
        &mut e,
        Choice::Play {
            card: 0,
            mode: 0,
            actor: None,
            target: Target::Minion(a),
        },
    );
    let req = expect(&mut e, SeatId(0), WindowLabel::PlayTerms);
    e.choose(index_of(&req, Choice::SetX(1)));
    let req = expect(&mut e, SeatId(0), WindowLabel::ResolutionChoice);
    assert!(
        !e.state.seats[0].hand.contains(&top),
        "Blessing of the Beast must not replace before choosing Spiritus cards"
    );
    assert_eq!(e.state.seats[0].library, vec![top]);
    assert_eq!(
        req.options,
        vec![Choice::FindCard(nose), Choice::FindCard(howl)]
    );
    e.choose(index_of(&req, Choice::FindCard(nose)));
    request(&mut e);
    assert!(e.state.seats[0].hand.contains(&top));
    assert!(e.state.seats[0].library.is_empty());
}

#[test]
fn may_discard_to_keep_deduplicates_identical_hand_copies() {
    let mut e = Engine::bare(2);
    e.add_minion(SeatId(0), plain("Brujah", 0), 4, false);
    e.add_minion(SeatId(1), plain("Ventrue", 0), 4, false);
    let grimm = put(&mut e, "Brothers Grimm", 0, None);
    e.state.seats[0].hand = cards(&["Ascendance", "Ascendance", "Dominion"]).into();
    e.state.seats[1].hand = cards(&["Ascendance", "Dominion"]).into();
    let req = until(&mut e, SeatId(1), WindowLabel::MasterPhase);
    e.choose(index_of(&req, use_ability(grimm)));
    pick_when(&mut e, Choice::Discard(1));
    let req = expect(&mut e, SeatId(0), WindowLabel::ResolutionChoice);
    assert_eq!(
        req.options,
        vec![Choice::Pass, Choice::Discard(0), Choice::Discard(2)]
    );
}

#[test]
fn may_discard_for_block_deduplicates_identical_hand_copies() {
    let mut e = Engine::bare(3);
    e.add_minion(SeatId(0), plain("Ventrue", 0), 4, false);
    let a = e.add_minion(SeatId(1), plain("Brujah", 0), 4, false);
    let luc = e.add_minion(SeatId(2), find_card("Lucubratio"), 4, false);
    e.state.seats[2].hand =
        cards(&["Eyes of Argus", "Eyes of Argus", "Telepathic Misdirection"]).into();
    e.state.seats[2].library = cards(&["Soak"; 10]).into();
    until(&mut e, SeatId(1), WindowLabel::MinionPhase);
    pick(&mut e, bleed(a));
    pick_when(&mut e, block(luc));
    let req = expect(&mut e, SeatId(2), WindowLabel::ResolutionChoice);
    assert_eq!(
        req.options,
        vec![Choice::Pass, Choice::Discard(0), Choice::Discard(2)]
    );
}
