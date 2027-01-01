//! Seat-scoped table view (docs/protocol.md §6): projects `legal_view`
//! (blanking hidden cards) in two passes—first collecting visible copies
//! to update per-viewer numbering, then emitting wire ids.

use std::cell::RefCell;

use zvtes::actions::ActionState;
use zvtes::cards::{AbilitySource, StrikeKind as Sk, Target as T};
use zvtes::combat::Range as R;
pub use zvtes::copies::minion_copy;
use zvtes::copies::CopyId;
use zvtes::crypt::{Sect as Se, Title as Ti, CRYPT};
use zvtes::decision::ActionKind as Ak;
use zvtes::game::{Engine, Phase as P};
use zvtes::ids::{MinionId, SeatId};
use zvtes::library::LIBRARY;
use zvtes::referendum::{RefKind, RefStep, Source};
use zvtes::state::{CardId, GameState, MinionKind as Mk, HIDDEN};
use zvtes_api::ids::{
    ActionKind, ActionStep, ActiveEffectKind, ActiveEffectScope, MarkerKind, MinionKind, Phase,
    Range, ReferendumStep, Sect, StatSourceKind, StrikeKind, Trait, VoteSource,
};
use zvtes_api::option::{DisciplineLevel, Mode};
use zvtes_api::view::{
    ActionView, ActiveEffectView, Allocated, Card, CombatSide, CombatView, InPlayView, Marker,
    MinionView, ReferendumView, SeatView, SlotView, StatPart, Strike, TableView, Target, Terms,
    Title, Vote,
};

use crate::numbering::{Decks, MinionNames, Numbering, Seen};

/// Who is viewing the table: one seat (`legal_view`), a public spectator
/// (`public_view`, all private zones hidden), or omniscient (offline replay /
/// internal tests only, never sent to a live client).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum ViewerKind {
    #[default]
    Omniscient,
    Public,
    Seat(SeatId),
}

/// One viewer's view of the game: its numbering kept across views.
#[derive(Clone, Debug, Default)]
pub struct Viewer {
    pub kind: ViewerKind,
    pub numbering: Numbering,
    pub names: MinionNames,
}

impl Viewer {
    pub fn new(seat: Option<SeatId>) -> Viewer {
        Viewer {
            kind: match seat {
                Some(s) => ViewerKind::Seat(s),
                None => ViewerKind::Omniscient,
            },
            numbering: Numbering::default(),
            names: MinionNames::default(),
        }
    }

    pub fn public() -> Viewer {
        Viewer {
            kind: ViewerKind::Public,
            numbering: Numbering::default(),
            names: MinionNames::default(),
        }
    }

    pub fn seat(&self) -> Option<SeatId> {
        match self.kind {
            ViewerKind::Seat(s) => Some(s),
            ViewerKind::Public | ViewerKind::Omniscient => None,
        }
    }

    /// The table now, the numbering brought up to date.
    pub fn view(&mut self, e: &Engine, decks: &Decks, names: &[String]) -> TableView {
        let st = match self.kind {
            ViewerKind::Seat(v) => e.state.legal_view(v),
            ViewerKind::Public => e.state.public_view(),
            ViewerKind::Omniscient => e.state.clone(),
        };
        let viewer = self.seat();
        let probe = Build {
            e,
            viewer,
            st: &st,
            names,
            numbering: None,
            seen: RefCell::new(Vec::new()),
        };
        probe.table();
        let seen = probe.seen.into_inner();
        self.numbering.update(decks, &seen);
        let minion_names = RefCell::new(std::mem::take(&mut self.names));
        let v = Build {
            e,
            viewer,
            st: &st,
            names,
            numbering: Some((&self.numbering, &minion_names)),
            seen: RefCell::new(Vec::new()),
        }
        .table();
        self.names = minion_names.into_inner();
        v
    }

    /// A minion's or a card in play's wire copy (options and events name
    /// them so), as of the last view.
    pub fn minion(&self, e: &Engine, m: MinionId) -> Option<u32> {
        self.numbering
            .get(minion_copy(&e.state, m.index()))
            .map(|(c, _)| c)
    }

    pub fn card(&self, e: &Engine, c: CardId) -> Option<u32> {
        self.numbering
            .get(*e.state.cards[c.index()].copy)
            .map(|(c, _)| c)
    }
}

struct Build<'a> {
    e: &'a Engine,
    viewer: Option<SeatId>,
    st: &'a GameState,
    names: &'a [String],
    /// `None`: the first pass, collecting; then the numbering, and the
    /// minions' names numbered in table order.
    numbering: Option<(&'a Numbering, &'a RefCell<MinionNames>)>,
    seen: RefCell<Vec<Seen>>,
}

