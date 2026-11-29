//! Decklists: the 14 full-size V5 precons (the v1 training roster, DESIGN
//! §3), the 14 New Blood mini-starters, the anniversary decks (reviewed
//! decklists), joined from the generated crypt and library tables, and the
//! recent tournament-winning decks fully in the pool (`twda.rs`,
//! gen_twda.py's `WINDOW_MONTHS`).

use crate::crypt::{ANNIVERSARY_PRECONS, MINI_PRECONS, PRECONS, SABBAT_PRECONS};
use crate::library::{ANNIVERSARY_LIBRARIES, MINI_LIBRARIES, PRECON_LIBRARIES, SABBAT_LIBRARIES};
use crate::twda::{Decklist, TWDA};

/// Cards and copies: (CRYPT or LIBRARY index, copies).
pub type CardList<'a> = &'a [(u16, u8)];

/// A decklist: crypt and library as (CRYPT / LIBRARY index, copies).
#[derive(Clone, Copy, Debug)]
pub struct Deck {
    pub name: &'static str,
    pub crypt: &'static [(u16, u8)],
    pub library: &'static [(u16, u8)],
    pub kind: Kind,
}

/// What a decklist is.
#[derive(Clone, Copy, Debug)]
pub enum Kind {
    /// A preconstructed deck: the full-size precons, the anniversary and
    /// the Sabbat V5 decks.
    Precon,
    /// A New Blood mini-starter: a half deck, never trained on (DESIGN §3).
    Starter,
    /// A tournament-winning deck, with its archive entry (title, event,
    /// date, id).
    Twda(&'static Decklist),
}

impl Deck {
    /// The full-size precon `i` (`PRECONS` order).
    pub fn precon(i: usize) -> Deck {
        Deck {
            name: PRECONS[i].0,
            crypt: PRECONS[i].1,
            library: PRECON_LIBRARIES[i].1,
            kind: Kind::Precon,
        }
    }

    /// The New Blood mini-starter `i` (`MINI_PRECONS` order).
    pub fn mini(i: usize) -> Deck {
        Deck {
            name: MINI_PRECONS[i].0,
            crypt: MINI_PRECONS[i].1,
            library: MINI_LIBRARIES[i].1,
            kind: Kind::Starter,
        }
    }

    /// The anniversary deck `i` (`ANNIVERSARY_PRECONS` order).
    pub fn anniversary(i: usize) -> Deck {
        Deck {
            name: ANNIVERSARY_PRECONS[i].0,
            crypt: ANNIVERSARY_PRECONS[i].1,
            library: ANNIVERSARY_LIBRARIES[i].1,
            kind: Kind::Precon,
        }
    }

    /// The Sabbat V5 precon `i` (`SABBAT_PRECONS` order).
    pub fn sabbat(i: usize) -> Deck {
        Deck {
            name: SABBAT_PRECONS[i].0,
            crypt: SABBAT_PRECONS[i].1,
            library: SABBAT_LIBRARIES[i].1,
            kind: Kind::Precon,
        }
    }

    /// The TWDA deck `i` (`TWDA` order).
    pub fn twda(i: usize) -> Deck {
        let d = &TWDA[i];
        Deck {
            name: d.name,
            crypt: d.crypt,
            library: d.library,
            kind: Kind::Twda(d),
        }
    }

    /// The deck's own name: a TWDA deck's archive title; a precon's or a
    /// starter's name without its set (`gen_crypt.py` writes `deck (set)`,
    /// the deck with no parenthesis of its own, a set may: `Fifth Edition
    /// (Anarch)`; `precon_names_are_deck_then_set`).
    pub fn title(&self) -> &'static str {
        match self.kind {
            Kind::Twda(t) => t.title,
            Kind::Precon | Kind::Starter => {
                self.name.split_once(" (").map_or(self.name, |(t, _)| t)
            }
        }
    }

