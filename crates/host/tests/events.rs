//! The events a seat is told (docs/protocol.md §9), checked against the
//! views it is sent: each decision's view is the last one with the
//! events since applied (`reduce`); an action is told ended before the
//! next is announced, a combat begun, its strikes, then ended. Every copy
//! an event names is numbered; English only when the settings ask, and
//! then what `zvtes_text` renders from the event's data (the renderer's
//! oracle).

use std::collections::HashMap;

use zvtes_api::event::{Event, EventKind};
use zvtes_api::ids::{MinionKind, OptionKind};
use zvtes_api::option::EffectKind;
use zvtes_api::spec::Views;
use zvtes_api::view::{Card, TableView};
use zvtes_api::{Command, GameSpec, In, Message, Out, Player, SeatSpec, Settings};
use zvtes_host::{Bots, Clock, Game};
use zvtes_text::Names;

mod reduce;

/// The card a sweep names at a `name_card` decision (Precision, Sibyl's
/// Tongue): the library's first.
fn named(d: &zvtes_api::Decision) -> Option<u32> {
    (d.options.first()?.key.kind == OptionKind::NameCard).then(|| zvtes::library::LIBRARY[0].id)
}

/// The first seed a sweep plays (`HOST_SEED_FROM`, to look at one).
fn from() -> u32 {
    std::env::var("HOST_SEED_FROM").map_or(1, |s| s.parse().unwrap())
}

/// Seeds kept for a cause a deeper sweep met, each re-probed on its own as the
/// catalog changes (those at 40 or below play in the default sweep; a cause
/// whose cards the catalog no longer deals is in `PINNED`): Mask of a Thousand
/// Faces (58), Victor Pelletier's price (88), the strikes shown after an undo
/// (39), Spiritual Guidance's play from the ash heap (70); and the table kept
/// from the events: a vampire banished and back between two views (13), one
/// influenced into a contest (53), a unique ally or card put into one (23), a
/// contested minion's cards (51), a merge (40), a vampire moved within its
/// uncontrolled region (8), two Methuselahs ousted at once (238), a vampire's
/// excess drained in one (20), an action's intercept changed between two views
/// (8), a play canceled as it is announced (2074: Andrew Stuart), a cost
/// reduced by a lasting effect whose card is in the ash heap (831: Inner
/// Essence); and the causes a deeper sweep found missing: blood to an
/// uncontrolled vampire (375), a diablerie in a torpor block (409), Yawp
/// Court's yawp (426), a burn to prevent (113), a diseased vampire's paid
/// infernal unlock (2777), a searched ally paid once its cost reductions are
/// asked (376); and the view paths the events missed: an ally stolen for good
/// (499: Entrancement), Call the Great Beast become a vampire (196), an open
/// hand and cards into it (523), an advanced vampire merged before a view (40),
/// Anathema's pool (709); and an action its Methuselah's oust ended mid-way
/// (25), one whose referendum ended the game, its card out of limbo (19); and a
/// minion's title changed between two views (15); and a created vampire
/// banished with a card on it (78); and a neighbour's contest yielded (66: Mina
/// Grotius); and an action shown alike after another ended (22: a hunt again);
/// and a contested card on a minion taken (233), a combat the game's end cut
/// short (75); and the cards stored on an ally's card, numbered as cards (130),
/// a card in its own contest going out with its minion (593), a copy gone with
/// its ousted Methuselah: the card granting an action (908), and a target out
/// of play (4275: Harass), Unleash Hell's Fury blocking (3472); and an
/// after-combat gain (147: Imposing Phantasm); and a banished vampire sent to
/// its crypt (498: Kaymakli Nightmares), and one drawn back out face down
/// (2704).
const KEPT: [u32; 30] = [
    51, 53, 58, 66, 70, 75, 78, 88, 113, 130, 147, 196, 233, 238, 375, 376, 409, 426, 498, 499,
    523, 593, 709, 831, 908, 2074, 2704, 2777, 3472, 4275,
];

/// The sweep's seeds: `HOST_SEED_FROM` to `HOST_SEEDS` (40), the kept
/// ones past it, the pinned, the imbued and the two-player ones. Under
/// `ZVTEST_QUICK=1` (when `HOST_SEEDS`/`HOST_SEED_FROM` are unset), runs
/// a representative fast slice covering 4p, open-hand, imbued, and 2p.
fn seeds() -> Vec<u32> {
    if std::env::var_os("ZVTEST_QUICK").is_some()
        && std::env::var_os("HOST_SEEDS").is_none()
        && std::env::var_os("HOST_SEED_FROM").is_none()
    {
        return (1..=10)
            .chain([14])
            .chain(PINNED.iter().map(|&(s, _)| s))
            .chain(IMBUED.into_iter().take(2))
            .chain(TWO.take(20))
            .collect();
    }
    let to: u32 = std::env::var("HOST_SEEDS").map_or(40, |s| s.parse().unwrap());
    let kept = KEPT.into_iter().filter(|&s| s > to && from() == 1);
    let pinned = PINNED.iter().map(|&(s, _)| s).filter(|_| from() == 1);
    let imbued = IMBUED.into_iter().filter(|_| from() == 1);
    let two = TWO.filter(|_| from() == 1);
    (from()..=to)
        .chain(kept)
        .chain(pinned)
        .chain(imbued)
        .chain(two)
        .collect()
}

/// Seeds dealing every seat its catalog deck with the cards a kept cause needs
/// added (four of a library card, two of a vampire), for the causes whose cards
/// the catalog no longer deals: the cards stay, the decks they join reshuffle,
/// so each seed is re-probed as the catalog changes, as KEPT's. Past the swept
/// range (from 30001), in order: training counters (Web of Knives Recruit),
/// Assad Salhoum's blood as he blocks, Amelia's or Jason's after-combat burn,
/// Burning Touch's burn as its action is blocked, a Gehenna rider's pool burn
/// (Afifa, The Herald), a turn begun with its skip asked (First Tradition: The
/// Masquerade), an action in another's turn after an as-played window (Madness
/// Network), an acting vampire merged mid-action (Epiphany), a nameless ghoul
/// token (Absimiliard's Army), a vampire into its predator's control as it
/// enters and its contest on its owner's board (Parmenides), a lasting effect
/// on no minion entering and burned (Deploy the Hand), a banished vampire's
/// card back in play with the cards stored on it (Inceptor), Eye of Unforgiving
/// Heaven's pool, Heather Florent's Edge blood, The Capuchin back face down,
/// Charming Lobby in limbo until its action ends, another's card in an ousted
/// hand removed to its owner (Agaitas), a banished vampire influenced back into
/// a contest, a merged vampire's traits lost (Valerius Maior), a trophy in play
/// become a vampire (Trophy: Progeny), a path trait while contested, a
/// contested vampire's capacity (Dementation), a vote's copy gone with its
/// ousted Methuselah (Oxford University), a block attempt its action's end cut
/// short (Shadow Play), a rider fired as its bearer blocks and imbued into a
/// contest at once (Lock), Brigitte Gebauer's life, an open hand and cards into
/// it (Revelations, Owl Companion).
const PINNED: [(u32, &[&str]); 27] = [
    (30067, &["Web of Knives Recruit"]),
    (31003, &["Assad Salhoum"]),
    (
        32002,
        &["Amelia, The Blood Red Tears", "Jason, The World's Voice"],
    ),
    (33043, &["Burning Touch", "Lailah", "Langa", "Aredhel"]),
    (34001, &["Afifa, The Herald", "Thirst", "Blood Weakens"]),
    (
        35002,
        &[
            "First Tradition: The Masquerade",
            "Victor Pelletier",
            "Warmaksan",
        ],
    ),
    (36011, &["Madness Network", "Assad Salhoum"]),
    (37012, &["Epiphany", "Gengis", "Gengis (ADV)"]),
    (38001, &["Absimiliard's Army", "Thirst", "Blood Weakens"]),
    (39001, &["Parmenides"]),
    (40012, &["Deploy the Hand", "Fabrizia Contreraz"]),
    (41005, &["Inceptor", "Afifa, The Herald", "Banishment"]),
    (42073, &["Eye of Unforgiving Heaven", "Lailah"]),
    (43001, &["Heather Florent, The Opportunist"]),
    (45049, &["Capuchin, The"]),
    (
        46066,
        &[
            "Charming Lobby",
            "Kine Resources Contested",
            "Victor Pelletier",
            "Heather Florent, The Opportunist",
        ],
    ),
    (47017, &["Agaitas, The Scholar of Antiquities"]),
    (
        48011,
        &[
            "Lock",
            "François \"Warden\" Loehr",
            "Lupe \"Cabbie22\" Droin",
        ],
    ),
    (
        49001,
        &[
            "Valerius Maior, Hell's Fool",
            "Valerius Maior, Hell's Fool (ADV)",
        ],
    ),
    (50045, &["Trophy: Progeny", "Jayne Jonestown", "Banishment"]),
    (51001, &["Suwira", "Lika, The Purger"]),
    (54012, &["Dementation", "Suwira"]),
    (55754, &["Oxford University, England", "Ferraille"]),
    (
        56280,
        &[
            "Shadow Play",
            "Nocturn",
            "Claudia",
            "Aaron Duggan, Cameron's Toady",
        ],
    ),
    (
        58333,
        &[
            "Lock",
            "François \"Warden\" Loehr",
            "Lupe \"Cabbie22\" Droin",
        ],
    ),
    (64057, &["Brigitte Gebauer", "Alek König"]),
    (
        65006,
        &[
            "Revelations",
            "Isabel de Leon",
            "Veejay Vinod",
            "Zöe",
            "Martin Franckel",
        ],
    ),
];

/// `list` with `seed`'s pinned cards added.
fn pinned(seed: u32, mut list: zvtes_api::DeckList) -> zvtes_api::DeckList {
    let crypt = |name: &str| {
        zvtes_host::cards()
            .iter()
            .any(|(id, n)| n == name && zvtes::crypt::CRYPT.iter().any(|c| c.id == *id))
    };
    for (_, cards) in PINNED.iter().filter(|&&(s, _)| s == seed) {
        for &name in cards.iter() {
            *list.entry(name.to_string()).or_default() += if crypt(name) { 2 } else { 4 };
        }
    }
    list
}

/// Seeds whose seat after the human's plays the imbued: one
/// incapacitated, burned or recovering between two views.
const IMBUED: [u32; 4] = [1007, 1011, 1014, 1016];

/// Seeds played by two seats (VEKN's two-player variant, its suggested
/// lists), both the same list every other one: crypt cards contested in
/// play.
const TWO: std::ops::RangeInclusive<u32> = 2001..=2040;

fn host_trace() -> bool {
    static V: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
    *V.get_or_init(|| std::env::var_os("HOST_TRACE").is_some())
}

fn host_reduce() -> bool {
    static V: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
    *V.get_or_init(|| std::env::var_os("HOST_REDUCE").is_some())
}

/// A copy the viewer's numbering lacks, told by its sentinel (`u32::MAX`):
/// a seat reading it would look for a card that does not exist.
fn unnumbered(x: &serde_json::Value) -> bool {
    match x {
        serde_json::Value::Number(n) => n.as_u64() == Some(u32::MAX.into()),
        serde_json::Value::Object(o) => o.values().any(unnumbered),
        serde_json::Value::Array(a) => a.iter().any(unnumbered),
        _ => false,
    }
}

/// Every imbued, every power and conviction.
fn imbued() -> zvtes_api::DeckList {
    use zvtes::crypt::CRYPT;
    use zvtes::library::{CardType, LIBRARY};
    let crypt = CRYPT.iter().filter(|c| c.imbued).map(|c| (c.id, 1));
    let library = LIBRARY
        .iter()
        .filter(|c| {
            c.types
                .iter()
                .any(|t| matches!(t, CardType::Power | CardType::Conviction))
        })
        .map(|c| {
            (
                c.id,
                if c.types.contains(&CardType::Conviction) {
                    8
                } else {
                    3
                },
            )
        });
    crypt
        .chain(library)
        .map(|(id, n)| (id.to_string(), n))
        .collect()
}

struct NoBots;

impl Bots for NoBots {
    fn profiles(&self) -> Vec<String> {
        vec![]
    }
    fn make(
        &self,
        _: &str,
        _: u64,
    ) -> Option<(Box<dyn zvtes::agent::Agent>, zvtes_api::record::BotRecord)> {
        None
    }
}

struct Ticks(std::cell::Cell<u64>);

impl Clock for Ticks {
    fn now(&self) -> u64 {
        self.0.set(self.0.get() + 1);
        self.0.get()
    }
}

struct Rng(u64);

impl Rng {
    fn below(&mut self, n: usize) -> usize {
        self.0 = self
            .0
            .wrapping_mul(6364136223846793005)
            .wrapping_add(1442695040888963407);
        ((self.0 >> 33) as usize) % n
    }
}

/// The precon with the most political action cards.
fn political(decks: &[(String, zvtes_api::DeckList)]) -> usize {
    static INDEX: std::sync::OnceLock<usize> = std::sync::OnceLock::new();
    *INDEX.get_or_init(|| {
        use zvtes::library::{CardType, LIBRARY};
        let pol_ids: std::collections::HashSet<String> = LIBRARY
            .iter()
            .filter(|c| c.types.contains(&CardType::PoliticalAction))
            .map(|c| c.id.to_string())
            .collect();
        let politics = |list: &zvtes_api::DeckList| -> u32 {
            list.iter()
                .filter(|(id, _)| pol_ids.contains(id.as_str()))
                .map(|(_, &n)| n)
                .sum()
        };
        (0..decks.len())
            .max_by_key(|&i| politics(&decks[i].1))
            .unwrap()
    })
}

fn catalog() -> &'static [(String, zvtes_api::DeckList)] {
    static CATALOG: std::sync::OnceLock<Vec<(String, zvtes_api::DeckList)>> =
        std::sync::OnceLock::new();
    CATALOG.get_or_init(zvtes_host::catalog)
}

fn two_player_catalog() -> &'static [(String, zvtes_api::DeckList)] {
    static CATALOG: std::sync::OnceLock<Vec<(String, zvtes_api::DeckList)>> =
        std::sync::OnceLock::new();
    CATALOG.get_or_init(zvtes_host::two_player_catalog)
}

fn game(seed: u64, settings: Settings) -> Game {
    let n = if TWO.contains(&(seed as u32)) { 2 } else { 4 };
    // Two seats play VEKN's suggested lists, the variant's decks.
    let decks = match n {
        2 => two_player_catalog(),
        _ => catalog(),
    };
    let styles = ["aggro_bleed", "wall", "random"];
    let human = seed as usize % n;
    let spec = GameSpec {
        seed: Some(zvtes_api::format_seed(u128::from(seed))),
        time_limit: Some(40),
        spectator_delay: None,
        client: Some("tests".into()),
        bot_pool: None,
        seats: (0..n)
            .map(|i| {
                // Every other game, the human plays the most political
                // precon: referendums, their allocations and votes.
                let pick = if n == 2 && seed.is_multiple_of(2) {
                    seed as usize % decks.len()
                } else if i == human && seed.is_multiple_of(2) {
                    political(decks)
                } else {
                    (seed as usize + i * 5) % decks.len()
                };
                let (name, list) = if IMBUED.contains(&(seed as u32)) && i == (human + 1) % n {
                    ("Imbued".to_string(), imbued())
                } else {
                    decks[pick].clone()
                };
                SeatSpec {
                    name,
                    deck: pinned(seed as u32, list),
                    player: if i == human {
                        Player::Human {
                            settings: settings.clone(),
                        }
                    } else {
                        Player::Bot {
                            profile: styles[(seed as usize + i) % 3].into(),
                        }
                    },
                }
            })
            .collect(),
    };
    Game::new(
        format!("g{seed}"),
        spec,
        &NoBots,
        Box::new(Ticks(Default::default())),
    )
    .unwrap()
}