impl Build<'_> {
    /// An uncontrolled vampire's card: its crypt card, or a banished
    /// created vampire's library card.
    fn slot_card(&self, u: &zvtes::state::UncontrolledSlot) -> Card {
        let (card, crypt) = crate::describe::slot_face(self.e, u);
        self.card(*u.copy, card, crypt)
    }

    /// A card: its face if the viewer sees it, its copy if numbered.
    fn card(&self, copy: CopyId, card: u16, crypt: bool) -> Card {
        let id = (card != HIDDEN).then(|| {
            if crypt {
                CRYPT[card as usize].id
            } else {
                LIBRARY[card as usize].id
            }
        });
        let (copy, nth) = match (id, copy == CopyId::NONE) {
            (Some(id), false) => match self.numbering.map(|(n, _)| n) {
                None => {
                    self.seen.borrow_mut().push((copy, id, crypt));
                    (None, None)
                }
                Some(n) => match n.get(copy) {
                    Some((w, nth)) => (Some(w), Some(nth)),
                    None => (None, None),
                },
            },
            _ => (None, None),
        };
        Card {
            copy,
            id,
            crypt,
            nth,
            numbered: None,
        }
    }

    fn pile(&self, p: &zvtes::copies::Pile, crypt: bool) -> Vec<Card> {
        p.pairs()
            .map(|(c, copy)| self.card(copy, c, crypt))
            .collect()
    }

    /// Seat `s`'s crypt: backs, except the top card when its controller
    /// sees it.
    fn crypt(&self, s: SeatId) -> Vec<Card> {
        let seen = self
            .viewer
            .is_some_and(|v| self.e.state.crypt_top_seen_by(s, v));
        self.seen_top(&self.st.seats[s.index()].crypt, seen, true)
    }

    /// Seat `s`'s library: backs, except the top card when its controller
    /// sees it.
    fn library(&self, s: SeatId) -> Vec<Card> {
        let seen = self
            .viewer
            .is_some_and(|v| self.e.state.library_top_seen_by(s, v));
        self.seen_top(&self.st.seats[s.index()].library, seen, false)
    }

    /// A pile of backs, its top card shown when `seen`.
    fn seen_top(&self, pile: &zvtes::copies::Pile, seen: bool, crypt: bool) -> Vec<Card> {
        match pile.pairs().next_back() {
            Some((card, copy)) if seen => {
                let mut v = self.backs(pile.len() - 1, crypt);
                v.push(self.card(copy, card, crypt));
                v
            }
            _ => self.backs(pile.len(), crypt),
        }
    }

    /// A pile the viewer never looks through (libraries, crypts): backs.
    fn backs(&self, n: usize, crypt: bool) -> Vec<Card> {
        (0..n)
            .map(|_| Card {
                copy: None,
                id: None,
                crypt,
                nth: None,
                numbered: None,
            })
            .collect()
    }

    fn minion_ref(&self, m: MinionId) -> u32 {
        self.wire(minion_copy(self.st, m.index()))
    }

    fn card_ref(&self, c: CardId) -> u32 {
        self.wire(*self.st.cards[c.index()].copy)
    }

    fn wire(&self, c: CopyId) -> u32 {
        self.known(c).unwrap_or(u32::MAX)
    }

    /// Wire copy for `c`, or `None` once out of sight (ousted actor,
    /// granting card, blocker, or removed target).
    fn known(&self, c: CopyId) -> Option<u32> {
        self.numbering.and_then(|(n, _)| n.get(c)).map(|(w, _)| w)
    }

    fn known_minion(&self, m: MinionId) -> Option<u32> {
        self.known(minion_copy(self.st, m.index()))
    }

    fn known_card(&self, c: CardId) -> Option<u32> {
        self.known(*self.st.cards[c.index()].copy)
    }

    fn active_effects(&self) -> Vec<ActiveEffectView> {
        use zvtes::explain::{ActiveEffectTag as T, ActiveScope as S};
        self.e
            .active_effects()
            .into_iter()
            .map(|ef| ActiveEffectView {
                kind: match ef.kind {
                    T::TurnsReversed => ActiveEffectKind::TurnsReversed,
                    T::CardBarred => ActiveEffectKind::CardBarred,
                    T::ClanBlockBan => ActiveEffectKind::ClanBlockBan,
                    T::BlockerClanBan => ActiveEffectKind::BlockerClanBan,
                    T::BlindSpot => ActiveEffectKind::BlindSpot,
                    T::NoModifiers => ActiveEffectKind::NoModifiers,
                    T::NoMoreModifiers => ActiveEffectKind::NoMoreModifiers,
                    T::NoDisciplineCards => ActiveEffectKind::NoDisciplineCards,
                    T::ModifierBar => ActiveEffectKind::ModifierBar,
                    T::Unblockable => ActiveEffectKind::Unblockable,
                    T::BlockRestriction => ActiveEffectKind::BlockRestriction,
                    T::EquipmentBarred => ActiveEffectKind::EquipmentBarred,
                    T::RetainersSilenced => ActiveEffectKind::RetainersSilenced,
                    T::NoStrikeCards => ActiveEffectKind::NoStrikeCards,
                    T::NoFortitudePrevention => ActiveEffectKind::NoFortitudePrevention,
                    T::ForcedBleed => ActiveEffectKind::ForcedBleed,
                    T::LastingEffect => ActiveEffectKind::LastingEffect,
                    T::TimedModifier => ActiveEffectKind::TimedModifier,
                },
                scope: match ef.scope {
                    S::Table => ActiveEffectScope::Table,
                    S::Seat => ActiveEffectScope::Seat,
                    S::Minion => ActiveEffectScope::Minion,
                    S::Action => ActiveEffectScope::Action,
                    S::Combat => ActiveEffectScope::Combat,
                },
                card: ef.card.map(|c| {
                    if ef.crypt {
                        CRYPT[c as usize].id
                    } else {
                        LIBRARY[c as usize].id
                    }
                }),
                seat: ef.seat.map(|s| s.0),
                minion: ef.minion.and_then(|m| self.known_minion(m)),
                n: ef.n,
                detail: ef.detail,
            })
            .collect()
    }

    fn table(&self) -> TableView {
        let e = self.e;
        let st = self.st;
        TableView {
            viewer: None,
            decision: e.log.len() as u64,
            turn: st.turn,
            active: st.active.0,
            phase: phase(e.phase()),
            seats: (0..st.seats.len()).map(|s| self.seat(s)).collect(),
            action: e.action().map(|a| {
                let blocker = match a.state {
                    ActionState::Attempt(m) | ActionState::Blocked(m) => Some(m),
                    _ => None,
                };
                // While a deferred named card is still in hand, show the
                // granting card; once an action card returns to a hidden
                // zone, drop its copy so Numbering forgets it (protocol §3).
                let active_card = a.public_card();
                ActionView {
                    seat: a.seat.0,
                    acting: self.minion_ref(a.acting),
                    kind: action_kind(a.kind),
                    step: action_step(a.state),
                    card: active_card.map(|p| {
                        let copy = if a.card_returned {
                            CopyId::NONE
                        } else {
                            *p.copy
                        };
                        self.card(copy, p.card, false)
                    }),
                    mode: active_card.map(|p| mode(p.card, p.mode)),
                    x: active_card.map(|p| p.x).filter(|&x| x > 0),
                    source: match a.source {
                        Some(AbilitySource::Card(c)) => self.known_card(c),
                        _ => None,
                    },
                    target: self
                        .target(a.torpor_target.map_or(a.target, T::Minion))
                        .or_else(|| active_card.and_then(|p| self.target(p.target))),
                    bleed_target: a.bleed_target.map(|s| s.0),
                    directed_seats: a.directed_seats(&e.state).iter().map(|s| s.0).collect(),
                    bleed: (a.kind == Ak::Bleed).then(|| a.bleed_amount(&e.state)),
                    stealth: a.stealth(&e.state),
                    blocker: blocker.and_then(|m| self.known_minion(m)),
                    intercept: blocker.map(|m| a.intercept_of(&e.state, m)),
                    joint_blocker: match a.state {
                        ActionState::Attempt(_) => a.joint,
                        ActionState::Blocked(_) => a.joint_blocked.map(|(j, _)| j),
                        _ => None,
                    }
                    .and_then(|m| self.known_minion(m)),
                    declined: a.declined.iter().map(|s| s.0).collect(),
                    declining: a.declining(&e.state),
                    bleed_breakdown: stat_parts(e.bleed_breakdown()),
                    stealth_breakdown: stat_parts(e.stealth_breakdown()),
                    intercept_breakdown: blocker
                        .map(|m| stat_parts(e.intercept_breakdown(m)))
                        .unwrap_or_default(),
                }
            }),
            combat: e.combat().map(|c| CombatView {
                minions: [
                    self.minion_ref(c.sides[0].minion),
                    self.minion_ref(c.sides[1].minion),
                ],
                round: c.round,
                range: Some(match c.combat_range() {
                    R::Close => Range::Close,
                    R::Long => Range::Long,
                }),
                sides: (0..2)
                    .map(|i| (i, c.combatant_side(i)))
                    .map(|(i, s)| CombatSide {
                        minion: self.minion_ref(s.minion),
                        strike: s.chosen.then_some(s.strike).flatten().map(|k| {
                            let card = s
                                .strike_source
                                .map(|c| LIBRARY[e.state.cards[c.index()].card as usize].id);
                            // Its second choosing: not readable now.
                            let standing = c.second_swap.as_ref().is_none_or(|sw| sw.0 != i);
                            let hit = (s.strike_at.is_none() && !s.strike_at_second && standing)
                                .then(|| c.strike_told(&e.state, e.action(), i, k));
                            let mut st_view = told(strike(k, card), hit.flatten());
                            if hit.flatten().is_some() {
                                st_view.breakdown = stat_parts(e.strike_breakdown(i, k));
                            }
                            st_view
                        }),
                        maneuvers: s.maneuvers,
                        presses: s.presses,
                        second: s.second.map(|m| self.minion_ref(m)),
                        second_strike: c
                            .second_side(i)
                            .and_then(|w| w.chosen.then_some(w.strike).flatten().map(|k| (w, k)))
                            .map(|(w, k)| {
                                let card = w
                                    .strike_source
                                    .map(|c| LIBRARY[e.state.cards[c.index()].card as usize].id);
                                strike(k, card)
                            }),
                    })
                    .collect(),
            }),
            transfers: e.transfers_left(),
            turns_reversed: st.turn_reversed.0 > 0,
            active_effects: self.active_effects(),
            referendum: e.referendum().map(|r| {
                let ((votes_for, votes_against), (ballots_for, ballots_against)) =
                    r.tally_with_ballots(&e.state);
                let mut seats: Vec<u8> = r.terms.chosen.iter().map(|s| s.0).collect();
                for s in &r.terms.seats {
                    if !seats.contains(&s.0) {
                        seats.push(s.0);
                    }
                }
                let seat_alloc_effects = crate::describe::allocated_point_effects(e, false);
                let card_alloc_effects = crate::describe::allocated_point_effects(e, true);
                let mut allocated: Vec<Allocated> = r
                    .terms
                    .alloc
                    .iter()
                    .map(|&(s, points)| Allocated {
                        to: Target::Seat { seat: s.0 },
                        points,
                        effects: seat_alloc_effects.clone(),
                    })
                    .collect();
                allocated.extend(r.terms.card_alloc.iter().map(|&(c, points)| Allocated {
                    to: Target::Card {
                        copy: self.card_ref(c),
                    },
                    points,
                    effects: card_alloc_effects.clone(),
                }));
                ReferendumView {
                    caller: r.caller.0,
                    step: match r.step {
                        RefStep::Terms => ReferendumStep::Terms,
                        RefStep::Polling => ReferendumStep::Polling,
                        RefStep::Shortfall { .. } => ReferendumStep::Shortfall,
                        RefStep::Choose => ReferendumStep::Choose,
                    },
                    calling: r.calling.map(|m| self.minion_ref(m)),
                    card: match r.kind {
                        RefKind::BloodHunt { .. } => None,
                        RefKind::Political => e.action().and_then(|a| match (&a.card, a.source) {
                            (Some(p), _) => Some(LIBRARY[p.card as usize].id),
                            (None, Some(AbilitySource::Card(c))) => {
                                Some(LIBRARY[e.state.cards[c.index()].card as usize].id)
                            }
                            (None, Some(AbilitySource::Vampire(m))) => {
                                let (card, crypt) = minion_face(&e.state.minions[m.index()]);
                                Some(if crypt {
                                    CRYPT[card as usize].id
                                } else {
                                    LIBRARY[card as usize].id
                                })
                            }
                            (None, None) => None,
                        }),
                    },
                    votes_for,
                    votes_against,
                    ballots_for,
                    ballots_against,
                    terms: Terms {
                        seats,
                        cards: r
                            .terms
                            .minions
                            .iter()
                            .map(|&m| self.minion_ref(m))
                            .chain(r.terms.cards.iter().map(|&c| self.card_ref(c)))
                            .collect(),
                        clan: r.terms.clan.map(|c| snake(&String::from(c))),
                        allocated,
                        pending: r.terms.pending.iter().map(|s| s.0).collect(),
                        effects: crate::describe::referendum_chosen_effects(e),
                    },
                    votes: r
                        .records
                        .iter()
                        .map(|v| {
                            let (source, copy) = match v.source {
                                Source::Vampire(m) => (VoteSource::Vampire, self.known_minion(m)),
                                Source::Printed(m) => (VoteSource::Printed, self.known_minion(m)),
                                Source::Edge(_) => (VoteSource::Edge, None),
                                Source::Card(_) => (VoteSource::Card, None),
                                Source::InPlay(c) | Source::Counters(c) | Source::Event(c) => {
                                    (VoteSource::InPlay, self.known_card(c))
                                }
                                Source::Pool(_) => (VoteSource::Pool, None),
                                Source::Granted(_) => (VoteSource::Granted, None),
                            };
                            Vote {
                                seat: v.seat.0,
                                source,
                                copy,
                                favor: v.favor,
                                n: r.n_of(&e.state, v).min(u8::MAX as u32) as u8,
                                ballots: v.ballots,
                                canceled: v.canceled,
                            }
                        })
                        .collect(),
                }
            }),
        }
    }

    fn target(&self, t: T) -> Option<Target> {
        Some(match t {
            T::None => return None,
            T::Minion(m) => Target::Card {
                copy: self.known_minion(m)?,
            },
            T::Seat(s) => Target::Seat { seat: s.0 },
            // An uncontrolled vampire, by its position in its owner's
            // region: named by its copy when the viewer sees it.
            T::Uncontrolled(_) => return None,
            T::Card(c) => Target::Card {
                copy: self.known_card(c)?,
            },
        })
    }

    fn seat(&self, s: usize) -> SeatView {
        let st = self.st;
        let seat = &st.seats[s];
        let sid = SeatId(s as u8);
        let mut ash = self.pile(&seat.ash, false);
        ash.extend(self.pile(&seat.ash_crypt, true));
        let mut removed = self.pile(&seat.removed, false);
        removed.extend(self.pile(&seat.removed_crypt, true));
        let mine: Vec<usize> = (0..st.minions.len())
            .filter(|&i| st.minions[i].in_play && st.minions[i].owner == sid)
            .collect();
        let minions = |region: Region| {
            mine.iter()
                .filter(|&&i| Region::of(&st.minions[i]) == region)
                .map(|&i| self.minion(i))
                .collect()
        };
        let mut v = SeatView {
            seat: s as u8,
            name: self.names.get(s).cloned().unwrap_or_default(),
            pool: seat.pool,
            vp_halves: seat.half_vps,
            turns_taken: seat.turns_taken,
            ousted: seat.ousted,
            withdrawing: seat.withdrawal == zvtes::state::Withdrawal::Announced,
            withdrew: seat.withdrew,
            edge: seat.has_edge,
            shattered: seat.shattered.0,
            prey: st.prey(sid).0,
            predator: st.predator(sid).0,
            crypt: self.crypt(sid),
            library: self.library(sid),
            hand: self.pile(&seat.hand, false),
            research: self.pile(&seat.research, false),
            ash_heap: ash,
            removed,
            uncontrolled: seat
                .uncontrolled
                .iter()
                .map(|u| SlotView {
                    card: self.slot_card(u),
                    counters: u.counters,
                    banished: u.banished.is_some(),
                    // A created vampire's own card is its face, not a
                    // card on it.
                    cards: u.banished.as_ref().map_or_else(Vec::new, |b| {
                        b.cards
                            .iter()
                            .filter(|&&c| st.cards[c.index()].body != Some(b.minion))
                            .flat_map(|&c| {
                                let c = &st.cards[c.index()];
                                std::iter::once(self.card(*c.copy, c.card, false))
                                    .chain(self.pile(&c.stored, false))
                            })
                            .collect()
                    }),
                })
                .collect(),
            training: (0..st.cards.len())
                .filter(|&c| {
                    let card = &st.cards[c];
                    card.training && !card.in_play && card.controller == sid
                })
                .map(|c| self.in_play(c))
                .collect(),
            ready: minions(Region::Ready),
            torpor: minions(Region::Torpor),
            incapacitated: minions(Region::Incapacitated),
            in_play: (0..st.cards.len())
                .filter(|&c| {
                    shown_card(st, c)
                        && st.cards[c].host.is_none()
                        && st.card_controller(CardId(c as u32)) == sid
                })
                .map(|c| self.in_play(c))
                .collect(),
            limbo: self.limbo(s),
        };
        // An ousted Methuselah's cards are out of the game, in no place
        // (the engine keeps its crypt cards in its ash heap and removed).
        if seat.ousted {
            v = SeatView {
                crypt: vec![],
                library: vec![],
                hand: vec![],
                research: vec![],
                ash_heap: vec![],
                removed: vec![],
                uncontrolled: vec![],
                training: vec![],
                ready: vec![],
                torpor: vec![],
                incapacitated: vec![],
                in_play: vec![],
                limbo: vec![],
                ..v
            };
        }
        v
    }

    /// The cards the seat is playing, then the action's cards while it holds
    /// them, as the engine's census places them (`copies::census`).
    fn limbo(&self, s: usize) -> Vec<Card> {
        let e = self.e;
        let flight = e.in_flight();
        let mut out: Vec<Card> = flight
            .iter()
            .filter(|p| p.seat.index() == s)
            .map(|p| self.card(*p.copy, p.card, false))
            .collect();
        let action = e.action();
        let lobby = action.and_then(|a| a.lobby.as_ref());
        let card = action
            .filter(|a| !a.card_entered_play && !a.card_returned)
            .filter(|a| a.lobby.is_none() || a.named_played)
            .and_then(|a| a.card.as_ref());
        for p in lobby
            .into_iter()
            .chain(card)
            .filter(|p| p.seat.index() == s)
        {
            if !flight
                .iter()
                .any(|q| q.seat == p.seat && q.card == p.card && q.actor == p.actor)
            {
                out.push(self.card(*p.copy, p.card, false));
            }
        }
        out
    }

    fn in_play(&self, i: usize) -> InPlayView {
        let st = self.st;
        let c = &st.cards[i];
        InPlayView {
            card: self.card(*c.copy, c.card, false),
            controller: st.card_controller(CardId(i as u32)).0,
            locked: c.locked,
            counters: c.counters,
            vandal: c.vandal.0,
            contested: c.contested,
            stored: self.pile(&c.stored, false),
            mode: in_play_mode(st, c),
        }
    }

    /// A minion's card, numbered by its name in the second pass.
    fn minion_card(
        &self,
        m: &zvtes::state::Minion,
        copy: CopyId,
        card: u16,
        crypt: bool,
        kind: MinionKind,
    ) -> Card {
        let mut c = self.card(copy, card, crypt);
        if let (Some((_, names)), Some(w)) = (self.numbering, c.copy) {
            c.numbered = names
                .borrow_mut()
                .label(w, &minion_base(m), kind == MinionKind::Token);
        }
        c
    }

    fn minion(&self, i: usize) -> MinionView {
        let st = self.st;
        let m = &st.minions[i];
        let id = MinionId(i as u32);
        let (card, crypt) = minion_face(m);
        let kind = minion_kind(m);
        let marker = |kind, n: u8| Marker {
            kind,
            seat: None,
            n: Some(n),
            card: None,
            text: None,
        };
        let mut markers: Vec<Marker> = m
            .corruption
            .iter()
            .map(|&(s, n)| Marker {
                seat: Some(s.0),
                ..marker(MarkerKind::Corruption, n)
            })
            .collect();
        markers.extend(m.transfusion.0.iter().map(|&(s, n)| Marker {
            seat: Some(s.0),
            ..marker(MarkerKind::TransfusionCounters, n)
        }));
        for (kind, n) in [
            (MarkerKind::Hostage, m.hostage),
            (MarkerKind::Nightmare, m.nightmare),
            (MarkerKind::Torture, m.torture),
            (MarkerKind::Pact, m.pact),
            (MarkerKind::Taint, m.taint),
        ] {
            if n > 0 {
                markers.push(marker(kind, n));
            }
        }
        for &(k, n) in &m.counters.0 {
            let kind = match k {
                zvtes::cards::MinionCounter::Status => MarkerKind::StatusCounters,
                zvtes::cards::MinionCounter::Allegiance => MarkerKind::AllegianceCounters,
                zvtes::cards::MinionCounter::Derangement => MarkerKind::DerangementCounters,
                zvtes::cards::MinionCounter::Trap => MarkerKind::TrapCounters,
                zvtes::cards::MinionCounter::Burn => MarkerKind::BurnCounters,
                zvtes::cards::MinionCounter::Founder => MarkerKind::FounderCounters,
                zvtes::cards::MinionCounter::Research => MarkerKind::ResearchCounters,
                zvtes::cards::MinionCounter::Seduction => MarkerKind::SeductionCounters,
            };
            if n > 0 {
                markers.push(marker(kind, n));
            }
        }
        for card in &st.cards {
            if card.pathos.0 > 0 && card.present() && card.host == Some(id) {
                markers.push(Marker {
                    card: Some(LIBRARY[card.card as usize].id),
                    ..marker(MarkerKind::PathosCounters, card.pathos.0)
                });
            }
        }
        for &(s, _) in st.red_list_marks.iter().filter(|&&(_, t)| t == id) {
            markers.push(Marker {
                seat: Some(s.0),
                n: None,
                ..marker(MarkerKind::RedListMark, 0)
            });
        }
        for (kind, on) in [
            (MarkerKind::Disease, m.disease),
            (MarkerKind::TitleContested, m.title_contested),
            (MarkerKind::Expelled, m.is_expelled()),
            (MarkerKind::OutOfPlay, m.out_of_play),
            (MarkerKind::Contested, m.contested_in_play),
        ] {
            if on {
                markers.push(Marker {
                    n: None,
                    ..marker(kind, 0)
                });
            }
        }
        // Lasting effects whose card is in the ash heap (rules-qa 21.1).
        for c in st
            .cards
            .iter()
            .filter(|c| c.in_play && c.effect_only && c.host == Some(id))
        {
            markers.push(Marker {
                card: Some(LIBRARY[c.card as usize].id),
                n: (c.counters > 0).then_some(c.counters),
                ..marker(MarkerKind::Effect, 0)
            });
        }
        let (printed_str, printed_bld) = st.printed_stats(id);
        let live_str = st.base_strength(id);
        let live_bld = st.base_bleed(id);
        let recruited_mode = minion_mode(st, m);
        MinionView {
            card: self.minion_card(m, minion_copy(st, i), card, crypt, kind),
            kind,
            name: crate::cards::printed(m.name()),
            blood: m.blood,
            // Out of play in a contest, the cards on it too: told again as
            // it comes back (§9).
            capacity: st.capacity_of(id).filter(|_| !m.contested),
            locked: m.locked,
            contested: m.contested,
            title: if m.is_vampire() {
                title(st.title_of(id))
            } else {
                None
            },
            // Out of play in a contest: none, as no title nor capacity.
            sect: (!m.contested && m.is_vampire())
                .then(|| st.sect_of(id))
                .flatten()
                .map(sect),
            owner: Some(m.owner_seat()).filter(|&o| o != m.owner).map(|o| o.0),
            cards: (0..st.cards.len())
                .filter(|&c| shown_card(st, c) && st.cards[c].host == Some(id))
                .map(|c| self.in_play(c))
                .collect(),
            markers,
            // Out of play in a contest: none, as no title nor capacity.
            traits: if m.contested { vec![] } else { traits(st, id) },
            disciplines: if m.contested {
                vec![]
            } else {
                disciplines(st, id)
            },
            // An ally's or a created minion's cards stored on its card in
            // play, as on the minion.
            stored: self
                .pile(&m.stored.0, false)
                .into_iter()
                .chain(
                    (0..st.cards.len())
                        .filter(|&c| st.cards[c].in_play && face_of(st, c) == Some(id))
                        .flat_map(|c| self.pile(&st.cards[c].stored, false)),
                )
                .collect(),
            strength: (!m.contested && live_str != printed_str).then_some(live_str),
            bleed: (!m.contested && live_bld != printed_bld).then_some(live_bld),
            mode: recruited_mode,
        }
    }
}

