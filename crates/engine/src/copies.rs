//! Card copy tracking (`CopyId`, `docs/online-plan.md`): bookkeeping
//! outside game-state hashing (`Pile` hashes card ids alone, `Untracked`
//! nothing); read by ownership/memory rules (LSJ 20001031), skipped for
//! unnumbered fixture cards.

use std::hash::{Hash, Hasher};
use std::ops::Deref;

use crate::game::Engine;
use crate::rng::Rng;
use crate::state::{GameState, MinionKind, CREATED};

/// Test fixture: assign `CopyId`s to unnumbered fixture cards.
#[cfg(feature = "fixtures")]
pub fn number_unnumbered(e: &mut Engine) {
    let st = &mut e.state;
    let counter = &mut st.copy_counter.0;
    let mut fresh = |c: &mut CopyId| {
        if *c == CopyId::NONE {
            *c = counter.deal();
        }
    };
    for s in &mut st.seats {
        for pile in [
            &mut s.crypt,
            &mut s.library,
            &mut s.hand,
            &mut s.ash,
            &mut s.ash_crypt,
            &mut s.removed,
            &mut s.removed_crypt,
            &mut s.research,
        ] {
            pile.copies.iter_mut().for_each(&mut fresh);
        }
        for slot in &mut s.uncontrolled {
            if slot.card != CREATED {
                fresh(&mut slot.copy.0);
            }
        }
    }
    for c in &mut st.cards {
        if !c.effect_only {
            fresh(&mut c.copy.0);
        }
        c.stored.copies.iter_mut().for_each(&mut fresh);
        if let Some((_, copy, _)) = c.held_vampire.as_mut() {
            fresh(&mut copy.0);
        }
    }
    for m in &mut st.minions {
        if matches!(
            m.kind,
            MinionKind::Vampire(_)
                | MinionKind::Imbued(_)
                | MinionKind::CryptAlly(_)
                | MinionKind::Represented { .. }
                | MinionKind::Token { .. }
        ) {
            fresh(&mut m.copy.0);
        }
        if m.merged.is_some() {
            fresh(&mut m.merged_copy.0);
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Place {
    Zone(u8, &'static str),
    /// Uncontrolled crypt card, or banished created vampire's library card.
    Uncontrolled(u8),
    /// Card in play (`stored`: stored on it or on a training card).
    Card {
        id: u32,
        stored: bool,
    },
    /// Crypt vampire or token in play (`merged`: base card).
    Minion {
        id: u32,
        merged: bool,
    },
    InFlight(u8),
    /// On a banished vampire in `seat`'s uncontrolled region (`slot`:
    /// vampire's copy, `stored`: arena index of host card if stored).
    Banished {
        seat: u8,
        slot: CopyId,
        stored: Option<u32>,
    },
    /// In `seat`'s uncontrolled region with training counters (out of play).
    Training(u8),
    /// Stored face down on a minion in play (`Minion::stored`).
    MinionStored(u32),
}

/// Copy census (`CopyId::NONE` for unnumbered fixture cards); ousted
/// seats' cards are absent (rulebook "Ending the Game").
pub fn census(e: &Engine) -> Vec<(CopyId, u16, Place)> {
    let st = &e.state;
    let mut out = Vec::new();
    let mut add = |copy: CopyId, card: u16, place: Place| out.push((copy, card, place));
    let mut banished = Vec::new();
    for (i, s) in st.seats.iter().enumerate() {
        let i = i as u8;
        for (name, pile) in [
            ("crypt", &s.crypt),
            ("library", &s.library),
            ("hand", &s.hand),
            ("ash", &s.ash),
            ("ash_crypt", &s.ash_crypt),
            ("removed", &s.removed),
            ("removed_crypt", &s.removed_crypt),
            ("research", &s.research),
        ] {
            for (card, copy) in pile.pairs() {
                add(copy, card, Place::Zone(i, name));
            }
        }
        for slot in &s.uncontrolled {
            if slot.card != CREATED {
                add(*slot.copy, slot.card, Place::Uncontrolled(i));
            }
            if let Some(b) = &slot.banished {
                for &c in &b.cards {
                    let own = st.cards[c.index()].body == Some(b.minion);
                    banished.push((c.0, i, *slot.copy, own));
                }
            }
        }
    }
    for (id, c) in st.cards.iter().enumerate() {
        let id = id as u32;
        let away = banished.iter().find(|&&(b, ..)| b == id);
        let (at, stored) = match away {
            Some(&(_, seat, slot, own)) => (
                match own {
                    true => Place::Uncontrolled(seat),
                    false => Place::Banished {
                        seat,
                        slot,
                        stored: None,
                    },
                },
                Place::Banished {
                    seat,
                    slot,
                    stored: Some(id),
                },
            ),
            None if c.training => (
                Place::Training(c.controller.0),
                Place::Card { id, stored: true },
            ),
            None => (
                Place::Card { id, stored: false },
                Place::Card { id, stored: true },
            ),
        };
        if (c.in_play || c.training || away.is_some()) && !c.effect_only {
            add(*c.copy, c.card, at);
        }
        for (card, copy) in c.stored.pairs() {
            add(copy, card, stored);
        }
        if let Some((card, copy, _)) = c.held_vampire {
            add(copy.0, card, stored);
        }
    }
    for (id, m) in st.minions.iter().enumerate() {
        let id = id as u32;
        if !m.in_play {
            continue;
        }
        match m.kind {
            MinionKind::Vampire(card)
            | MinionKind::Imbued(card)
            | MinionKind::CryptAlly(card)
            | MinionKind::Represented { card, .. }
            | MinionKind::Token { card, .. } => {
                add(*m.copy, card, Place::Minion { id, merged: false });
            }
            _ => {}
        }
        if let Some(base) = m.merged {
            add(*m.merged_copy, base, Place::Minion { id, merged: true });
        }
        for (card, copy) in m.stored.0.pairs() {
            add(copy, card, Place::MinionStored(id));
        }
    }
    for p in e.in_flight().into_iter().chain(&e.opening) {
        add(*p.copy, p.card, Place::InFlight(p.seat.0));
    }
    // Found equipment waiting on the minion to take it.
    for i in &e.interrupts {
        if let crate::draws::Interrupt::MinionOf {
            seat,
            purpose: crate::draws::MinionPurpose::EquipFoundOn { card, copy },
            ..
        } = *i
        {
            add(copy, card, Place::InFlight(seat.0));
        }
    }
    // Action card until it enters play or returns to hand, plus any
    // named lobby card in flight (`ActionCtx::lobby`).
    if let Some(a) = e.action() {
        if let Some(p) = &a.lobby {
            add(*p.copy, p.card, Place::InFlight(p.seat.0));
        }
        let card = a.card.filter(|_| a.lobby.is_none() || a.named_played);
        if let Some(p) = card.filter(|_| !a.card_entered_play && !a.card_returned) {
            add(*p.copy, p.card, Place::InFlight(p.seat.0));
        }
    }
    out
}

/// Minion's `CopyId`: its own for crypt/token, else its card in play's.
pub fn minion_copy(st: &GameState, i: usize) -> CopyId {
    let m = &st.minions[i];
    match m.kind {
        MinionKind::Ally { id, .. }
        | MinionKind::Created { id, .. }
        | MinionKind::GreatBeast { id, .. }
        | MinionKind::Fury { id, .. } => *st.cards[id.index()].copy,
        _ => *m.copy,
    }
}

/// Physical card copy id (`NONE` for unnumbered test-fixture cards).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
#[cfg_attr(feature = "snapshot", derive(serde::Serialize, serde::Deserialize))]
pub struct CopyId(pub u16);

impl CopyId {
    pub const NONE: CopyId = CopyId(u16::MAX);
}

impl Default for CopyId {
    fn default() -> Self {
        CopyId::NONE
    }
}

/// A value kept beside the game's identity: always equal, never hashed.
#[derive(Clone, Copy, Debug, Default)]
#[cfg_attr(feature = "snapshot", derive(serde::Serialize, serde::Deserialize))]
pub struct Untracked<T>(pub T);

impl<T> PartialEq for Untracked<T> {
    fn eq(&self, _: &Self) -> bool {
        true
    }
}

impl<T> Eq for Untracked<T> {}

impl<T> Hash for Untracked<T> {
    fn hash<H: Hasher>(&self, _: &mut H) {}
}

impl<T> Deref for Untracked<T> {
    type Target = T;
    fn deref(&self) -> &T {
        &self.0
    }
}

/// Zone cards (`CRYPT`/`LIBRARY` indices, top last) with paired copies;
/// `Deref`s to `[u16]` and every move keeps card and copy together.
#[derive(Clone, Debug, Default)]
#[cfg_attr(feature = "snapshot", derive(serde::Serialize, serde::Deserialize))]
#[cfg_attr(feature = "snapshot", serde(default))]
pub struct Pile {
    cards: Vec<u16>,
    copies: Vec<CopyId>,
}

impl PartialEq for Pile {
    fn eq(&self, o: &Self) -> bool {
        self.cards == o.cards
    }
}

impl Eq for Pile {}

impl PartialEq<Vec<u16>> for Pile {
    fn eq(&self, o: &Vec<u16>) -> bool {
        &self.cards == o
    }
}

impl Hash for Pile {
    /// Hash card ids alone (matching `Vec<u16>`).
    fn hash<H: Hasher>(&self, h: &mut H) {
        self.cards.hash(h)
    }
}

impl Deref for Pile {
    type Target = [u16];
    fn deref(&self) -> &[u16] {
        &self.cards
    }
}

impl Pile {
    pub fn new() -> Pile {
        Pile::default()
    }

    pub fn copy(&self, i: usize) -> CopyId {
        self.copies[i]
    }

    pub fn copies(&self) -> &[CopyId] {
        &self.copies
    }

    /// Bottom first.
    pub fn pairs(&self) -> impl DoubleEndedIterator<Item = (u16, CopyId)> + '_ {
        self.cards.iter().copied().zip(self.copies.iter().copied())
    }

    pub fn to_cards(&self) -> Vec<u16> {
        self.cards.clone()
    }

    pub fn put(&mut self, card: u16, copy: CopyId) {
        self.cards.push(card);
        self.copies.push(copy);
    }

    /// Insert at `i` (0 = bottom).
    pub fn put_at(&mut self, i: usize, card: u16, copy: CopyId) {
        self.cards.insert(i, card);
        self.copies.insert(i, copy);
    }

    pub fn take(&mut self, i: usize) -> (u16, CopyId) {
        (self.cards.remove(i), self.copies.remove(i))
    }

    pub fn swap_take(&mut self, i: usize) -> (u16, CopyId) {
        (self.cards.swap_remove(i), self.copies.swap_remove(i))
    }

    pub fn take_top(&mut self) -> Option<(u16, CopyId)> {
        let card = self.cards.pop()?;
        Some((card, self.copies.pop().expect("a copy per card")))
    }

    /// Wipe hidden card identities while preserving pile length.
    pub(crate) fn redact(&mut self) {
        self.cards.fill(0);
        self.copies.fill(CopyId::NONE);
    }

    /// Take the first matching `card` from the bottom.
    pub fn take_card(&mut self, card: u16) -> Option<(u16, CopyId)> {
        let i = self.cards.iter().position(|&c| c == card)?;
        Some(self.take(i))
    }

    pub fn take_all(&mut self) -> Vec<(u16, CopyId)> {
        let cards = std::mem::take(&mut self.cards);
        let copies = std::mem::take(&mut self.copies);
        cards.into_iter().zip(copies).collect()
    }

    pub fn take_from(&mut self, at: usize) -> Pile {
        Pile {
            cards: self.cards.split_off(at),
            copies: self.copies.split_off(at),
        }
    }

    pub fn take_bottom(&mut self, n: usize) -> Vec<(u16, CopyId)> {
        let cards = self.cards.drain(..n);
        cards.zip(self.copies.drain(..n)).collect()
    }

    /// Remove cards rejected by `keep`, bottom first, preserving order.
    pub fn take_unless(&mut self, mut keep: impl FnMut(u16) -> bool) -> Vec<(u16, CopyId)> {
        let mut out = Vec::new();
        let mut i = 0;
        while i < self.cards.len() {
            if keep(self.cards[i]) {
                i += 1;
            } else {
                out.push(self.take(i));
            }
        }
        out
    }

    pub fn put_all(&mut self, cards: impl IntoIterator<Item = (u16, CopyId)>) {
        for (card, copy) in cards {
            self.put(card, copy);
        }
    }

    pub fn clear(&mut self) {
        self.cards.clear();
        self.copies.clear();
    }

    pub fn shuffle_top(&mut self, n: usize, rng: &mut Rng) {
        let from = self.cards.len().saturating_sub(n);
        let mut order: Vec<usize> = (from..self.cards.len()).collect();
        rng.shuffle(&mut order);
        let cards: Vec<u16> = order.iter().map(|&i| self.cards[i]).collect();
        let copies: Vec<CopyId> = order.iter().map(|&i| self.copies[i]).collect();
        self.cards.truncate(from);
        self.copies.truncate(from);
        self.cards.extend(cards);
        self.copies.extend(copies);
    }

    /// Shuffle cards and copies using the same RNG draws as card ids alone.
    pub fn shuffle(&mut self, rng: &mut Rng) {
        let mut order: Vec<usize> = (0..self.cards.len()).collect();
        rng.shuffle(&mut order);
        self.cards = order.iter().map(|&i| self.cards[i]).collect();
        self.copies = order.iter().map(|&i| self.copies[i]).collect();
    }

    pub fn sort_by_key<K: Ord>(&mut self, mut key: impl FnMut(u16) -> K) {
        let mut pairs: Vec<_> = self.pairs().collect();
        pairs.sort_by_key(|&(c, _)| key(c));
        self.cards = pairs.iter().map(|p| p.0).collect();
        self.copies = pairs.iter().map(|p| p.1).collect();
    }

    /// Redact card id at `i` while keeping its copy.
    pub fn set_card(&mut self, i: usize, card: u16) {
        self.cards[i] = card;
    }

    /// Redact every copy in a hidden view.
    pub fn set_copies(&mut self, copy: CopyId) {
        self.copies.fill(copy);
    }

    #[cfg(feature = "fixtures")]
    pub fn push(&mut self, card: u16) {
        self.put(card, CopyId::NONE);
    }

    #[cfg(feature = "fixtures")]
    pub fn reverse(&mut self) {
        self.cards.reverse();
        self.copies.reverse();
    }

    #[cfg(feature = "fixtures")]
    pub fn truncate(&mut self, n: usize) {
        self.cards.truncate(n);
        self.copies.truncate(n);
    }

    #[cfg(feature = "fixtures")]
    pub fn retain(&mut self, mut keep: impl FnMut(&u16) -> bool) {
        self.take_unless(|c| keep(&c));
    }

    #[cfg(feature = "fixtures")]
    pub fn insert(&mut self, i: usize, card: u16) {
        self.put_at(i, card, CopyId::NONE);
    }
}

#[cfg(feature = "fixtures")]
impl Extend<u16> for Pile {
    fn extend<I: IntoIterator<Item = u16>>(&mut self, cards: I) {
        for c in cards {
            self.push(c);
        }
    }
}

#[cfg(feature = "fixtures")]
impl From<Vec<u16>> for Pile {
    fn from(cards: Vec<u16>) -> Pile {
        let copies = vec![CopyId::NONE; cards.len()];
        Pile { cards, copies }
    }
}

#[cfg(feature = "fixtures")]
impl FromIterator<u16> for Pile {
    fn from_iter<I: IntoIterator<Item = u16>>(cards: I) -> Pile {
        Pile::from(cards.into_iter().collect::<Vec<_>>())
    }
}

impl FromIterator<(u16, CopyId)> for Pile {
    fn from_iter<I: IntoIterator<Item = (u16, CopyId)>>(pairs: I) -> Pile {
        let mut p = Pile::new();
        p.put_all(pairs);
        p
    }
}

impl IntoIterator for Pile {
    type Item = (u16, CopyId);
    type IntoIter = std::iter::Zip<std::vec::IntoIter<u16>, std::vec::IntoIter<CopyId>>;
    fn into_iter(self) -> Self::IntoIter {
        self.cards.into_iter().zip(self.copies)
    }
}

impl<'a> IntoIterator for &'a Pile {
    type Item = &'a u16;
    type IntoIter = std::slice::Iter<'a, u16>;
    fn into_iter(self) -> Self::IntoIter {
        self.cards.iter()
    }
}

/// Copies dealt in order: decklists first, then created cards.
#[derive(Clone, Copy, Debug, Default)]
#[cfg_attr(feature = "snapshot", derive(serde::Serialize, serde::Deserialize))]
pub struct CopyCounter(pub u16);

impl CopyCounter {
    pub fn deal(&mut self) -> CopyId {
        let c = CopyId(self.0);
        self.0 += 1;
        c
    }

    pub fn number(&mut self, cards: Vec<u16>) -> Pile {
        cards.into_iter().map(|c| (c, self.deal())).collect()
    }
}
