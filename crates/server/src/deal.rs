//! A bot seat sent with no deck is dealt one (protocol §10 `POST /games`):
//! from the bot pool, the precons and the tournament winners the served
//! weights play well (a measured VP share of `MIN_VP_SHARE` or more; owner,
//! 2026-11-08), at two seats VEKN's two-player lists (the variant's only
//! decks, protocol §1), around every seat's crypt, the human's included,
//! by `zvtes_host::deck::deal`.

use zvtes::rng::Rng;
use zvtes_api::{DeckKind, DeckList, GameSpec, Player};
use zvtes_host::deck::{self, Crypt};

/// The least VP share the served weights take with a tournament winner
/// for the bots to play it.
const MIN_VP_SHARE: f64 = 0.15;

/// A deck of the pool: its catalog name and list, and its crypt.
pub struct Pooled {
    pub name: String,
    list: DeckList,
    crypt: Crypt,
}

fn crypt(list: &DeckList) -> Crypt {
    deck::resolve(0, list)
        .map(|d| deck::crypt(&d.crypt))
        .unwrap_or_default()
}

/// The bot pool: the catalog's precons, then the measured winners.
pub fn pool(taught: Option<&zvtes_api::TaughtDecks>) -> Vec<Pooled> {
    let precons = zvtes_host::catalog_decks()
        .into_iter()
        .filter(|d| d.kind == DeckKind::Precon)
        .map(|d| (d.name, d.list));
    let winners = taught
        .into_iter()
        .flat_map(|t| &t.decks)
        .filter(|d| d.strength.vp_share >= MIN_VP_SHARE)
        .map(|d| (d.strength.name.clone(), d.list.clone()));
    pooled(precons.chain(winners))
}

/// The two-player pool: VEKN's suggested lists (`GET /catalog?seats=2`).
pub fn two_player_pool() -> Vec<Pooled> {
    pooled(zvtes_host::two_player_catalog().into_iter())
}

fn pooled(decks: impl Iterator<Item = (String, DeckList)>) -> Vec<Pooled> {
    decks
        .map(|(name, list)| {
            let crypt = crypt(&list);
            Pooled { name, list, crypt }
        })
        .collect()
}

/// Deals every bot seat of `spec` sent with no deck, the others' decks
/// as sent; each seat's dealt deck by its catalog name.
pub fn deal(spec: &mut GameSpec, pool: &[Pooled], seed: u128) -> Vec<Option<String>> {
    let open: Vec<usize> = (0..spec.seats.len())
        .filter(|&i| {
            matches!(spec.seats[i].player, Player::Bot { .. }) && spec.seats[i].deck.is_empty()
        })
        .collect();
    let mut dealt = vec![None; spec.seats.len()];
    if open.is_empty() {
        return dealt;
    }
    let sent: Vec<Crypt> = (0..spec.seats.len())
        .filter(|i| !open.contains(i))
        .map(|i| crypt(&spec.seats[i].deck))
        .collect();
    let crypts: Vec<&Crypt> = pool.iter().map(|p| &p.crypt).collect();
    let picked = deck::deal(
        &sent,
        &crypts,
        open.len(),
        &mut Rng::from_seed(seed, 0x5EA7_DEA1, 0),
    );
    for (&seat, p) in open.iter().zip(picked) {
        spec.seats[seat].deck = pool[p].list.clone();
        dealt[seat] = Some(pool[p].name.clone());
    }
    dealt
}

#[cfg(test)]
mod tests {
    use super::*;
    use zvtes_api::spec::SeatSpec;
    use zvtes_host::deck::contest;

    fn table(human: &DeckList) -> GameSpec {
        GameSpec {
            seed: None,
            time_limit: None,
            spectator_delay: None,
            client: None,
            seats: (0..4)
                .map(|i| SeatSpec {
                    name: format!("seat {i}"),
                    deck: if i == 1 {
                        human.clone()
                    } else {
                        DeckList::new()
                    },
                    player: if i == 1 {
                        Player::Human {
                            settings: Default::default(),
                        }
                    } else {
                        Player::Bot {
                            profile: "network".into(),
                        }
                    },
                })
                .collect(),
        }
    }