/// A minion's traits, read live.
fn traits(st: &zvtes::state::GameState, m: MinionId) -> Vec<Trait> {
    let printed =
        |f: fn(&zvtes::crypt::CryptCard) -> bool| st.minions[m.index()].vampire().is_some_and(f);
    [
        (st.is_black_hand(m), Trait::BlackHand),
        (st.is_infernal(m), Trait::Infernal),
        (st.is_red_list(m), Trait::RedList),
        (st.blood_cursed(m), Trait::BloodCursed),
        (printed(|c| c.scarce), Trait::Scarce),
        (printed(|c| c.sterile), Trait::Sterile),
        (st.is_seraph(m), Trait::Seraph),
    ]
    .into_iter()
    .filter_map(|(has, t)| has.then_some(t))
    .chain(path(st.minions[m.index()].path()))
    .collect()
}

const VIRTUE_KEYS: [&str; 7] = ["def", "inn", "jud", "mar", "red", "ven", "viz"];

/// A minion's live effective Disciplines and virtues, read live.
fn disciplines(st: &zvtes::state::GameState, m: MinionId) -> Vec<DisciplineLevel> {
    let mut out: Vec<DisciplineLevel> = zvtes::cards::DISCIPLINE_KEYS
        .into_iter()
        .chain(VIRTUE_KEYS)
        .filter_map(|d| {
            let level = st.discipline_level(m, d);
            (level > 0).then(|| DisciplineLevel {
                discipline: d.to_string(),
                superior: level >= 2,
            })
        })
        .collect();
    out.sort_by(|a, b| a.discipline.cmp(&b.discipline));
    out
}

