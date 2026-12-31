//! Each terms decision told as a client reads it: its prompt and its
//! options' text and effects, the unit counted, where from and where to
//! (docs/protocol.md §5, §7), from positions built by hand.

use zvtes::cards::defs::DEFS;
use zvtes::cards::vampires::VAMPIRES;
use zvtes::cards::{AbilitySource, Effect as E, Layer, Scope, Target, Terms};
use zvtes::copies::CopyId;
use zvtes::crypt::{CryptCard, Title, CRYPT};
use zvtes::decision::{ActionKind, Choice, DecisionRequest};
use zvtes::game::{Engine, Step};
use zvtes::ids::{MinionId, SeatId};
use zvtes::library::LIBRARY;
use zvtes::state::{find_card, find_library, CardId, CardInPlay, UncontrolledSlot};
use zvtes_api::message::Decision;
use zvtes_api::option::{EffectKind, OptionView};

use crate::describe;
use crate::numbering::Decks;
use crate::view::Viewer;

const SEATS: [&str; 4] = ["Ann", "Bob", "Cid", "Dee"];

/// The decision `req` as the deciding seat is sent it with the text
/// setting: built as `Game::advance` builds it, its prompt and options
/// rendered as `Game::tell` renders them.
pub(crate) fn told(e: &Engine, req: &DecisionRequest) -> Decision {
    let names: Vec<String> = SEATS[..e.state.seats.len()]
        .iter()
        .map(|s| s.to_string())
        .collect();
    let dealt = Decks::dealt(e);
    let mut viewer = Viewer::new(Some(req.seat));
    let view = viewer.view(e, &dealt, &names);
    let n = &viewer.numbering;
    let options = req
        .options
        .iter()
        .enumerate()
        .map(|(i, c)| OptionView {
            index: i as u32,
            key: describe::key(e, req, c, n),
            effects: describe::effects(e, req, c, n),
            abilities: describe::abilities(e, c),
            apart: describe::ability_apart(e, c),
            user: describe::ability_user(e, req, c, n),
            low_impact: false,
            count: describe::option_count(e, req, c),
            text: None,
        })
        .collect();
    let mut d = Decision {
        decision: 0,
        seat: req.seat.0,
        window: crate::ids::window(req.window),
        source: describe::source(e, req, n),
        purpose: e.interrupt().map(|i| crate::ids::purpose(&i)),
        about: describe::about(e, req, n),
        play: describe::play(e, req, n).map(Box::new),
        due: describe::dues(e, req, n),
        options,
        undo: false,
        allocation: None,
        votes: None,
        prompt: None,
        unplayable: Vec::new(),
        unplayable_by_actor: Vec::new(),
        unplayable_in_play: Vec::new(),
        view,
    };
    let mut known = zvtes_text::Names::new(crate::cards::cards());
    known.see(&d.view);
    d.prompt = zvtes_text::prompt(&d, &known);
    let offered = d.options.clone();
    for o in &mut d.options {
        o.text = zvtes_text::option(
            o,
            d.window,
            d.purpose,
            d.about.as_ref(),
            d.seat,
            &offered,
            &known,
        );
    }
    d
}

/// Runs `e` to the first decision `stop` accepts, taking at each the first
/// option `want` accepts, else a pass (or a hand strike), else the first.
fn drive(
    e: &mut Engine,
    want: impl Fn(&Engine, &Choice) -> bool,
    stop: impl Fn(&Engine, &DecisionRequest) -> bool,
) -> DecisionRequest {
    zvtes::copies::number_unnumbered(e);
    let mut last = None;
    for _ in 0..300 {
        let Step::Decision(req) = e.run() else {
            panic!("over before the terms: {last:?}");
        };
        if stop(e, &req) {
            return req;
        }
        let i = req
            .options
            .iter()
            .position(|o| want(e, o))
            .or_else(|| {
                req.options
                    .iter()
                    .position(|o| matches!(o, Choice::Pass | Choice::HandStrike))
            })
            .unwrap_or(0);
        e.choose(i);
        last = Some(req);
    }
    panic!("the terms never asked: {last:?}");
}

/// Driven to the terms of the in-play ability of `source`.
fn to_ability_terms(
    e: &mut Engine,
    source: AbilitySource,
    want: impl Fn(&Engine, &Choice) -> bool,
) -> Decision {
    let req = drive(e, want, |e, _| {
        e.ability_terms().is_some_and(|(s, ..)| s == source)
    });
    told(e, &req)
}

/// Driven to the rider terms of `card` at `seat`.
fn to_rider_terms(e: &mut Engine, card: CardId, seat: u8) -> Decision {
    let req = drive(
        e,
        |_, _| false,
        |e, req| req.seat == SeatId(seat) && e.rider_terms().is_some_and(|(c, _)| c == card),
    );
    told(e, &req)
}

/// The use of `source`'s ability, whatever its actor and target.
fn uses(source: AbilitySource) -> impl Fn(&Engine, &Choice) -> bool {
    move |_, c| matches!(c, Choice::UseAbility { source: s, .. } if *s == source)
}

/// The play of the hand card named `name` by `seat`.
fn plays(e: &Engine, c: &Choice, seat: u8, name: &str) -> bool {
    matches!(c, Choice::Play { card, .. }
        if e.state.active == SeatId(seat)
            && e.playable_card(SeatId(seat), *card) == find_library(name))
}

/// The option choosing the amount `n`.
fn amount(d: &Decision, n: u8) -> &OptionView {
    d.options
        .iter()
        .find(|o| o.key.amount == Some(n))
        .unwrap_or_else(|| panic!("no amount {n}: {:?}", d.options))
}

fn text(o: &OptionView) -> &str {
    o.text.as_deref().unwrap_or("<none>")
}

fn detail(d: &Decision) -> Option<&str> {
    d.about.as_ref().and_then(|a| a.detail.as_deref())
}

/// The `nth` V5 vampire with no printed-text definition matching `f`.
fn vampire(f: impl Fn(&CryptCard) -> bool, nth: usize) -> u16 {
    CRYPT
        .iter()
        .enumerate()
        .filter(|(i, c)| f(c) && zvtes::cards::vampire(*i as u16).is_none())
        .nth(nth)
        .map(|(i, _)| i as u16)
        .expect("a vampire matching the filter")
}

/// The `nth` untitled vampire of `clan` of capacity 5 or more.
fn plain(clan: &str, nth: usize) -> u16 {
    vampire(
        |c| c.clan == clan && c.title == Title::None && c.capacity >= 5,
        nth,
    )
}

fn name(card: u16) -> &'static str {
    CRYPT[card as usize].name
}

fn game(seats: usize) -> Engine {
    let mut e = Engine::bare(seats);
    for s in &mut e.state.seats {
        s.pool = 10;
    }
    e.state.turn = 4;
    e
}