/// What the events told since the last view.
struct Stream {
    seed: u32,
    text: bool,
    /// A combat told begun, not yet told ended; unknown after an undo.
    in_combat: Option<bool>,
    told: usize,
    /// The plays told resolved and canceled.
    played: [usize; 2],
    /// The bleeds told started or ended, each with its target.
    bleeds: usize,
    /// Views showing a minion contested in play (two seats).
    contested: usize,
    texts: usize,
    names: Names<'static>,
    /// Each decision's view as first sent, and the decision an undo
    /// asks again: its view must be the same.
    asked: HashMap<u64, TableView>,
    again: Option<u64>,
    reasked: usize,
    /// Decisions an undo went back to that were never asked.
    unasked: Vec<u64>,
    /// The legacy lines the renderer told otherwise: (legacy, rendered).
    misses: Vec<(String, String)>,
    /// Each minion's `numbered`, as the views and its entering or leaving
    /// play told it (forgotten at an undo: it takes back those given
    /// since).
    name_numbers: HashMap<u32, Option<u8>>,
    /// The action told announced and not yet ended (seat, acting), by the
    /// events alone; unknown after an undo, until a view shows the table.
    open: Option<Option<(u8, u32)>>,
    /// The seat of the last decision, until the action it announced or
    /// the next turn.
    decided: Option<u8>,
    /// Actions announced and ended within one message, and announced with
    /// no decision before (a forced action).
    within: usize,
    undecided: usize,
    started: bool,
    /// The turn's active seat, as its `turn` told it.
    active: Option<u8>,
    /// The acting minion of the action ended last, until the next one,
    /// decision or turn: none of its effects told after its end.
    closed: Option<Closed>,
    /// Pool and blood events, each with its cause.
    caused: usize,
    /// The source and purpose each decision asked was told with.
    sources: HashMap<
        u64,
        (
            Option<zvtes_api::option::CardRef>,
            Option<zvtes_api::ids::Purpose>,
        ),
    >,
    /// Markers the views showed, and combats a decision's view did.
    markers: usize,
    combats: usize,
    /// Cards told moving, among them as backs, and within an uncontrolled
    /// region (a reshuffle).
    moved: [usize; 3],
    /// Each copy's KRCG id, as the messages first showed it: an undo
    /// forgets none (a number never names another card).
    faces: HashMap<u32, u64>,
    /// Messages seen; each copy's first message; each decision's message,
    /// as last asked (what an undo to it restores); the copies first sent
    /// after a decision an undo went back to, never sent again (§3: never
    /// given twice).
    seq: usize,
    born: HashMap<u32, usize>,
    asked_at: HashMap<u64, usize>,
    dead: std::collections::HashSet<u32>,
    /// The viewing seat, and the copies told played into limbo (since an
    /// undo).
    viewer: Option<u8>,
    played_in: std::collections::HashSet<u32>,
    /// The phase the events told last (a turn's: its unlock phase) and
    /// the transfers left (unknown after an undo).
    phase: Option<zvtes_api::ids::Phase>,
    transfers: Option<u8>,
    /// The last decision's view.
    prev: Option<TableView>,
    /// The table kept from the events since the last decision's view
    /// (none after an undo, until a view shows the table), the paths it
    /// missed with an example, and the places in another order.
    table: Option<reduce::Table>,
    unreduced: std::collections::BTreeMap<String, (usize, String)>,
    unordered: std::collections::BTreeMap<&'static str, usize>,
    reduced: usize,
    /// Cards told moving into a hand open to the viewer (`Table::into_open`).
    into_open: usize,
    /// Discard-phase discard-and-replace steps checked: [opponent, active].
    discard_replaces: [usize; 2],
    /// Per kind of state, its changes between two decisions' views.
    changes: std::collections::BTreeMap<&'static str, usize>,
    /// Scene-end `Events` frames carrying a `TableView`: [action, combat,
    /// referendum].
    scene_cuts: [usize; 3],
    /// A `views: steps` scene-end `Events` frame omitted its `TableView` and
    /// must be followed immediately by `Decision` or `Over`.
    expect_view_next: bool,
}

/// The action ended last: its seat, acting minion and card's copy.
#[derive(Clone, Copy)]
struct Closed {
    seat: u8,
    acting: u32,
    card: Option<u32>,
}

/// An option names no copy the viewer has not seen (`u32::MAX`), in its
/// key, effects or user: an uncontrolled vampire by its `slot`, its copy
/// only to who sees it.
fn sees_its_copies(o: &zvtes_api::option::OptionView) -> bool {
    use zvtes_api::option::User;
    use zvtes_api::view::Target;
    let k = &o.key;
    let copies = [
        k.actor,
        k.minion,
        k.card.as_ref().and_then(|c| c.copy),
        k.card.as_ref().and_then(|c| c.from),
        match k.target {
            Some(Target::Card { copy }) => Some(copy),
            _ => None,
        },
        match o.user {
            Some(User::Minion { copy }) => Some(copy),
            _ => None,
        },
    ];
    copies
        .into_iter()
        .chain(o.effects.iter().map(|e| e.copy))
        .all(|c| c != Some(u32::MAX))
}

/// A slot the view shows as a back: the option names no card or copy of
/// it.
fn keeps_backs(o: &zvtes_api::option::OptionView, v: &TableView) -> bool {
    let Some(r) = o.key.slot else {
        return true;
    };
    let back = v
        .seats
        .iter()
        .find(|s| s.seat == r.seat)
        .and_then(|s| s.uncontrolled.get(r.slot as usize))
        .is_none_or(|u| u.card.id.is_none());
    !back || (o.key.card.is_none() && o.key.target.is_none())
}

fn numbered(c: &Card) -> bool {
    c.copy.is_some() && c.id.is_some() && c.nth.is_some()
}

impl Stream {
    /// A pool or blood event's cause: there; and another seat's pool or
    /// another minion's blood the action ended just before moved (a
    /// bleed's, by its acting minion or its card) is told within it, not
    /// after (the acting minion's own riders may follow on itself: César
    /// Holfield's minion phase end).
    fn cause(&mut self, cause: Option<&zvtes_api::event::Cause>, e: &Event) {
        let seed = self.seed;
        let c = cause.unwrap_or_else(|| panic!("seed {seed}: no cause: {e:?}"));
        use zvtes_api::event::{CauseKind, CauseRule as R};
        let (pool, delta) = match e.kind {
            EventKind::Pool { delta, .. } => (true, delta),
            EventKind::Blood { delta, .. } => (false, delta),
            _ => unreachable!("a pool or blood event"),
        };
        // A cost is paid, never gained.
        assert!(
            !(c.kind == CauseKind::Cost && delta > 0),
            "seed {seed}: a cost gained: {e:?}"
        );
        // A rule moves what it can: a transfer 1 of the active seat's pool
        // (to an uncontrolled vampire, or back), combat blood (damage, a
        // strike stealing it), a disease or capacity blood lost, the Edge's
        // pool gained, a vote's price pool.
        let fits = match c.rule {
            None => c.card.is_some(),
            Some(R::Transfer) => {
                let active = |s: u8| self.active.is_none_or(|a| a == s);
                pool && delta.abs() == 1
                    && matches!(e.kind, EventKind::Pool { seat, .. } if active(seat))
            }
            Some(R::Strikes) => !pool,
            Some(R::Disease | R::Capacity) => !pool && delta < 0,
            Some(R::Edge) => pool && delta > 0,
            Some(R::Vote) => pool && delta < 0,
            Some(R::Oust | R::Withdrawal) => pool,
            Some(R::Contest) => delta < 0,
            Some(R::Diablerie) => true,
            Some(R::Unknown) => false,
        };
        assert!(fits, "seed {seed}: a cause that cannot be: {e:?}");
        if let Some(a) = self.closed {
            let by = c.card.as_ref().and_then(|c| c.copy);
            let of_action = by.is_some() && (by == Some(a.acting) || by == a.card);
            let other = match e.kind {
                EventKind::Pool { seat, .. } => seat != a.seat,
                EventKind::Blood { minion, .. } => minion != a.acting,
                _ => false,
            };
            assert!(
                !(c.kind == CauseKind::Effect && of_action && other),
                "seed {seed}: told after its action: {e:?}"
            );
        }
        self.caused += 1;
    }