/// The trait of a Sabbat path, by its name (`SABBAT_PATHS`).
fn path(name: Option<&str>) -> Option<Trait> {
    let [caine, cathari, death, power] = zvtes::state::SABBAT_PATHS;
    Some(match name? {
        n if n == caine => Trait::PathOfCaine,
        n if n == cathari => Trait::PathOfCathari,
        n if n == death => Trait::PathOfDeathAndTheSoul,
        n if n == power => Trait::PathOfPowerAndTheInnerVoice,
        other => unreachable!("not a Sabbat path: {other}"),
    })
}

/// The region a minion in play is in.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Region {
    Ready,
    Torpor,
    /// An imbued with no life (rulebook "Appendix: Imbued Rules" 5).
    Incapacitated,
}

impl Region {
    pub fn of(m: &zvtes::state::Minion) -> Region {
        Region::from_flags(m.in_torpor, m.incapacitated)
    }

    pub fn from_flags(torpor: bool, incapacitated: bool) -> Region {
        if incapacitated {
            Region::Incapacitated
        } else if torpor {
            Region::Torpor
        } else {
            Region::Ready
        }
    }

    pub fn zone(self) -> zvtes_api::ids::Zone {
        match self {
            Region::Ready => zvtes_api::ids::Zone::Ready,
            Region::Torpor => zvtes_api::ids::Zone::Torpor,
            Region::Incapacitated => zvtes_api::ids::Zone::Incapacitated,
        }
    }
}

pub(crate) fn minion_kind(m: &zvtes::state::Minion) -> MinionKind {
    match m.kind {
        Mk::Vampire(_) => MinionKind::Vampire,
        Mk::Imbued(_) => MinionKind::Imbued,
        Mk::Ally { .. } | Mk::CryptAlly(_) | Mk::Represented { .. } => MinionKind::Ally,
        Mk::Created { .. } | Mk::GreatBeast { .. } | Mk::Fury { .. } => MinionKind::Created,
        Mk::Token { .. } => MinionKind::Token,
    }
}

/// A minion's face: its card, crypt or library.
pub(crate) fn minion_face(m: &zvtes::state::Minion) -> (u16, bool) {
    match m.kind {
        Mk::Vampire(c) | Mk::Imbued(c) | Mk::CryptAlly(c) => (c, true),
        Mk::Represented { card, crypt, .. } => (card, crypt),
        Mk::Ally { card, .. }
        | Mk::Created { card, .. }
        | Mk::GreatBeast { card, .. }
        | Mk::Fury { card, .. }
        | Mk::Token { card, .. } => (card, false),
    }
}

/// Library card shown as its own card: not a minion body and not an
/// effect-only ash-heap card attached to a minion (unattached markers
/// show without a copy).
fn shown_card(st: &GameState, i: usize) -> bool {
    let c = &st.cards[i];
    c.in_play && (!c.effect_only || c.host.is_none()) && face_of(st, i).is_none()
}

/// Minion represented by card `i`: its `body` (kept when an ally leaves
/// play), else its in-play card (`GameState::minion_of_card`, e.g. a
/// `Mk::Fury` card while blocking).
pub(crate) fn face_of(st: &GameState, i: usize) -> Option<MinionId> {
    st.cards[i]
        .body
        .or_else(|| st.minion_of_card(CardId(i as u32)))
}

pub fn snake(s: &str) -> String {
    s.trim()
        .to_lowercase()
        .replace(['\'', '’'], "")
        .replace([' ', '-'], "_")
}

/// A title as a snake_case id for an option's `detail`: `primogen`,
/// `prince_of_paris`, `justicar_of_ventrue`.
pub(crate) fn title_detail(t: Ti) -> String {
    match title(t) {
        Some(Title {
            id, of: Some(of), ..
        }) => format!("{id}_of_{}", snake(&of)),
        Some(Title { id, .. }) => id,
        None => "none".into(),
    }
}

pub(crate) fn sect(s: Se) -> Sect {
    match s {
        Se::Camarilla => Sect::Camarilla,
        Se::Anarch => Sect::Anarch,
        Se::Independent => Sect::Independent,
        Se::Sabbat => Sect::Sabbat,
        Se::Laibon => Sect::Laibon,
    }
}

pub(crate) fn title(t: Ti) -> Option<Title> {
    let make = |id: &str, of: Option<&str>, votes: Option<u8>| {
        Some(Title {
            id: id.into(),
            of: of.map(Into::into),
            votes,
        })
    };
    match t {
        Ti::None => None,
        Ti::Primogen => make("primogen", None, None),
        Ti::Prince(c) => make("prince", Some(c), None),
        Ti::Baron(c) => make("baron", Some(c), None),
        Ti::Justicar(c) => make("justicar", Some(c), None),
        Ti::InnerCircle(c) => make("inner_circle", Some(c), None),
        Ti::Archbishop(c) => make("archbishop", Some(c), None),
        Ti::Bishop => make("bishop", None, None),
        Ti::Cardinal => make("cardinal", None, None),
        Ti::Priscus => make("priscus", None, None),
        Ti::Regent => make("regent", None, None),
        Ti::Magaji => make("magaji", None, None),
        Ti::Independent { name, votes } => make("independent", Some(name), Some(votes)),
        Ti::Laibon { name, votes } => make("laibon", Some(name), Some(votes)),
        Ti::Camarilla { name, votes } => make("camarilla", Some(name), Some(votes)),
        Ti::Votes(n) => make("votes", None, Some(n)),
    }
}

pub(crate) fn strike(k: Sk, card: Option<u32>) -> Strike {
    let mut s = Strike {
        kind: StrikeKind::Unknown,
        n: None,
        ranged: false,
        aggravated: false,
        card,
        resolved: None,
        text: None,
        breakdown: Vec::new(),
    };
    s.kind = match k {
        Sk::Hand { bonus } => {
            s.n = Some(1 + bonus);
            StrikeKind::Hand
        }
        Sk::Melee { aggravated, .. } => {
            s.aggravated = aggravated;
            StrikeKind::Melee
        }
        Sk::Dodge => StrikeKind::Dodge,
        Sk::CombatEnds { .. } => StrikeKind::CombatEnds,
        Sk::Damage {
            n,
            ranged,
            aggravated,
        } => {
            s.n = Some(n);
            s.ranged = ranged;
            s.aggravated = aggravated;
            StrikeKind::Damage
        }
        Sk::StealBlood { n, ranged } => {
            s.n = Some(n);
            s.ranged = ranged;
            StrikeKind::StealBlood
        }
        Sk::TorporOrBurn => StrikeKind::TorporOrBurn,
        Sk::Torpor { .. } => StrikeKind::Torpor,
        Sk::CardEffect { .. } => StrikeKind::CardEffect,
        Sk::BurnWeapon => StrikeKind::BurnWeapon,
        Sk::StealEquipment => StrikeKind::StealEquipment,
        Sk::BurnEquipment { damage } => {
            s.n = (damage > 0).then_some(damage);
            StrikeKind::BurnEquipment
        }
        Sk::RangedBurnEquipment => {
            s.ranged = true;
            StrikeKind::RangedBurnEquipment
        }
        Sk::Corrupt => StrikeKind::Corrupt,
        Sk::StealOpponent { .. } => StrikeKind::StealMinion,
        // Ranged damage strike; amount told live.
        Sk::RangedStrength { .. } => {
            s.ranged = true;
            StrikeKind::Damage
        }
        Sk::BurnLife { n } => {
            s.n = Some(n);
            s.ranged = true;
            StrikeKind::BurnLife
        }
        // Area ranged aggravated damage.
        Sk::Area { n, .. } => {
            s.n = Some(n);
            s.ranged = true;
            s.aggravated = true;
            StrikeKind::Damage
        }
        // Ranged damage strike; amount told live.
        Sk::CapacityGap { .. } => {
            s.ranged = true;
            StrikeKind::Damage
        }
        // Ranged damage strike; amount told live.
        Sk::ChosenWeaponDamage { .. } => {
            s.ranged = true;
            StrikeKind::Damage
        }
        Sk::ChosenWeaponPoolCost => StrikeKind::Damage,
    };
    s
}

/// A strike with the damage the engine says it inflicts now, when it is a
/// damage strike in a live combat (`CombatCtx::strike_told`).
pub(crate) fn told(mut s: Strike, hit: Option<zvtes::combat::StrikeHit>) -> Strike {
    if let Some(h) = hit {
        s.n = Some(h.n);
        s.aggravated = h.aggravated;
    }
    s
}

fn stat_parts(terms: Vec<zvtes::explain::StatTerm>) -> Vec<StatPart> {
    use zvtes::explain::StatTermKind as K;
    terms
        .into_iter()
        .map(|t| StatPart {
            n: t.n,
            kind: match t.kind {
                K::Base => StatSourceKind::Base,
                K::Card => StatSourceKind::Card,
                K::Modifier => StatSourceKind::Modifier,
                K::Reduction => StatSourceKind::Reduction,
                K::Cap => StatSourceKind::Cap,
            },
            card: t.card.and_then(|c| {
                if t.crypt {
                    CRYPT.get(c as usize).map(|x| x.id)
                } else {
                    LIBRARY.get(c as usize).map(|x| x.id)
                }
            }),
        })
        .collect()
}

/// A minion's name as numbering reads it: its printed name, every ghoul
/// token alike.
pub(crate) fn minion_base(m: &zvtes::state::Minion) -> String {
    match minion_kind(m) {
        MinionKind::Token => "ghoul token".into(),
        _ => crate::cards::printed(m.name()),
    }
}

/// The card types a mode's tags may name (a multi-type card's line).
const CARD_TYPES: [(&str, &str); 8] = [
    ("ACTION", "action"),
    ("ACTION MODIFIER", "action_modifier"),
    ("ACTIONMODIFIER", "action_modifier"),
    ("REACTION", "reaction"),
    ("COMBAT", "combat"),
    ("REFLEX", "reflex"),
    ("POLITICAL", "political_action"),
    ("POLITICAL ACTION", "political_action"),
];

