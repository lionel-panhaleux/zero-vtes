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

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
#[cfg_attr(feature = "snapshot", derive(serde::Serialize, serde::Deserialize))]
pub enum DrawSource {
    Learjet,
    Vampire(crate::ids::MinionId),
    /// All-or-none extra draws granted by a card.
    Card {
        card: u16,
        n: u8,
    },
}

#[derive(Clone, Copy, Debug, Default)]
pub struct ExtraDraws {
    /// As the card is played, whatever becomes of its replacement.
    pub on_play: Option<DrawSource>,
    /// With its replacement, if that draws.
    pub on_replace: [Option<DrawSource>; 2],
}

impl Engine {
    /// Distinct library cards in `seat`'s ash heap, excluding `except`.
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

    /// Draw alternatives on cards in play; none if library empty or card
    /// contested (spec §1.13.3; spec §6.8.3; ANK 20200905).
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

    /// Run `f` with `self.interrupts[keep..]` detached so follow-up interrupts
    /// (draws, redraws) resolve ahead of the waiting tail.
    pub(super) fn with_tail_detached<F: FnOnce(&mut Self)>(&mut self, keep: usize, f: F) {
        let tail = self.interrupts.split_off(keep);
        f(self);
        self.interrupts.extend(tail);
    }

    /// Draw top card for `s` ahead of waiting tail interrupts while keeping
    /// consecutive `Interrupt::Redraw` entries for `s` in FIFO order.
    pub(super) fn draw_top_ahead(&mut self, s: SeatId) {
        let keep = 1 + self.interrupts[1..]
            .iter()
            .take_while(|i| matches!(i, Interrupt::Redraw { seat, .. } if *seat == s))
            .count();
        self.with_tail_detached(keep, |e| e.draw_top(s));
    }

    /// Distinct hand cards matching `of`; if `earmarked`, only earmarked
    /// copies (PIB 20150428).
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

    pub(super) fn store_cost(&self, seat: SeatId, card: u16) -> (i32, u8) {
        (
            cards::pool_cost(&self.state, seat, card, crate::cards::Target::None),
            cards::blood_cost(&self.state, card, 0),
        )
    }

    /// Card whose `WouldReplace` rider takes `s`'s replacement, excluding
    /// `except` ("other than this card").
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

    pub(crate) fn apply_replacement_rider(&mut self, id: CardId) {
        let def = cards::lookup(self.state.cards[id.index()].card).expect("definition");
        for r in def.riders.iter().filter(|r| r.hook == Hook::WouldReplace) {
            for &e in r.effects {
                self.apply_rider_effect(id, e, Hook::WouldReplace);
            }
        }
    }

    /// True if `s` has queued interrupts or draw alternatives, preserving
    /// draw order.
    pub(crate) fn draws_interrupt(&self, s: SeatId) -> bool {
        self.interrupts.iter().any(|i| i.seat() == s) || !self.draw_alternatives(s).is_empty()
    }

    /// Move the top `n` cards of the card's controller's library onto it,
    /// as many as there are (rules-qa 6.6).
    pub(crate) fn store_top_cards(&mut self, id: CardId, n: u8) {
        let s = self.state.card_controller(id);
        for _ in 0..n {
            let Some((top, copy)) = self.state.seats[s.index()].library.take_top() else {
                break;
            };
            self.state.cards[id.index()].stored.put(top, copy);
            self.state.cards[id.index()].stored_owner = Some(s);
        }
    }

    pub(crate) fn draw_top(&mut self, s: SeatId) {
        let seat = &mut self.state.seats[s.index()];
        if let Some((c, copy)) = seat.library.take_top() {
            seat.hand.put(c, copy);
            self.profiles[s.index()].record_draw();
            self.offer_redraw(s, c);
        }
    }

    /// `s`'s vampire with an unspent once-per-turn redraw: works in torpor
    /// and on each Methuselah's turn (ANK 20180719-4).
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

    /// Offer redraw for `card` unless `s`'s library is now empty.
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

    /// End of store search: shuffle library; burn card if empty, else enter
    /// contest now that cards are stored (spec §1.13.2).
    pub(super) fn finish_store_search(&mut self, s: SeatId, card: CardId) {
        self.shuffle_library(s);
        if self.state.cards[card.index()].stored.is_empty() {
            self.burn_card_in_play(card);
        } else {
            self.enter_library_contest(card);
        }
    }

    pub(crate) fn discard_choices(&self, s: SeatId) -> Vec<Choice> {
        let hand = &self.state.seats[s.index()].hand;
        (0..hand.len())
            .filter(|&i| !hand[..i].contains(&hand[i]))
            .map(|i| Choice::Discard(i as u8))
            .collect()
    }
}