    fn event(&mut self, e: &Event) {
        let seed = self.seed;
        if let EventKind::Decided {
            seat,
            choice,
            source,
            purpose,
            decision,
            window,
            ..
        } = &e.kind
        {
            // Another seat's answer in the card's as-played window comes
            // between the play and its action (Madness Network's action in
            // another's turn: seed 944).
            if *window != zvtes_api::ids::Window::CardAsPlayed {
                self.decided = Some(*seat);
            }
            assert!(sees_its_copies(choice), "seed {seed}: {e:?}");
            assert!(
                source.as_ref().and_then(|c| c.copy) != Some(u32::MAX),
                "seed {seed}: {e:?}"
            );
            // An uncontrolled vampire named only as the viewer has seen
            // it (a transfer's target, a slot choice's card, a play's).
            if choice.key.slot.is_some() {
                use zvtes_api::view::Target;
                let named = match choice.key.target {
                    Some(Target::Card { copy }) => Some(copy),
                    _ => None,
                };
                let card = (choice.key.kind == OptionKind::Slot)
                    .then_some(choice.key.card.as_ref())
                    .flatten();
                assert!(
                    named.is_none_or(|c| self.names.knows(c))
                        && card.is_none_or(|c| c.copy.is_some_and(|c| self.names.knows(c))),
                    "seed {seed}: a face down vampire named: {e:?}"
                );
            }
            // As the decision told its seat.
            if let Some(told) = self.sources.remove(decision) {
                assert_eq!(told, (*source, *purpose), "seed {seed}: {e:?}");
            }
        }
        let decided = self.decided;
        self.told += 1;
        // An acting minion named before it acts: in a view, or entering
        // play first (a vampire created and hunting in one run).
        if let EventKind::ActionStarts { acting, .. } = &e.kind {
            assert!(
                self.names.is_minion(acting),
                "seed {seed}: acting before entering play: {e:?}"
            );
        }
        self.names.hear(&e.kind);
        if let Some(t) = &mut self.table {
            t.apply(&e.kind);
        }
        if std::env::var_os("HOST_TRACE").is_some() {
            eprintln!("event {seed} {:?} {:?}", e.kind, e.text);
        }
        if let Some(t) = &e.text {
            assert!(self.text, "seed {seed}: text unasked: {e:?}");
            assert!(!t.is_empty(), "seed {seed}");
            self.texts += 1;
            let rendered = match e.kind {
                // Its option's line (`zvtes_text::option`).
                EventKind::Decided { .. } => t.clone(),
                _ => zvtes_text::event(&e.kind, &self.names).unwrap_or_default(),
            };
            if &rendered != t {
                self.misses.push((t.clone(), rendered));
            }
        }
        // A minion entering or leaving play, or acting: its name's number
        // as the views give it (docs/protocol.md §3), a ghoul token's none.
        if let EventKind::EntersPlay {
            card,
            minion: Some(kind),
            ..
        }
        | EventKind::LeavesPlay {
            card,
            minion: Some(kind),
            ..
        }
        | EventKind::ActionStarts {
            acting: card,
            minion: kind,
            ..
        }
        | EventKind::ActingChanges {
            acting: card,
            minion: kind,
            ..
        } = &e.kind
        {
            if let Some(c) = card.copy {
                if *kind == MinionKind::Token {
                    assert_eq!(card.numbered, None, "seed {seed}: a token numbered");
                }
                self.number(c, card.numbered, "an event");
            }
        }
        // A play finished: the card played numbered for the viewer, each
        // minion or card its effects name too.
        match &e.kind {
            EventKind::Resolved { card, effects, .. } => {
                assert!(card.copy.is_some(), "seed {seed}: {e:?}");
                // Its copy told as it was played (docs/protocol.md §9).
                let c = card.copy.unwrap_or_default();
                assert!(
                    self.played_in.contains(&c),
                    "seed {seed}: played untold: {e:?}"
                );
                // What it moves at once told by its events, not twice.
                use zvtes_api::option::EffectKind as K;
                assert!(
                    !effects
                        .iter()
                        .any(|f| f.when.is_none() && matches!(f.kind, K::Pool | K::Blood | K::Life)),
                    "seed {seed}: told twice: {e:?}"
                );
                for c in effects.iter().filter_map(|f| f.copy) {
                    assert_ne!(c, u32::MAX, "seed {seed}: an unnumbered copy: {e:?}");
                }
                self.played[0] += 1;
            }
            EventKind::Canceled { card, .. } => {
                assert!(card.copy.is_some(), "seed {seed}: {e:?}");
                let c = card.copy.unwrap_or_default();
                assert!(
                    self.played_in.contains(&c),
                    "seed {seed}: played untold: {e:?}"
                );
                self.played[1] += 1;
            }
            _ => {}
        }
        // Bleed targets and directed_seats: ascending, unique, never including
        // the acting seat (docs/protocol.md §9).
        if let EventKind::ActionStarts { seat, action, .. }
        | EventKind::ActionBlocked { seat, action, .. }
        | EventKind::ActionEnds { seat, action, .. } = &e.kind
        {
            assert!(
                action.directed_seats.windows(2).all(|w| w[0] < w[1]),
                "seed {seed}: directed_seats not strictly ascending: {e:?}"
            );
            assert!(
                !action.directed_seats.contains(seat),
                "seed {seed}: action directed at acting seat {seat}: {e:?}"
            );
            match action.kind {
                zvtes_api::ids::ActionKind::Bleed => {
                    let Some(zvtes_api::view::Target::Seat { seat: target }) = action.target else {
                        panic!("seed {seed}: a bleed told without its target: {e:?}");
                    };
                    assert_eq!(
                        action.directed_seats,
                        vec![target],
                        "seed {seed}: bleed directed_seats disagrees with target: {e:?}"
                    );
                    self.bleeds += 1;
                }
                zvtes_api::ids::ActionKind::Hunt | zvtes_api::ids::ActionKind::Political => {
                    assert!(
                        action.directed_seats.is_empty(),
                        "seed {seed}: undirected action has non-empty directed_seats: {e:?}"
                    );
                }
                _ => {}
            }
        }
        if let EventKind::ActionState { action } = &e.kind {
            assert!(
                action.directed_seats.windows(2).all(|w| w[0] < w[1]),
                "seed {seed}: ActionView.directed_seats not strictly ascending: {e:?}"
            );
            assert!(
                !action.directed_seats.contains(&action.seat),
                "seed {seed}: ActionView directed at acting seat: {e:?}"
            );
            if action.kind == zvtes_api::ids::ActionKind::Bleed {
                assert_eq!(
                    action.directed_seats,
                    action.bleed_target.into_iter().collect::<Vec<_>>(),
                    "seed {seed}: ActionView bleed directed_seats disagrees with bleed_target: {e:?}"
                );
            }
        }
        let copy = |c: u32| assert_ne!(c, u32::MAX, "seed {seed}: an unnumbered minion: {e:?}");
        match &e.kind {
            EventKind::Turn { active, .. } => {
                self.active = Some(*active);
                self.closed = None;
                self.decided = None;
                self.phase = Some(zvtes_api::ids::Phase::Unlock);
                self.transfers = None;
            }
            // A phase begun: a new one, the game's end its `over` message.
            EventKind::Phase { phase } => {
                assert_ne!(*phase, zvtes_api::ids::Phase::Over, "seed {seed}: {e:?}");
                assert_ne!(self.phase, Some(*phase), "seed {seed}: told again: {e:?}");
                self.phase = Some(*phase);
                self.transfers = None;
            }
            // A card as the viewer may know it: a back where neither place
            // shows it (a library, a crypt, another's face-down vampires),
            // its face where one plainly does.
            EventKind::CardMoves { card, from, to, .. } => {
                use zvtes_api::ids::Zone as Z;
                self.moved[0] += 1;
                self.moved[1] += usize::from(card.id.is_none());
                let region = from.zone == Z::Uncontrolled && to.zone == Z::Uncontrolled;
                self.moved[2] += usize::from(region && from.seat == to.seat);
                let v = self.viewer;
                let hidden =
                    |r: &zvtes_api::event::ZoneRef| matches!(r.zone, Z::Library | Z::Crypt);
                let shown = |r: &zvtes_api::event::ZoneRef| match r.zone {
                    Z::AshHeap | Z::Removed | Z::Limbo | Z::InPlay | Z::Ready | Z::Torpor => true,
                    Z::Hand | Z::Uncontrolled => Some(r.seat) == v,
                    _ => false,
                };
                if hidden(from) && hidden(to) {
                    assert!(
                        card.id.is_none() && card.copy.is_none(),
                        "seed {seed}: {e:?}"
                    );
                }
                if shown(from) || shown(to) {
                    assert!(card.id.is_some(), "seed {seed}: a face withheld: {e:?}");
                }
                if to.zone == Z::Limbo {
                    self.played_in
                        .insert(card.copy.expect("a card into limbo numbered"));
                }
                // The acting vampire merged mid-action (Epiphany: seed
                // 417): its base card onto the advanced one, the minion
                // that one's from now on.
                if let (Some(Some((s, a))), Some(on), true) =
                    (self.open, to.on, card.crypt && from.zone == Z::Ready)
                {
                    if card.copy == Some(a) && to.zone == Z::Ready {
                        self.open = Some(Some((s, on)));
                    }
                }
            }
            // At each change: never the same twice in a row.
            EventKind::Transfers { left } => {
                assert_ne!(
                    self.transfers,
                    Some(*left),
                    "seed {seed}: told again: {e:?}"
                );
                self.transfers = Some(*left);
            }
            // An uncontrolled vampire's counters: a transfer, or a card.
            EventKind::Counters {
                slot: Some(_),
                cause,
                ..
            } => {
                assert!(cause.is_some(), "seed {seed}: no cause: {e:?}");
            }
            EventKind::Decided { .. } => self.closed = None,
            EventKind::Undone { to, .. } => {
                self.again = Some(*to);
                // Back in another turn, perhaps: the next view tells it.
                self.active = None;
                self.sources.clear();
                self.open = None;
                self.in_combat = None;
                self.name_numbers.clear();
                self.prev = None;
                self.table = None;
                self.phase = None;
                self.transfers = None;
                self.played_in.clear();
            }
            EventKind::CombatBegins { minions } => {
                minions.iter().for_each(|&m| copy(m));
                assert_ne!(self.in_combat, Some(true), "seed {seed}: begun twice");
                self.in_combat = Some(true);
            }
            EventKind::Strikes { sides, .. } => {
                sides.iter().for_each(|s| copy(s.minion));
                for s in sides {
                    assert!(
                        s.strike_damage <= s.damage,
                        "seed {seed}: a strike's share beyond the damage: {s:?}"
                    );
                }
                assert_ne!(
                    self.in_combat,
                    Some(false),
                    "seed {seed}: strikes out of combat"
                );
            }
            EventKind::StrikeDeclared { minion, .. } => {
                copy(*minion);
                assert_ne!(
                    self.in_combat,
                    Some(false),
                    "seed {seed}: a strike out of combat"
                );
            }
            EventKind::CombatEnds => {
                assert_ne!(
                    self.in_combat,
                    Some(false),
                    "seed {seed}: an untold combat ended"
                );
                self.in_combat = Some(false);
            }
            EventKind::ActionStarts { seat, acting, .. } => {
                let acting = &acting.copy.expect("the acting minion's copy");
                copy(*acting);
                // A forced action (no decision of its seat before it: a
                // hunt) is the active Methuselah's: told after its turn's
                // `turn`. One decided may be another's (a minion phase a
                // card grants).
                if let (Some(active), true) = (self.active, decided != Some(*seat)) {
                    assert_eq!(active, *seat, "seed {seed}: forced before its turn: {e:?}");
                }
                self.closed = None;
                if let Some(open) = self.open {
                    assert_eq!(open, None, "seed {seed}: announced while one is open");
                }
                self.open = Some(Some((*seat, *acting)));
                self.undecided += usize::from(decided != Some(*seat));
                self.decided = None;
                self.started = true;
            }
            // Another minion now acting: within an action of its seat.
            EventKind::ActingChanges { seat, acting, .. } => {
                let acting = acting.copy.expect("the acting minion's copy");
                copy(acting);
                if let Some(open) = self.open {
                    let Some((s, _)) = open else {
                        panic!("seed {seed}: acting changes with no action");
                    };
                    assert_eq!(s, *seat, "seed {seed}: another seat's action");
                    self.open = Some(Some((s, acting)));
                }
            }
            EventKind::ActionEnds {
                seat,
                acting,
                blocker,
                action,
                ..
            } => {
                copy(*acting);
                blocker.iter().for_each(|&m| copy(m));
                if let Some(open) = self.open {
                    assert_eq!(
                        open,
                        Some((*seat, *acting)),
                        "seed {seed}: ended unannounced"
                    );
                }
                self.open = Some(None);
                self.closed = Some(Closed {
                    seat: *seat,
                    acting: *acting,
                    card: action.card.as_ref().and_then(|c| c.copy),
                });
                self.within += usize::from(self.started);
            }
            EventKind::ReferendumEnds { action, .. } => {
                // A political action's referendum ends within it.
                if let (Some(open), Some(_)) = (self.open, action) {
                    assert!(
                        open.is_some(),
                        "seed {seed}: a referendum ended after its action"
                    );
                }
            }
            EventKind::Pool { cause, .. } => self.cause(cause.as_ref(), e),
            EventKind::Blood { minion, cause, .. } => {
                copy(*minion);
                self.cause(cause.as_ref(), e);
            }
            EventKind::Torpor { minion, .. } => copy(*minion),
            EventKind::EntersPlay {
                card, on, effect, ..
            }
            | EventKind::Moves { card, on, effect } => {
                assert!(numbered(card) != *effect, "seed {seed}: {e:?}");
                on.iter().for_each(|&m| copy(m));
            }
            EventKind::LeavesPlay { card, effect, .. } => {
                assert!(numbered(card) != *effect, "seed {seed}: {e:?}");
            }
            EventKind::BlockFails { minion } => {
                copy(*minion);
                if let Some(open) = self.open {
                    assert!(
                        open.is_some(),
                        "seed {seed}: a block failed after its action"
                    );
                }
            }
            EventKind::ActionBlocked {
                seat,
                acting,
                blocker,
                joint_blocker,
                ..
            } => {
                copy(*acting);
                copy(*blocker);
                joint_blocker.iter().for_each(|&j| copy(j));
                if let Some(open) = self.open {
                    assert_eq!(
                        open,
                        Some((*seat, *acting)),
                        "seed {seed}: action_blocked outside its open action: {e:?}"
                    );
                }
                assert_ne!(
                    self.in_combat,
                    Some(true),
                    "seed {seed}: action_blocked during combat: {e:?}"
                );
            }
            _ => {}
        }
    }

    /// `c`'s name number, `n`, as one message tells it: the same as every
    /// other told it since the last undo.
    fn number(&mut self, c: u32, n: Option<u8>, what: &str) {
        let seed = self.seed;
        let was = *self.name_numbers.entry(c).or_insert(n);
        assert_eq!(was, n, "seed {seed}: {c}'s number in {what}");
    }

    fn view(&mut self, v: &TableView, at: &str) {
        let seed = self.seed;
        self.viewer = v.viewer;
        let in_play = |m: &zvtes_api::view::MinionView| {
            m.markers
                .iter()
                .any(|k| k.kind == zvtes_api::ids::MarkerKind::Contested)
        };
        if v.seats.iter().flat_map(|s| &s.ready).any(in_play) {
            self.contested += 1;
        }
        // A card in limbo at the first view, or the view an undo goes back
        // to, was played before (the events since tell the rest).
        if self.prev.is_none() {
            let limbo = v.seats.iter().flat_map(|s| &s.limbo).filter_map(|c| c.copy);
            self.played_in.extend(limbo);
        }
        self.names.see(v);
        // Minions of one name told apart, each as told before.
        let mut names: Vec<(&str, Option<u8>)> = Vec::new();
        for m in v.seats.iter().flat_map(|s| s.minions()) {
            if let Some(c) = m.card.copy {
                self.number(c, m.card.numbered, at);
            }
            if m.kind == MinionKind::Token {
                continue;
            }
            let n = (m.name.as_str(), m.card.numbered);
            assert!(!names.contains(&n), "seed {seed} {at}: two {n:?}");
            names.push(n);
        }
        // A combat's strikes in English exactly when the settings ask.
        for s in v
            .combat
            .iter()
            .flat_map(|c| &c.sides)
            .filter_map(|s| s.strike.as_ref())
        {
            let want = self
                .text
                .then(|| zvtes_text::strike_declared(s, &self.names));
            assert_eq!(s.text, want, "seed {seed} {at}: a strike's text");
        }
        // Markers in English likewise, from their data.
        for k in v
            .seats
            .iter()
            .flat_map(|s| s.minions())
            .flat_map(|m| &m.markers)
        {
            let want = self.text.then(|| zvtes_text::marker(k, &self.names));
            assert_eq!(k.text, want, "seed {seed} {at}: a marker's text");
            self.markers += 1;
        }
        self.shows(v, at);
        if at.starts_with("decision") && v.combat.is_some() {
            self.combats += 1;
        }
        // The kinds of state a view changed, each told (`reduce`).
        if let Some(p) = self.prev.take() {
            record_changes(&p, v, &mut self.changes);
        }
        self.prev = Some(v.clone());
    }

    /// The table the events kept since the last decision's view is this
    /// one (`over`'s: the phase over); then this view is the table.
    fn reduce(&mut self, v: &TableView, at: &str, over: bool) {
        if host_trace() {
            eprintln!("view {} {at}", self.seed);
        }
        let mut open = Default::default();
        if let Some(mut t) = self.table.take() {
            if over {
                t.v.phase = zvtes_api::ids::Phase::Over;
                t.v.transfers = None;
            }
            let missed = reduce::check(&mut t.v, v, &mut self.unordered);
            self.reduced += 1;
            self.into_open += t.into_open;
            for (path, example) in missed {
                if host_reduce() {
                    eprintln!("seed {} {at}: {path}: {example}", self.seed);
                }
                let e = self.unreduced.entry(path).or_insert((0, String::new()));
                e.0 += 1;
                if e.1.is_empty() {
                    e.1 = format!("seed {} {at}: {example}", self.seed);
                }
            }
            open = t.open;
        }
        self.table = Some(reduce::Table::new(v.clone(), &open));
    }

    /// The view shows the action the events told under way, if any.
    fn shows(&mut self, v: &TableView, at: &str) {
        let action = v.action.as_ref().map(|a| (a.seat, a.acting));
        if let Some(open) = self.open {
            assert_eq!(open, action, "seed {} {at}: the action told", self.seed);
        }
        self.open = Some(action);
    }

    /// Every card `x` names by its copy and id (a view's card, an
    /// option's or an event's): the card its copy first named.
    fn faces(&mut self, val: &serde_json::Value) {
        fn walk(x: &serde_json::Value, out: &mut Vec<(u64, u64)>) {
            match x {
                serde_json::Value::Object(o) => {
                    if let (Some(c), Some(id)) = (
                        o.get("copy").and_then(|c| c.as_u64()),
                        o.get("id").and_then(|c| c.as_u64()),
                    ) {
                        out.push((c, id));
                    }
                    o.values().for_each(|x| walk(x, out));
                }
                serde_json::Value::Array(a) => a.iter().for_each(|x| walk(x, out)),
                _ => {}
            }
        }
        let mut cards = Vec::new();
        walk(val, &mut cards);
        for (c, id) in cards {
            let c = c as u32;
            let was = *self.faces.entry(c).or_insert(id);
            assert_eq!(was, id, "seed {}: copy {c} names another card", self.seed);
            assert!(
                !self.dead.contains(&c),
                "seed {}: copy {c} given again",
                self.seed
            );
            self.born.entry(c).or_insert(self.seq);
        }
    }