pub(crate) fn card_mode(card: u16, m: u8) -> Option<Mode> {
    (LIBRARY[card as usize].modes.len() > 1).then(|| mode(card, m))
}

/// Played mode shown on an active in-play card (hidden while contested,
/// effect-only, or on a contested host).
pub(crate) fn in_play_mode(
    st: &zvtes::state::GameState,
    c: &zvtes::state::CardInPlay,
) -> Option<Mode> {
    (!c.effect_only
        && !c.contested
        && c.in_play
        && !c.host.is_some_and(|h| st.minions[h.index()].contested))
    .then(|| card_mode(c.card, c.mode))
    .flatten()
}

/// Played mode shown on an uncontested ally minion.
pub(crate) fn minion_mode(st: &zvtes::state::GameState, m: &zvtes::state::Minion) -> Option<Mode> {
    match m.kind {
        zvtes::state::MinionKind::Ally { card, id: cid, .. } if !m.contested => {
            card_mode(card, st.cards[cid.index()].mode)
        }
        _ => None,
    }
}

/// A play's mode: its printed line's Disciplines (level by case) and type.
pub fn mode(card: u16, mode: u8) -> Mode {
    let printed = zvtes::cards::lookup(card)
        .filter(|def| (mode as usize) < def.modes.len())
        .map(|_| zvtes::cards::library_mode(card, mode as usize));
    let tags = printed
        .and_then(|m| LIBRARY[card as usize].modes.get(m))
        .map_or(&[][..], |m| m.tags);
    let mut out = Mode {
        index: mode,
        line: printed.unwrap_or(mode as usize) as u8,
        disciplines: vec![],
        card_type: None,
        apart: apart(card, mode as usize),
    };
    for t in tags {
        match CARD_TYPES.iter().find(|(tag, _)| tag == t) {
            Some((_, id)) => out.card_type = Some((*id).into()),
            None => out.disciplines.push(DisciplineLevel {
                discipline: t.to_lowercase(),
                superior: !t.chars().any(|c| c.is_lowercase()),
            }),
        }
    }
    out
}

/// What sets a mode apart from the other modes sharing its printed tags:
/// its effects that not all of them have ("gain 3 blood" against "gain 2
/// blood and unlock").
fn apart(card: u16, mode: usize) -> Vec<zvtes_api::option::Effect> {
    let Some(def) = zvtes::cards::lookup(card) else {
        return Vec::new();
    };
    let Some(own) = def.modes.get(mode) else {
        return Vec::new();
    };
    let tags_of = |m: usize| {
        LIBRARY[card as usize]
            .modes
            .get(zvtes::cards::library_mode(card, m))
            .map_or(&[][..], |m| m.tags)
    };
    let tags = tags_of(mode);
    let siblings = (0..def.modes.len())
        .filter(|&i| i != mode && tags_of(i) == tags)
        .map(|i| &def.modes[i]);
    apart_from(own, siblings)
}

/// `own`'s curated effects that not all of `siblings` have, for no one in
/// particular (alike on every option of `own`); none without siblings.
pub(crate) fn apart_from<'a>(
    own: &zvtes::cards::ModeDef,
    siblings: impl Iterator<Item = &'a zvtes::cards::ModeDef>,
) -> Vec<zvtes_api::option::Effect> {
    let siblings: Vec<_> = siblings
        .map(|m| crate::effects::mode(m, crate::effects::Whom::default()))
        .collect();
    if siblings.is_empty() {
        return Vec::new();
    }
    crate::effects::mode(own, crate::effects::Whom::default())
        .into_iter()
        .filter(|e| siblings.iter().any(|s| !s.contains(e)))
        .collect()
}

pub fn phase(p: P) -> Phase {
    match p {
        P::Unlock => Phase::Unlock,
        P::Master => Phase::Master,
        P::Minion => Phase::Minion,
        P::Influence => Phase::Influence,
        P::Discard => Phase::Discard,
        P::Over => Phase::Over,
    }
}

pub fn action_kind(k: Ak) -> ActionKind {
    match k {
        Ak::Bleed => ActionKind::Bleed,
        Ak::Hunt => ActionKind::Hunt,
        Ak::LeaveTorpor => ActionKind::LeaveTorpor,
        Ak::Rescue => ActionKind::Rescue,
        Ak::Diablerie => ActionKind::Diablerie,
        Ak::Employ => ActionKind::Employ,
        Ak::Recruit => ActionKind::Recruit,
        Ak::Political => ActionKind::Political,
        Ak::Card => ActionKind::Card,
        Ak::BurnCard => ActionKind::BurnCard,
        Ak::StealCard => ActionKind::StealCard,
        Ak::Equip => ActionKind::Equip,
        Ak::EquipFrom => ActionKind::EquipFrom,
        Ak::EquipFound => ActionKind::EquipFound,
        Ak::Ability => ActionKind::Ability,
        Ak::BecomeAnarch => ActionKind::BecomeAnarch,
        Ak::RedListHunt => ActionKind::RedListHunt,
        Ak::Power => ActionKind::Power,
        Ak::BurnImbued => ActionKind::BurnImbued,
    }
}

fn action_step(s: ActionState) -> ActionStep {
    match s {
        ActionState::AsAnnounced => ActionStep::Announced,
        ActionState::Open => ActionStep::Open,
        ActionState::Attempt(_) => ActionStep::Attempt,
        ActionState::Declined => ActionStep::Declined,
        ActionState::WouldSucceed => ActionStep::WouldSucceed,
        ActionState::Blocked(_) => ActionStep::Blocked,
        // Between chained combats: the prior combat is over.
        ActionState::QueuedCombat => ActionStep::AfterCombat,
        ActionState::AfterResolution => ActionStep::Resolved,
        ActionState::AfterDiablerie(..) => ActionStep::Diablerie,
    }
}

#[cfg(test)]
mod tests {
    use zvtes::crypt::CRYPT;
    use zvtes::game::Engine;
    use zvtes::ids::SeatId;
    use zvtes_api::ids::Trait;

    use super::Viewer;
    use crate::numbering::Decks;

    /// The first crypt card matching `f`.
    fn crypt(f: impl Fn(&zvtes::crypt::CryptCard) -> bool) -> u16 {
        CRYPT
            .iter()
            .position(f)
            .map(|i| i as u16)
            .expect("a vampire")
    }

    // The Embrace banished (RTR 19990712): its card the slot's face, not a
    // card on it, the cards it carries listed (the events tell those only).
    #[test]
    fn a_banished_created_vampire_shows_its_card_once() {
        use zvtes::library::LIBRARY;
        use zvtes::state::{find_library, Banished, CardId, CardInPlay, MinionKind as Mk};
        use zvtes::state::{UncontrolledSlot, CREATED};
        let mut e = Engine::bare(2);
        let m = e.add_minion(SeatId(0), crypt(|c| !c.unique), 1, false);
        let embrace = find_library("Embrace, The");
        let laptop = find_library("Laptop Computer");
        let mut body = CardInPlay::new(embrace, SeatId(0), None, 0);
        body.body = Some(m);
        body.copy = e.state.minions[m.index()].copy;
        e.state.cards.push(body);
        e.state
            .cards
            .push(CardInPlay::new(laptop, SeatId(0), Some(m), 0));
        let n = e.state.cards.len();
        let v = &mut e.state.minions[m.index()];
        v.kind = Mk::Created {
            card: embrace,
            id: CardId(n as u32 - 2),
            clan: Some("Brujah"),
            sect: zvtes::crypt::Sect::Camarilla,
            born: &zvtes::state::NEWBORN,
        };
        v.in_play = false;
        let copy = v.copy;
        for c in &mut e.state.cards {
            c.in_play = false;
        }
        e.state.seats[0].uncontrolled.push(UncontrolledSlot {
            card: CREATED,
            copy: zvtes::copies::Untracked(*copy),
            counters: 1,
            banished: Some(Banished {
                minion: m,
                cards: vec![CardId(n as u32 - 2), CardId(n as u32 - 1)],
            }),
        });
        let names = vec!["a".to_string(), "b".to_string()];
        let decks = Decks::dealt(&e);
        let v = Viewer::new(Some(SeatId(0))).view(&e, &decks, &names);
        let slot = &v.seats[0].uncontrolled[0];
        let id = |c: u16| Some(LIBRARY[c as usize].id);
        assert_eq!(slot.card.id, id(embrace));
        let on: Vec<_> = slot.cards.iter().map(|c| c.id).collect();
        assert_eq!(on, [id(laptop)]);
    }

    // Two uncontrolled vampires of one printed name, two cards (Helena and
    // Helena (ADV)), are told apart in the text by their decklist names.
    #[test]
    fn namesakes_uncontrolled_are_named_apart() {
        let mut e = Engine::bare(2);
        for (i, id) in [200586, 200587].into_iter().enumerate() {
            e.state.seats[0]
                .uncontrolled
                .push(zvtes::state::UncontrolledSlot {
                    card: crypt(|c| c.id == id),
                    copy: zvtes::copies::Untracked(zvtes::copies::CopyId(i as u16 + 1)),
                    counters: 0,
                    banished: None,
                });
        }
        let names = vec!["a".to_string(), "b".to_string()];
        let decks = Decks::dealt(&e);
        let v = Viewer::new(Some(SeatId(0))).view(&e, &decks, &names);
        let mut n = zvtes_text::Names::new(crate::cards::cards());
        n.see(&v);
        let told: Vec<String> = v.seats[0]
            .uncontrolled
            .iter()
            .map(|u| n.copy(u.card.copy.expect("seen")))
            .collect();
        assert_eq!(told, ["Helena", "Helena (ADV)"]);
    }

