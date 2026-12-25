//! Decklists as clients hold them: KRCG card ids and copies (Succubus
//! Club's `DeckList = Record<KrcgId, number>`; KRCG deck JSON's
//! `cards[].{id, count}`), resolved against the engine's pool; and the
//! bots' deal (`contest`, `deal`) the server and the deck measure share.

use std::collections::{HashMap, HashSet};
use std::sync::OnceLock;

use zvtes::crypt::CRYPT;
use zvtes::decks::Deck;
use zvtes::library::LIBRARY;
use zvtes::rng::Rng;
use zvtes::state::{HAND_SIZE, UNCONTROLLED_START};
use zvtes_api::message::SpecError;
use zvtes_api::{DeckList, Seat};

/// A decklist resolved to engine indices: crypt and library as (CRYPT /
/// LIBRARY index, copies), in the list's id order.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Resolved {
    pub crypt: Vec<(u16, u8)>,
    pub library: Vec<(u16, u8)>,
}

struct CardIndex {
    by_id: HashMap<u32, (bool, u16)>,
    library_by_lower: HashMap<String, u32>,
    crypt_by_lower: HashMap<String, Vec<usize>>,
    multi_group: HashSet<&'static str>,
}

fn index() -> &'static CardIndex {
    static INDEX: OnceLock<CardIndex> = OnceLock::new();
    INDEX.get_or_init(|| {
        let mut by_id = HashMap::with_capacity(CRYPT.len() + LIBRARY.len());
        let mut library_by_lower = HashMap::with_capacity(LIBRARY.len());
        let mut crypt_by_lower: HashMap<String, Vec<usize>> = HashMap::with_capacity(CRYPT.len());
        let mut first_group: HashMap<&'static str, u8> = HashMap::with_capacity(CRYPT.len());
        let mut multi_group = HashSet::new();
        for (i, c) in CRYPT.iter().enumerate() {
            by_id.entry(c.id).or_insert((true, i as u16));
            crypt_by_lower
                .entry(c.name.to_lowercase())
                .or_default()
                .push(i);
            match first_group.get(c.name) {
                None => {
                    first_group.insert(c.name, c.group);
                }
                Some(&g) if g != c.group => {
                    multi_group.insert(c.name);
                }
                Some(_) => {}
            }
        }
        for (i, c) in LIBRARY.iter().enumerate() {
            by_id.entry(c.id).or_insert((false, i as u16));
            library_by_lower
                .entry(c.name.to_lowercase())
                .or_insert(c.id);
        }
        CardIndex {
            by_id,
            library_by_lower,
            crypt_by_lower,
            multi_group,
        }
    })
}

/// A decklist key: a KRCG id or card name as `GET /cards` returns it
/// (case-insensitive); a shared-name vampire takes its group/ADV suffix,
/// or bare selects the single base vampire.
fn id_of(key: &str) -> Option<u32> {
    if let Ok(id) = key.parse::<u32>() {
        return Some(id);
    }
    let idx = index();
    if let Some(&id) = idx.library_by_lower.get(&key.to_lowercase()) {
        return Some(id);
    }
    let (base, suffix) = match key.strip_suffix(')').and_then(|k| k.rsplit_once(" (")) {
        Some((base, suffix))
            if suffix
                .split(' ')
                .all(|t| t.eq_ignore_ascii_case("adv") || group(t).is_some()) =>
        {
            (base, Some(suffix))
        }
        _ => (key, None),
    };
    let indices = idx.crypt_by_lower.get(&base.to_lowercase())?;
    let named = indices.iter().map(|&i| &CRYPT[i]);
    let found: Vec<u32> = match suffix {
        Some(suffix) => {
            let adv = suffix.split(' ').any(|t| t.eq_ignore_ascii_case("adv"));
            let g = suffix.split(' ').find_map(group);
            named
                .filter(|c| c.adv == adv && g.is_none_or(|g| c.group == g))
                .map(|c| c.id)
                .collect()
        }
        None => {
            let all: Vec<_> = named.collect();
            let base: Vec<u32> = all.iter().filter(|c| !c.adv).map(|c| c.id).collect();
            match base.is_empty() {
                true => all.iter().map(|c| c.id).collect(),
                false => base,
            }
        }
    };
    match found[..] {
        [id] => Some(id),
        _ => None,
    }
}