    fn see(&mut self, outs: &[Out]) {
        for o in outs {
            self.seq += 1;
            if let Message::Events { events, .. } = &o.message {
                for e in events {
                    if let EventKind::Undone { to, .. } = e.kind {
                        if let Some(&at) = self.asked_at.get(&to) {
                            let since = self.born.iter().filter(|&(_, &b)| b > at);
                            self.dead.extend(since.map(|(&c, _)| c));
                        }
                    }
                }
            }
            if let Message::Decision(d) = &o.message {
                self.asked_at.insert(d.decision, self.seq);
            }
            let val = serde_json::to_value(&o.message).expect("serializes");
            self.faces(&val);
            assert!(
                !unnumbered(&val),
                "seed {}: a copy unnumbered: {:?}",
                self.seed,
                o.message
            );
            self.started = false;
            if self.expect_view_next {
                assert!(
                    matches!(o.message, Message::Decision(_) | Message::Over(_)),
                    "seed {}: scene end without view followed by {:?}",
                    self.seed,
                    o.message
                );
                self.expect_view_next = false;
            }
            match &o.message {
                // A step's view is the table after the step, or after the
                // whole allocation an `allocate` answered: checked where
                // everything is told (decisions, the end).
                Message::Events { events, view } => {
                    if let Some(EventKind::Decided {
                        seat,
                        window: zvtes_api::ids::Window::DiscardPhase,
                        choice,
                        ..
                    }) = events.first().map(|e| &e.kind)
                    {
                        if choice.key.kind == OptionKind::Discard {
                            use zvtes_api::ids::Zone as Z;
                            let discard_idx = events.iter().position(|e| {
                                matches!(
                                    &e.kind,
                                    EventKind::CardMoves { from, to, .. }
                                        if from.seat == *seat
                                            && from.zone == Z::Hand
                                            && to.seat == *seat
                                            && to.zone == Z::AshHeap
                                )
                            });
                            let draw_idx = events.iter().position(|e| {
                                matches!(
                                    &e.kind,
                                    EventKind::Draw { seat: s, crypt: false, .. } if s == seat
                                )
                            });
                            let replace_idx = events.iter().position(|e| {
                                matches!(
                                    &e.kind,
                                    EventKind::CardMoves { from, to, .. }
                                        if from.zone == Z::Library
                                            && to.seat == *seat
                                            && to.zone == Z::Hand
                                )
                            });
                            if let (Some(d), Some(r)) = (discard_idx, replace_idx) {
                                assert!(
                                    d < r,
                                    "seed {}: discard after replacement move: {events:?}",
                                    self.seed
                                );
                                if let Some(dr) = draw_idx {
                                    assert!(
                                        d < dr && dr < r,
                                        "seed {}: discard/draw/replace out of order: {events:?}",
                                        self.seed
                                    );
                                    self.discard_replaces
                                        [usize::from(self.viewer == Some(*seat))] += 1;
                                }
                            }
                        }
                    }
                    let last_action_end = events
                        .iter()
                        .rposition(|e| matches!(e.kind, EventKind::ActionEnds { .. }));
                    let last_combat_end = events
                        .iter()
                        .rposition(|e| matches!(e.kind, EventKind::CombatEnds));
                    let last_ref_end = events
                        .iter()
                        .rposition(|e| matches!(e.kind, EventKind::ReferendumEnds { .. }));
                    for (label, idx) in [
                        ("action_ends", last_action_end),
                        ("combat_ends", last_combat_end),
                        ("referendum_ends", last_ref_end),
                    ] {
                        if let Some(i) = idx {
                            let trailing = events[i + 1..].iter().find(|e| {
                                matches!(
                                    e.kind,
                                    EventKind::Turn { .. }
                                        | EventKind::Phase { .. }
                                        | EventKind::ActionStarts { .. }
                                        | EventKind::CombatBegins { .. }
                                )
                            });
                            assert!(
                                trailing.is_none(),
                                "seed {}: {label} followed in same frame by {:?}: {events:?}",
                                self.seed,
                                trailing
                            );
                        }
                    }
                    events.iter().for_each(|e| self.event(e));
                    let has_scene_end = last_action_end.is_some()
                        || last_combat_end.is_some()
                        || last_ref_end.is_some();
                    if let Some(v) = view {
                        if has_scene_end {
                            if last_action_end.is_some() {
                                assert!(
                                    v.action.is_none(),
                                    "seed {}: action_ends cut still shows action: {:?}",
                                    self.seed,
                                    v.action
                                );
                                self.scene_cuts[0] += 1;
                            }
                            if last_combat_end.is_some() {
                                assert!(
                                    v.combat.is_none(),
                                    "seed {}: combat_ends cut still shows combat: {:?}",
                                    self.seed,
                                    v.combat
                                );
                                self.scene_cuts[1] += 1;
                            }
                            if last_ref_end.is_some() {
                                assert!(
                                    v.referendum.is_none(),
                                    "seed {}: referendum_ends cut still shows referendum: {:?}",
                                    self.seed,
                                    v.referendum
                                );
                                self.scene_cuts[2] += 1;
                            }
                            self.reduce(v, "scene cut", false);
                        }
                        self.names.see(v);
                        self.active = Some(v.active);
                        self.shows(v, "a step");
                    } else if has_scene_end {
                        self.expect_view_next = true;
                    }
                }
                Message::Decision(d) => {
                    self.active = Some(d.view.active);
                    for o in &d.options {
                        assert!(sees_its_copies(o), "seed {}: {o:?}", self.seed);
                        assert!(keeps_backs(o, &d.view), "seed {}: {o:?}", self.seed);
                    }
                    if d.window == zvtes_api::ids::Window::CardAsPlayed {
                        assert!(
                            d.source.is_some() && d.play.is_some(),
                            "seed {}: card_as_played missing source/play: {d:?}",
                            self.seed
                        );
                        if let Some(p) = &d.play {
                            assert_ne!(p.actor, Some(u32::MAX), "seed {}: {p:?}", self.seed);
                            assert!(
                                !p.minions.contains(&u32::MAX)
                                    && p.cards.iter().all(|c| c.copy != Some(u32::MAX)),
                                "seed {}: {p:?}",
                                self.seed
                            );
                            if let Some(zvtes_api::view::Target::Card { copy }) = p.target {
                                assert_ne!(copy, u32::MAX, "seed {}: {p:?}", self.seed);
                            }
                            if let Some(r) = p.slot {
                                let back = d
                                    .view
                                    .seats
                                    .iter()
                                    .find(|s| s.seat == r.seat)
                                    .and_then(|s| s.uncontrolled.get(r.slot as usize))
                                    .is_none_or(|u| u.card.id.is_none());
                                assert!(
                                    !back || p.target.is_none(),
                                    "seed {}: face-down uncontrolled leaked in play: {p:?}",
                                    self.seed
                                );
                            }
                        }
                    }
                    self.sources.insert(d.decision, (d.source, d.purpose));
                    if let Some(to) = self.again.take() {
                        assert_eq!(d.decision, to, "seed {}: asked again", self.seed);
                        let first = self.asked.get(&to);
                        if first.is_none() {
                            self.unasked.push(to);
                        }
                        if let Some(first) = first {
                            assert_eq!(&d.view, first, "seed {}: the view asked again", self.seed);
                            self.reasked += 1;
                        }
                    }
                    self.asked.insert(d.decision, d.view.clone());
                    let at = format!("decision {}", d.decision);
                    self.reduce(&d.view, &at, false);
                    self.view(&d.view, &at)
                }
                Message::Over(over) => {
                    self.reduce(&over.view, "over", true);
                    self.view(&over.view, "over")
                }
                Message::Joined(j) => {
                    self.table = Some(reduce::Table::new(j.view.clone(), &Default::default()));
                    self.view(&j.view, "joined")
                }
                _ => {}
            }
        }
    }
}

/// Amounts giving all the allocation's points, within each cap, to at
/// least `min_nonzero` recipients.
fn amounts(a: &zvtes_api::option::Allocation, rng: &mut Rng) -> Option<Vec<u8>> {
    let n = a.recipients.len();
    let cap = |i: usize| a.recipients[i].cap.unwrap_or(a.points);
    let mut out = vec![0u8; n];
    let mut left = a.points;
    for (i, o) in out.iter_mut().enumerate().take(a.min_nonzero as usize) {
        if left > 0 && cap(i) > 0 {
            *o = 1;
            left -= 1;
        }
    }
    while left > 0 {
        let open: Vec<usize> = (0..n).filter(|&i| out[i] < cap(i)).collect();
        if open.is_empty() {
            return None;
        }
        out[open[rng.below(open.len())]] += 1;
        left -= 1;
    }
    Some(out)
}

fn cmd(command: Command) -> In {
    In { id: None, command }
}

#[test]
fn the_events_tell_what_the_views_show() {
    let seeds = seeds();
    #[derive(Default)]
    struct Acc {
        told: usize,
        texts: usize,
        undone: usize,
        allocated: usize,
        voted: usize,
        played: [usize; 2],
        bleeds: usize,
        contested: usize,
        within: usize,
        undecided: usize,
        caused: usize,
        markers: usize,
        combats: usize,
        moved: [usize; 3],
        reasked: usize,
        incapacitated: usize,
        into_open: usize,
        discard_replaces: [usize; 2],
        unreduced: std::collections::BTreeMap<String, (usize, String)>,
        unordered: std::collections::BTreeMap<&'static str, usize>,
        reduced: usize,
        changes: std::collections::BTreeMap<&'static str, usize>,
        misses: Vec<(u32, (String, String))>,
        scene_cuts: [usize; 3],
        replayed_cuts: usize,
    }
    let run_seed = |seed: u32, acc: &mut Acc| {
        let settings = Settings {
            prompt_mode: if seed.is_multiple_of(3) {
                zvtes_api::PromptMode::Smart
            } else {
                zvtes_api::PromptMode::All
            },
            views: Views::Steps,
            text: seed.is_multiple_of(2),
            stops: Default::default(),
        };
        let mut g = game(seed.into(), settings.clone());
        let human = g.human();
        let mut rng = Rng(seed as u64 * 7 + 1);
        let mut s = Stream {
            seed,
            text: settings.text,
            in_combat: Some(false),
            told: 0,
            texts: 0,
            names: Names::new(zvtes_host::cards::cards()),
            misses: Vec::new(),
            asked: HashMap::new(),
            again: None,
            reasked: 0,
            unasked: Vec::new(),
            name_numbers: HashMap::new(),
            played: [0, 0],
            bleeds: 0,
            contested: 0,
            open: Some(None),
            decided: None,
            within: 0,
            undecided: 0,
            started: false,
            active: None,
            closed: None,
            caused: 0,
            sources: HashMap::new(),
            markers: 0,
            combats: 0,
            moved: [0; 3],
            faces: HashMap::new(),
            seq: 0,
            born: HashMap::new(),
            asked_at: HashMap::new(),
            dead: Default::default(),
            viewer: None,
            played_in: Default::default(),
            phase: None,
            transfers: None,
            prev: None,
            table: None,
            unreduced: Default::default(),
            unordered: Default::default(),
            reduced: 0,
            into_open: 0,
            discard_replaces: [0; 2],
            changes: Default::default(),
            scene_cuts: [0; 3],
            expect_view_next: false,
        };
        let mut live = Vec::new();
        let mut outs = g.handle(
            human,
            cmd(Command::Join {
                token: None,
                after: None,
            }),
        );
        live.extend(outs.iter().cloned());
        s.see(&outs);
        let mut steps = 0;
        while !g.is_over() {
            steps += 1;
            assert!(steps < 20_000, "seed {seed}: no end");
            let d = outs
                .iter()
                .rev()
                .find_map(|o| match &o.message {
                    Message::Decision(d) => Some(d.clone()),
                    _ => None,
                })
                .expect("a decision until the end");
            let c = if let Some(a) = d.allocation.as_ref().filter(|_| rng.below(2) == 0) {
                let Some(amounts) = amounts(a, &mut rng) else {
                    panic!("seed {seed}: an allocation with no way to give its points: {a:?}");
                };
                // Too many points: refused, nothing changes.
                let mut bad = amounts.clone();
                bad[0] += 1;
                let refused = g.handle(
                    human,
                    cmd(Command::Allocate {
                        decision: d.decision,
                        amounts: bad,
                    }),
                );
                live.extend(refused.iter().cloned());
                assert!(
                    matches!(
                        refused[..],
                        [Out {
                            message: Message::Error(_),
                            ..
                        }]
                    ),
                    "seed {seed}: {refused:?}"
                );
                acc.allocated += 1;
                Command::Allocate {
                    decision: d.decision,
                    amounts,
                }
            } else if let Some(v) = d
                .votes
                .filter(|v| v.favor + v.against > 0 && rng.below(3) == 0)
            {
                acc.voted += 1;
                Command::VoteAll {
                    decision: d.decision,
                    favor: v.favor > 0 && (v.against == 0 || rng.below(2) == 0),
                }
            } else if d.undo && rng.below(6) == 0 {
                acc.undone += 1;
                Command::Undo {
                    decision: d.decision,
                }
            } else {
                // Cards played half the time: referendums (allocations,
                // votes) come of political actions.
                let plays: Vec<_> = d
                    .options
                    .iter()
                    .filter(|o| o.key.kind == OptionKind::Play)
                    .collect();
                let o = if !plays.is_empty() && rng.below(2) == 0 {
                    plays[rng.below(plays.len())]
                } else {
                    &d.options[rng.below(d.options.len())]
                };
                Command::Answer {
                    decision: d.decision,
                    option: o.index,
                    card: named(&d),
                }
            };
            outs = g.handle(human, cmd(c));
            live.extend(outs.iter().cloned());
            s.see(&outs);
            for o in &outs {
                if let Message::Events { events, .. } = &o.message {
                    acc.incapacitated += events
                        .iter()
                        .filter(|e| matches!(e.kind, EventKind::Incapacitated { .. }))
                        .count();
                }
            }
        }
        assert!(!settings.text || s.texts > 0, "seed {seed}: no text");
        assert!(
            !s.expect_view_next,
            "seed {seed}: dangling scene end without view at end of stream"
        );
        let replay = g.handle(
            human,
            cmd(Command::Join {
                token: None,
                after: Some(0),
            }),
        );
        if let Some(Out {
            message: Message::Replay { .. },
            ..
        }) = replay.first()
        {
            let replayed_outs = &replay[1..];
            assert_eq!(
                replayed_outs.len(),
                live.len(),
                "seed {seed}: after: 0 replay length differs"
            );
            for (got, want) in replayed_outs.iter().zip(&live) {
                assert_eq!(got.seq, want.seq, "seed {seed}: replay seq differs");
                if let (
                    Message::Events {
                        events: ge,
                        view: gv,
                    },
                    Message::Events {
                        events: we,
                        view: wv,
                    },
                ) = (&got.message, &want.message)
                {
                    assert_eq!(
                        ge, we,
                        "seed {seed}: replay events differ at seq {}",
                        got.seq
                    );
                    assert_eq!(
                        gv, wv,
                        "seed {seed}: replay view differs at seq {}",
                        got.seq
                    );
                    let is_cut = gv.is_some()
                        && ge.iter().any(|e| {
                            matches!(
                                e.kind,
                                EventKind::ActionEnds { .. }
                                    | EventKind::CombatEnds
                                    | EventKind::ReferendumEnds { .. }
                            )
                        });
                    if is_cut {
                        acc.replayed_cuts += 1;
                    }
                }
            }
        }
        acc.reasked += s.reasked;
        assert!(
            s.unasked.is_empty(),
            "seed {seed}: undone to {:?}, never asked",
            s.unasked
        );
        acc.told += s.told;
        acc.texts += s.texts;
        acc.within += s.within;
        acc.undecided += s.undecided;
        acc.caused += s.caused;
        acc.markers += s.markers;
        acc.combats += s.combats;
        for (m, n) in acc.moved.iter_mut().zip(s.moved) {
            *m += n;
        }
        for (k, n) in s.changes {
            *acc.changes.entry(k).or_default() += n;
        }
        acc.played[0] += s.played[0];
        acc.played[1] += s.played[1];
        acc.bleeds += s.bleeds;
        acc.contested += s.contested;
        acc.misses.extend(s.misses.into_iter().map(|m| (seed, m)));
        acc.reduced += s.reduced;
        if s.into_open > 0 && std::env::var_os("HOST_REDUCE").is_some() {
            eprintln!("seed {seed}: {} into an open hand", s.into_open);
        }
        if s.moved[2] > 0 && std::env::var_os("HOST_REDUCE").is_some() {
            eprintln!("seed {seed}: {} moved within a region", s.moved[2]);
        }
        acc.into_open += s.into_open;
        acc.discard_replaces[0] += s.discard_replaces[0];
        acc.discard_replaces[1] += s.discard_replaces[1];
        for (a, n) in acc.scene_cuts.iter_mut().zip(s.scene_cuts) {
            *a += n;
        }
        for (k, (n, ex)) in s.unreduced {
            let e = acc.unreduced.entry(k).or_insert((0, ex));
            e.0 += n;
        }
        for (k, n) in s.unordered {
            *acc.unordered.entry(k).or_insert(0) += n;
        }
    };
    let mut acc = Acc::default();
    if std::env::var_os("HOST_SEED_FROM").is_some() || std::env::var_os("HOST_REDUCE").is_some() {
        for &seed in &seeds {
            run_seed(seed, &mut acc);
        }
    } else {
        let next = std::sync::atomic::AtomicUsize::new(0);
        let threads = std::thread::available_parallelism()
            .map_or(4, |n| n.get())
            .min(seeds.len().max(1));
        let parts: Vec<Acc> = std::thread::scope(|sc| {
            let handles: Vec<_> = (0..threads)
                .map(|_| {
                    sc.spawn(|| {
                        let mut local = Acc::default();
                        loop {
                            let i = next.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
                            if i >= seeds.len() {
                                break;
                            }
                            run_seed(seeds[i], &mut local);
                        }
                        local
                    })
                })
                .collect();
            handles.into_iter().map(|h| h.join().unwrap()).collect()
        });
        for p in parts {
            acc.told += p.told;
            acc.texts += p.texts;
            acc.undone += p.undone;
            acc.allocated += p.allocated;
            acc.voted += p.voted;
            acc.played[0] += p.played[0];
            acc.played[1] += p.played[1];
            acc.bleeds += p.bleeds;
            acc.contested += p.contested;
            acc.within += p.within;
            acc.undecided += p.undecided;
            acc.caused += p.caused;
            acc.markers += p.markers;
            acc.combats += p.combats;
            for (m, n) in acc.moved.iter_mut().zip(p.moved) {
                *m += n;
            }
            acc.reasked += p.reasked;
            acc.incapacitated += p.incapacitated;
            acc.into_open += p.into_open;
            acc.discard_replaces[0] += p.discard_replaces[0];
            acc.discard_replaces[1] += p.discard_replaces[1];
            for (a, n) in acc.scene_cuts.iter_mut().zip(p.scene_cuts) {
                *a += n;
            }
            acc.replayed_cuts += p.replayed_cuts;
            acc.reduced += p.reduced;
            acc.misses.extend(p.misses);
            for (k, n) in p.changes {
                *acc.changes.entry(k).or_default() += n;
            }
            for (k, (n, ex)) in p.unreduced {
                let e = acc.unreduced.entry(k).or_insert((0, ex));
                e.0 += n;
            }
            for (k, n) in p.unordered {
                *acc.unordered.entry(k).or_insert(0) += n;
            }
        }
    }
    let Acc {
        told,
        texts,
        undone,
        allocated,
        voted,
        played,
        bleeds,
        contested,
        within,
        undecided,
        caused,
        markers,
        combats,
        moved,
        reasked,
        incapacitated,
        into_open,
        discard_replaces,
        unreduced,
        unordered,
        reduced,
        changes,
        misses,
        scene_cuts,
        replayed_cuts,
    } = acc;
    for (seed, (legacy, rendered)) in misses.iter().take(20) {
        eprintln!("seed {seed}: {legacy:?} rendered {rendered:?}");
    }
    assert!(
        misses.is_empty(),
        "{} events rendered otherwise",
        misses.len()
    );
    assert!(bleeds > 0, "no bleed told");
    eprintln!(
        "{} games: {told} events ({texts} with text), {undone} undos, \
         {allocated} allocations, {voted} votes cast at once, {reasked} views asked again alike",
        seeds.len()
    );
    assert!(
        contested > 0 || !seeds.iter().any(|s| TWO.contains(s)),
        "no two-player contest in view"
    );
    assert!(
        allocated > 0 && voted > 0,
        "allocations and votes at once untried"
    );
    eprintln!("plays told: {} resolved, {} canceled", played[0], played[1]);
    assert!(played[0] > 0 && played[1] > 0, "plays told: {played:?}");
    // The actions no view between two messages shows, and those the
    // engine announces itself, followed all the same.
    eprintln!("actions: {within} announced and ended in one message, {undecided} with no decision");
    assert!(within > 0 && undecided > 0, "actions untried");
    eprintln!("{caused} pool and blood events, each with its cause; {markers} markers told");
    assert!(caused > 0, "no pool or blood told");
    assert!(markers > 0, "no marker seen");
    eprintln!("{incapacitated} imbued told entering or leaving incapacitation");
    assert!(incapacitated > 0, "no imbued incapacitated");
    assert!(combats > 0, "no combat a decision's view showed");
    // Each kind of the table's state changes at least once between two
    // decisions' views: the reducer's check below meets it.
    for kind in [
        "phase",
        "transfers",
        "minion locked",
        "card locked",
        "card counters",
        "slot counters",
        "card controller",
        "minion capacity",
        "minion title",
        "minion markers",
        "action.step",
        "action.stealth",
        "action.bleed",
        "action.intercept",
        "referendum.votes",
        "referendum.terms",
        "referendum.step",
    ] {
        assert!(
            changes.get(kind).is_some_and(|&n| n > 0),
            "no {kind} change between two views"
        );
    }
    let n: usize = changes.values().sum();
    eprintln!("{n} changes of the table's state between decisions");
    eprintln!("{} cards told moving, {} as backs", moved[0], moved[1]);
    // Each decision's view is the last one with the events since applied
    // (`HOST_REDUCE=1` names each miss), a place's order the view's.
    eprintln!("{reduced} views kept from the events; places in another order: {unordered:?}");
    // A card into a hand open to the viewer keeps its face (`hand`).
    assert!(into_open > 0 || from() != 1, "no card into an open hand");
    // An uncontrolled region's order told too (`slot`): the counters an
    // event names by place are on the vampire the view shows there.
    assert!(
        !unordered.contains_key("uncontrolled"),
        "an uncontrolled region in another order: {unordered:?}"
    );
    assert!(
        moved[2] > 0 || from() != 1,
        "no vampire moved within its region"
    );
    for (path, (n, ex)) in &unreduced {
        eprintln!("  {path}: {n}, as {ex}");
    }
    assert!(
        unreduced.is_empty(),
        "{} paths the events miss",
        unreduced.len()
    );
    assert!(
        moved[0] > 0 && moved[1] > 0,
        "no card moves told: {moved:?}"
    );
    assert!(
        discard_replaces[0] > 0 && discard_replaces[1] > 0 || from() != 1,
        "no discard-and-replace steps checked: {discard_replaces:?}"
    );
    eprintln!(
        "scene-end cuts: action={}, combat={}, referendum={} ({replayed_cuts} verified on after: 0 replay)",
        scene_cuts[0], scene_cuts[1], scene_cuts[2]
    );
    assert!(
        scene_cuts.iter().all(|&n| n > 0) || from() != 1,
        "missing scene-end cuts: {scene_cuts:?}"
    );
    assert!(
        replayed_cuts > 0 || from() != 1,
        "no scene-end cuts verified on after: 0 replay"
    );
}