    // Pathos counters, shown on the minion bearing the card: Grasp the
    // Ghostly's equipment and Ambrosius's retainer, each named with its
    // count.
    #[test]
    fn pathos_counters_are_a_marker_on_the_bearer() {
        let mut e = Engine::bare(2);
        let m = e.add_minion(SeatId(0), crypt(|c| !c.unique), 4, false);
        let gun = zvtes::state::find_library(".44 Magnum");
        let spy = zvtes::state::find_library("Raven Spy");
        for (card, n) in [(gun, 3), (spy, 2)] {
            let mut c = zvtes::state::CardInPlay::new(card, SeatId(0), Some(m), 0);
            c.pathos = zvtes::state::Sparse(n);
            e.state.cards.push(c);
        }
        let names = vec!["a".to_string(), "b".to_string()];
        let decks = Decks::dealt(&e);
        let v = Viewer::new(Some(SeatId(1))).view(&e, &decks, &names);
        let id = |c: u16| Some(zvtes::library::LIBRARY[c as usize].id);
        assert_eq!(
            v.seats[0].ready[0]
                .markers
                .iter()
                .map(|k| (k.kind, k.n, k.card))
                .collect::<Vec<_>>(),
            [
                (zvtes_api::ids::MarkerKind::PathosCounters, Some(3), id(gun)),
                (zvtes_api::ids::MarkerKind::PathosCounters, Some(2), id(spy)),
            ]
        );
    }

    // Minions of one name told apart (docs/protocol.md §3): the second and
    // third of a name numbered in table order, whatever their seat, kept in
    // a later view. Markers are data: a hostage's count, a lasting effect's
    // card.
    #[test]
    fn minions_of_one_name_are_numbered_in_the_view() {
        let mut e = Engine::bare(2);
        let plain = crypt(|c| !c.unique);
        let first = e.add_minion(SeatId(0), plain, 4, false);
        e.add_minion(SeatId(1), plain, 4, false);
        e.add_minion(SeatId(1), plain, 4, false);
        for (i, m) in e.state.minions.iter_mut().enumerate() {
            m.copy = zvtes::copies::Untracked(zvtes::copies::CopyId(i as u16));
        }
        e.state.minions[first.index()].hostage = 2;
        let fame = zvtes::state::find_library("Fame");
        let mut effect = zvtes::state::CardInPlay::new(fame, SeatId(1), Some(first), 0);
        effect.effect_only = true;
        e.state.cards.push(effect);
        let names = vec!["a".to_string(), "b".to_string()];
        let decks = Decks::dealt(&e);
        let mut viewer = Viewer::new(Some(SeatId(1)));
        let numbered = |v: &zvtes_api::view::TableView| -> Vec<Option<u8>> {
            v.seats
                .iter()
                .flat_map(|s| s.ready.iter().map(|m| m.card.numbered))
                .collect()
        };
        let v = viewer.view(&e, &decks, &names);
        assert!(v.seats[0].ready[0].card.copy.is_some(), "numbered copies");
        assert_eq!(numbered(&v), [None, Some(2), Some(3)]);
        assert_eq!(
            v.seats[0].ready[0]
                .markers
                .iter()
                .map(|k| (k.kind, k.n, k.card))
                .collect::<Vec<_>>(),
            [
                (zvtes_api::ids::MarkerKind::Hostage, Some(2), None),
                (
                    zvtes_api::ids::MarkerKind::Effect,
                    None,
                    Some(zvtes::library::LIBRARY[fame as usize].id)
                )
            ]
        );
        let v = viewer.view(&e, &decks, &names);
        assert_eq!(numbered(&v), [None, Some(2), Some(3)], "kept");
    }

    /// A vampire's Sabbat path is a trait: printed, or followed since
    /// (Black Chantry 2025-06-12; rules-qa 49.7).
    #[test]
    fn a_vampires_path_is_a_trait() {
        let mut e = Engine::bare(2);
        e.add_minion(
            SeatId(0),
            zvtes::state::find_card("Aaradhya, The Callous Tyrant"),
            4,
            false,
        );
        let hartmut = e.add_minion(
            SeatId(0),
            zvtes::state::find_card("Hartmut Stover"),
            4,
            false,
        );
        let names = vec!["a".to_string(), "b".to_string()];
        let traits = |e: &Engine| {
            let v = Viewer::new(Some(SeatId(1))).view(e, &Decks::dealt(e), &names);
            let r = &v.seats[0].ready;
            (r[0].traits.clone(), r[1].traits.clone())
        };
        assert_eq!(
            traits(&e),
            (vec![Trait::PathOfPowerAndTheInnerVoice], vec![])
        );
        e.state.minions[hartmut.index()].path_override = Some("Cathari");
        assert_eq!(traits(&e).1, vec![Trait::PathOfCathari]);
    }

    // A minion's traits in every viewer's view, read live: a printed Black
    // Hand vampire, one become Black Hand (Mateusz Kazimirski's way), an
    // infernal one, a Red List one (marked this turn by seat 1: the mark
    // shown), a Sterile one, a Blood Cursed one in torpor; a plain one none.
    #[test]
    fn a_minions_traits_are_in_the_view() {
        let mut e = Engine::bare(2);
        let only = |t: fn(&zvtes::crypt::CryptCard) -> bool| {
            crypt(move |c| {
                let all = [
                    c.black_hand,
                    c.infernal,
                    c.red_list,
                    c.blood_cursed,
                    c.scarce,
                    c.sterile,
                    c.seraph,
                ];
                t(c) && all.iter().filter(|&&b| b).count() == 1
            })
        };
        e.add_minion(SeatId(0), only(|c| c.black_hand), 4, false);
        let plain = crypt(|c| {
            !(c.black_hand
                || c.infernal
                || c.red_list
                || c.blood_cursed
                || c.scarce
                || c.sterile
                || c.seraph)
        });
        let gained = e.add_minion(SeatId(0), plain, 4, false);
        e.state.minions[gained.index()].gained_black_hand = true;
        e.add_minion(SeatId(0), crypt(|c| c.infernal), 4, false);
        let red = e.add_minion(SeatId(0), crypt(|c| c.red_list), 4, false);
        e.state.red_list_marks.push((SeatId(1), red));
        e.add_minion(SeatId(0), only(|c| c.sterile), 4, false);
        e.add_minion(SeatId(0), only(|c| c.blood_cursed), 0, true);
        e.add_minion(SeatId(1), plain, 4, false);
        let names = vec!["a".to_string(), "b".to_string()];
        let v = Viewer::new(Some(SeatId(1))).view(&e, &Decks::dealt(&e), &names);
        let ready = &v.seats[0].ready;
        assert_eq!(ready[0].traits, vec![Trait::BlackHand]);
        assert_eq!(ready[1].traits, vec![Trait::BlackHand], "gained");
        assert!(ready[2].traits.contains(&Trait::Infernal));
        assert!(ready[3].traits.contains(&Trait::RedList));
        let mark = ready[3]
            .markers
            .iter()
            .find(|m| m.kind == zvtes_api::ids::MarkerKind::RedListMark);
        assert_eq!(mark.and_then(|m| m.seat), Some(1), "marked by seat 1");
        assert_eq!(ready[4].traits, vec![Trait::Sterile]);
        assert_eq!(v.seats[0].torpor[0].traits, vec![Trait::BloodCursed]);
        assert!(v.seats[1].ready[0].traits.is_empty());
    }

    #[test]
    fn public_view_hides_private_hands_and_lobby_hides_unplayed_hand_card() {
        use zvtes::decision::{Choice, WindowLabel};
        use zvtes::game::Step;
        use zvtes::ids::SeatId;
        use zvtes::state::find_library;

        let mut e = Engine::bare(3);
        e.state.turn = 4;
        // François Villon ([CEL] [OBF] [PRE], 2 blood) plays Charming Lobby
        // naming Reckless Agitation (2 blood); Seat 1 attempts to block,
        // François Villon plays Forgotten Labyrinth (1 blood) so Reckless
        // Agitation is unpayable at resolution -> fizzle_short opens
        // ActionAfterResolution for Forced March ([cel], 0 blood) while
        // a.lobby is set and !a.named_played.
        let actor = e.add_minion(
            SeatId(0),
            zvtes::state::find_card("François Villon"),
            2,
            false,
        );
        e.state.minions[actor.index()].sect_override = Some(zvtes::crypt::Sect::Anarch);
        e.state.minions[actor.index()].gained_levels = vec!["obf", "for"];
        let blocker = e.add_minion(
            SeatId(1),
            zvtes::state::find_card("Isabel de Leon"),
            4,
            false,
        );
        e.state.minions[actor.index()].copy = zvtes::copies::Untracked(zvtes::copies::CopyId(1));
        e.state.minions[blocker.index()].copy = zvtes::copies::Untracked(zvtes::copies::CopyId(2));
        let lobby_idx = find_library("Charming Lobby");
        let reckless_idx = find_library("Reckless Agitation");
        let lab_idx = find_library("Forgotten Labyrinth");
        let march_idx = find_library("Forced March");
        let senses_idx = find_library("Enhanced Senses");
        e.state.seats[0].hand.push(lobby_idx);
        e.state.seats[0].hand.push(reckless_idx);
        e.state.seats[0].hand.push(lab_idx);
        e.state.seats[0].hand.push(march_idx);
        e.state.seats[1].hand.push(senses_idx);
        let names = vec!["a".to_string(), "b".to_string(), "c".to_string()];
        let decks = Decks::dealt(&e);

        let pub_v = Viewer::public().view(&e, &decks, &names);
        assert_eq!(pub_v.viewer, None);
        assert_eq!(pub_v.seats[0].hand.len(), 4);
        assert!(
            pub_v.seats[0]
                .hand
                .iter()
                .all(|c| c.id.is_none() && c.copy.is_none()),
            "public_view must hide private hands"
        );

        let mut seat1 = Viewer::new(Some(SeatId(1)));
        let mut saw_lobby_action = false;
        let mut attempted_block = false;
        let mut played_senses = false;
        let mut played_lab = false;
        for _ in 0..80 {
            let Step::Decision(req) = e.run() else {
                break;
            };
            if let Some(a) = e.action() {
                if a.lobby.is_some() && !a.named_played {
                    saw_lobby_action = true;
                    let v = seat1.view(&e, &decks, &names);
                    let av = v.action.as_ref().unwrap();
                    let shown = av.card.as_ref().unwrap();
                    assert_eq!(
                        shown.id,
                        Some(zvtes::library::LIBRARY[lobby_idx as usize].id),
                        "must show Charming Lobby, not unplayed hand card"
                    );
                    assert_eq!(
                        av.mode,
                        a.lobby.as_ref().map(|l| super::mode(l.card, l.mode)),
                        "must show Charming Lobby's mode, not unplayed hand card's"
                    );
                    assert_eq!(av.x, None);
                    let reckless_id = zvtes::library::LIBRARY[reckless_idx as usize].id;
                    assert!(
                        av.stealth_breakdown
                            .iter()
                            .chain(av.bleed_breakdown.iter())
                            .all(|p| p.card != Some(reckless_id)),
                        "breakdowns must not leak unplayed Charming Lobby hand card"
                    );
                }
            }
            if req.window == WindowLabel::MinionPhase {
                if let Some(i) = req.options.iter().position(|o| {
                    matches!(o, Choice::Play { card, .. }
                        if e.state.seats[0].hand.get(*card as usize) == Some(&lobby_idx))
                }) {
                    e.choose(i);
                    continue;
                }
            }
            if req.window == WindowLabel::PlayTerms {
                e.choose(0);
                continue;
            }
            if !attempted_block && req.seat == SeatId(1) && req.window == WindowLabel::ActionBlock {
                if let Some(i) = req
                    .options
                    .iter()
                    .position(|o| matches!(o, Choice::DeclareBlock { .. }))
                {
                    attempted_block = true;
                    e.choose(i);
                    continue;
                }
            }
            if !played_senses && req.seat == SeatId(1) && e.action().is_some() {
                if let Some(i) = req.options.iter().position(|o| {
                    matches!(o, Choice::Play { card, .. }
                        if e.state.seats[1].hand.get(*card as usize) == Some(&senses_idx))
                }) {
                    played_senses = true;
                    e.choose(i);
                    continue;
                }
            }
            if !played_lab && req.seat == SeatId(0) && e.action().is_some() {
                if let Some(i) = req.options.iter().position(|o| {
                    matches!(o, Choice::Play { card, .. }
                        if e.state.seats[0].hand.get(*card as usize) == Some(&lab_idx))
                }) {
                    played_lab = true;
                    e.choose(i);
                    continue;
                }
            }
            let pass = req.options.iter().position(|o| *o == Choice::Pass);
            e.choose(pass.unwrap_or(0));
        }
        assert!(
            saw_lobby_action,
            "test must pause while a.lobby is set and !a.named_played (attempted={attempted_block}, played_lab={played_lab})"
        );
    }