/// A library card already in play for `owner`, on `host` if any, with its
/// first mode's layers (no play).
fn put(e: &mut Engine, card: &str, owner: u8, host: Option<MinionId>) -> CardId {
    let card = find_library(card);
    e.state.cards.push(CardInPlay::entering(
        card,
        CopyId::NONE,
        SeatId(owner),
        host,
        0,
    ));
    let id = CardId(e.state.cards.len() as u32 - 1);
    for effect in zvtes::cards::lookup(card).expect("defined").modes[0].effects {
        if let E::Layer(modifier) = effect {
            e.state.layers.push(Layer {
                scope: Scope::InPlay,
                modifier: *modifier,
                source: id,
            });
        }
    }
    id
}

fn hand(e: &mut Engine, seat: usize, cards: &[&str]) {
    for c in cards {
        e.state.seats[seat].hand.put(find_library(c), CopyId::NONE);
    }
}

// Drawn cards, then as many returned to the bottom.
#[test]
fn heart_of_nizchetus_counts_cards_drawn_then_bottomed() {
    let mut e = game(2);
    let m = e.add_minion(SeatId(0), plain("Brujah", 0), 4, false);
    e.add_minion(SeatId(1), plain("Ventrue", 0), 4, false);
    let heart = put(&mut e, "Heart of Nizchetus", 0, Some(m));
    for _ in 0..3 {
        e.state.seats[0]
            .library
            .put(find_library("Soak"), CopyId::NONE);
    }
    let src = AbilitySource::Card(heart);
    let d = to_ability_terms(&mut e, src, uses(src));
    assert_eq!(detail(&d), Some("count"));
    assert_eq!(
        d.prompt.as_deref(),
        Some(
            "Heart of Nizchetus: how many cards to draw, then as many from your hand to the \
             bottom of your library"
        )
    );
    let o = amount(&d, 2);
    assert_eq!(
        (o.effects[0].kind, o.effects[0].detail.as_deref()),
        (EffectKind::Draw, Some("then_bottom"))
    );
    assert_eq!(
        text(o),
        "Draw 2 card(s), then 2 to the bottom of the library"
    );
}

// Blood put on the chosen vampire with the burn.
#[test]
fn jake_washington_counts_blood_on_his_target() {
    let mut e = game(2);
    let card = plain("Brujah", 0);
    let empty = e.add_minion(SeatId(0), card, 4, false);
    e.add_minion(SeatId(0), plain("Brujah", 1), 2, false);
    e.add_minion(SeatId(1), plain("Ventrue", 0), 4, false);
    hand(&mut e, 0, &["Jake Washington"]);
    e.at_master_phase();
    // Emptied once its own minion phase is past (it would hunt).
    drive(
        &mut e,
        |e, c| plays(e, c, 0, "Jake Washington"),
        |_, req| req.seat == SeatId(1),
    );
    e.state.minions[empty.index()].blood = 0;
    let jake = e
        .state
        .cards
        .iter()
        .position(|c| c.in_play && c.card == find_library("Jake Washington"))
        .map(|i| CardId(i as u32))
        .expect("Jake in play");
    let src = AbilitySource::Card(jake);
    let d = to_ability_terms(&mut e, src, |_, c| {
        matches!(c, Choice::UseAbility { source, target: Target::Minion(t), .. }
            if *source == src && *t == empty)
    });
    assert_eq!(detail(&d), Some("blood_on_target"));
    assert!(d.about.as_ref().unwrap().minion.is_some());
    assert_eq!(
        d.prompt.as_deref().unwrap(),
        format!("Jake Washington: how much blood to put on {}", name(card))
    );
    let o = amount(&d, 3);
    assert_eq!(o.effects[0].kind, EffectKind::Blood);
    assert_eq!(o.effects[0].n, Some(3));
    assert_eq!(o.effects[0].copy, d.about.as_ref().unwrap().minion);
    assert_eq!(text(o), format!("3 blood on {}", name(card)));
}

// Cards moved from hand to the bottom of the library.
#[test]
fn nehemiah_counts_cards_moved_to_the_bottom() {
    let mut e = game(2);
    let n = e.add_minion(SeatId(0), find_card("Nehemiah"), 4, false);
    e.add_minion(SeatId(1), plain("Ventrue", 0), 4, false);
    hand(&mut e, 0, &["Kevlar Vest", "Sport Bike"]);
    let src = AbilitySource::Vampire(n);
    let d = to_ability_terms(&mut e, src, uses(src));
    assert_eq!(detail(&d), Some("hand_to_bottom"));
    assert_eq!(
        d.prompt.as_deref(),
        Some("Nehemiah: how many cards to move from your hand to the bottom of your library")
    );
    let o = amount(&d, 2);
    assert_eq!(
        (
            o.effects[0].kind,
            o.effects[0].detail.as_deref(),
            o.effects[0].to
        ),
        (
            EffectKind::Move,
            Some("hand_to_bottom"),
            Some(zvtes_api::ids::Zone::Library)
        )
    );
    assert_eq!(text(o), "2 card(s) to the bottom of the library");
}

// Cards discarded at random from the bleeder's controller's hand.
#[test]
fn ilonka_counts_cards_discarded_at_random_from_the_bleeders_hand() {
    let mut e = game(2);
    let a = e.add_minion(SeatId(0), plain("Ventrue", 0), 4, false);
    e.add_minion(SeatId(0), plain("Brujah", 0), 4, false);
    let ilonka = e.add_minion(SeatId(1), find_card("Ilonka"), 4, false);
    hand(&mut e, 0, &["Blood Rage", "Army of Rats"]);
    let src = AbilitySource::Vampire(ilonka);
    let d = to_ability_terms(&mut e, src, move |_, c| {
        matches!(c, Choice::TakeAction { minion, action: ActionKind::Bleed, .. } if *minion == a)
            || matches!(c, Choice::UseAbility { source, .. } if *source == src)
    });
    assert_eq!(detail(&d), Some("discard_at_random"));
    assert_eq!(d.about.as_ref().unwrap().seat, Some(0));
    assert_eq!(
        d.prompt.as_deref(),
        Some("Ilonka: how many cards to discard at random from Ann's hand")
    );
    let o = amount(&d, 1);
    assert_eq!(
        (
            o.effects[0].kind,
            o.effects[0].detail.as_deref(),
            o.effects[0].seat
        ),
        (EffectKind::Discard, Some("at_random"), Some(0))
    );
    assert_eq!(text(o), "Discard 1 card(s) at random from Ann's hand");
}

// Selected ghoul from hand is put on the source, not discarded.
#[test]
fn fleshforge_chamber_puts_the_card_picked_on_itself() {
    let mut e = game(3);
    e.add_minion(SeatId(0), plain("Ventrue", 0), 4, false);
    e.add_minion(SeatId(1), plain("Brujah", 0), 4, false);
    let ff = put(&mut e, "Fleshforge Chamber", 0, None);
    // Two ghouls: one alone would be picked with no decision.
    hand(&mut e, 0, &["Szlachta Assistant", "Szlachta Bodyguard"]);
    e.at_master_phase();
    let src = AbilitySource::Card(ff);
    let d = to_ability_terms(&mut e, src, uses(src));
    assert_eq!(detail(&d), Some("put_on_source"));
    assert_eq!(
        d.prompt.as_deref(),
        Some("Fleshforge Chamber: the card from your hand to put on it")
    );
    let o = d
        .options
        .iter()
        .find(|o| o.key.card.as_ref().and_then(|c| c.id) == Some(card_id("Szlachta Assistant")))
        .expect("the Assistant offered");
    let f = &o.effects[0];
    assert_eq!(
        (f.kind, f.detail.as_deref(), f.to, f.card),
        (
            EffectKind::Move,
            Some("on_source"),
            Some(zvtes_api::ids::Zone::InPlay),
            Some(card_id("Fleshforge Chamber"))
        )
    );
    assert!(f.copy.is_some(), "the location's copy");
    assert_eq!(
        f.copy,
        d.source.as_ref().and_then(|c| c.copy),
        "the source's"
    );
    assert_eq!(text(o), "Put Szlachta Assistant on Fleshforge Chamber");
}