    /// Every decklist: the precons, the minis, the anniversary decks, the
    /// Sabbat V5 precons, then the TWDA decks.
    pub fn all() -> impl Iterator<Item = Deck> {
        (0..PRECONS.len())
            .map(Deck::precon)
            .chain((0..MINI_PRECONS.len()).map(Deck::mini))
            .chain((0..ANNIVERSARY_PRECONS.len()).map(Deck::anniversary))
            .chain((0..SABBAT_PRECONS.len()).map(Deck::sabbat))
            .chain((0..TWDA.len()).map(Deck::twda))
    }

    /// The share of crypt two decks have in common: shared copies over the
    /// smaller crypt. Tables avoid seating decks sharing more than 20%
    /// (owner, 2026-09-28: crippling contests; `crates/py`).
    pub fn crypt_share(&self, other: &Deck) -> f32 {
        let shared: u32 = self
            .crypt
            .iter()
            .filter_map(|&(c, n)| {
                other
                    .crypt
                    .iter()
                    .find(|&&(o, _)| o == c)
                    .map(|&(_, m)| n.min(m) as u32)
            })
            .sum();
        let size = |d: &Deck| d.crypt.iter().map(|&(_, n)| n as u32).sum::<u32>();
        shared as f32 / size(self).min(size(other)).max(1) as f32
    }

    /// The deck's clan: the clan with the most crypt copies (ties: the
    /// first in crypt order). Training draws a clan, then a deck of it.
    pub fn clan(&self) -> &'static str {
        let mut counts: Vec<(&'static str, u32)> = Vec::new();
        for &(c, n) in self.crypt {
            let clan = crate::crypt::CRYPT[c as usize].clan;
            match counts.iter_mut().find(|(k, _)| *k == clan) {
                Some((_, m)) => *m += n as u32,
                None => counts.push((clan, n as u32)),
            }
        }
        let best = counts.iter().map(|&(_, n)| n).max().unwrap_or(0);
        counts
            .into_iter()
            .find(|&(_, n)| n == best)
            .map_or("", |(k, _)| k)
    }

    /// The deck's path: the path with the most crypt copies, if any (ties:
    /// the first in crypt order).
    pub fn path(&self) -> Option<&'static str> {
        let mut counts: Vec<(&'static str, u32)> = Vec::new();
        for &(c, n) in self.crypt {
            let Some(p) = crate::crypt::CRYPT[c as usize].path else {
                continue;
            };
            match counts.iter_mut().find(|(k, _)| *k == p) {
                Some((_, m)) => *m += n as u32,
                None => counts.push((p, n as u32)),
            }
        }
        let best = counts.iter().map(|&(_, n)| n).max()?;
        counts.into_iter().find(|&(_, n)| n == best).map(|(k, _)| k)
    }

    /// What training draws a seat's deck by (owner, 2026-10-05): a Sabbat
    /// V5 precon's path — a category apart from clans —, any other deck's
    /// clan.
    pub fn category(&self) -> &'static str {
        if SABBAT_PRECONS.iter().any(|p| p.0 == self.name) {
            self.path().unwrap_or("")
        } else {
            self.clan()
        }
    }

    /// The crypt as a list of cards, one entry per copy.
    pub fn crypt_cards(&self) -> Vec<u16> {
        expand(self.crypt)
    }

    /// The library as a list of cards, one entry per copy.
    pub fn library_cards(&self) -> Vec<u16> {
        expand(self.library)
    }
}