/// KRCG's suffix for a vampire whose name others carry: its group when
/// they are of others (`G2`), `ADV` an advanced one.
pub fn suffix(c: &zvtes::crypt::CryptCard) -> Option<String> {
    let mut suffix = Vec::new();
    if index().multi_group.contains(c.name) {
        suffix.push(format!("G{}", c.group));
    }
    if c.adv {
        suffix.push("ADV".to_string());
    }
    (!suffix.is_empty()).then(|| suffix.join(" "))
}

/// A suffix's group: `G2`.
fn group(token: &str) -> Option<u8> {
    token.strip_prefix(['G', 'g'])?.parse().ok()
}

/// The cards the engine plays (`GET /cards`): KRCG id and the name a
/// decklist may give for it, the crypt then the library.
pub fn cards() -> Vec<(u32, String)> {
    let crypt = CRYPT.iter().map(|c| match suffix(c) {
        None => (c.id, c.name.to_string()),
        Some(s) => (c.id, format!("{} ({s})", c.name)),
    });
    let library = LIBRARY.iter().map(|c| (c.id, c.name.to_string()));
    crypt.chain(library).collect()
}

/// Normalizes `seat`'s decklist to KRCG ids (summing duplicate keys) so
/// future shared card names cannot alter a recorded deck; rejects any
/// unknown key.
pub fn by_id(seat: Seat, list: &DeckList) -> Result<DeckList, SpecError> {
    let idx = index();
    let mut out = DeckList::new();
    let mut unsupported = Vec::new();
    for (key, &n) in list {
        if n == 0 {
            continue;
        }
        match id_of(key) {
            Some(id) if idx.by_id.contains_key(&id) => {
                let copies = out.entry(id.to_string()).or_default();
                *copies = copies.saturating_add(n);
            }
            _ => unsupported.push(key.clone()),
        }
    }
    if !unsupported.is_empty() {
        return Err(SpecError::Unsupported {
            seat,
            cards: unsupported,
        });
    }
    Ok(out)
}

/// Resolve `seat`'s decklist against the engine's pool: cards it does not
/// define named, a deck too small to deal (4 crypt, 7 library) or with a
/// card counted past 255 refused, not clamped.
pub fn resolve(seat: Seat, list: &DeckList) -> Result<Resolved, SpecError> {
    let list = by_id(seat, list)?;
    let idx = index();
    let mut out = Resolved {
        crypt: Vec::new(),
        library: Vec::new(),
    };
    let (mut crypt, mut library) = (0u32, 0u32);
    let mut over = false;
    for (id, &n) in &list {
        let k: u32 = id.parse().expect("by_id's keys");
        over |= n > u8::MAX as u32;
        let copies = n.min(u8::MAX as u32) as u8;
        match idx.by_id.get(&k) {
            Some(&(true, i)) => {
                out.crypt.push((i, copies));
                crypt = crypt.saturating_add(n);
            }
            Some(&(false, i)) => {
                out.library.push((i, copies));
                library = library.saturating_add(n);
            }
            None => {}
        }
    }
    if over || (crypt as usize) < UNCONTROLLED_START || (library as usize) < HAND_SIZE {
        return Err(SpecError::DeckSize {
            seat,
            crypt,
            library,
        });
    }
    Ok(out)
}

/// `seat`'s deck as a game of `seats` takes it, or the refusal a game
/// would make (`POST /decks/check` answers it for a deck alone).
pub fn playable(seat: Seat, list: &DeckList, seats: usize) -> Result<Resolved, SpecError> {
    let deck = resolve(seat, list)?;
    // VEKN's two-player variant: its decks only (rules-digest §18.5).
    if seats == 2 {
        two_player_legal(seat, &deck)?;
    }
    Ok(deck)
}

/// Shared by any number of seats (its card's text makes it no contest).
const FREE: &str = "Anarch Convert";

/// A crypt by vampire name (a contest's: advanced and base, every group,
/// one vampire), its copies.
pub type Crypt = HashMap<&'static str, u32>;

/// A crypt (CRYPT index, copies), by vampire name.
pub fn crypt(cards: &[(u16, u8)]) -> Crypt {
    let mut out = Crypt::new();
    for &(i, n) in cards {
        *out.entry(CRYPT[i as usize].name).or_default() += u32::from(n);
    }
    out
}

