//! A bot seat sent with no deck is dealt one (protocol §10 `POST /games`):
//! under `mix` (default), the precons and the tournament winners the served
//! weights play well (a measured VP share of `MIN_VP_SHARE` or more); under
//! `meta`, only those qualifying tournament winners, weighted sublinearly
//! (`sqrt(wins)`) toward widespread 18-month TWDA archetypes; at two seats
//! VEKN's two-player lists (the variant's only decks, protocol §1), around
//! every seat's crypt, the human's included, by `deck::deal_weighted`.

use std::collections::HashMap;

use zvtes::rng::Rng;
use zvtes_api::{DeckKind, DeckList, GameSpec, Player};
use zvtes_host::deck::{self, Crypt};

/// The least VP share the served weights take with a tournament winner
/// for the bots to play it.
const MIN_VP_SHARE: f64 = 0.15;

/// Minimum qualifying TWDA decks required for a standalone `meta` pool
/// (a 5-seat table deals up to 4 bots).
const MIN_META_POOL: usize = 4;

/// A deck of the pool: its catalog name, list, crypt, and sampling weight.
pub struct Pooled {
    pub name: String,
    list: DeckList,
    crypt: Crypt,
    weight: f64,
}

fn crypt(list: &DeckList) -> Crypt {
    deck::resolve(0, list)
        .map(|d| deck::crypt(&d.crypt))
        .unwrap_or_default()
}

/// The `mix` bot pool: catalog precons plus measured winners, uniform.
pub fn pool(taught: Option<&zvtes_api::TaughtDecks>) -> Vec<Pooled> {
    let precons = zvtes_host::catalog_decks()
        .into_iter()
        .filter(|d| d.kind == DeckKind::Precon)
        .map(|d| (d.name, d.list, 1.0));
    let winners = taught
        .into_iter()
        .flat_map(|t| &t.decks)
        .filter(|d| d.strength.vp_share >= MIN_VP_SHARE)
        .map(|d| (d.strength.name.clone(), d.list.clone(), 1.0));
    pooled(precons.chain(winners))
}

/// The `meta` bot pool: only measured winners (`vp_share >= MIN_VP_SHARE`),
/// weighted sublinearly (`sqrt(wins)`) by 18-month TWDA archetype win count;
/// falls back to [`pool`] when fewer than `MIN_META_POOL` qualify.
pub fn meta_pool(taught: Option<&zvtes_api::TaughtDecks>) -> Vec<Pooled> {
    let wins: HashMap<&str, u16> = zvtes::twda::TWDA.iter().map(|d| (d.name, d.wins)).collect();
    let winners: Vec<(String, DeckList, f64)> = taught
        .into_iter()
        .flat_map(|t| &t.decks)
        .filter(|d| d.strength.vp_share >= MIN_VP_SHARE)
        .map(|d| {
            let w = f64::from(
                wins.get(d.strength.name.as_str())
                    .copied()
                    .unwrap_or(1)
                    .max(1),
            );
            (d.strength.name.clone(), d.list.clone(), w.sqrt())
        })
        .collect();
    if winners.len() < MIN_META_POOL {
        return pool(taught);
    }
    pooled(winners.into_iter())
}

/// The two-player pool: VEKN's suggested lists (`GET /catalog?seats=2`).
pub fn two_player_pool() -> Vec<Pooled> {
    pooled(
        zvtes_host::two_player_catalog()
            .into_iter()
            .map(|(n, l)| (n, l, 1.0)),
    )
}