fn card_id(name: &str) -> u32 {
    LIBRARY[find_library(name) as usize].id
}

// Any number of master cards discarded, one at a time.
#[test]
fn angelica_discards_any_masters_one_at_a_time() {
    let mut e = game(2);
    let a = e.add_minion(
        SeatId(0),
        vampire(|c| c.disciplines.contains(&"obt"), 0),
        4,
        false,
    );
    e.add_minion(SeatId(0), plain("Brujah", 0), 4, false);
    let ang = e.add_minion(SeatId(1), find_card("Angelica, The Canonicus"), 4, false);
    hand(&mut e, 0, &["Shadow Play"]);
    hand(&mut e, 1, &["Metro Underground", "Gird Minions"]);
    let src = AbilitySource::Vampire(ang);
    let d = to_ability_terms(&mut e, src, move |e, c| {
        matches!(c, Choice::TakeAction { minion, action: ActionKind::Bleed, .. } if *minion == a)
            || *c == Choice::DeclareBlock { minion: ang }
            || plays(e, c, 0, "Shadow Play")
            || matches!(c, Choice::UseAbility { source, .. } if *source == src)
    });
    assert_eq!(detail(&d), Some("discard_any"));
    assert_eq!(
        d.prompt.as_deref(),
        Some("Angelica, The Canonicus: the cards to discard, one at a time")
    );
    let o = d
        .options
        .iter()
        .find(|o| o.key.card.as_ref().and_then(|c| c.id) == Some(card_id("Gird Minions")))
        .expect("Gird Minions offered");
    assert_eq!(text(o), "Discard Gird Minions");
}

/// Seat 0's card in play with `counters`, seat 1 paying at its unlock.
fn prey_pays(card: &str, counters: u8) -> (Engine, CardId) {
    let mut e = game(3);
    e.add_minion(SeatId(0), plain("Ventrue", 0), 4, false);
    e.add_minion(SeatId(0), plain("Ventrue", 1), 4, false);
    e.add_minion(SeatId(1), plain("Brujah", 0), 4, false);
    e.add_minion(SeatId(2), plain("Brujah", 1), 4, false);
    let id = put(&mut e, card, 0, None);
    e.state.cards[id.index()].counters = counters;
    (e, id)
}

// Each unit paid as 1 pool or 1 blood from a vampire.
#[test]
fn smiling_jack_tells_each_unit_paid_in_pool_or_blood() {
    let (mut e, jack) = prey_pays("Smiling Jack, The Anarch", 2);
    let d = to_rider_terms(&mut e, jack, 1);
    assert_eq!(detail(&d), Some("pool_or_blood"));
    assert_eq!(
        d.prompt.as_deref(),
        Some(
            "Smiling Jack, The Anarch: 2 still to pay, each 1 pool or 1 blood from a vampire \
             you control"
        )
    );
    assert_eq!(text(&d.options[0]), "Burn 1 pool");
    assert_eq!(
        text(&d.options[1]),
        format!("Burn 1 blood from {}", name(plain("Brujah", 0)))
    );
}

// Cards burned at random from hand, the rest paid in pool.
#[test]
fn constant_revolution_tells_cards_burned_from_the_hand_and_pool() {
    let (mut e, cr) = prey_pays("Constant Revolution", 2);
    hand(&mut e, 1, &["Villein", "Bonding", "Flash"]);
    let d = to_rider_terms(&mut e, cr, 1);
    assert_eq!(detail(&d), Some("pool_or_hand_cards"));
    assert_eq!(
        d.prompt.as_deref(),
        Some(
            "Constant Revolution: 2 to pay: how many cards to burn at random from your hand, \
             the rest in pool"
        )
    );
    let o = amount(&d, 1);
    assert_eq!(
        (o.effects[0].kind, o.effects[0].detail.as_deref()),
        (EffectKind::Burn, Some("hand_at_random"))
    );
    assert_eq!(
        (o.effects[1].kind, o.effects[1].n, o.effects[1].cost),
        (EffectKind::Pool, Some(-1), true)
    );
    assert_eq!(
        text(o),
        "Burn 1 card(s) at random from your hand and 1 pool"
    );
}

// Ash heap cards removed at random, the rest paid in pool.
#[test]
fn gate_of_acheron_tells_ash_cards_removed_and_pool() {
    let (mut e, gate) = prey_pays("Gate of Acheron, The", 2);
    for _ in 0..2 {
        e.state.seats[1].ash.put(find_library("Soak"), CopyId::NONE);
    }
    let d = to_rider_terms(&mut e, gate, 1);
    assert_eq!(detail(&d), Some("pool_or_ash_cards"));
    assert_eq!(
        d.prompt.as_deref(),
        Some(
            "The Gate of Acheron: 2 to pay: how many cards at random from your ash heap to \
             remove from the game, the rest in pool"
        )
    );
    let o = amount(&d, 1);
    assert_eq!(
        (
            o.effects[0].kind,
            o.effects[0].detail.as_deref(),
            o.effects[0].to
        ),
        (
            EffectKind::Move,
            Some("ash_at_random"),
            Some(zvtes_api::ids::Zone::Removed)
        )
    );
    assert_eq!(
        text(o),
        "Remove 1 card(s) at random from your ash heap and burn 1 pool"
    );
}

// 1 pool paid, or the ally burned.
#[test]
fn spectral_servitor_tells_pool_or_burn() {
    let mut e = game(3);
    e.add_minion(SeatId(0), plain("Hecata", 0), 4, false);
    let sup = e.add_ally_version(SeatId(0), find_library("Spectral Servitor"), 1);
    let card = e.state.minions[sup.index()].ally_id().expect("an ally");
    let d = to_rider_terms(&mut e, card, 0);
    assert_eq!(detail(&d), Some("pool_or_burn"));
    assert_eq!(
        d.prompt.as_deref(),
        Some("Spectral Servitor: burn 1 pool, or burn it")
    );
    assert_eq!(text(&d.options[0]), "Burn 1 pool");
    assert_eq!(text(&d.options[1]), "Burn Spectral Servitor");
}