/// Scores table crypt sharing (owner, 2026-11-28): returns vampires
/// beyond one shared 1–2-copy exception (aside from Anarch Convert)
/// and total shared copies; 0 means the table qualifies.
pub fn contest(table: &[&Crypt]) -> (usize, u32) {
    let mut held: HashMap<&str, Vec<u32>> = HashMap::new();
    for c in table {
        for (&name, &n) in c.iter() {
            held.entry(name).or_default().push(n);
        }
    }
    let shared: Vec<&Vec<u32>> = held
        .iter()
        .filter(|(&name, h)| name != FREE && h.len() > 1)
        .map(|(_, h)| h)
        .collect();
    let over_two = shared.iter().filter(|h| h.iter().any(|&n| n > 2)).count();
    let beyond = shared.len().saturating_sub(1) + over_two;
    (beyond, shared.iter().map(|h| h.iter().sum::<u32>()).sum())
}

/// Random draws tried before the least-sharing one is kept.
const TRIES: usize = 256;

/// Deals `open` distinct decks from `pool` around `sent` that qualify
/// under `contest`, or picks the least-sharing draw after `TRIES` tries.
pub fn deal(sent: &[Crypt], pool: &[&Crypt], open: usize, rng: &mut Rng) -> Vec<usize> {
    deal_weighted(sent, pool, None, open, rng)
}

/// Like [`deal`], optionally weighting candidate draws (Efraimidis–Spirakis
/// weighted order) so higher-weight decks appear more often while keeping the
/// same crypt-contest minimization.
pub fn deal_weighted(
    sent: &[Crypt],
    pool: &[&Crypt],
    weights: Option<&[f64]>,
    open: usize,
    rng: &mut Rng,
) -> Vec<usize> {
    debug_assert!(weights.is_none_or(|w| w.len() == pool.len()));
    let mut best: Option<((usize, u32), Vec<usize>)> = None;
    for _ in 0..TRIES {
        let mut order: Vec<usize> = (0..pool.len()).collect();
        match weights {
            None => rng.shuffle(&mut order),
            Some(w) => {
                let mut keyed: Vec<(usize, f64)> = (0..pool.len())
                    .map(|i| {
                        let u = ((rng.next_u64() >> 11) + 1) as f64 / ((1u64 << 53) as f64 + 1.0);
                        (i, u.ln() / w[i].max(f64::MIN_POSITIVE))
                    })
                    .collect();
                keyed.sort_by(|a, b| b.1.total_cmp(&a.1));
                order = keyed.into_iter().map(|(i, _)| i).collect();
            }
        }
        let mut picked: Vec<usize> = Vec::new();
        for _ in 0..open {
            let table = |extra: usize| {
                let mut t: Vec<&Crypt> = sent.iter().collect();
                t.extend(picked.iter().chain([&extra]).map(|&p| pool[p]));
                contest(&t)
            };
            let free = order.iter().copied().filter(|p| !picked.contains(p));
            let pick = free
                .clone()
                .find(|&p| table(p).0 == 0)
                .or_else(|| free.min_by_key(|&p| table(p)))
                .expect("a bot pool larger than the table");
            picked.push(pick);
        }
        let mut t: Vec<&Crypt> = sent.iter().collect();
        t.extend(picked.iter().map(|&p| pool[p]));
        let cost = contest(&t);
        if best.as_ref().is_none_or(|(b, _)| cost < *b) {
            best = Some((cost, picked));
        }
        if best.as_ref().is_some_and(|(b, _)| b.0 == 0) {
            break;
        }
    }
    best.expect("a draw tried").1
}

/// The decklist of one of the engine's decks (precons, minis, TWDA).
pub fn list_of(deck: &Deck) -> DeckList {
    let crypt = deck.crypt.iter().map(|&(c, n)| (CRYPT[c as usize].id, n));
    let library = deck
        .library
        .iter()
        .map(|&(c, n)| (LIBRARY[c as usize].id, n));
    crypt
        .chain(library)
        .map(|(id, n)| (id.to_string(), n as u32))
        .collect()
}

/// Every deck the engine ships, in catalog order, cached once.
pub(crate) fn catalog_ref() -> &'static [(String, DeckList)] {
    static CATALOG: OnceLock<Vec<(String, DeckList)>> = OnceLock::new();
    CATALOG.get_or_init(|| {
        Deck::all()
            .map(|d| (d.name.to_string(), list_of(&d)))
            .collect()
    })
}

/// Every deck the engine ships, in catalog order.
pub fn catalog() -> Vec<(String, DeckList)> {
    catalog_ref().to_vec()
}