pub(crate) fn expand(list: &[(u16, u8)]) -> Vec<u16> {
    list.iter()
        .flat_map(|&(card, copies)| std::iter::repeat_n(card, copies as usize))
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::crypt::CRYPT;
    use crate::library::LIBRARY;

    #[test]
    fn precon_names_are_deck_then_set() {
        for d in Deck::all().filter(|d| !matches!(d.kind, Kind::Twda(_))) {
            let set = d
                .name
                .strip_prefix(d.title())
                .and_then(|r| r.strip_prefix(" ("));
            assert!(set.is_some_and(|s| s.ends_with(')')), "{}", d.name);
            assert!(!d.title().contains(['(', ')']), "{}", d.name);
        }
        assert_eq!(Deck::precon(0).title(), "Hecata");
        let banu = Deck::all().find(|d| d.name == "Banu Haqim (Fifth Edition (Anarch))");
        assert_eq!(banu.map(|d| d.title()), Some("Banu Haqim"));
        assert_eq!(Deck::twda(0).title(), crate::twda::TWDA[0].title);
        // A TWDA name is its archive fields, joined (the server's taught
        // decks check a measure's event and date against them).
        for t in &crate::twda::TWDA {
            assert_eq!(t.name, format!("{} ({}, {})", t.title, t.event, t.date));
        }
    }

    #[test]
    fn crypt_share_counts_copies_over_the_smaller_crypt() {
        let a = Deck::precon(0);
        assert_eq!(a.crypt_share(&a), 1.0);
        let b = Deck {
            name: "half",
            crypt: &[],
            library: &[],
            kind: Kind::Starter,
        };
        assert_eq!(a.crypt_share(&b), 0.0);
        // Distinct precons of one clan share some vampires, others none.
        let shares: Vec<f32> = (1..14).map(|i| a.crypt_share(&Deck::precon(i))).collect();
        assert!(shares.iter().all(|&x| (0.0..=1.0).contains(&x)));
    }

    #[test]
    fn every_precon_is_its_own_clan() {
        let mut clans: Vec<&str> = (0..14).map(|i| Deck::precon(i).clan()).collect();
        clans.sort();
        clans.dedup();
        assert_eq!(clans.len(), 14);
    }

    #[test]
    fn decklists_are_complete() {
        assert_eq!(PRECONS.len(), 14);
        assert_eq!(MINI_PRECONS.len(), 14);
        for (i, (name, _)) in PRECON_LIBRARIES.iter().enumerate() {
            assert_eq!(*name, PRECONS[i].0);
        }
        for (i, (name, _)) in MINI_LIBRARIES.iter().enumerate() {
            assert_eq!(*name, MINI_PRECONS[i].0);
        }
        assert_eq!(ANNIVERSARY_PRECONS.len(), ANNIVERSARY_LIBRARIES.len());
        assert_eq!(SABBAT_PRECONS.len(), SABBAT_LIBRARIES.len());
        for (i, (name, _)) in SABBAT_LIBRARIES.iter().enumerate() {
            assert_eq!(*name, SABBAT_PRECONS[i].0);
        }
        for (i, (name, _)) in ANNIVERSARY_LIBRARIES.iter().enumerate() {
            assert_eq!(*name, ANNIVERSARY_PRECONS[i].0);
        }
        for deck in Deck::all() {
            let (crypt, library) = (deck.crypt_cards(), deck.library_cards());
            assert!(crypt.iter().all(|&c| (c as usize) < CRYPT.len()));
            assert!(library.iter().all(|&c| (c as usize) < LIBRARY.len()));
            let (crypt_sizes, sizes) = match deck.name {
                n if MINI_PRECONS.iter().any(|p| p.0 == n) => (6..=6, 48..=49),
                n if PRECONS.iter().any(|p| p.0 == n) => (12..=12, 77..=77),
                n if ANNIVERSARY_PRECONS.iter().any(|p| p.0 == n) => (12..=12, 88..=88),
                n if SABBAT_PRECONS.iter().any(|p| p.0 == n) => (12..=12, 77..=77),
                // Tournament-legal (tournament rules 6.2: crypt 12+, library
                // 60–90; rulebook: "no maximum limit" on the crypt).
                _ => (12..=usize::MAX, 60..=90),
            };
            assert!(crypt_sizes.contains(&crypt.len()), "{}", deck.name);
            assert!(sizes.contains(&library.len()), "{}", deck.name);
        }
    }
}