/// Every option a seat is shown is told in English with the text
/// setting, every decision taken too (a pass where it does something),
/// and no line falls back to an unnamed card or minion: a name the client
/// was never shown is a field missing. A pass reads the same without the
/// options beside it and the action or referendum under way: what it
/// does is in its data, never only in its English (docs/protocol.md §7).
/// A maneuver offered names the range it moves to; an optional one none.
#[test]
fn every_option_and_choice_is_told() {
    let seeds = seeds();
    let decks = catalog();
    #[derive(Default)]
    struct ToldAcc {
        options: usize,
        decided: usize,
        prompts: usize,
        maneuvers: usize,
        unnamed: std::collections::BTreeMap<String, (usize, String)>,
    }
    let next = std::sync::atomic::AtomicUsize::new(0);
    let threads = std::thread::available_parallelism()
        .map_or(4, |n| n.get())
        .min(seeds.len().max(1));
    let parts: Vec<ToldAcc> = std::thread::scope(|sc| {
        let handles: Vec<_> = (0..threads)
            .map(|_| {
                sc.spawn(|| {
                    let mut acc = ToldAcc::default();
                    loop {
                        let idx = next.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
                        if idx >= seeds.len() {
                            break;
                        }
                        let seed = seeds[idx];
                        let settings = Settings {
                            prompt_mode: if seed.is_multiple_of(3) {
                                zvtes_api::PromptMode::Smart
                            } else {
                                zvtes_api::PromptMode::All
                            },
                            views: Views::Decisions,
                            text: true,
                            stops: Default::default(),
                        };
                        let mut g = game(seed.into(), settings);
                        let human = g.human();
                        let mut rng = Rng(seed as u64 * 11 + 3);
                        let mut outs = g.handle(
                            human,
                            cmd(Command::Join {
                                token: None,
                                after: None,
                            }),
                        );
                        // Names known with no action or referendum seen.
                        let mut bare = Names::new(zvtes_host::cards::cards());
                        let see = |names: &mut Names, v: &TableView| {
                            let mut v = v.clone();
                            v.action = None;
                            v.referendum = None;
                            names.see(&v);
                        };
                        let mut check = |what: String, text: &str| {
                            // Gap left by an empty name (deck names aside).
                            if text != text.trim() || text.contains("  ") {
                                let words = decks.iter().fold(text.to_string(), |t, (name, _)| {
                                    t.replace(name.as_str(), "Deck")
                                });
                                assert!(
                                    words == words.trim() && !words.contains("  "),
                                    "seed {seed}: {what}: a gap in {text:?}"
                                );
                            }
                            // Hidden picks (library search, bottom, store,
                            // hand) and non-card phrasing.
                            let hidden = [
                                "Bottom in",
                                "DrawStored in",
                                "in LibrarySearch",
                                "decided hidden TakeFrom in",
                                "decided hidden FindCard in",
                                "decided hidden AshVampire in",
                            ];
                            if hidden.iter().any(|h| what.contains(h)) {
                                return;
                            }
                            let text = text
                                .replace("from a minion", "")
                                .replace("a card requiring", "")
                                .replace("with a card in your hand", "")
                                .replace("a minion of", "")
                                .replace("bottom a card", "")
                                .replace("a card in your library", "")
                                .replace("Discard a card from", "")
                                .replace("unless you discard a card", "");
                            for bare in ["a card", "a minion"] {
                                if text.contains(bare) {
                                    let e = acc
                                        .unnamed
                                        .entry(what.clone())
                                        .or_insert((0, format!("seed {seed}: {text}")));
                                    e.0 += 1;
                                }
                            }
                        };
                        loop {
                            for o in &outs {
                                if let Message::Events { events, view, .. } = &o.message {
                                    for e in events {
                                        bare.hear(&e.kind);
                                        // Optional maneuver names no range.
                                        if let EventKind::Resolved { effects, .. } = &e.kind {
                                            for f in effects
                                                .iter()
                                                .filter(|f| f.kind == EffectKind::Maneuver)
                                            {
                                                if f.detail.as_deref() == Some("optional") {
                                                    assert_eq!(f.range, None, "seed {seed}");
                                                }
                                            }
                                        }
                                        if let EventKind::Decided {
                                            seat,
                                            choice,
                                            window,
                                            ..
                                        } = &e.kind
                                        {
                                            let t = e.text.as_deref();
                                            // Pass told only if it acts.
                                            let told = choice.key.kind != OptionKind::Pass
                                                || !choice.effects.is_empty();
                                            assert_eq!(
                                                t.is_some_and(|t| !t.is_empty()),
                                                told,
                                                "seed {seed}: a decision told {t:?}: {e:?}"
                                            );
                                            if let Some(t) = t {
                                                acc.decided += 1;
                                                // Redact other seats' hidden
                                                // picks; own/AshHeap stay.
                                                let redacted = *seat != human
                                                    && choice
                                                        .key
                                                        .card
                                                        .as_ref()
                                                        .is_some_and(|c| c.id.is_none());
                                                let what = if choice.key.kind
                                                    == OptionKind::TakeFrom
                                                    && choice.key.zone.is_some_and(|z| {
                                                        z.zone != zvtes_api::ids::Zone::AshHeap
                                                    }) {
                                                    format!("decided hidden TakeFrom in {window:?}")
                                                } else if redacted
                                                    && matches!(
                                                        choice.key.kind,
                                                        OptionKind::FindCard
                                                            | OptionKind::AshVampire
                                                    )
                                                {
                                                    format!(
                                                        "decided hidden {:?} in {window:?}",
                                                        choice.key.kind
                                                    )
                                                } else {
                                                    format!(
                                                        "decided {:?} in {window:?}",
                                                        choice.key.kind
                                                    )
                                                };
                                                check(what, t);
                                            }
                                        } else if let Some(t) = &e.text {
                                            check(
                                                format!("{:?}", std::mem::discriminant(&e.kind)),
                                                t,
                                            );
                                        }
                                    }
                                    if let Some(v) = view {
                                        see(&mut bare, v);
                                    }
                                }
                            }
                            if g.is_over() {
                                break;
                            }
                            let d = outs
                                .iter()
                                .rev()
                                .find_map(|o| match &o.message {
                                    Message::Decision(d) => Some(d.clone()),
                                    _ => None,
                                })
                                .unwrap();
                            see(&mut bare, &d.view);
                            if let Some(p) = &d.prompt {
                                acc.prompts += 1;
                                check(
                                    format!("prompt in {:?} for {:?}", d.window, d.purpose),
                                    p,
                                );
                            }
                            for o in &d.options {
                                let t = o.text.as_deref();
                                assert!(
                                    t.is_some_and(|t| !t.is_empty()),
                                    "seed {seed}: an option untold in {:?} for {:?}: {o:?}",
                                    d.window,
                                    d.purpose
                                );
                                acc.options += 1;
                                check(format!("{:?} in {:?}", o.key.kind, d.window), t.unwrap());
                                // Maneuver names new range; optional none.
                                if let Some(standing) = d.view.combat.as_ref().and_then(|c| c.range)
                                {
                                    let away = match standing {
                                        zvtes_api::ids::Range::Close => zvtes_api::ids::Range::Long,
                                        _ => zvtes_api::ids::Range::Close,
                                    };
                                    for e in
                                        o.effects.iter().filter(|e| e.kind == EffectKind::Maneuver)
                                    {
                                        let want = match e.detail.as_deref() {
                                            Some("optional") => None,
                                            _ => Some(away),
                                        };
                                        assert_eq!(e.range, want, "seed {seed}: {o:?}");
                                        acc.maneuvers += 1;
                                    }
                                }
                                if o.key.kind == OptionKind::Pass {
                                    let alone = zvtes_text::option(
                                        o,
                                        d.window,
                                        d.purpose,
                                        d.about.as_ref(),
                                        d.seat,
                                        &[],
                                        &bare,
                                    );
                                    assert_eq!(
                                        alone.as_deref(),
                                        t,
                                        "seed {seed}: a pass in {:?} for {:?} told beyond its data: {o:?}",
                                        d.window,
                                        d.purpose
                                    );
                                }
                            }
                            // Options read apart unless effects match.
                            for (i, a) in d.options.iter().enumerate() {
                                for b in &d.options[i + 1..] {
                                    assert!(
                                        a.text != b.text
                                            || a.text.is_none()
                                            || a.effects == b.effects,
                                        "seed {seed}: two options read {:?} in {:?}",
                                        a.text,
                                        d.window
                                    );
                                }
                            }
                            let plays: Vec<_> = d
                                .options
                                .iter()
                                .filter(|o| o.key.kind == OptionKind::Play)
                                .collect();
                            let o = if !plays.is_empty() && rng.below(2) == 0 {
                                plays[rng.below(plays.len())]
                            } else {
                                &d.options[rng.below(d.options.len())]
                            };
                            outs = g.handle(
                                human,
                                cmd(Command::Answer {
                                    decision: d.decision,
                                    option: o.index,
                                    card: named(&d),
                                }),
                            );
                        }
                    }
                    acc
                })
            })
            .collect();
        handles.into_iter().map(|h| h.join().unwrap()).collect()
    });
    let (mut options, mut decided, mut prompts, mut maneuvers) = (0, 0, 0, 0);
    let mut unnamed: std::collections::BTreeMap<String, (usize, String)> = Default::default();
    for p in parts {
        options += p.options;
        decided += p.decided;
        prompts += p.prompts;
        maneuvers += p.maneuvers;
        for (k, (n, eg)) in p.unnamed {
            let e = unnamed.entry(k).or_insert((0, eg));
            e.0 += n;
        }
    }
    let mut unnamed: Vec<_> = unnamed.into_iter().collect();
    unnamed.sort_by_key(|(_, (n, _))| std::cmp::Reverse(*n));
    for (what, (n, eg)) in &unnamed {
        eprintln!("unnamed: {n:6} {what} (e.g. {eg:?})");
    }
    eprintln!(
        "{} games: {options} options, {decided} decisions, {prompts} prompts told, \
         {maneuvers} maneuvers",
        seeds.len()
    );
    assert!(maneuvers > 0, "no maneuver offered");
    assert!(
        unnamed.is_empty(),
        "{} kinds of lines name nothing",
        unnamed.len()
    );
}