// Blood moved from target vampire to controller's pool.
#[test]
fn villein_tells_blood_moved_from_its_vampire_to_the_pool() {
    let mut e = game(2);
    let card = plain("Ventrue", 0);
    let v = e.add_minion(SeatId(0), card, 5, false);
    e.add_minion(SeatId(1), plain("Brujah", 0), 4, false);
    hand(&mut e, 0, &["Villein"]);
    e.at_master_phase();
    let req = drive(
        &mut e,
        move |e, c| {
            plays(e, c, 0, "Villein")
                && matches!(c, Choice::Play { target: Target::Minion(t), .. } if *t == v)
        },
        |e, _| e.play_terms().is_some(),
    );
    let d = told(&e, &req);
    let about = d.about.as_ref().unwrap();
    assert_eq!(
        (about.detail.as_deref(), about.minion.is_some(), about.to),
        (Some("blood_range"), true, None)
    );
    assert_eq!(
        d.prompt.as_deref().unwrap(),
        format!(
            "Villein: how much blood to move from {} to your pool",
            name(card)
        )
    );
    let o = amount(&d, 2);
    assert_eq!(
        (o.effects[0].kind, o.effects[0].n, o.effects[0].copy),
        (EffectKind::Blood, Some(-2), about.minion)
    );
    assert_eq!(
        (o.effects[1].kind, o.effects[1].n),
        (EffectKind::Pool, Some(2)),
        "to the pool"
    );
    assert_eq!(text(o), format!("2 blood from {}", name(card)));
}

// Blood moved from the actor to the uncontrolled vampire.
#[test]
fn grooming_the_protege_tells_blood_moved_from_the_actor_to_the_protege() {
    let mut e = game(3);
    let card = plain("Ventrue", 0);
    let a = e.add_minion(SeatId(0), card, 4, false);
    e.add_minion(SeatId(1), plain("Brujah", 0), 4, false);
    let cap = CRYPT[card as usize].capacity;
    let young = vampire(|c| c.clan == "Ventrue" && c.capacity < cap, 0);
    e.state.seats[0].uncontrolled.push(UncontrolledSlot {
        card: young,
        copy: Default::default(),
        counters: 0,
        banished: None,
    });
    hand(&mut e, 0, &["Grooming the Protégé"]);
    e.at_master_phase();
    let req = drive(
        &mut e,
        move |e, c| {
            plays(e, c, 0, "Grooming the Protégé")
                && matches!(c, Choice::Play { actor: Some(x), .. } if *x == a)
        },
        |e, _| e.play_terms().is_some(),
    );
    let d = told(&e, &req);
    let about = d.about.as_ref().unwrap();
    assert_eq!(about.detail.as_deref(), Some("blood_range"));
    assert!(about.minion.is_some() && about.to.is_some(), "{about:?}");
    assert_eq!(
        d.prompt.as_deref().unwrap(),
        format!(
            "Grooming the Protégé: how much blood to move from {} to {}",
            name(card),
            name(young)
        )
    );
    let o = amount(&d, 3);
    assert_eq!(
        (o.effects[0].kind, o.effects[0].n, o.effects[0].copy),
        (EffectKind::Blood, Some(-3), about.minion)
    );
    assert_eq!(
        (o.effects[1].kind, o.effects[1].n, o.effects[1].copy),
        (EffectKind::Blood, Some(3), about.to),
        "to the protégé"
    );
    assert_eq!(o.effects[1].on, Some(zvtes_api::option::On::Uncontrolled));
    assert_eq!(text(o), format!("3 blood from {}", name(card)));
}

// Location counters counted with the action card they pay for.
#[test]
fn ravnos_carnival_tells_the_counters_used_for_a_play() {
    let mut e = game(3);
    let r = e.add_minion(
        SeatId(0),
        vampire(
            |c| c.clan == "Ravnos" && c.disciplines.contains(&"pre") && c.title == Title::None,
            0,
        ),
        1,
        false,
    );
    e.add_minion(SeatId(0), plain("Brujah", 0), 4, false);
    e.add_minion(SeatId(1), plain("Brujah", 1), 4, false);
    let carnival = put(&mut e, "Ravnos Carnival", 0, None);
    e.state.cards[carnival.index()].counters = 2;
    hand(&mut e, 0, &["Propaganda"]);
    let req = drive(
        &mut e,
        move |e, c| {
            plays(e, c, 0, "Propaganda")
                && matches!(c, Choice::Play { actor: Some(x), .. } if *x == r)
        },
        |e, _| e.cost_terms_source().is_some(),
    );
    let d = told(&e, &req);
    let about = d.about.as_ref().unwrap();
    assert_eq!(about.detail.as_deref(), Some("cost_counters"));
    assert_eq!(
        about.card.as_ref().and_then(|c| c.id),
        Some(card_id("Ravnos Carnival"))
    );
    assert_eq!(
        d.prompt.as_deref(),
        Some("Propaganda: how many counters from Ravnos Carnival to use")
    );
    let o = amount(&d, 2);
    assert_eq!(text(o), "2 counter(s)");
}

#[test]
fn cost_reductions_tell_real_amounts_and_kinds() {
    let mut e = game(3);
    let v = e.add_minion(SeatId(0), plain("Ventrue", 0), 2, false);
    e.state.minions[v.index()]
        .gained_levels
        .extend(["for", "for"]);
    e.add_minion(SeatId(0), plain("Ventrue", 1), 4, false);
    e.add_minion(SeatId(1), plain("Brujah", 0), 4, true);
    e.state.seats[0].has_edge = true;
    let maso = put(&mut e, "Masochism", 0, Some(v));
    e.state.cards[maso.index()].counters = 2;
    let shard = put(&mut e, "Shard, London, The", 0, None);
    hand(&mut e, 0, &["Freak Drive"]);
    let req = drive(
        &mut e,
        move |e, c| {
            matches!(c, Choice::TakeAction { minion, action: zvtes::decision::ActionKind::Bleed, .. } if *minion == v)
                || (plays(e, c, 0, "Freak Drive")
                    && matches!(c, Choice::Play { actor: Some(x), .. } if *x == v))
        },
        |e, _| e.cost_terms().is_some() && e.cost_terms_source().is_none(),
    );
    let d = told(&e, &req);
    assert_eq!(
        d.about.as_ref().and_then(|a| a.detail.as_deref()),
        Some("cost_reductions")
    );
    let maso_opt = d
        .options
        .iter()
        .find(|o| o.key.card.as_ref().and_then(|c| c.id) == Some(card_id("Masochism")))
        .expect("Masochism cost reduction option");
    assert_eq!(maso_opt.effects.len(), 1);
    assert_eq!(
        maso_opt.effects[0].kind,
        zvtes_api::option::EffectKind::Cost
    );
    assert_eq!(maso_opt.effects[0].n, Some(-1));
    assert_eq!(maso_opt.effects[0].detail.as_deref(), Some("blood"));
    assert_eq!(text(maso_opt), "Masochism: -1 blood cost");

    let shard_opt = d
        .options
        .iter()
        .find(|o| o.key.card.as_ref().and_then(|c| c.id) == Some(card_id("Shard, London, The")))
        .expect("Shard, London, The cost reduction option");
    assert_eq!(shard_opt.effects.len(), 1);
    assert_eq!(
        shard_opt.effects[0].kind,
        zvtes_api::option::EffectKind::Cost
    );
    assert_eq!(shard_opt.effects[0].n, Some(-2));
    assert_eq!(shard_opt.effects[0].detail, None);
    assert_eq!(text(shard_opt), "The Shard, London: -2 cost");
    let _ = shard;
}