    #[test]
    fn minion_view_reports_live_sect_including_anarch_convert_override() {
        use zvtes::decision::Choice;
        use zvtes::game::Step;
        use zvtes::state::UncontrolledSlot;
        use zvtes::state::{find_card, find_library, CardId, CardInPlay, MinionKind as Mk};
        use zvtes_api::ids::Sect;

        let mut e = Engine::bare(2);
        let nak = e.add_minion(SeatId(0), find_card("Nakhthorheb"), 10, false);
        let ally = e.add_minion(SeatId(0), crypt(|c| !c.unique), 1, false);
        let ally_card = find_library("Carlton Van Wyk");
        let mut body = CardInPlay::new(ally_card, SeatId(0), None, 0);
        body.body = Some(ally);
        body.copy = e.state.minions[ally.index()].copy;
        e.state.cards.push(body);
        let body_id = CardId(e.state.cards.len() as u32 - 1);
        e.state.minions[ally.index()].kind = Mk::Ally {
            card: ally_card,
            id: body_id,
            body: zvtes::library::LIBRARY[ally_card as usize]
                .body
                .expect("ally body"),
        };
        let contested = e.add_minion(SeatId(1), find_card("Anson"), 8, false);
        e.state.minions[contested.index()].contested = true;
        e.state.seats[0].uncontrolled.push(UncontrolledSlot {
            card: find_card("Anarch Convert"),
            copy: zvtes::copies::Untracked(zvtes::copies::CopyId(99)),
            counters: 1,
            banished: None,
        });

        let names = vec!["a".to_string(), "b".to_string()];
        let decks = Decks::dealt(&e);
        let before = Viewer::new(Some(SeatId(0))).view(&e, &decks, &names);
        assert_eq!(before.seats[0].ready[0].sect, Some(Sect::Independent));
        assert_eq!(before.seats[0].ready[1].sect, None, "ally has no sect");
        assert_eq!(before.seats[1].ready[0].sect, None, "contested omits sect");

        let mut influenced = false;
        let mut chose_nak = false;
        for _ in 0..80 {
            let Step::Decision(req) = e.run() else {
                break;
            };
            if req.seat == SeatId(0) {
                if let Some(i) = req
                    .options
                    .iter()
                    .position(|o| matches!(o, Choice::InfluenceOut { .. }))
                {
                    influenced = true;
                    e.choose(i);
                    continue;
                }
                if influenced {
                    if let Some(i) = req
                        .options
                        .iter()
                        .position(|o| matches!(o, Choice::ChooseMinion(minion) if *minion == nak))
                    {
                        chose_nak = true;
                        e.choose(i);
                        break;
                    }
                }
            }
            let pass = req.options.iter().position(|o| *o == Choice::Pass);
            e.choose(pass.unwrap_or(0));
        }
        assert!(
            influenced && chose_nak,
            "Anarch Convert must turn Nakhthorheb Anarch"
        );
        let after = Viewer::new(Some(SeatId(0))).view(&e, &decks, &names);
        let nak_view = after.seats[0]
            .ready
            .iter()
            .find(|m| m.name == "Nakhthorheb")
            .expect("Nakhthorheb in play");
        assert_eq!(nak_view.sect, Some(Sect::Anarch));
    }

    #[test]
    fn minion_view_reports_live_effective_disciplines() {
        use zvtes::state::find_card;
        use zvtes_api::option::DisciplineLevel;

        let mut e = Engine::bare(2);
        let anson = e.add_minion(SeatId(0), find_card("Anson"), 8, false);
        // Anson prints CEL, PRE, aus, dom; grant +1 aus (superior) and +1 obf.
        e.state.minions[anson.index()]
            .gained_levels
            .extend(["aus", "obf"]);
        let contested = e.add_minion(SeatId(1), find_card("Anson"), 8, false);
        e.state.minions[contested.index()].contested = true;

        let names = vec!["a".to_string(), "b".to_string()];
        let decks = Decks::dealt(&e);
        let view = Viewer::new(Some(SeatId(0))).view(&e, &decks, &names);
        assert_eq!(
            view.seats[0].ready[0].disciplines,
            vec![
                DisciplineLevel {
                    discipline: "aus".into(),
                    superior: true,
                },
                DisciplineLevel {
                    discipline: "cel".into(),
                    superior: true,
                },
                DisciplineLevel {
                    discipline: "dom".into(),
                    superior: false,
                },
                DisciplineLevel {
                    discipline: "obf".into(),
                    superior: false,
                },
                DisciplineLevel {
                    discipline: "pre".into(),
                    superior: true,
                },
            ]
        );
        assert!(
            view.seats[1].ready[0].disciplines.is_empty(),
            "contested minion omits disciplines"
        );
    }

    #[test]
    fn referendum_view_card_falls_back_to_action_source_and_omits_blood_hunt() {
        use zvtes::decision::{Choice, WindowLabel};
        use zvtes::game::Step;
        use zvtes::library::LIBRARY;
        use zvtes::state::{find_card, find_library, CardId, CardInPlay};

        let mut e = Engine::bare(2);
        let actor = e.add_minion(SeatId(0), find_card("Anson"), 8, false);
        let host = e.add_minion(SeatId(1), find_card("Nakhthorheb"), 10, false);
        e.state.minions[host.index()].sect_override = Some(zvtes::crypt::Sect::Anarch);
        let fee_stake = find_library("Fee Stake: Corte");
        let mut card = CardInPlay::new(fee_stake, SeatId(1), Some(host), 0);
        card.copy = zvtes::copies::Untracked(zvtes::copies::CopyId(77));
        e.state.cards.push(card);
        let fee_stake_id = CardId(e.state.cards.len() as u32 - 1);
        e.state.seats[0].has_edge = true;

        let names = vec!["a".to_string(), "b".to_string()];
        let decks = Decks::dealt(&e);
        let mut saw_fee_stake_ref = false;
        for _ in 0..40 {
            let Step::Decision(req) = e.run() else {
                break;
            };
            if e.referendum().is_some() {
                let v = Viewer::new(Some(SeatId(0))).view(&e, &decks, &names);
                assert_eq!(
                    v.referendum.as_ref().and_then(|r| r.card),
                    Some(LIBRARY[fee_stake as usize].id),
                    "ability-called political action must expose action.source card id"
                );
                saw_fee_stake_ref = true;
                break;
            }
            if req.window == WindowLabel::MinionPhase && req.seat == SeatId(0) {
                if let Some(i) = req.options.iter().position(|o| {
                    matches!(
                        o,
                        Choice::UseAbility {
                            source: zvtes::cards::AbilitySource::Card(c),
                            actor: Some(a),
                            ..
                        } if *c == fee_stake_id && *a == actor
                    )
                }) {
                    e.choose(i);
                    continue;
                }
            }
            let pass = req.options.iter().position(|o| *o == Choice::Pass);
            e.choose(pass.unwrap_or(0));
        }
        assert!(saw_fee_stake_ref, "must reach Fee Stake: Corte referendum");

        let mut e = Engine::bare(2);
        let diablerist = e.add_minion(SeatId(0), find_card("Anson"), 8, false);
        let victim = e.add_minion(SeatId(1), find_card("Nakhthorheb"), 1, true);
        e.state.seats[0].has_edge = true;
        let decks = Decks::dealt(&e);
        let mut saw_blood_hunt = false;
        for _ in 0..40 {
            let Step::Decision(req) = e.run() else {
                break;
            };
            if req.window == WindowLabel::BloodHuntPolling {
                let v = Viewer::new(Some(SeatId(0))).view(&e, &decks, &names);
                assert_eq!(
                    v.referendum.as_ref().and_then(|r| r.card),
                    None,
                    "blood hunt referendum must not carry a calling card"
                );
                saw_blood_hunt = true;
                break;
            }
            if req.window == WindowLabel::MinionPhase && req.seat == SeatId(0) {
                if let Some(i) = req.options.iter().position(|o| {
                    matches!(
                        o,
                        Choice::TakeAction {
                            minion: a,
                            action: zvtes::decision::ActionKind::Diablerie,
                            target: Some(t),
                        } if *a == diablerist && *t == victim
                    )
                }) {
                    e.choose(i);
                    continue;
                }
            }
            let pass = req.options.iter().position(|o| *o == Choice::Pass);
            e.choose(pass.unwrap_or(0));
        }
        assert!(saw_blood_hunt, "must reach blood hunt polling");
    }