/// Catalog decks in order with kind (precon, starter, or TWDA metadata).
pub fn catalog_decks() -> Vec<zvtes_api::CatalogDeck> {
    use zvtes::decks::Kind;
    use zvtes_api::DeckKind;
    Deck::all()
        .map(|d| {
            let (kind, t) = match d.kind {
                Kind::Precon => (DeckKind::Precon, None),
                Kind::Starter => (DeckKind::Starter, None),
                Kind::Twda(t) => (DeckKind::Twda, Some(t)),
            };
            zvtes_api::CatalogDeck {
                name: d.name.into(),
                title: d.title().into(),
                kind,
                list: list_of(&d),
                twda: t.map(|t| t.id.into()),
                event: t.map(|t| t.event.into()),
                date: t.map(|t| t.date.into()),
            }
        })
        .collect()
}

/// VEKN's two-player variant's decks (`data/two-player.json`, from
/// `scripts/two_player.py`): the cards it allows, its suggested lists.
#[derive(serde::Deserialize)]
struct TwoPlayer {
    allowed: Vec<Allowed>,
    decks: Vec<TwoPlayerList>,
}

#[derive(serde::Deserialize)]
struct Allowed {
    id: u32,
}

#[derive(serde::Deserialize)]
struct TwoPlayerList {
    name: String,
    cards: DeckList,
}

fn two_player() -> &'static TwoPlayer {
    static DATA: std::sync::OnceLock<TwoPlayer> = std::sync::OnceLock::new();
    DATA.get_or_init(|| {
        serde_json::from_str(include_str!("../../../data/two-player.json"))
            .expect("data/two-player.json")
    })
}

/// VEKN's suggested two-player decklists, by name (`GET
/// /catalog?seats=2`).
pub fn two_player_catalog() -> Vec<(String, DeckList)> {
    two_player()
        .decks
        .iter()
        .map(|d| (d.name.clone(), d.cards.clone()))
        .collect()
}