/// Count state-kind changes between consecutive views without JSON or
/// debug-string allocations.
fn record_changes(
    a: &TableView,
    b: &TableView,
    changes: &mut std::collections::BTreeMap<&'static str, usize>,
) {
    let mut bump = |kind: &'static str| {
        *changes.entry(kind).or_default() += 1;
    };
    if a.phase != b.phase {
        bump("phase");
    }
    if a.transfers != b.transfers {
        bump("transfers");
    }
    if let (Some(aa), Some(ba)) = (&a.action, &b.action) {
        if aa.seat == ba.seat && aa.acting == ba.acting {
            if aa.step != ba.step {
                bump("action.step");
            }
            if aa.stealth != ba.stealth {
                bump("action.stealth");
            }
            if aa.bleed != ba.bleed {
                bump("action.bleed");
            }
            if aa.intercept != ba.intercept {
                bump("action.intercept");
            }
        }
    }
    if let (Some(ar), Some(br)) = (&a.referendum, &b.referendum) {
        if ar.caller == br.caller {
            if ar.votes != br.votes {
                bump("referendum.votes");
            }
            if ar.terms != br.terms {
                bump("referendum.terms");
            }
            if ar.step != br.step {
                bump("referendum.step");
            }
        }
    }
    for (sa, sb) in a.seats.iter().zip(&b.seats) {
        for (i, ua) in sa.uncontrolled.iter().enumerate() {
            if let Some(ub) = sb.uncontrolled.get(i) {
                if ua.card.copy == ub.card.copy && ua.counters != ub.counters {
                    bump("slot counters");
                }
            }
        }
    }
    let b_minions: HashMap<u32, &zvtes_api::view::MinionView> = b
        .seats
        .iter()
        .flat_map(|s| s.minions())
        .filter_map(|m| Some((m.card.copy?, m)))
        .collect();
    let b_cards: HashMap<u32, &zvtes_api::view::InPlayView> = b
        .seats
        .iter()
        .flat_map(|s| s.in_play.iter().chain(s.minions().flat_map(|m| &m.cards)))
        .filter_map(|c| Some((c.card.copy?, c)))
        .collect();
    for sa in &a.seats {
        for ma in sa.minions() {
            let (Some(copy), false) = (ma.card.copy, ma.contested) else {
                continue;
            };
            if let Some(&mb) = b_minions.get(&copy) {
                if !mb.contested {
                    if ma.locked != mb.locked {
                        bump("minion locked");
                    }
                    if ma.capacity != mb.capacity {
                        bump("minion capacity");
                    }
                    if ma.title != mb.title {
                        bump("minion title");
                    }
                    if ma.markers.len() != mb.markers.len()
                        || ma.markers.iter().zip(&mb.markers).any(|(x, y)| {
                            (x.kind, x.seat, x.n, x.card) != (y.kind, y.seat, y.n, y.card)
                        })
                    {
                        bump("minion markers");
                    }
                }
            }
        }
        for ca in sa.in_play.iter().chain(sa.minions().flat_map(|m| &m.cards)) {
            let (Some(copy), false) = (ca.card.copy, ca.contested) else {
                continue;
            };
            if let Some(&cb) = b_cards.get(&copy) {
                if !cb.contested {
                    if ca.locked != cb.locked {
                        bump("card locked");
                    }
                    if ca.counters != cb.counters {
                        bump("card counters");
                    }
                    if ca.controller != cb.controller {
                        bump("card controller");
                    }
                }
            }
        }
    }
}

/// An extra draw's offer names what brings it, a vampire's text or Learjet.
#[test]
fn an_extra_draw_names_its_source() {
    use zvtes::cards::Target;
    use zvtes::decision::Choice;
    use zvtes::game::{Engine, Step};
    use zvtes::ids::SeatId;
    use zvtes::state::{find_card, find_library};
    let mut e = Engine::bare(2);
    e.state.turn = 4;
    for s in &mut e.state.seats {
        s.pool = 10;
    }
    e.add_minion(SeatId(0), find_card("Ira Rivers"), 4, false);
    let other = e.add_minion(SeatId(0), find_card("Hagar Stone"), 4, false);
    e.state.minions[other.index()].in_torpor = true;
    e.add_minion(SeatId(1), find_card("Topaz"), 4, false);
    e.state.seats[0].hand.push(find_library("Revelations"));
    e.state.seats[0].library = vec![find_library("Bonding"); 9].into();
    let Step::Decision(req) = e.run() else {
        panic!("a decision")
    };
    let play = req
        .options
        .iter()
        .position(|o| {
            matches!(
                o,
                Choice::Play {
                    target: Target::Seat(_),
                    ..
                }
            )
        })
        .expect("Revelations on offer");
    e.choose(play);
    let Step::Decision(req) = e.run() else {
        panic!("a decision")
    };
    let about =
        zvtes_host::describe::about(&e, &req, &zvtes_host::describe::EngineNames).expect("told");
    assert!(about.card.is_none(), "not Learjet: {about:?}");
    assert!(about.minion.is_some(), "Ira: {about:?}");
}

/// Drive a bare engine through `Session` + `Viewer::tell` + `zvtes_text`,
/// assigning distinct copy ids to existing minions and cards in play.
fn drive_events(
    mut e: zvtes::game::Engine,
    mut pick: impl FnMut(&zvtes::game::Engine, &zvtes::decision::DecisionRequest) -> Option<usize>,
) -> (
    Vec<(EventKind, Option<String>)>,
    zvtes_host::view::Viewer,
    zvtes::game::Engine,
) {
    use zvtes::copies::{CopyId, Untracked};
    use zvtes_host::numbering::Decks;
    use zvtes_host::session::{Next, Session, Taken};
    use zvtes_host::view::Viewer;

    let mut next_copy = 1u16;
    for m in &mut e.state.minions {
        if *m.copy == CopyId::NONE {
            m.copy = Untracked(CopyId(next_copy));
            next_copy += 1;
        }
    }
    for c in &mut e.state.cards {
        if *c.copy == CopyId::NONE {
            c.copy = Untracked(CopyId(next_copy));
            next_copy += 1;
        }
    }
    let seats = e.state.seats.len();
    let names: Vec<String> = (0..seats).map(|i| format!("Seat {i}")).collect();
    let decks = Decks::dealt(&e);
    let mut viewer = Viewer::new(None);
    let initial = viewer.view(&e, &decks, &names);
    let mut text_names = Names::new(zvtes_host::cards::cards());
    text_names.see(&initial);
    let mut session = Session::from_engine(
        1,
        None,
        Vec::new(),
        (0..seats).map(|_| None).collect(),
        e,
        decks.clone(),
    );
    let mut out = Vec::new();
    let drain = |session: &mut Session,
                 viewer: &mut Viewer,
                 text_names: &mut Names<'static>,
                 out: &mut Vec<(EventKind, Option<String>)>| {
        let told = session.take_told();
        if told.is_empty() {
            return;
        }
        let (_, named) = viewer.tell(session.engine(), &decks, &names, told);
        for (t, kind) in named {
            let Some(kind) = kind else { continue };
            text_names.hear(&kind);
            let text = t
                .told
                .then(|| zvtes_text::event(&kind, text_names))
                .flatten();
            out.push((kind, text));
        }
    };
    for _ in 0..80 {
        match session.advance() {
            Next::Over => {
                drain(&mut session, &mut viewer, &mut text_names, &mut out);
                break;
            }
            Next::Ask { .. } => {
                drain(&mut session, &mut viewer, &mut text_names, &mut out);
                let req = session.request().expect("pending request").clone();
                let Some(idx) = pick(session.engine(), &req) else {
                    break;
                };
                session.take(idx, Taken::Passed);
            }
            Next::Take { index, taken } => {
                drain(&mut session, &mut viewer, &mut text_names, &mut out);
                session.take(index, taken);
            }
        }
    }
    drain(&mut session, &mut viewer, &mut text_names, &mut out);
    (out, viewer, session.engine().clone())
}

/// Action announcement emits `action_starts` before the acting minion's
/// `locked` (both basic actions and action cards; docs/protocol.md §9).
#[test]
fn action_starts_precedes_actor_locked() {
    use zvtes::decision::{ActionKind, Choice};
    use zvtes::game::Engine;
    use zvtes::ids::SeatId;
    use zvtes::state::{find_card, find_library};

    // 1. Basic bleed action.
    let mut e = Engine::bare(2);
    let a = e.add_minion(SeatId(0), find_card("Belinde"), 4, false);
    e.add_minion(SeatId(0), find_card("Hagar Stone"), 4, false);
    e.add_minion(SeatId(1), find_card("Topaz"), 4, false);
    let mut bled = false;
    let (events, viewer, engine) = drive_events(e, |_, req| {
        if bled {
            return None;
        }
        if let Some(i) = req.options.iter().position(|o| {
            *o == Choice::TakeAction {
                minion: a,
                action: ActionKind::Bleed,
                target: None,
            }
        }) {
            bled = true;
            return Some(i);
        }
        req.options.iter().position(|o| *o == Choice::Pass)
    });
    let a_copy = viewer.minion(&engine, a).expect("acting copy");
    let starts = events
        .iter()
        .position(|(k, _)| matches!(k, EventKind::ActionStarts { acting, .. } if acting.copy == Some(a_copy)))
        .expect("action_starts");
    let locked = events
        .iter()
        .position(|(k, _)| matches!(k, EventKind::Locked { copy, locked: true } if *copy == a_copy))
        .expect("actor locked");
    assert!(
        starts < locked,
        "basic bleed: action_starts ({starts}) must precede actor locked ({locked}): {events:?}"
    );

    // 2. Action card (Govern the Unaligned).
    let mut e = Engine::bare(2);
    let a = e.add_minion(SeatId(0), find_card("Belinde"), 4, false);
    e.state.minions[a.index()].gained_levels = vec!["dom"];
    e.add_minion(SeatId(0), find_card("Hagar Stone"), 4, false);
    e.add_minion(SeatId(1), find_card("Topaz"), 4, false);
    e.state.seats[0]
        .hand
        .push(find_library("Govern the Unaligned"));
    let mut played = false;
    let (events, viewer, engine) = drive_events(e, |_, req| {
        if played {
            return None;
        }
        if let Some(i) = req
            .options
            .iter()
            .position(|o| matches!(o, Choice::Play { actor: Some(m), .. } if *m == a))
        {
            played = true;
            return Some(i);
        }
        req.options.iter().position(|o| *o == Choice::Pass)
    });
    assert!(played, "Govern the Unaligned played");
    let a_copy = viewer.minion(&engine, a).expect("acting copy");
    let starts = events
        .iter()
        .position(|(k, _)| matches!(k, EventKind::ActionStarts { acting, .. } if acting.copy == Some(a_copy)))
        .expect("action_starts");
    let locked = events
        .iter()
        .position(|(k, _)| matches!(k, EventKind::Locked { copy, locked: true } if *copy == a_copy))
        .expect("actor locked");
    assert!(
        starts < locked,
        "action card: action_starts ({starts}) must precede actor locked ({locked}): {events:?}"
    );
}

/// Normal block emits `action_starts` < actor `locked` < `action_blocked`
/// (with English `text`) < blocker `locked` < `combat_begins` < `combat_ends`
/// < `action_ends { outcome: Blocked }` (docs/protocol.md §9).
#[test]
fn action_blocked_precedes_blocker_lock_and_combat() {
    use zvtes::decision::{ActionKind, Choice};
    use zvtes::game::Engine;
    use zvtes::ids::SeatId;
    use zvtes::state::find_card;

    let mut e = Engine::bare(2);
    let a = e.add_minion(SeatId(0), find_card("Belinde"), 4, false);
    e.add_minion(SeatId(0), find_card("Hagar Stone"), 4, false);
    let b = e.add_minion(SeatId(1), find_card("Topaz"), 4, false);
    let mut bled = false;
    let mut blocked = false;
    let (events, viewer, engine) = drive_events(e, |_, req| {
        if !bled {
            if let Some(i) = req.options.iter().position(|o| {
                *o == Choice::TakeAction {
                    minion: a,
                    action: ActionKind::Bleed,
                    target: None,
                }
            }) {
                bled = true;
                return Some(i);
            }
        }
        if !blocked {
            if let Some(i) = req
                .options
                .iter()
                .position(|o| *o == Choice::DeclareBlock { minion: b })
            {
                blocked = true;
                return Some(i);
            }
        }
        if bled && blocked && req.window == zvtes::decision::WindowLabel::MinionPhase {
            return None;
        }
        req.options.iter().position(|o| *o == Choice::Pass)
    });
    let a_copy = viewer.minion(&engine, a).expect("acting copy");
    let b_copy = viewer.minion(&engine, b).expect("blocker copy");
    let idx_starts = events
        .iter()
        .position(|(k, _)| matches!(k, EventKind::ActionStarts { acting, .. } if acting.copy == Some(a_copy)))
        .expect("action_starts");
    let idx_actor_lock = events
        .iter()
        .position(|(k, _)| matches!(k, EventKind::Locked { copy, locked: true } if *copy == a_copy))
        .expect("actor locked");
    let idx_blocked = events
        .iter()
        .position(|(k, _)| {
            matches!(
                k,
                EventKind::ActionBlocked {
                    seat: 0,
                    acting,
                    action,
                    blocker,
                    joint_blocker: None,
                } if *acting == a_copy
                    && action.kind == zvtes_api::ids::ActionKind::Bleed
                    && *blocker == b_copy
            )
        })
        .expect("action_blocked");
    let idx_blocker_lock = events
        .iter()
        .position(|(k, _)| matches!(k, EventKind::Locked { copy, locked: true } if *copy == b_copy))
        .expect("blocker locked");
    let idx_combat_begins = events
        .iter()
        .position(|(k, _)| matches!(k, EventKind::CombatBegins { .. }))
        .expect("combat_begins");
    let idx_combat_ends = events
        .iter()
        .position(|(k, _)| matches!(k, EventKind::CombatEnds))
        .expect("combat_ends");
    let idx_ends = events
        .iter()
        .position(|(k, _)| {
            matches!(
                k,
                EventKind::ActionEnds {
                    outcome: zvtes_api::event::ActionOutcome::Blocked,
                    blocker,
                    ..
                } if *blocker == Some(b_copy)
            )
        })
        .expect("action_ends");
    assert!(
        idx_starts < idx_actor_lock
            && idx_actor_lock < idx_blocked
            && idx_blocked < idx_blocker_lock
            && idx_blocker_lock < idx_combat_begins
            && idx_combat_begins < idx_combat_ends
            && idx_combat_ends < idx_ends,
        "unexpected order: starts={idx_starts}, actor_lock={idx_actor_lock}, blocked={idx_blocked}, blocker_lock={idx_blocker_lock}, combat_begins={idx_combat_begins}, combat_ends={idx_combat_ends}, ends={idx_ends}: {events:?}"
    );
    assert_eq!(
        events[idx_blocked].1.as_deref(),
        Some("Belinde's bleed is blocked by Topaz")
    );
}