fn pooled(decks: impl Iterator<Item = (String, DeckList, f64)>) -> Vec<Pooled> {
    decks
        .map(|(name, list, weight)| {
            let crypt = crypt(&list);
            Pooled {
                name,
                list,
                crypt,
                weight,
            }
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
    let weights: Option<Vec<f64>> = pool
        .iter()
        .any(|p| (p.weight - 1.0).abs() > f64::EPSILON)
        .then(|| pool.iter().map(|p| p.weight).collect());
    let picked = deck::deal_weighted(
        &sent,
        &crypts,
        weights.as_deref(),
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
            bot_pool: None,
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

    /// `meta_pool` holds only qualifying TWDA winners (`vp_share >= 0.15`),
    /// zero precons, weighted by `sqrt(wins)`, and falls back to `pool` when
    /// unmeasured.
    #[test]
    fn meta_pool_excludes_precons_and_weak_decks_and_weights_by_meta() {
        assert_eq!(meta_pool(None).len(), pool(None).len());
        let twda: Vec<_> = zvtes_host::catalog_decks()
            .into_iter()
            .filter(|d| d.kind == DeckKind::Twda)
            .collect();
        let mut by_wins: Vec<_> = zvtes::twda::TWDA
            .iter()
            .filter_map(|t| {
                twda.iter()
                    .find(|d| d.name == t.name)
                    .map(|d| (t.wins, d.clone()))
            })
            .collect();
        by_wins.sort_by_key(|(w, _)| std::cmp::Reverse(*w));
        let top = &by_wins[0];
        let low_start = by_wins.len() - 4;
        assert!(top.0 >= 16 && by_wins[low_start].0 == 1);
        let mk = |d: &zvtes_api::CatalogDeck, vp_share: f64| zvtes_api::TaughtDeck {
            title: d.title.clone(),
            list: d.list.clone(),
            strength: zvtes_api::DeckMeasure {
                name: d.name.clone(),
                twda: d.twda.clone().unwrap_or_default(),
                event: d.event.clone().unwrap_or_default(),
                date: d.date.clone().unwrap_or_default(),
                games: 100,
                wins: 20,
                vp: 1.0,
                vp_share,
            },
        };
        let mut decks = vec![mk(&top.1, 0.25)];
        for (_, d) in &by_wins[low_start..low_start + 3] {
            decks.push(mk(d, 0.20));
        }
        let weak = &by_wins[low_start + 3].1;
        decks.push(mk(weak, 0.14));
        let taught = zvtes_api::TaughtDecks {
            weights: "w".into(),
            engine: "e".into(),
            measured: "2026-12-12".into(),
            measure: "m".into(),
            decks,
        };
        let mp = meta_pool(Some(&taught));
        let names: Vec<&str> = mp.iter().map(|p| p.name.as_str()).collect();
        assert_eq!(mp.len(), 4);
        assert!(!names.contains(&weak.name.as_str()));
        let precon_names: std::collections::HashSet<String> = zvtes_host::catalog_decks()
            .into_iter()
            .filter(|d| d.kind == DeckKind::Precon)
            .map(|d| d.name)
            .collect();
        assert!(mp.iter().all(|p| !precon_names.contains(&p.name)));
        assert!((mp[0].weight - f64::from(top.0).sqrt()).abs() < 1e-9);
        assert!((mp[1].weight - 1.0).abs() < 1e-9);

        // Over 400 2-seat-like single-bot draws, the high-win archetype is
        // dealt substantially more often than a 1-win deck.
        let mut top_hits = 0usize;
        let mut low_hits = 0usize;
        let human = zvtes_host::catalog_decks()
            .into_iter()
            .find(|d| d.kind == DeckKind::Precon)
            .unwrap();
        for seed in 0u128..400 {
            let mut spec = GameSpec {
                seed: None,
                time_limit: None,
                spectator_delay: None,
                client: None,
                bot_pool: Some(zvtes_api::BotPool::Meta),
                seats: vec![
                    SeatSpec {
                        name: "human".into(),
                        deck: human.list.clone(),
                        player: Player::Human {
                            settings: Default::default(),
                        },
                    },
                    SeatSpec {
                        name: "bot".into(),
                        deck: DeckList::new(),
                        player: Player::Bot {
                            profile: "network".into(),
                        },
                    },
                ],
            };
            let dealt = deal(&mut spec, &mp, seed);
            let picked = dealt[1].as_deref().unwrap();
            if picked == top.1.name {
                top_hits += 1;
            } else if picked == by_wins[low_start].1.name {
                low_hits += 1;
            }
        }
        assert!(
            top_hits > low_hits * 2,
            "expected meta-weighted top deck ({top_hits}) > 2x 1-win deck ({low_hits})"
        );
    }
}