/// The effects `count_of` reads, and the rider effects `rider_payment`
/// reads.
fn counted(f: &E) -> bool {
    matches!(
        f,
        E::DrawThenBottom
            | E::BloodToTargetX
            | E::HandToBottomX
            | E::ActingControllerDiscardsAtRandom
            | E::MoveChosenBloodX
            | E::StealPoolFromControllerX
    )
}

fn per_counter(f: &E) -> bool {
    matches!(
        f,
        E::PoolOrBloodPerCounter
            | E::PoolOrRandomCardsPerCounter
            | E::PoolOrAshCardsPerCounter
            | E::BurnSelfUnlessPool(_)
    )
}

// Every count of an ability is of one effect `count_of` reads (none told
// by another card's reading), and every rider paid unit by unit is read
// by `rider_payment`.
#[test]
fn every_count_and_rider_payment_is_recognised() {
    let modes = DEFS
        .iter()
        .flat_map(|d| d.modes.iter().chain(d.abilities))
        .chain(VAMPIRES.iter().flat_map(|v| v.abilities.iter()));
    let mut counts = 0;
    for m in modes {
        if !matches!(m.terms, Some(Terms::Count { .. })) {
            continue;
        }
        counts += 1;
        let found: Vec<_> = m.effects.iter().filter(|f| counted(f)).collect();
        assert_eq!(found.len(), 1, "{:?}", m.effects);
        assert_eq!(describe::count_of(m).as_ref(), Some(found[0]));
    }
    assert!(counts >= 4, "{counts}");
    for v in VAMPIRES.iter() {
        let paid = v.riders.iter().flat_map(|r| r.effects).any(per_counter);
        assert!(!paid, "{}: a vampire's rider paid unit by unit", v.name);
    }
    let mut riders = 0;
    for d in DEFS.iter() {
        let found: Vec<_> = d
            .riders
            .iter()
            .flat_map(|r| r.effects)
            .filter(|f| per_counter(f))
            .collect();
        if found.is_empty() {
            continue;
        }
        riders += 1;
        assert_eq!(found.len(), 1, "{}: {found:?}", d.name);
        let mut e = Engine::bare(2);
        e.state.cards.push(CardInPlay::entering(
            find_library(d.name),
            CopyId::NONE,
            SeatId(0),
            None,
            0,
        ));
        assert_eq!(
            describe::rider_payment(&e, CardId(0)).as_ref(),
            Some(found[0]),
            "{}",
            d.name
        );
    }
    assert!(riders >= 5, "{riders}");
}

#[test]
fn every_play_and_referendum_term_has_explicit_detail_and_polarity() {
    use zvtes::cards::{RefEffect, Term};
    use zvtes_api::option::On;

    let modes = DEFS
        .iter()
        .flat_map(|d| d.modes.iter().chain(d.abilities))
        .chain(VAMPIRES.iter().flat_map(|v| v.abilities.iter()));
    let mut play_terms = 0;
    let mut ref_terms = 0;
    let mut alloc_refs = 0;
    for m in modes {
        if m.terms.is_some() {
            play_terms += 1;
            assert!(
                describe::play_term_detail(m).is_some(),
                "missing play_term_detail for {:?}",
                m.terms
            );
        }
        for eff in m.effects {
            if let E::CallReferendum(def) = eff {
                for (step, t) in def.terms.iter().enumerate() {
                    ref_terms += 1;
                    assert!(
                        describe::referendum_term_detail(*t, def.effect, step).is_some(),
                        "missing referendum_term_detail for ({t:?}, {:?}, step {step})",
                        def.effect
                    );
                    match t {
                        Term::Allocate { .. } => {
                            alloc_refs += 1;
                            assert!(
                                !describe::allocated_point_effects_for_ref(def.effect, false)
                                    .is_empty(),
                                "empty allocated_point_effects for {:?}",
                                def.effect
                            );
                        }
                        Term::AllocatePerChosenWithCards { .. } => {
                            alloc_refs += 1;
                            assert!(
                                !describe::allocated_point_effects_for_ref(def.effect, false)
                                    .is_empty(),
                                "empty seat allocated_point_effects for {:?}",
                                def.effect
                            );
                            assert!(
                                !describe::allocated_point_effects_for_ref(def.effect, true)
                                    .is_empty(),
                                "empty card allocated_point_effects for {:?}",
                                def.effect
                            );
                        }
                        _ => {}
                    }
                }
            }
        }
    }
    assert!(play_terms > 50, "{play_terms}");
    assert!(ref_terms > 20, "{ref_terms}");
    assert!(alloc_refs >= 5, "{alloc_refs}");

    let fist_pt =
        describe::allocated_point_effects_for_ref(RefEffect::BurnAllocatedChosenGains(1), false);
    assert_eq!(fist_pt.len(), 1);
    assert_eq!(
        (fist_pt[0].kind, fist_pt[0].n),
        (EffectKind::Pool, Some(-1))
    );
    let fist_chosen =
        describe::referendum_chosen_effects_for_ref(RefEffect::BurnAllocatedChosenGains(1), 3);
    assert_eq!(fist_chosen.len(), 1);
    assert_eq!(
        (fist_chosen[0].kind, fist_chosen[0].n, fist_chosen[0].on),
        (EffectKind::Pool, Some(1), Some(On::Chosen))
    );

    let parity_pt =
        describe::allocated_point_effects_for_ref(RefEffect::MoveAllocatedFromChosen, false);
    assert_eq!(parity_pt.len(), 1);
    assert_eq!(
        (parity_pt[0].kind, parity_pt[0].n),
        (EffectKind::Pool, Some(1))
    );
    let parity_chosen =
        describe::referendum_chosen_effects_for_ref(RefEffect::MoveAllocatedFromChosen, 3);
    assert_eq!(parity_chosen.len(), 1);
    assert_eq!(
        (
            parity_chosen[0].kind,
            parity_chosen[0].n,
            parity_chosen[0].on,
            parity_chosen[0].detail.as_deref()
        ),
        (
            EffectKind::Pool,
            Some(-3),
            Some(On::Chosen),
            Some("allocated")
        )
    );

    let screw = describe::referendum_chosen_effects_for_ref(
        RefEffect::BurnEachPlusChosen { each: 1, more: 1 },
        0,
    );
    assert_eq!(
        (screw[0].kind, screw[0].n, screw[0].on),
        (EffectKind::Pool, Some(-2), Some(On::Chosen))
    );

    let annex = DEFS
        .iter()
        .find(|d| d.name == "Storage Annex")
        .expect("Storage Annex");
    assert!(
        annex
            .abilities
            .iter()
            .any(|ab| describe::play_term_detail(ab) == Some("swap_with_stored")),
        "Storage Annex swap ability must emit swap_with_stored"
    );
}