/// A deck resolved for a two-player game, within the variant's rules: a
/// library of 40 to 60, every card on its list; else the cards off it.
pub fn two_player_legal(seat: Seat, deck: &Resolved) -> Result<(), SpecError> {
    static ALLOWED: OnceLock<HashSet<u32>> = OnceLock::new();
    let allowed = ALLOWED.get_or_init(|| two_player().allowed.iter().map(|a| a.id).collect());
    let ids = deck
        .crypt
        .iter()
        .map(|&(c, _)| CRYPT[c as usize].id)
        .chain(deck.library.iter().map(|&(c, _)| LIBRARY[c as usize].id));
    let cards: Vec<String> = ids
        .filter(|id| !allowed.contains(id))
        .map(|id| id.to_string())
        .collect();
    let library: u32 = deck.library.iter().map(|&(_, n)| u32::from(n)).sum();
    if cards.is_empty() && (40..=60).contains(&library) {
        return Ok(());
    }
    Err(SpecError::TwoPlayerDeck {
        seat,
        cards,
        library,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_shipped_deck_resolves_to_itself() {
        for deck in Deck::all() {
            let r = resolve(0, &list_of(&deck)).expect(deck.name);
            let mut crypt = deck.crypt.to_vec();
            let mut library = deck.library.to_vec();
            crypt.sort_by_key(|&(c, _)| CRYPT[c as usize].id);
            library.sort_by_key(|&(c, _)| LIBRARY[c as usize].id);
            let mut got = r.clone();
            got.crypt.sort_by_key(|&(c, _)| CRYPT[c as usize].id);
            got.library.sort_by_key(|&(c, _)| LIBRARY[c as usize].id);
            assert_eq!((got.crypt, got.library), (crypt, library), "{}", deck.name);
        }
    }

    #[test]
    fn unsupported_ids_are_named() {
        let mut list = list_of(&Deck::precon(0));
        list.insert("100000".into(), 1);
        list.insert("not-an-id".into(), 2);
        assert_eq!(
            resolve(1, &list),
            Err(SpecError::Unsupported {
                seat: 1,
                cards: vec!["100000".into(), "not-an-id".into()]
            })
        );
    }

    #[test]
    fn a_deck_too_small_to_deal_is_refused() {
        let list: DeckList = [(CRYPT[0].id.to_string(), 3), (LIBRARY[0].id.to_string(), 7)]
            .into_iter()
            .collect();
        assert_eq!(
            resolve(0, &list),
            Err(SpecError::DeckSize {
                seat: 0,
                crypt: 3,
                library: 7
            })
        );
    }

    /// VEKN's suggested two-player lists are within its rules, every one
    /// the engine plays.
    #[test]
    fn the_two_player_lists_are_legal() {
        let lists = two_player_catalog();
        assert_eq!(lists.len(), 18);
        for (name, list) in &lists {
            let r = resolve(0, list).expect(name);
            assert_eq!(two_player_legal(0, &r), Ok(()), "{name}");
        }
    }

    /// VEKN's 2026-12-07 two-player additions are legal under
    /// `two_player_legal` (V5 group only for multi-group vampires).
    #[test]
    fn two_player_2026_12_07_additions_are_legal() {
        let mut list = two_player_catalog()[0].1.clone();
        let backroom_deal = id_of("Backroom Deal").expect("Backroom Deal");
        let aisling_g6 = id_of("Aisling Sturbridge (G6)").expect("Aisling Sturbridge (G6)");
        let aisling_g2 = id_of("Aisling Sturbridge (G2)").expect("Aisling Sturbridge (G2)");
        list.insert(backroom_deal.to_string(), 1);
        list.insert(aisling_g6.to_string(), 1);
        let r = resolve(0, &list).expect("deck with 2026-12-07 additions");
        assert_eq!(two_player_legal(0, &r), Ok(()));

        list.insert(aisling_g2.to_string(), 1);
        let r_legacy = resolve(0, &list).expect("deck with legacy Aisling");
        assert!(matches!(
            two_player_legal(0, &r_legacy),
            Err(SpecError::TwoPlayerDeck { seat: 0, cards, .. })
                if cards == vec![aisling_g2.to_string()]
        ));
    }

    /// Every card resolves from the name `cards()` gives it, in any case;
    /// a vampire's name several carry, bare, is refused, not guessed.
    #[test]
    fn a_card_is_found_by_its_name() {
        for (id, name) in cards() {
            assert_eq!(id_of(&name), Some(id), "{name}");
            assert_eq!(id_of(&name.to_lowercase()), Some(id), "{name}");
        }
        let theo = |g: u8, adv: bool| {
            CRYPT
                .iter()
                .find(|c| c.name == "Theo Bell" && c.group == g && c.adv == adv)
                .unwrap()
                .id
        };
        assert_eq!(id_of("Theo Bell (G2)"), Some(theo(2, false)));
        assert_eq!(id_of("Theo Bell (G6)"), Some(theo(6, false)));
        assert_eq!(id_of("Theo Bell"), None);
        // The one advanced card (G2, round 26).
        assert_eq!(id_of("Theo Bell (ADV)"), Some(theo(2, true)));
        assert_eq!(id_of("Theo Bell (G2 ADV)"), Some(theo(2, true)));
    }

    /// A list by ids is its own `by_id` (records and goldens unchanged);
    /// one by names becomes it, a card named twice one key, its copies
    /// summed.
    #[test]
    fn a_list_by_names_is_keyed_by_ids() {
        let list = list_of(&Deck::precon(0));
        assert_eq!(by_id(0, &list), Ok(list.clone()));
        let names: std::collections::HashMap<u32, String> = cards().into_iter().collect();
        let mut named: DeckList = list
            .iter()
            .map(|(id, &n)| (names[&id.parse::<u32>().unwrap()].clone(), n))
            .collect();
        let (first, &n) = list.iter().next().unwrap();
        named.insert(first.clone(), 1);
        let mut want = list.clone();
        *want.get_mut(first).unwrap() = n + 1;
        assert_eq!(by_id(0, &named), Ok(want));
    }

    /// A count past what the engine holds is refused, not clamped.
    #[test]
    fn a_count_past_255_is_refused() {
        let mut list = list_of(&Deck::precon(0));
        let (id, _) = list
            .iter()
            .next_back()
            .map(|(k, v)| (k.clone(), *v))
            .unwrap();
        list.insert(id.clone(), 300);
        assert!(matches!(resolve(0, &list), Err(SpecError::DeckSize { .. })));
        // Named twice, its copies summed past what a count holds: refused,
        // not wrapped to a few copies.
        let names: std::collections::HashMap<u32, String> = cards().into_iter().collect();
        list.insert(id.clone(), u32::MAX);
        list.insert(names[&id.parse::<u32>().unwrap()].clone(), 5);
        assert!(matches!(resolve(0, &list), Err(SpecError::DeckSize { .. })));
    }
}
