//! Interrupts and draws: mid-resolution choices (`interrupt`, `settle`,
//! `request`, `apply`), draw alternatives, replacement treatments, and
//! library/crypt/ash searches (`search`; engine.md §6.2, §6.14).

use crate::cards::{self, Hook};
use crate::decision::Choice;
use crate::game::Engine;
use crate::ids::{MinionId, SeatId};
use crate::plays::HookAt;
use crate::state::{distinct, CardId, CardInPlay};

mod apply;
mod interrupt;
mod request;
mod search;
mod settle;

pub use interrupt::{Interrupt, MinionPurpose, MoveAmong, SecretGame};

/// What brings an extra draw (`Interrupt::MayDrawExtra`).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
#[cfg_attr(feature = "snapshot", derive(serde::Serialize, serde::Deserialize))]
pub enum DrawSource {
    Learjet,
    /// A vampire's text (Ira Rivers, Duality).
    Vampire(crate::ids::MinionId),
    /// A card's "can draw n cards", all or none (Pandora's Whisper [myt]).
    Card {
        card: u16,
        n: u8,
    },
}

/// The extra draws one card brings (`Engine::extra_draws`).
#[derive(Clone, Copy, Debug, Default)]
pub struct ExtraDraws {
    /// As the card is played, whatever becomes of its replacement.
    pub on_play: Option<DrawSource>,
    /// With its replacement, if that draws.
    pub on_replace: [Option<DrawSource>; 2],
}

impl Engine {
    /// The library cards of `seat`'s ash heap but the copy `except` (Lady
    /// Constancia's replacement), by name.
    pub(super) fn ash_replacements(
        &self,
        seat: SeatId,
        except: (u16, crate::copies::CopyId),
    ) -> Vec<u16> {
        let mut out: Vec<u16> = self.state.seats[seat.index()]
            .ash
            .pairs()
            .filter(|&p| p != except)
            .map(|p| p.0)
            .collect();
        out.sort_unstable();
        out.dedup();
        out
    }

    /// The cards `s` could draw instead of their library's top card, by
    /// card on each card in play (rules-qa 9.4); none from an empty library
    /// (rules-qa 8.3), none from a contested card (spec §1.13.3).
    pub(crate) fn draw_alternatives(&self, s: SeatId) -> Vec<Choice> {
        let st = &self.state;
        let mut out = Vec::new();
        if st.seats[s.index()].library.is_empty() {
            return out;
        }
        let on = |c: &CardInPlay| !c.stored.is_empty();
        let at = HookAt {
            seat: Some(s),
            ..HookAt::on(&on)
        };
        let mut cards: Vec<CardId> = self
            .fired_riders(Hook::WouldDraw, &at)
            .into_iter()
            .map(|(id, _)| id)
            .filter(|&id| st.card_controller(id) == s)
            .collect();
        cards.dedup();
        for id in cards {
            let stored = &st.cards[id.index()].stored;
            out.extend(
                distinct(stored, |_| true)
                    .into_iter()
                    .map(|stored| Choice::DrawStored { card: id.0, stored }),
            );
        }
        out
    }

    /// A Hold: `card` of `from`'s ash heap moves onto `on`, face up.
    pub(crate) fn store_from_ash(&mut self, on: CardId, from: SeatId, card: u16) {
        let ash = &mut self.state.seats[from.index()].ash;
        let i = ash
            .iter()
            .rposition(|&c| c == card)
            .expect("in that ash heap");
        let (_, copy) = ash.take(i);
        self.state.cards[on.index()].stored.put(card, copy);
        self.state.cards[on.index()].stored_owner = Some(from);
    }

    /// The distinct cards of `seat`'s hand matching `of` a store may take:
    /// with `earmarked`, among the seat's earmarked ones (Gift of Proteus,
    /// PIB 20150428).
    pub(crate) fn store_candidates(
        &self,
        seat: SeatId,
        of: crate::cards::CardFilter,
        earmarked: bool,
    ) -> Vec<u16> {
        let seat = &self.state.seats[seat.index()];
        let mut out: Vec<u16> = seat
            .hand
            .pairs()
            .filter(|&(c, copy)| of.matches(c) && (!earmarked || seat.earmarked.contains(&copy)))
            .map(|(c, _)| c)
            .collect();
        out.sort_unstable();
        out.dedup();
        out
    }

    /// `store_candidates`, those whose cost `payer` and `seat` can pay now
    /// (rules-digest D3: a payment the payer does not have is not offered).
    pub(crate) fn paid_store_candidates(
        &self,
        seat: SeatId,
        of: crate::cards::CardFilter,
        earmarked: bool,
        payer: Option<crate::ids::MinionId>,
    ) -> Vec<u16> {
        let mut out = self.store_candidates(seat, of, earmarked);
        if let Some(p) = payer {
            out.retain(|&c| {
                let (pool, blood) = self.store_cost(seat, c);
                blood <= self.state.minions[p.index()].blood
                    && pool <= self.state.seats[seat.index()].pool
            });
        }
        out
    }

    /// A stored card's printed cost: (pool, blood).
    pub(super) fn store_cost(&self, seat: SeatId, card: u16) -> (i32, u8) {
        (
            cards::pool_cost(&self.state, seat, card, crate::cards::Target::None),
            cards::blood_cost(&self.state, card, 0),
        )
    }