/// Coterie Tactics joint block: choosing the second vampire emits
/// `action_blocked { blocker: y, joint_blocker: Some(x) }` before
/// `combat_begins`, names both in English `text`, emits no spurious
/// `block_fails` for `x`, and does not unlock/relock `y`.
#[test]
fn joint_block_emits_action_blocked_without_spurious_block_fails() {
    use zvtes::cards::Target;
    use zvtes::crypt::{Sect, Title, CRYPT};
    use zvtes::decision::{ActionKind, Choice};
    use zvtes::game::Engine;
    use zvtes::ids::SeatId;
    use zvtes::state::find_library;

    let camarilla = |nth: usize| {
        CRYPT
            .iter()
            .enumerate()
            .filter(|(i, c)| {
                c.sect == Some(Sect::Camarilla)
                    && (4..=8).contains(&c.capacity)
                    && c.title == Title::None
                    && !c.imbued
                    && zvtes::cards::vampire(*i as u16).is_none()
            })
            .nth(nth)
            .map(|(i, _)| i as u16)
            .expect("textless Camarilla vampire")
    };
    let mut e = Engine::bare(2);
    let a_card = camarilla(0);
    let x_card = camarilla(2);
    let y_card = camarilla(3);
    let a = e.add_minion(SeatId(0), a_card, 4, false);
    e.add_minion(SeatId(0), camarilla(1), 4, false);
    let x = e.add_minion(SeatId(1), x_card, 4, false);
    let y = e.add_minion(SeatId(1), y_card, 4, false);
    e.state.minions[a.index()].next_action_stealth = 1;
    e.state.seats[1].hand.push(find_library("Coterie Tactics"));
    e.state.minions[x.index()].gained_levels = vec!["aus"];
    e.state.seats[1].hand.push(find_library("Eagle's Sight"));
    let mut bled = false;
    let mut coterie = false;
    let mut sight = false;
    let mut picked_y = false;
    let (events, viewer, engine) = drive_events(e, |_, req| {
        if !bled {
            if let Some(i) = req.options.iter().position(|o| {
                *o == Choice::TakeAction {
                    minion: a,
                    action: ActionKind::Bleed,
                    target: None,
                }
            }) {
                bled = true;
                return Some(i);
            }
        }
        if !coterie {
            if let Some(i) = req.options.iter().position(|o| {
                matches!(
                    o,
                    Choice::Play {
                        actor: Some(m),
                        target: Target::Minion(t),
                        ..
                    } if *m == x && *t == y
                )
            }) {
                coterie = true;
                return Some(i);
            }
        }
        if coterie && !sight {
            if let Some(i) = req.options.iter().position(|o| {
                matches!(
                    o,
                    Choice::Play {
                        actor: Some(m),
                        target: Target::None,
                        ..
                    } if *m == x
                )
            }) {
                sight = true;
                return Some(i);
            }
        }
        if !picked_y {
            if let Some(i) = req
                .options
                .iter()
                .position(|o| *o == Choice::ChooseMinion(y))
            {
                picked_y = true;
                return Some(i);
            }
        }
        if picked_y && req.window == zvtes::decision::WindowLabel::MinionPhase {
            return None;
        }
        req.options.iter().position(|o| *o == Choice::Pass)
    });
    assert!(picked_y, "Y chosen as joint blocker");
    let a_copy = viewer.minion(&engine, a).expect("acting copy");
    let x_copy = viewer.minion(&engine, x).expect("joint blocker copy");
    let y_copy = viewer.minion(&engine, y).expect("chosen blocker copy");
    let idx_blocked = events
        .iter()
        .position(|(k, _)| {
            matches!(
                k,
                EventKind::ActionBlocked {
                    seat: 0,
                    acting,
                    blocker,
                    joint_blocker,
                    ..
                } if *acting == a_copy && *blocker == y_copy && *joint_blocker == Some(x_copy)
            )
        })
        .expect("joint action_blocked");
    let idx_combat = events
        .iter()
        .position(|(k, _)| matches!(k, EventKind::CombatBegins { .. }))
        .expect("combat_begins");
    assert!(
        idx_blocked < idx_combat,
        "action_blocked before combat: {events:?}"
    );
    let expected_text = format!(
        "{}'s bleed is blocked by {} and {}",
        CRYPT[a_card as usize].name, CRYPT[y_card as usize].name, CRYPT[x_card as usize].name
    );
    assert_eq!(
        events[idx_blocked].1.as_deref(),
        Some(expected_text.as_str())
    );
    assert!(
        !events
            .iter()
            .any(|(k, _)| matches!(k, EventKind::BlockFails { minion } if *minion == x_copy)),
        "no spurious block_fails for joint partner: {events:?}"
    );
    assert!(
        !events.iter().any(
            |(k, _)| matches!(k, EventKind::Locked { copy, locked: false } if *copy == y_copy)
        ),
        "no unlock/relock bounce on chosen joint blocker: {events:?}"
    );
}

/// Unleash Hell's Fury blocking emits `action_blocked` before Fury burns,
/// deals 1 aggravated damage, and ends the action as blocked.
#[test]
fn fury_block_emits_action_blocked_before_burn() {
    use zvtes::decision::{ActionKind, Choice};
    use zvtes::game::Engine;
    use zvtes::ids::SeatId;
    use zvtes::state::{find_card, find_library};

    let mut e = Engine::bare(2);
    let a = e.add_minion(SeatId(0), find_card("Belinde"), 4, false);
    e.add_minion(SeatId(0), find_card("Hagar Stone"), 4, false);
    e.add_minion(SeatId(1), find_card("Topaz"), 4, false);
    let fury_lib = find_library("Unleash Hell's Fury");
    e.state
        .cards
        .push(zvtes::state::CardInPlay::new(fury_lib, SeatId(1), None, 0));
    let fury_card = zvtes::state::CardId(e.state.cards.len() as u32 - 1);
    e.state.minions.push(zvtes::state::Minion {
        in_play: false,
        ..zvtes::state::Minion::new(
            SeatId(1),
            zvtes::state::MinionKind::Fury {
                card: fury_lib,
                id: fury_card,
            },
            0,
        )
    });
    let fury = zvtes::ids::MinionId(e.state.minions.len() as u32 - 1);
    let mut bled = false;
    let mut blocked = false;
    let (events, viewer, engine) = drive_events(e, |_, req| {
        if !bled {
            if let Some(i) = req.options.iter().position(|o| {
                *o == Choice::TakeAction {
                    minion: a,
                    action: ActionKind::Bleed,
                    target: None,
                }
            }) {
                bled = true;
                return Some(i);
            }
        }
        if !blocked {
            if let Some(i) = req
                .options
                .iter()
                .position(|o| *o == Choice::DeclareBlock { minion: fury })
            {
                blocked = true;
                return Some(i);
            }
        }
        if bled && blocked && req.window == zvtes::decision::WindowLabel::MinionPhase {
            return None;
        }
        req.options.iter().position(|o| *o == Choice::Pass)
    });
    assert!(blocked, "Fury declared block");
    let a_copy = viewer.minion(&engine, a).expect("acting copy");
    let f_copy = viewer.minion(&engine, fury).expect("fury copy");
    let idx_blocked = events
        .iter()
        .position(|(k, _)| {
            matches!(
                k,
                EventKind::ActionBlocked {
                    seat: 0,
                    acting,
                    blocker,
                    joint_blocker: None,
                    ..
                } if *acting == a_copy && *blocker == f_copy
            )
        })
        .expect("Fury action_blocked");
    let idx_leaves = events
        .iter()
        .position(
            |(k, _)| matches!(k, EventKind::LeavesPlay { card, .. } if card.copy == Some(f_copy)),
        )
        .expect("Fury leaves_play");
    let idx_ends = events
        .iter()
        .position(|(k, _)| {
            matches!(
                k,
                EventKind::ActionEnds {
                    outcome: zvtes_api::event::ActionOutcome::Blocked,
                    ..
                }
            )
        })
        .expect("action_ends");
    assert!(
        idx_blocked < idx_leaves && idx_leaves < idx_ends,
        "Fury order: blocked={idx_blocked}, leaves={idx_leaves}, ends={idx_ends}: {events:?}"
    );
}

/// Younger blocker failing `Those Who Endure Judge`'s blood toll emits
/// `block_fails` and no `action_blocked`.
#[test]
fn failed_younger_blocker_toll_emits_no_action_blocked() {
    use zvtes::decision::{ActionKind, Choice};
    use zvtes::game::Engine;
    use zvtes::ids::SeatId;
    use zvtes::state::{find_card, find_library};

    let mut e = Engine::bare(2);
    // Laibon vampire of capacity >= 5 vs younger 0-blood blocker.
    let laibon = (0..zvtes::crypt::CRYPT.len() as u16)
        .find(|&i| {
            let c = &zvtes::crypt::CRYPT[i as usize];
            c.sect == Some(zvtes::crypt::Sect::Laibon) && c.capacity >= 6
        })
        .expect("Laibon cap >= 6");
    let a = e.add_minion(SeatId(0), laibon, 6, false);
    e.add_minion(SeatId(0), find_card("Hagar Stone"), 4, false);
    let younger = (0..zvtes::crypt::CRYPT.len() as u16)
        .find(|&i| {
            let c = &zvtes::crypt::CRYPT[i as usize];
            !c.imbued && c.capacity <= 4 && zvtes::cards::vampire(i).is_none()
        })
        .expect("younger vampire cap <= 4");
    let b = e.add_minion(SeatId(1), younger, 0, false);
    e.state.seats[0]
        .hand
        .push(find_library("Those Who Endure Judge"));
    let mut bled = false;
    let mut played_judge = false;
    let mut attempted = false;
    let (events, viewer, engine) = drive_events(e, |_, req| {
        if !bled {
            if let Some(i) = req.options.iter().position(|o| {
                *o == Choice::TakeAction {
                    minion: a,
                    action: ActionKind::Bleed,
                    target: None,
                }
            }) {
                bled = true;
                return Some(i);
            }
        }
        if bled && !played_judge {
            if let Some(i) = req
                .options
                .iter()
                .position(|o| matches!(o, Choice::Play { actor: Some(m), .. } if *m == a))
            {
                played_judge = true;
                return Some(i);
            }
        }
        if played_judge && !attempted {
            if let Some(i) = req
                .options
                .iter()
                .position(|o| *o == Choice::DeclareBlock { minion: b })
            {
                attempted = true;
                return Some(i);
            }
        }
        if attempted && req.window == zvtes::decision::WindowLabel::MinionPhase {
            return None;
        }
        req.options.iter().position(|o| *o == Choice::Pass)
    });
    assert!(
        played_judge && attempted,
        "judge played and block attempted"
    );
    let b_copy = viewer.minion(&engine, b).expect("blocker copy");
    assert!(
        events
            .iter()
            .any(|(k, _)| matches!(k, EventKind::BlockFails { minion } if *minion == b_copy)),
        "failed toll emits block_fails: {events:?}"
    );
    assert!(
        !events
            .iter()
            .any(|(k, _)| matches!(k, EventKind::ActionBlocked { .. })),
        "failed toll must not emit action_blocked: {events:?}"
    );
}

/// Coterie Tactics joint block ending immediately via `Mirror Walk` `[THA]`
/// (`end_on_block`) emits `action_blocked` before `action_ends` and emits no
/// spurious `block_fails` before or after `action_ends`.
#[test]
fn joint_block_end_on_block_emits_no_spurious_block_fails() {
    use zvtes::cards::Target;
    use zvtes::crypt::{Sect, Title, CRYPT};
    use zvtes::decision::{ActionKind, Choice};
    use zvtes::game::Engine;
    use zvtes::ids::SeatId;
    use zvtes::state::find_library;

    let camarilla = |nth: usize| {
        CRYPT
            .iter()
            .enumerate()
            .filter(|(i, c)| {
                c.sect == Some(Sect::Camarilla)
                    && (4..=8).contains(&c.capacity)
                    && c.title == Title::None
                    && !c.imbued
                    && zvtes::cards::vampire(*i as u16).is_none()
            })
            .nth(nth)
            .map(|(i, _)| i as u16)
            .expect("textless Camarilla vampire")
    };
    let mut e = Engine::bare(2);
    let a = e.add_minion(SeatId(0), camarilla(0), 4, false);
    e.add_minion(SeatId(0), camarilla(1), 4, false);
    let x = e.add_minion(SeatId(1), camarilla(2), 4, false);
    let y = e.add_minion(SeatId(1), camarilla(3), 4, false);
    e.state.minions[a.index()].gained_levels = vec!["tha", "tha"];
    e.state.seats[0].hand.push(find_library("Mirror Walk"));
    e.state.seats[1].hand.push(find_library("Coterie Tactics"));
    e.state.minions[x.index()].gained_levels = vec!["aus"];
    e.state.seats[1].hand.push(find_library("Eagle's Sight"));
    let mut bled = false;
    let mut coterie = false;
    let mut mirror_walk = false;
    let mut sight = false;
    let mut picked_y = false;
    let (events, viewer, engine) = drive_events(e, |_, req| {
        if !bled {
            if let Some(i) = req.options.iter().position(|o| {
                *o == Choice::TakeAction {
                    minion: a,
                    action: ActionKind::Bleed,
                    target: None,
                }
            }) {
                bled = true;
                return Some(i);
            }
        }
        if !coterie {
            if let Some(i) = req.options.iter().position(|o| {
                matches!(
                    o,
                    Choice::Play {
                        actor: Some(m),
                        target: Target::Minion(t),
                        ..
                    } if *m == x && *t == y
                )
            }) {
                coterie = true;
                return Some(i);
            }
        }
        if coterie && !mirror_walk {
            if let Some(i) = req.options.iter().position(|o| {
                matches!(
                    o,
                    Choice::Play {
                        mode: 1,
                        actor: Some(m),
                        ..
                    } if *m == a
                )
            }) {
                mirror_walk = true;
                return Some(i);
            }
        }
        if mirror_walk && !sight {
            if let Some(i) = req.options.iter().position(|o| {
                matches!(
                    o,
                    Choice::Play {
                        actor: Some(m),
                        target: Target::None,
                        ..
                    } if *m == x
                )
            }) {
                sight = true;
                return Some(i);
            }
        }
        if !picked_y {
            if let Some(i) = req
                .options
                .iter()
                .position(|o| *o == Choice::ChooseMinion(y))
            {
                picked_y = true;
                return Some(i);
            }
        }
        if picked_y && req.window == zvtes::decision::WindowLabel::MinionPhase {
            return None;
        }
        req.options.iter().position(|o| *o == Choice::Pass)
    });
    assert!(mirror_walk && picked_y, "Mirror Walk [THA] + joint block");
    let a_copy = viewer.minion(&engine, a).expect("acting copy");
    let x_copy = viewer.minion(&engine, x).expect("joint partner copy");
    let y_copy = viewer.minion(&engine, y).expect("chosen blocker copy");
    let idx_blocked = events
        .iter()
        .position(|(k, _)| {
            matches!(
                k,
                EventKind::ActionBlocked {
                    seat: 0,
                    acting,
                    blocker,
                    joint_blocker,
                    ..
                } if *acting == a_copy && *blocker == y_copy && *joint_blocker == Some(x_copy)
            )
        })
        .expect("joint action_blocked");
    let idx_ends = events
        .iter()
        .position(|(k, _)| {
            matches!(
                k,
                EventKind::ActionEnds {
                    outcome: zvtes_api::event::ActionOutcome::Blocked,
                    blocker,
                    ..
                } if *blocker == Some(y_copy)
            )
        })
        .expect("action_ends");
    assert!(idx_blocked < idx_ends, "action_blocked before action_ends");
    assert!(
        !events
            .iter()
            .any(|(k, _)| matches!(k, EventKind::CombatBegins { .. })),
        "Mirror Walk [THA] skips combat: {events:?}"
    );
    assert!(
        !events
            .iter()
            .any(|(k, _)| matches!(k, EventKind::BlockFails { .. })),
        "no spurious block_fails on joint end_on_block: {events:?}"
    );
}