#[test]
fn toreador_grand_ball_emits_slot_codes_across_both_steps() {
    use zvtes_api::ids::{OptionKind, Role};
    use zvtes_api::option::On;

    let mut e = game(2);
    e.add_minion(SeatId(0), plain("Toreador", 0), 4, false);
    e.add_minion(SeatId(0), plain("Toreador", 1), 4, false);
    e.add_minion(SeatId(0), plain("Toreador", 2), 4, false);
    e.add_minion(SeatId(1), plain("Ventrue", 0), 4, false);
    hand(&mut e, 0, &["Toreador Grand Ball"]);

    let req1 = drive(
        &mut e,
        |_, _| false,
        |e, req| {
            req.options
                .iter()
                .any(|c| plays(e, c, 0, "Toreador Grand Ball"))
        },
    );
    let d1 = told(&e, &req1);
    let gb_opt = d1
        .options
        .iter()
        .find(|o| o.key.kind == OptionKind::Play)
        .expect("Grand Ball play option");
    assert!(
        gb_opt.effects.iter().any(|ef| ef.kind == EffectKind::Lock
            && ef.on == Some(On::Target)
            && ef.clan.as_deref() == Some("toreador")),
        "step 1 missing lock clan effect: {:?}",
        gb_opt.effects
    );
    assert!(
        gb_opt.effects.iter().any(|ef| ef.kind == EffectKind::Role
            && ef.role == Some(Role::DoesNotUnlock)
            && ef.on == Some(On::Target)),
        "step 1 missing DoesNotUnlock role effect: {:?}",
        gb_opt.effects
    );

    e.choose(gb_opt.index as usize);
    let req2 = drive(&mut e, |_, _| false, |e, _| e.play_terms().is_some());
    let d2 = told(&e, &req2);
    assert_eq!(detail(&d2), Some("second_unblockable_non_bleed"));
    assert_eq!(
        d2.about.as_ref().and_then(|a| a.clan.as_deref()),
        Some("toreador")
    );
    assert!(
        d2.prompt
            .as_deref()
            .is_some_and(|p| p.contains("cannot be blocked")),
        "unexpected step 2 prompt: {:?}",
        d2.prompt
    );
}

#[test]
fn camarillas_iron_fist_emits_polarity_across_terms_and_polling() {
    use zvtes::decision::WindowLabel;
    use zvtes_api::option::On;

    let mut e = game(4);
    let prince = find_card("François Villon");
    e.add_minion(SeatId(0), prince, 10, false);
    e.add_minion(SeatId(1), plain("Ventrue", 0), 5, false);
    e.add_minion(SeatId(2), plain("Brujah", 0), 5, false);
    e.add_minion(SeatId(3), plain("Toreador", 0), 5, false);
    hand(&mut e, 0, &["Camarilla's Iron Fist"]);

    let req1 = drive(
        &mut e,
        |e, c| plays(e, c, 0, "Camarilla's Iron Fist"),
        |e, req| req.window == WindowLabel::ReferendumTerms && e.referendum().is_some(),
    );
    let d1 = told(&e, &req1);
    assert_eq!(detail(&d1), Some("gains_pool"));
    assert_eq!(d1.about.as_ref().and_then(|a| a.n), Some(1));
    assert!(
        d1.options
            .iter()
            .all(|o| o.effects.iter().any(|ef| ef.kind == EffectKind::Pool
                && ef.n == Some(1)
                && ef.on == Some(On::Chosen))),
        "step 1 options missing +1 pool effect: {:?}",
        d1.options
    );
    e.choose(0);

    let req2 = drive(
        &mut e,
        |_, _| false,
        |_, req| req.window == WindowLabel::ReferendumTerms,
    );
    let d2 = told(&e, &req2);
    assert_eq!(detail(&d2), Some("burn_allocated"));
    let live_pt = describe::allocated_point_effects(&e, false);
    assert_eq!(live_pt.len(), 1);
    assert_eq!(
        (live_pt[0].kind, live_pt[0].n),
        (EffectKind::Pool, Some(-1))
    );

    let req_poll = drive(
        &mut e,
        |_, c| matches!(c, Choice::AllocateTo { .. }),
        |_, req| req.window == WindowLabel::ReferendumPolling,
    );
    let d_poll = told(&e, &req_poll);
    let ref_view = d_poll.view.referendum.as_ref().expect("referendum view");
    assert_eq!(ref_view.terms.effects.len(), 1);
    assert_eq!(
        (
            ref_view.terms.effects[0].kind,
            ref_view.terms.effects[0].n,
            ref_view.terms.effects[0].on
        ),
        (EffectKind::Pool, Some(1), Some(On::Chosen))
    );
    assert!(!ref_view.terms.allocated.is_empty());
    for entry in &ref_view.terms.allocated {
        assert_eq!(entry.effects.len(), 1, "missing polarity on {entry:?}");
        assert_eq!(
            (entry.effects[0].kind, entry.effects[0].n),
            (EffectKind::Pool, Some(-1)),
            "expected burn (-1 pool) polarity on {entry:?}"
        );
    }
}

#[test]
fn louvre_paris_live_use_ability_options_are_distinct() {
    use zvtes_api::ids::OptionKind;
    use zvtes_api::option::On;

    let mut e = game(2);
    let prince = find_card("François Villon");
    e.add_minion(SeatId(0), prince, 10, false);
    let target_tor = e.add_minion(SeatId(1), plain("Toreador", 0), 5, false);
    e.add_minion(SeatId(1), plain("Ventrue", 0), 5, false);
    let louvre = put(&mut e, "Louvre, Paris, The", 0, None);

    let req = drive(
        &mut e,
        |_, _| false,
        |_, req| {
            req.seat == SeatId(0)
                && req.options.iter().any(|c| {
                    matches!(
                        c,
                        Choice::UseAbility {
                            source: AbilitySource::Card(id),
                            ability: 0,
                            ..
                        } if *id == louvre
                    )
                })
                && req.options.iter().any(|c| {
                    matches!(
                        c,
                        Choice::UseAbility {
                            source: AbilitySource::Card(id),
                            ability: 1,
                            ..
                        } if *id == louvre
                    )
                })
        },
    );
    let d = told(&e, &req);
    let ab0 = d
        .options
        .iter()
        .find(|o| {
            o.key.kind == OptionKind::UseAbility
                && o.key.ability == Some(0)
                && o.key.target.is_some()
        })
        .expect("ability 0 option");
    let ab1 = d
        .options
        .iter()
        .find(|o| {
            o.key.kind == OptionKind::UseAbility
                && o.key.ability == Some(1)
                && o.key.target == ab0.key.target
        })
        .expect("ability 1 option on same target");
    let _ = target_tor;
    for o in [ab0, ab1] {
        assert!(
            o.effects
                .iter()
                .any(|ef| ef.kind == EffectKind::Lock && ef.on == Some(On::Card) && ef.cost),
            "missing LockSelf cost: {:?}",
            o.effects
        );
        assert!(!o.apart.is_empty(), "empty apart on {o:?}");
        assert!(
            !text(o).contains("(ability "),
            "unexpected fallback label: {}",
            text(o)
        );
    }
    assert_ne!(ab0.effects, ab1.effects);
    assert_ne!(ab0.apart, ab1.apart);
    assert_ne!(text(ab0), text(ab1));
}