    /// The card whose `WouldReplace` rider takes a replacement of `s`
    /// instead (Visit from the Capuchin), `except` the card being replaced
    /// ("a card other than this card").
    pub(crate) fn replacement_rider(&self, s: SeatId, except: Option<CardId>) -> Option<CardId> {
        self.fired_riders(Hook::WouldReplace, &HookAt::of(s))
            .into_iter()
            .map(|(id, _)| id)
            .find(|&id| Some(id) != except && self.state.card_controller(id) == s)
    }

    /// A deferred replacement taken by a rider: no draw, so no extra one:
    /// every offer of the next card's goes.
    pub(super) fn drop_replacement_draws(&mut self, s: SeatId) {
        let next = self.interrupts.iter().find_map(|i| match *i {
            Interrupt::MayDrawExtra {
                seat,
                replaces: true,
                group,
                ..
            } if seat == s => Some(group),
            _ => None,
        });
        self.interrupts.retain(|i| {
            !matches!(i, Interrupt::MayDrawExtra { seat, replaces: true, group, .. }
                if *seat == s && Some(*group) == next)
        });
    }

    /// A replacement taken by that rider instead: a counter burned, the
    /// card burned with none left.
    pub(crate) fn apply_replacement_rider(&mut self, id: CardId) {
        let def = cards::lookup(self.state.cards[id.index()].card).expect("definition");
        for r in def.riders.iter().filter(|r| r.hook == Hook::WouldReplace) {
            for &e in r.effects {
                self.apply_rider_effect(id, e, Hook::WouldReplace);
            }
        }
    }

    /// Whether `s`'s draws are choices now: a draw alternative applies, or
    /// choices of theirs are still queued (their draws keep their order).
    pub(crate) fn draws_interrupt(&self, s: SeatId) -> bool {
        self.interrupts.iter().any(|i| i.seat() == s) || !self.draw_alternatives(s).is_empty()
    }

    /// Move the top `n` cards of the card's controller's library onto it,
    /// as many as there are (rules-qa 11.2).
    pub(crate) fn store_top_cards(&mut self, id: CardId, n: u8) {
        let s = self.state.card_controller(id);
        for _ in 0..n {
            let Some((top, copy)) = self.state.seats[s.index()].library.take_top() else {
                break;
            };
            self.state.cards[id.index()].stored.put(top, copy);
        }
    }

    pub(crate) fn draw_top(&mut self, s: SeatId) {
        let seat = &mut self.state.seats[s.index()];
        if let Some((c, copy)) = seat.library.take_top() {
            seat.hand.put(c, copy);
            self.offer_redraw(s, c);
        }
    }

    /// `s`'s vampire with an unspent once-each-turn redraw (Blackhorse
    /// Tanner): in torpor too, each Methuselah's turn (ANK 20180719-4).
    pub(super) fn redrawer(&self, s: SeatId) -> Option<MinionId> {
        let st = &self.state;
        st.minions_of(s).find(|&m| {
            st.printed_mod(
                m,
                cards::Stat::RedrawOncePerTurn,
                crate::state::PrintedCtx::default(),
            ) > 0
                && !st.turn_uses.contains(&crate::state::once_redraw_key(m))
        })
    }

    /// `card` was just drawn from `s`'s library: offer its redraw, if any
    /// — with no other card in the library there is nothing new to draw.
    pub(crate) fn offer_redraw(&mut self, s: SeatId, card: u16) {
        if self.state.seats[s.index()].library.is_empty() {
            return;
        }
        if let Some(minion) = self.redrawer(s) {
            self.interrupts.push(Interrupt::Redraw {
                seat: s,
                minion,
                card,
            });
        }
    }

    /// A card drawn from a card in play instead; the card's draw rider
    /// follows ("if this location has no cards on it, burn it").
    pub(super) fn take_stored(&mut self, s: SeatId, card: u32, stored: u16) {
        let id = CardId(card);
        let on = &mut self.state.cards[id.index()].stored;
        let k = on.iter().rposition(|&c| c == stored).expect("stored card");
        let (_, copy) = on.take(k);
        self.state.seats[s.index()].hand.put(stored, copy);
        let def = cards::lookup(self.state.cards[id.index()].card).expect("definition");
        for r in def.riders.iter().filter(|r| r.hook == Hook::WouldDraw) {
            for &e in r.effects {
                self.apply_rider_effect(id, e, Hook::WouldDraw);
            }
        }
    }

    /// The end of Black Market Cache's search: the library is shuffled;
    /// holding no card, the location is burned at once (rules-qa 11.3),
    /// else a unique copy enters contest now that its cards are on it
    /// (spec §1.13.2).
    pub(super) fn finish_store_search(&mut self, s: SeatId, card: CardId) {
        self.shuffle_library(s);
        if self.state.cards[card.index()].stored.is_empty() {
            self.burn_card_in_play(card);
        } else {
            self.enter_library_contest(card);
        }
    }

    /// One discard choice per card name in `s`'s hand (its first copy).
    pub(crate) fn discard_choices(&self, s: SeatId) -> Vec<Choice> {
        let hand = &self.state.seats[s.index()].hand;
        (0..hand.len())
            .filter(|&i| !hand[..i].contains(&hand[i]))
            .map(|i| Choice::Discard(i as u8))
            .collect()
    }
}