    /// Around each precon a human brings, the three bots share no vampire
    /// with each other nor with the human beyond Anarch Convert and one at
    /// 1–2 copies.
    #[test]
    fn the_bots_are_dealt_crypts_contesting_nothing_beyond_the_exception() {
        let pool = pool(None);
        for (seed, human) in pool.iter().enumerate() {
            let mut spec = table(&human.list);
            let dealt = deal(&mut spec, &pool, seed as u128);
            assert_eq!(dealt.iter().flatten().count(), 3);
            assert!(dealt[1].is_none(), "the human's deck as sent");
            assert_eq!(spec.seats[1].deck, human.list);
            let crypts: Vec<Crypt> = spec.seats.iter().map(|s| crypt(&s.deck)).collect();
            let t: Vec<&Crypt> = crypts.iter().collect();
            assert_eq!(contest(&t).0, 0, "around {}: {dealt:?}", human.name);
        }
    }

    /// At two seats the bot is dealt one of VEKN's two-player lists, a deck
    /// the variant plays, sharing nothing with the human's beyond the
    /// exception.
    #[test]
    fn a_two_seat_bot_is_dealt_a_two_player_list() {
        let pool = two_player_pool();
        for (seed, human) in pool.iter().enumerate() {
            let mut spec = table(&human.list);
            spec.seats.truncate(2);
            let dealt = deal(&mut spec, &pool, seed as u128);
            assert!(dealt[0].is_some() && dealt[1].is_none());
            zvtes_host::deck::playable(0, &spec.seats[0].deck, 2).expect("a two-player deck");
            let crypts: Vec<Crypt> = spec.seats.iter().map(|s| crypt(&s.deck)).collect();
            assert_eq!(
                contest(&[&crypts[0], &crypts[1]]).0,
                0,
                "around {}",
                human.name
            );
        }
    }

    /// The pool: the precons, and the winners the served weights take a
    /// VP share of 0.15 or more with.
    #[test]
    fn the_pool_holds_the_precons_and_the_winners_played_well() {
        let path = concat!(
            env!("CARGO_MANIFEST_DIR"),
            "/tests/fixtures/taught.decks.json"
        );
        let weights = "b9035931a5276ec68d7c8c03b516861df8502d475a670579b9615cdc6c870d65";
        let mut taught = crate::load_taught(std::path::Path::new(path), Some(weights)).unwrap();
        taught.decks[0].strength.vp_share = 0.14;
        let names: Vec<String> = pool(Some(&taught)).into_iter().map(|p| p.name).collect();
        let precons = zvtes_host::catalog_decks()
            .into_iter()
            .filter(|d| d.kind == DeckKind::Precon)
            .count();
        assert_eq!(names.len(), precons + taught.decks.len() - 1);
        assert!(!names.contains(&taught.decks[0].strength.name));
        assert!(taught.decks[1..]
            .iter()
            .all(|d| names.contains(&d.strength.name)));
    }

    /// A bot's deck sent is played as sent; a table no deal clears shares
    /// least.
    #[test]
    fn a_sent_bot_deck_is_kept_and_the_least_sharing_draw_taken() {
        let pool = pool(None);
        let mut spec = table(&pool[0].list);
        spec.seats[2].deck = pool[0].list.clone();
        let dealt = deal(&mut spec, &pool, 7);
        assert_eq!(spec.seats[2].deck, pool[0].list);
        assert!(dealt[2].is_none() && dealt[0].is_some() && dealt[3].is_some());
        let crypts: Vec<Crypt> = spec.seats.iter().map(|s| crypt(&s.deck)).collect();
        let t: Vec<&Crypt> = crypts.iter().collect();
        let (beyond, _) = contest(&t);
        let twins = contest(&[&crypts[1], &crypts[2]]).0;
        assert_eq!(
            beyond, twins,
            "the dealt seats add no sharing to the twins'"
        );
    }
}