/// Coterie Tactics joint block whose chosen younger vampire fails `Those Who
/// Endure Judge`'s blood toll emits `block_fails` for the attempting vampire
/// and no `action_blocked`.
#[test]
fn joint_block_failed_toll_emits_block_fails_and_no_action_blocked() {
    use zvtes::cards::Target;
    use zvtes::crypt::{Sect, Title, CRYPT};
    use zvtes::decision::{ActionKind, Choice};
    use zvtes::game::Engine;
    use zvtes::ids::SeatId;
    use zvtes::state::find_library;

    let laibon = (0..CRYPT.len() as u16)
        .find(|&i| {
            let c = &CRYPT[i as usize];
            c.sect == Some(Sect::Laibon) && c.capacity >= 6
        })
        .expect("Laibon cap >= 6");
    let younger_camarilla = |nth: usize| {
        CRYPT
            .iter()
            .enumerate()
            .filter(|(i, c)| {
                c.sect == Some(Sect::Camarilla)
                    && c.capacity <= 4
                    && c.title == Title::None
                    && !c.imbued
                    && zvtes::cards::vampire(*i as u16).is_none()
            })
            .nth(nth)
            .map(|(i, _)| i as u16)
            .expect("younger textless Camarilla vampire")
    };
    let mut e = Engine::bare(2);
    let a = e.add_minion(SeatId(0), laibon, 6, false);
    e.add_minion(SeatId(0), younger_camarilla(0), 3, false);
    let x = e.add_minion(SeatId(1), younger_camarilla(1), 3, false);
    let y = e.add_minion(SeatId(1), younger_camarilla(2), 0, false);
    e.state.seats[0]
        .hand
        .push(find_library("Those Who Endure Judge"));
    e.state.seats[1].hand.push(find_library("Coterie Tactics"));
    let mut bled = false;
    let mut judge = false;
    let mut coterie = false;
    let mut picked_y = false;
    let (events, viewer, engine) = drive_events(e, |_, req| {
        if !bled {
            if let Some(i) = req.options.iter().position(|o| {
                *o == Choice::TakeAction {
                    minion: a,
                    action: ActionKind::Bleed,
                    target: None,
                }
            }) {
                bled = true;
                return Some(i);
            }
        }
        if bled && !judge {
            if let Some(i) = req
                .options
                .iter()
                .position(|o| matches!(o, Choice::Play { actor: Some(m), .. } if *m == a))
            {
                judge = true;
                return Some(i);
            }
        }
        if judge && !coterie {
            if let Some(i) = req.options.iter().position(|o| {
                matches!(
                    o,
                    Choice::Play {
                        actor: Some(m),
                        target: Target::Minion(t),
                        ..
                    } if *m == x && *t == y
                )
            }) {
                coterie = true;
                return Some(i);
            }
        }
        if coterie && !picked_y {
            if let Some(i) = req
                .options
                .iter()
                .position(|o| *o == Choice::ChooseMinion(y))
            {
                picked_y = true;
                return Some(i);
            }
        }
        if picked_y && req.window == zvtes::decision::WindowLabel::MinionPhase {
            return None;
        }
        req.options.iter().position(|o| *o == Choice::Pass)
    });
    assert!(judge && coterie && picked_y, "judge + joint attempt + pick");
    let x_copy = viewer.minion(&engine, x).expect("attempter copy");
    assert!(
        events
            .iter()
            .any(|(k, _)| matches!(k, EventKind::BlockFails { minion } if *minion == x_copy)),
        "failed joint toll emits block_fails for attempter: {events:?}"
    );
    assert!(
        !events
            .iter()
            .any(|(k, _)| matches!(k, EventKind::ActionBlocked { .. })),
        "failed joint toll must not emit action_blocked: {events:?}"
    );
}

/// A solo block after a continued `Coterie Tactics` joint block (`Form of
/// Mist` `[PRO]`) emits `action_blocked` with `joint_blocker: None`.
#[test]
fn solo_block_after_continued_joint_block_has_no_stale_joint_blocker() {
    use zvtes::cards::Target;
    use zvtes::crypt::{Sect, Title, CRYPT};
    use zvtes::decision::{ActionKind, Choice};
    use zvtes::game::Engine;
    use zvtes::ids::SeatId;
    use zvtes::state::find_library;

    let camarilla = |nth: usize| {
        CRYPT
            .iter()
            .enumerate()
            .filter(|(i, c)| {
                c.sect == Some(Sect::Camarilla)
                    && (4..=8).contains(&c.capacity)
                    && c.title == Title::None
                    && !c.imbued
                    && zvtes::cards::vampire(*i as u16).is_none()
            })
            .nth(nth)
            .map(|(i, _)| i as u16)
            .expect("textless Camarilla vampire")
    };
    let mut e = Engine::bare(3);
    let a = e.add_minion(SeatId(0), camarilla(0), 6, false);
    e.add_minion(SeatId(0), camarilla(1), 4, false);
    let x = e.add_minion(SeatId(1), camarilla(2), 4, false);
    let y = e.add_minion(SeatId(1), camarilla(3), 4, false);
    let z = e.add_minion(SeatId(2), camarilla(4), 4, false);
    e.state.minions[a.index()].gained_levels = vec!["pro", "pro"];
    e.state.seats[0].hand.push(find_library("Form of Mist"));
    e.state.seats[1].hand.push(find_library("Coterie Tactics"));
    // Undirected hunt (1 stealth) so prey (seat 1) and predator (seat 2)
    // can block.
    e.state.minions[x.index()].gained_levels = vec!["aus"];
    e.state.seats[1].hand.push(find_library("Eagle's Sight"));
    e.state.minions[z.index()].gained_levels = vec!["aus"];
    e.state.seats[2].hand.push(find_library("Eagle's Sight"));
    e.state.seats[2].hand.push(find_library("Enhanced Senses"));
    let mut hunted = false;
    let mut coterie = false;
    let mut sight1 = false;
    let mut picked_y = false;
    let mut form_of_mist = false;
    let mut continued = false;
    let mut z_blocked = false;
    let mut z_intercepts = 0usize;
    let (events, viewer, engine) = drive_events(e, |_, req| {
        if !hunted {
            if let Some(i) = req.options.iter().position(|o| {
                *o == Choice::TakeAction {
                    minion: a,
                    action: ActionKind::Hunt,
                    target: None,
                }
            }) {
                hunted = true;
                return Some(i);
            }
        }
        if !coterie {
            if let Some(i) = req.options.iter().position(|o| {
                matches!(
                    o,
                    Choice::Play {
                        actor: Some(m),
                        target: Target::Minion(t),
                        ..
                    } if *m == x && *t == y
                )
            }) {
                coterie = true;
                return Some(i);
            }
        }
        if coterie && !sight1 {
            if let Some(i) = req.options.iter().position(|o| {
                matches!(
                    o,
                    Choice::Play {
                        actor: Some(m),
                        target: Target::None,
                        ..
                    } if *m == x
                )
            }) {
                sight1 = true;
                return Some(i);
            }
        }
        if !picked_y {
            if let Some(i) = req
                .options
                .iter()
                .position(|o| *o == Choice::ChooseMinion(y))
            {
                picked_y = true;
                return Some(i);
            }
        }
        if picked_y && !form_of_mist {
            if let Some(i) = req.options.iter().position(|o| {
                matches!(
                    o,
                    Choice::Play {
                        mode: 1,
                        actor: Some(m),
                        ..
                    } if *m == a
                )
            }) {
                form_of_mist = true;
                return Some(i);
            }
        }
        if form_of_mist && !continued {
            if let Some(i) = req
                .options
                .iter()
                .position(|o| *o == Choice::ContinueAction)
            {
                continued = true;
                return Some(i);
            }
        }
        if continued && !z_blocked {
            if let Some(i) = req
                .options
                .iter()
                .position(|o| *o == Choice::DeclareBlock { minion: z })
            {
                z_blocked = true;
                return Some(i);
            }
        }
        if z_blocked && z_intercepts < 2 {
            if let Some(i) = req.options.iter().position(|o| {
                matches!(
                    o,
                    Choice::Play {
                        actor: Some(m),
                        target: Target::None,
                        ..
                    } if *m == z
                )
            }) {
                z_intercepts += 1;
                return Some(i);
            }
        }
        if z_intercepts == 2 && req.window == zvtes::decision::WindowLabel::MinionPhase {
            return None;
        }
        req.options.iter().position(|o| *o == Choice::Pass)
    });
    assert!(
        continued && z_blocked && z_intercepts == 2,
        "continued + solo block"
    );
    let x_copy = viewer.minion(&engine, x).expect("joint partner copy");
    let y_copy = viewer.minion(&engine, y).expect("first blocker copy");
    let z_copy = viewer.minion(&engine, z).expect("solo blocker copy");
    let blocked: Vec<(u32, Option<u32>)> = events
        .iter()
        .filter_map(|(k, _)| match *k {
            EventKind::ActionBlocked {
                blocker,
                joint_blocker,
                ..
            } => Some((blocker, joint_blocker)),
            _ => None,
        })
        .collect();
    assert_eq!(
        blocked,
        vec![(y_copy, Some(x_copy)), (z_copy, None)],
        "second solo block must not carry stale joint_blocker: {events:?}"
    );
}

#[test]
fn information_exchange_with_deadly_secrets_orders_windows_and_attributes_draw() {
    use zvtes::cards::Target;
    use zvtes::crypt::Title;
    use zvtes::decision::{Choice, WindowLabel};
    use zvtes::ids::SeatId;
    use zvtes::library::LIBRARY;
    use zvtes::state::{find_card, find_library};
    use zvtes_api::event::{Cause, CauseKind};

    let mut e = zvtes::game::Engine::bare(3);
    for s in &mut e.state.seats {
        s.pool = 10;
    }
    e.state.turn = 4;
    let n = e.add_minion(SeatId(0), find_card("Nikolaus Vermeulen"), 7, false);
    e.state.minions[n.index()].gained_levels = vec!["obf"];
    e.add_minion(SeatId(0), find_card("Bret Stryker"), 4, false);
    let p = e.add_minion(SeatId(1), find_card("Lenny Burkhead"), 4, false);
    e.state.minions[p.index()].granted_title = Some(Title::Prince("Paris"));
    e.add_minion(SeatId(2), find_card("Mateo García"), 2, false);
    let ie = find_library("Information Exchange");
    let ds = find_library("Deadly Secrets");
    let ds_id = LIBRARY[ds as usize].id;
    let dodge = find_library("Dodge");
    let filler = find_library("Form of Mist");
    let wake = find_library("Wake with Evening's Freshness");
    e.state.seats[0].hand.push(ie);
    e.state.seats[0].hand.push(ds);
    e.state.seats[0].hand.push(wake);
    while e.state.seats[0].hand.len() < 7 {
        e.state.seats[0].hand.push(filler);
    }
    for _ in 0..6 {
        e.state.seats[0].library.push(filler);
    }
    e.state.seats[2].hand.push(dodge);

    let mut windows = Vec::new();
    let mut ie_played = false;
    let mut allocs = 0u8;
    let mut ds_played = false;
    let mut voted = false;
    let mut discarded_opp = false;
    let mut discarded_own = false;
    let (events, _, _) = drive_events(e, |_, req| {
        if !ie_played {
            if let Some(i) = req.options.iter().position(|o| {
                matches!(
                    o,
                    Choice::Play {
                        card: 0,
                        mode: 0,
                        actor: Some(m),
                        ..
                    } if *m == n
                )
            }) {
                ie_played = true;
                return Some(i);
            }
        }
        if ie_played && allocs < 2 && req.window == WindowLabel::ReferendumTerms {
            if let Some(i) = req.options.iter().position(|o| {
                *o == Choice::AllocateTo {
                    seat: SeatId(allocs),
                    n: 0,
                }
            }) {
                allocs += 1;
                return Some(i);
            }
        }
        if !ds_played && req.window == WindowLabel::ReferendumPolling {
            if let Some(i) = req.options.iter().position(|o| {
                matches!(
                    o,
                    Choice::Play {
                        card: 0,
                        mode: 1,
                        actor: Some(m),
                        target: Target::Minion(t),
                    } if *m == n && *t == p
                )
            }) {
                ds_played = true;
                return Some(i);
            }
        }
        if ds_played && !voted && req.window == WindowLabel::ReferendumPolling {
            if let Some(i) = req.options.iter().position(|o| {
                matches!(
                    o,
                    Choice::CastVotes {
                        minion,
                        favor: true,
                        ..
                    } if *minion == n
                )
            }) {
                voted = true;
                return Some(i);
            }
        }
        if voted && req.seat == SeatId(0) {
            if req.window == WindowLabel::ResolutionChoice && !discarded_opp {
                windows.push(req.window);
                discarded_opp = true;
                return req
                    .options
                    .iter()
                    .position(|o| *o == Choice::FindCard(dodge));
            }
            if req.window == WindowLabel::DiscardDown && !discarded_own {
                windows.push(req.window);
                discarded_own = true;
                return req
                    .options
                    .iter()
                    .position(|o| matches!(o, Choice::Discard(_)));
            }
            if discarded_own && req.window == WindowLabel::MinionPhase {
                return None;
            }
        }
        req.options.iter().position(|o| *o == Choice::Pass)
    });

    assert_eq!(
        windows,
        vec![WindowLabel::ResolutionChoice, WindowLabel::DiscardDown],
        "opponent discard must precede own discard-down"
    );
    let draw_ev = events
        .iter()
        .find(|(k, _)| {
            matches!(
                k,
                EventKind::Draw {
                    seat: 0,
                    n: 1,
                    crypt: false,
                    cause: Some(Cause {
                        kind: CauseKind::Effect,
                        card: Some(c),
                        rule: None,
                    }),
                } if c.id == Some(ds_id)
            )
        })
        .expect("Deadly Secrets draw event with source attribution");
    assert!(
        draw_ev
            .1
            .as_deref()
            .is_some_and(|s| s.contains("Deadly Secrets")),
        "text rendering should name Deadly Secrets: {:?}",
        draw_ev.1
    );
}