#[test]
fn card_as_played_hand_contract_countered_by_wash() {
    use zvtes::decision::WindowLabel;
    use zvtes_api::ids::{OptionKind, Window};
    use zvtes_api::view::Target as WireTarget;

    let mut e = game(2);
    let bh_card = find_card("Tariq, The Silent");
    let target_card = plain("Ventrue", 0);
    let _bh = e.add_minion(SeatId(0), bh_card, 6, false);
    let _target = e.add_minion(SeatId(1), target_card, 5, false);
    let hc_id = LIBRARY[find_library("Hand Contract") as usize].id;
    let wash_id = LIBRARY[find_library("Wash") as usize].id;
    e.state.seats[0].hand.push(find_library("Hand Contract"));
    e.state.seats[1].hand.push(find_library("Wash"));
    e.state.seats[0].library.push(find_library("Blood Doll"));
    e.state.seats[1].library.push(find_library("Blood Doll"));

    let req = drive(
        &mut e,
        |e, c| {
            plays(e, c, 0, "Hand Contract")
                && matches!(c, Choice::Play { target: Target::Minion(m), .. } if e.state.minions[m.index()].owner == SeatId(1))
                || matches!(c, Choice::ChooseMinion(_))
        },
        |_, req| req.seat == SeatId(1) && req.window == WindowLabel::CardAsPlayed,
    );
    let d = told(&e, &req);
    assert_eq!(d.window, Window::CardAsPlayed);
    assert_eq!(d.source.and_then(|c| c.id), Some(hc_id));
    assert!(d.source.and_then(|c| c.copy).is_some());
    assert!(
        d.options
            .iter()
            .any(|o| o.key.kind == OptionKind::Play
                && o.key.card.and_then(|c| c.id) == Some(wash_id)),
        "Wash must be offered: {:?}",
        d.options
    );
    let target_copy = d.view.seats[1].ready[0].card.copy.expect("target copy");
    let bh_copy = d.view.seats[0].ready[0].card.copy.expect("bh copy");
    let play = d.play.as_ref().expect("Decision.play on card_as_played");
    assert_eq!(play.seat, 0);
    assert_eq!(play.actor, None);
    assert_eq!(play.target, Some(WireTarget::Card { copy: target_copy }));
    assert_eq!(play.slot, None);
    assert_eq!(play.detail.as_deref(), Some("black_hand_vampire"));
    assert_eq!(play.minions, vec![bh_copy]);
    let prompt = d.prompt.as_deref().expect("English prompt");
    assert_eq!(
        prompt,
        format!(
            "Ann plays Hand Contract on {} (Black Hand vampire: {})",
            name(target_card),
            name(bh_card)
        )
    );
}

#[test]
fn card_as_played_villein_exposes_target_and_x_blood() {
    use zvtes::decision::WindowLabel;
    use zvtes_api::ids::Window;
    use zvtes_api::view::Target as WireTarget;

    let mut e = game(2);
    let vamp_card = plain("Ventrue", 0);
    let _v = e.add_minion(SeatId(0), vamp_card, 6, false);
    e.add_minion(SeatId(1), plain("Toreador", 0), 5, false);
    let villein_id = LIBRARY[find_library("Villein") as usize].id;
    e.state.seats[0].hand.push(find_library("Villein"));
    e.state.seats[1].hand.push(find_library("Wash"));
    e.state.seats[0].library.push(find_library("Blood Doll"));
    e.state.seats[1].library.push(find_library("Blood Doll"));

    let req = drive(
        &mut e,
        |e, c| plays(e, c, 0, "Villein") || matches!(c, Choice::SetX(4)),
        |_, req| req.seat == SeatId(1) && req.window == WindowLabel::CardAsPlayed,
    );
    let d = told(&e, &req);
    assert_eq!(d.window, Window::CardAsPlayed);
    assert_eq!(d.source.and_then(|c| c.id), Some(villein_id));
    let vamp_copy = d.view.seats[0].ready[0].card.copy.expect("vamp copy");
    let play = d.play.as_ref().expect("Decision.play");
    assert_eq!(play.seat, 0);
    assert_eq!(play.target, Some(WireTarget::Card { copy: vamp_copy }));
    assert_eq!(play.x, Some(4));
    assert_eq!(play.detail.as_deref(), Some("blood_range"));
    assert_eq!(
        d.prompt.as_deref(),
        Some(format!("Ann plays Villein on {} (4 blood)", name(vamp_card)).as_str())
    );
}