    #[test]
    fn rescue_and_torpor_targeted_actions_expose_target() {
        use zvtes::cards::Target as CardTarget;
        use zvtes::decision::{ActionKind as Ak, Choice, WindowLabel};
        use zvtes::game::Step;
        use zvtes::state::{find_card, find_library};
        use zvtes_api::event::EventKind;
        use zvtes_api::ids::ActionKind as WireActionKind;
        use zvtes_api::view::Target as WireTarget;

        let names = vec!["a".to_string(), "b".to_string()];

        let number_minions = |e: &mut Engine| {
            for (i, m) in e.state.minions.iter_mut().enumerate() {
                m.copy = zvtes::copies::Untracked(zvtes::copies::CopyId(i as u16));
            }
        };

        // 1. Rulebook Rescue: ActionView.target and ActionStarts name the
        // torporized target during RescueCost and ActionBlock.
        let mut e = Engine::bare(2);
        let rescuer = e.add_minion(SeatId(0), find_card("Anson"), 8, false);
        let torpid = e.add_minion(SeatId(0), find_card("Nakhthorheb"), 1, true);
        let _blocker = e.add_minion(SeatId(1), find_card("Arika"), 11, false);
        number_minions(&mut e);
        let decks = Decks::dealt(&e);
        let mut seat1_viewer = Viewer::new(Some(SeatId(1)));
        let init = seat1_viewer.view(&e, &decks, &names);
        let torpid_copy = init.seats[0].torpor[0].card.copy.expect("torpor copy");

        let mut saw_rescue_cost = false;
        let mut saw_block_view = false;
        for _ in 0..40 {
            let Step::Decision(req) = e.run() else {
                break;
            };
            if req.window == WindowLabel::RescueCost {
                let mut v0 = Viewer::new(Some(SeatId(0)));
                let view0 = v0.view(&e, &decks, &names);
                let t0 = view0.seats[0].torpor[0].card.copy.expect("torpor copy");
                assert_eq!(
                    view0.action.as_ref().and_then(|a| a.target),
                    Some(WireTarget::Card { copy: t0 }),
                    "ActionView.target must be set during RescueCost"
                );
                saw_rescue_cost = true;
            }
            if req.window == WindowLabel::ActionBlock && req.seat == SeatId(1) {
                let a = e.action().expect("active rescue action");
                let fact = crate::narrate::ActionFact::of(a, a.directed_seats(&e.state));
                assert_eq!(fact.target, CardTarget::Minion(torpid));
                let told = vec![crate::narrate::Told {
                    fact: crate::narrate::Fact::ActionStarts(fact),
                    told: true,
                    faces: crate::narrate::faces(&e),
                }];
                let (view1, events) = seat1_viewer.tell(&e, &decks, &names, told);
                assert_eq!(
                    view1.action.as_ref().and_then(|a| a.target),
                    Some(WireTarget::Card { copy: torpid_copy }),
                    "ActionView.target must name the torporized target during ActionBlock"
                );
                assert!(
                    events.iter().any(|(_, ev)| matches!(
                        ev,
                        Some(EventKind::ActionStarts { action, .. })
                            if action.kind == WireActionKind::Rescue
                                && action.target == Some(WireTarget::Card { copy: torpid_copy })
                    )),
                    "ActionStarts for Rescue must target the torporized vampire"
                );
                saw_block_view = true;
                break;
            }
            if req.window == WindowLabel::MinionPhase && req.seat == SeatId(0) {
                if let Some(i) = req.options.iter().position(|o| {
                    matches!(
                        o,
                        Choice::TakeAction {
                            minion: a,
                            action: Ak::Rescue,
                            target: Some(t),
                        } if *a == rescuer && *t == torpid
                    )
                }) {
                    e.choose(i);
                    continue;
                }
            }
            let pass = req.options.iter().position(|o| *o == Choice::Pass);
            e.choose(pass.unwrap_or(0));
        }
        assert!(saw_rescue_cost, "must observe RescueCost window");
        assert!(saw_block_view, "must observe ActionBlock for Rescue");

        // 2. Rulebook Diablerie: ActionView.target names the torporized victim.
        let mut e = Engine::bare(2);
        let diablerist = e.add_minion(SeatId(0), find_card("Anson"), 8, false);
        let victim = e.add_minion(SeatId(1), find_card("Nakhthorheb"), 1, true);
        let _blocker = e.add_minion(SeatId(1), find_card("Arika"), 11, false);
        number_minions(&mut e);
        let decks = Decks::dealt(&e);
        let mut seat1_viewer = Viewer::new(Some(SeatId(1)));
        let init = seat1_viewer.view(&e, &decks, &names);
        let victim_copy = init.seats[1].torpor[0].card.copy.expect("victim copy");
        let mut saw_diablerie = false;
        for _ in 0..40 {
            let Step::Decision(req) = e.run() else {
                break;
            };
            if req.window == WindowLabel::ActionBlock && req.seat == SeatId(1) {
                let view1 = seat1_viewer.view(&e, &decks, &names);
                assert_eq!(
                    view1.action.as_ref().and_then(|a| a.target),
                    Some(WireTarget::Card { copy: victim_copy }),
                    "ActionView.target must name the torporized Diablerie victim"
                );
                saw_diablerie = true;
                break;
            }
            if req.window == WindowLabel::MinionPhase && req.seat == SeatId(0) {
                if let Some(i) = req.options.iter().position(|o| {
                    matches!(
                        o,
                        Choice::TakeAction {
                            minion: a,
                            action: Ak::Diablerie,
                            target: Some(t),
                        } if *a == diablerist && *t == victim
                    )
                }) {
                    e.choose(i);
                    continue;
                }
            }
            let pass = req.options.iter().position(|o| *o == Choice::Pass);
            e.choose(pass.unwrap_or(0));
        }
        assert!(saw_diablerie, "must observe ActionBlock for Diablerie");

        // 3. Card-driven torpor rescue (Healing Touch [OBE]): ActionView.target
        // names the torporized vampire.
        let mut e = Engine::bare(2);
        let actor = e.add_minion(SeatId(0), find_card("Anson"), 8, false);
        e.state.minions[actor.index()]
            .gained_levels
            .extend(["obe", "obe"]);
        let torpid = e.add_minion(SeatId(0), find_card("Nakhthorheb"), 1, true);
        let _blocker = e.add_minion(SeatId(1), find_card("Arika"), 11, false);
        number_minions(&mut e);
        let healing_touch = find_library("Healing Touch");
        e.state.seats[0].hand.push(healing_touch);
        let decks = Decks::dealt(&e);
        let mut seat1_viewer = Viewer::new(Some(SeatId(1)));
        let init = seat1_viewer.view(&e, &decks, &names);
        let torpid_copy = init.seats[0].torpor[0].card.copy.expect("torpor copy");
        let mut saw_card_rescue = false;
        for _ in 0..40 {
            let Step::Decision(req) = e.run() else {
                break;
            };
            if req.window == WindowLabel::ActionBlock && req.seat == SeatId(1) {
                let view1 = seat1_viewer.view(&e, &decks, &names);
                assert_eq!(
                    view1.action.as_ref().and_then(|a| a.target),
                    Some(WireTarget::Card { copy: torpid_copy }),
                    "ActionView.target must name the torporized target for card rescue"
                );
                saw_card_rescue = true;
                break;
            }
            if req.window == WindowLabel::MinionPhase && req.seat == SeatId(0) {
                if let Some(i) = req.options.iter().position(|o| {
                    matches!(
                        o,
                        Choice::Play {
                            card: 0,
                            target: CardTarget::Minion(t),
                            ..
                        } if *t == torpid
                    )
                }) {
                    e.choose(i);
                    continue;
                }
            }
            let pass = req.options.iter().position(|o| *o == Choice::Pass);
            e.choose(pass.unwrap_or(0));
        }
        assert!(
            saw_card_rescue,
            "must observe ActionBlock for Healing Touch"
        );
    }

    #[test]
    fn action_modifier_mode_tag_maps_to_card_type() {
        let swallowed = zvtes::library::LIBRARY
            .iter()
            .position(|c| c.name == "Swallowed by the Night")
            .expect("Swallowed by the Night in LIBRARY") as u16;
        let m = super::mode(swallowed, 0);
        assert_eq!(m.card_type.as_deref(), Some("action_modifier"));
        assert!(
            !m.disciplines.iter().any(|d| d.discipline.contains(' ')),
            "card type tag must not leak into disciplines: {:?}",
            m.disciplines
        );
    }

    #[test]
    fn in_play_mode_and_minion_mode_hide_contested_and_effect_only() {
        let mut e = Engine::bare(2);
        let host = e.add_minion(SeatId(0), 0, 8, false);
        let multi = zvtes::library::LIBRARY
            .iter()
            .position(|c| c.modes.len() > 1)
            .expect("multi-mode library card") as u16;
        let cid = zvtes::state::CardId(e.state.cards.len() as u32);
        e.state.cards.push(zvtes::state::CardInPlay::new(
            multi,
            SeatId(0),
            Some(host),
            1,
        ));
        assert!(super::in_play_mode(&e.state, &e.state.cards[cid.index()]).is_some());

        // Effect-only, contested card, or contested host all suppress mode.
        e.state.cards[cid.index()].effect_only = true;
        assert!(super::in_play_mode(&e.state, &e.state.cards[cid.index()]).is_none());
        e.state.cards[cid.index()].effect_only = false;
        e.state.cards[cid.index()].contested = true;
        assert!(super::in_play_mode(&e.state, &e.state.cards[cid.index()]).is_none());
        e.state.cards[cid.index()].contested = false;
        e.state.minions[host.index()].contested = true;
        assert!(super::in_play_mode(&e.state, &e.state.cards[cid.index()]).is_none());

        // Multi-mode ally exposes its mode while uncontested and hides it when
        // contested.
        let ally_card = zvtes::library::LIBRARY
            .iter()
            .position(|c| c.types.contains(&zvtes::library::CardType::Ally) && c.modes.len() > 1)
            .expect("multi-mode ally card") as u16;
        let ally = e.add_ally(SeatId(0), ally_card);
        assert!(super::minion_mode(&e.state, &e.state.minions[ally.index()]).is_some());
        e.state.minions[ally.index()].contested = true;
        assert!(super::minion_mode(&e.state, &e.state.minions[ally.index()]).is_none());
    }
}