#[test]
fn card_as_played_exposes_disciplines_uncontrolled_slot_seat_and_card_targets() {
    use zvtes::decision::WindowLabel;
    use zvtes_api::option::SlotRef;
    use zvtes_api::view::Target as WireTarget;

    // Govern [DOM] on Seat 0's face-down uncontrolled vampire: Seat 1 sees
    // slot + [DOM] + actor, never the hidden card/copy.
    let mut e = game(2);
    let actor_card = find_card("Arika");
    let hidden_card = plain("Ventrue", 0);
    let arika = e.add_minion(SeatId(0), actor_card, 11, false);
    e.state.minions[arika.index()].gained_levels.push("dom");
    e.state.minions[arika.index()].gained_levels.push("dom");
    e.add_minion(SeatId(1), plain("Toreador", 0), 5, false);
    e.state.seats[0].uncontrolled.push(UncontrolledSlot {
        card: hidden_card,
        counters: 0,
        banished: None,
        copy: zvtes::copies::Untracked(CopyId::NONE),
    });
    e.state.seats[0]
        .hand
        .push(find_library("Govern the Unaligned"));
    e.state.seats[1]
        .hand
        .push(find_library("Direct Intervention"));
    e.state.seats[0].library.push(find_library("Blood Doll"));
    e.state.seats[1].library.push(find_library("Blood Doll"));

    let req = drive(
        &mut e,
        |e, c| plays(e, c, 0, "Govern the Unaligned") && matches!(c, Choice::Play { mode: 1, .. }),
        |_, req| req.seat == SeatId(1) && req.window == WindowLabel::CardAsPlayed,
    );
    let d = told(&e, &req);
    let actor_copy = d.view.seats[0].ready[0].card.copy.expect("actor copy");
    let play = d.play.as_ref().expect("Decision.play");
    assert_eq!(play.seat, 0);
    assert_eq!(play.actor, Some(actor_copy));
    assert_eq!(
        play.target, None,
        "must not leak face-down uncontrolled copy"
    );
    assert_eq!(play.slot, Some(SlotRef { seat: 0, slot: 0 }));
    let discs = &play.mode.as_ref().expect("mode").disciplines;
    assert_eq!(discs.len(), 1);
    assert_eq!(discs[0].discipline, "dom");
    assert!(discs[0].superior);
    let prompt = d.prompt.as_deref().expect("prompt");
    assert!(prompt.contains("Govern the Unaligned at superior [DOM]"));
    assert!(prompt.contains("Ann's uncontrolled vampire #1"));
    assert!(!prompt.contains(name(hidden_card)));

    // 2. Seat target: Curse of Nitocris targeting Seat 1, countered by Wash.
    let mut e2 = game(2);
    e2.add_minion(SeatId(0), plain("Ventrue", 0), 5, false);
    e2.add_minion(SeatId(1), plain("Toreador", 0), 5, false);
    e2.state.seats[0]
        .hand
        .push(find_library("Curse of Nitocris"));
    e2.state.seats[1].hand.push(find_library("Wash"));
    e2.state.seats[0].library.push(find_library("Blood Doll"));
    e2.state.seats[1].library.push(find_library("Blood Doll"));

    let req2 = drive(
        &mut e2,
        |e, c| {
            plays(e, c, 0, "Curse of Nitocris")
                && matches!(
                    c,
                    Choice::Play {
                        target: Target::Seat(SeatId(1)),
                        ..
                    }
                )
        },
        |_, req| req.seat == SeatId(1) && req.window == WindowLabel::CardAsPlayed,
    );
    let d2 = told(&e2, &req2);
    let play2 = d2.play.as_ref().expect("Decision.play");
    assert_eq!(play2.target, Some(WireTarget::Seat { seat: 1 }));
    assert_eq!(
        d2.prompt.as_deref(),
        Some("Ann plays Curse of Nitocris on Bob")
    );

    // Card-in-play target: Arson on Seat 1's location, Direct Intervention.
    let mut e3 = game(2);
    e3.add_minion(SeatId(0), plain("Ventrue", 0), 5, false);
    e3.add_minion(SeatId(1), plain("Toreador", 0), 5, false);
    let _loc = put(&mut e3, "Academic Hunting Ground", 1, None);
    e3.state.seats[0].hand.push(find_library("Arson"));
    e3.state.seats[1]
        .hand
        .push(find_library("Direct Intervention"));
    e3.state.seats[0].library.push(find_library("Blood Doll"));
    e3.state.seats[1].library.push(find_library("Blood Doll"));

    let req3 = drive(
        &mut e3,
        |e, c| plays(e, c, 0, "Arson"),
        |_, req| req.seat == SeatId(1) && req.window == WindowLabel::CardAsPlayed,
    );
    let d3 = told(&e3, &req3);
    let loc_copy = d3.view.seats[1].in_play[0].card.copy.expect("loc copy");
    let play3 = d3.play.as_ref().expect("Decision.play");
    assert_eq!(play3.target, Some(WireTarget::Card { copy: loc_copy }));
    assert!(
        d3.prompt
            .as_deref()
            .is_some_and(|p| p.contains("Arson") && p.contains("Academic Hunting Ground")),
        "prompt: {:?}",
        d3.prompt
    );
}

#[test]
fn card_as_played_disguised_weapon_hides_hand_named_equipment() {
    use zvtes::decision::WindowLabel;

    let mut e = game(2);
    let actor = e.add_minion(SeatId(0), find_card("Arika"), 11, false);
    e.state.minions[actor.index()].gained_levels.push("obf");
    e.add_minion(SeatId(1), plain("Toreador", 0), 5, false);
    e.state.seats[0].hand.push(find_library("Disguised Weapon"));
    e.state.seats[0].hand.push(find_library(".44 Magnum"));
    e.state.seats[1]
        .hand
        .push(find_library("Direct Intervention"));
    e.state.seats[0].library.push(find_library("Blood Doll"));
    e.state.seats[1].library.push(find_library("Blood Doll"));

    let req = drive(
        &mut e,
        |e, c| {
            matches!(
                c,
                Choice::TakeAction {
                    action: ActionKind::Bleed,
                    ..
                } | Choice::DeclareBlock { .. }
                    | Choice::EmployFromHand { .. }
            ) || plays(e, c, 0, "Disguised Weapon")
        },
        |_, req| req.seat == SeatId(1) && req.window == WindowLabel::CardAsPlayed,
    );
    let d = told(&e, &req);
    let play = d.play.as_ref().expect("Decision.play");
    assert_eq!(play.seat, 0);
    assert!(play.cards.is_empty(), "hidden hand weapon leaked: {play:?}");
    assert_eq!(play.detail, None);
    let prompt = d.prompt.as_deref().expect("prompt");
    assert!(prompt.contains("Disguised Weapon"), "prompt: {prompt}");
    assert!(
        !prompt.contains("Magnum"),
        "leaked weapon in prompt: {prompt}"
    );
}

#[test]
fn second_tradition_domain_duplicate_tag_modes_are_told_apart() {
    use zvtes::cards::Lasting;
    use zvtes::decision::WindowLabel;
    use zvtes::state::Expiry;

    let mut e = game(2);
    let actor = e.add_minion(SeatId(0), plain("Ventrue", 0), 4, false);
    e.add_minion(SeatId(0), plain("Ventrue", 0), 4, false);
    e.state.minions[actor.index()]
        .timed
        .push((Lasting::Stealth(1), Expiry::EndOfTurn, SeatId(0)));
    let anneke = e.add_minion(SeatId(1), find_card("Anneke"), 8, false);
    e.state.minions[anneke.index()].locked = true;
    e.state.seats[1].hand.push(find_library("Eyes of Argus"));
    e.state.seats[1]
        .hand
        .push(find_library("Second Tradition: Domain"));
    e.state.seats[0].library.push(find_library("Blood Doll"));
    e.state.seats[1].library.push(find_library("Blood Doll"));

    let eyes = find_library("Eyes of Argus");
    let second = find_library("Second Tradition: Domain");
    let req = drive(
        &mut e,
        |e, c| {
            matches!(
                c,
                Choice::TakeAction {
                    action: ActionKind::Bleed,
                    ..
                } | Choice::DeclareBlock { .. }
            ) || matches!(
                c,
                Choice::Play { card, mode: 1, .. } if e.playable_card(SeatId(1), *card) == eyes
            )
        },
        |e, req| {
            req.seat == SeatId(1)
                && req.window == WindowLabel::ActionBlock
                && req
                    .options
                    .iter()
                    .filter(|c| matches!(c, Choice::Play { card, .. } if e.playable_card(SeatId(1), *card) == second))
                    .count()
                    == 2
        },
    );
    let d = told(&e, &req);
    let secs: Vec<_> = d
        .options
        .iter()
        .filter(|o| {
            o.key.card.as_ref().and_then(|c| c.id)
                == Some(LIBRARY[find_library("Second Tradition: Domain") as usize].id)
        })
        .collect();
    assert_eq!(secs.len(), 2);
    let t0 = secs[0].text.as_deref().expect("text 0");
    let t1 = secs[1].text.as_deref().expect("text 1");
    assert_ne!(t0, t1, "duplicate Second Tradition labels: {t0}");
    assert_ne!(
        secs[0].key.mode.as_ref().map(|m| &m.apart),
        secs[1].key.mode.as_ref().map(|m| &m.apart)
    );
}
