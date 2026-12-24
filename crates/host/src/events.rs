//! What happened, told to one viewer (docs/protocol.md §9): the engine's
//! facts (`narrate.rs`) named by the viewer's copies. Every
//! fact is public; a card it names is shown, numbered as the viewer last
//! saw it (`Numbering::name`).

use crate::narrate::{ActionFact, Fact, Held, Spot, Told};
use zvtes::actions::Outcome;
use zvtes::cards::AbilitySource;
use zvtes::combat::{CombatNote, Range as R};
use zvtes::copies::{CopyId, Place};
use zvtes::crypt::CRYPT;
use zvtes::game::Engine;
use zvtes::game::LookedZone;
use zvtes::ids::MinionId;
use zvtes::library::LIBRARY;
use zvtes::state::CardId;
use zvtes_api::event::{
    ActionOutcome, ActionRef, EventKind, ReferendumOutcome, StruckSide, ZoneRef,
};
use zvtes_api::ids::{MinionKind, Range, Zone};
use zvtes_api::option::SlotRef;
use zvtes_api::view::Card;

use crate::numbering::Decks;
use crate::view::{action_kind, minion_base, strike, Viewer};

struct Namer<'a> {
    e: &'a Engine,
    decks: &'a Decks,
    viewer: &'a mut Viewer,
    /// The minions as the fact found them (`Told::faces`).
    faces: &'a [(CopyId, u16, bool)],
}

impl Namer<'_> {
    fn card(&mut self, copy: CopyId, card: u16, crypt: bool) -> Card {
        let id = if crypt {
            CRYPT[card as usize].id
        } else {
            LIBRARY[card as usize].id
        };
        let named = self.viewer.numbering.name(self.decks, copy, id, crypt);
        Card {
            copy: named.map(|(c, _)| c),
            id: Some(id),
            crypt,
            nth: named.map(|(_, n)| n),
            numbered: None,
        }
    }

    /// A minion entering or leaving play: its card, numbered by its name.
    fn minion_named(&mut self, m: MinionId) -> Card {
        let mut c = self.minion_card(m);
        let v = &self.e.state.minions[m.index()];
        if let Some(w) = c.copy {
            let token = self.minion_kind(m) == MinionKind::Token;
            c.numbered = self.viewer.names.label(w, &minion_base(v), token);
        }
        c
    }

    fn minion_card(&mut self, m: MinionId) -> Card {
        let (copy, card, crypt) = self.faces[m.index()];
        self.card(copy, card, crypt)
    }

    fn minion_kind(&self, m: MinionId) -> MinionKind {
        crate::view::minion_kind(&self.e.state.minions[m.index()])
    }

    fn minion(&mut self, m: MinionId) -> u32 {
        self.minion_card(m).copy.unwrap_or(u32::MAX)
    }

    fn cause(&mut self, c: zvtes::notes::Cause) -> zvtes_api::event::Cause {
        use zvtes::notes::{Cause as C, Rule, Source};
        let (kind, source) = match c {
            C::Cost(s) => (zvtes_api::event::CauseKind::Cost, s),
            C::Effect(s) => (zvtes_api::event::CauseKind::Effect, s),
        };
        let (card, rule) = match source {
            Source::Played { card, copy } => (Some(self.card(copy, card, false)), None),
            Source::Card(c) => (Some(self.in_play(c)), None),
            Source::Minion(m) => (Some(self.minion_named(m)), None),
            Source::Rule(r) => {
                use zvtes_api::event::CauseRule as R;
                let r = match r {
                    Rule::Strikes => R::Strikes,
                    Rule::Transfer => R::Transfer,
                    Rule::Oust => R::Oust,
                    Rule::Edge => R::Edge,
                    Rule::Contest => R::Contest,
                    Rule::Disease => R::Disease,
                    Rule::Diablerie => R::Diablerie,
                    Rule::Capacity => R::Capacity,
                    Rule::Vote => R::Vote,
                    Rule::Withdrawal => R::Withdrawal,
                };
                (None, Some(r))
            }
        };
        zvtes_api::event::Cause { kind, card, rule }
    }

    fn in_play(&mut self, c: CardId) -> Card {
        let card = &self.e.state.cards[c.index()];
        self.card(*card.copy, card.card, false)
    }

    fn sees(&self, at: Spot) -> bool {
        at.seen_by(self.viewer.kind, self.e.state.seats.len())
    }

    /// A place as a seat's zone, held as the fact found it (`Spot`): a
    /// stored card's, the card it is on; a card on a minion's, the
    /// minion; a banished vampire's cards', it.
    fn zone_ref(&mut self, p: Place, at: Spot) -> Option<ZoneRef> {
        let minion = at.region.zone();
        let (zone, on) = match p {
            Place::Zone(..) | Place::Uncontrolled(_) => (zone(p)?, None),
            Place::InFlight(_) => (Zone::Limbo, None),
            Place::Training(_) => (Zone::Training, None),
            // With the banished vampire, by its slot's copy.
            Place::Banished { slot, .. } => {
                let on = self.viewer.numbering.get(slot).map(|(w, _)| w);
                (Zone::Uncontrolled, on)
            }
            Place::Card { id, stored: true } => {
                (Zone::Stored, Some(self.in_play(CardId(id)).copy?))
            }
            // An ally is a minion; a card becoming one this step stays at its
            // recorded `at` (old host or none) and is told in play there.
            Place::Card { .. } if at.minion => (minion, None),
            Place::Card { .. } => (Zone::InPlay, at.on.map(|m| self.minion(m))),
            // A merged vampire's base card: on the minion it is now.
            Place::Minion { id, merged: true } => (minion, Some(self.minion(MinionId(id)))),
            Place::Minion { .. } => (minion, None),
            Place::MinionStored(id) => (Zone::Stored, Some(self.minion(MinionId(id)))),
        };
        Some(ZoneRef {
            seat: at.seat.0,
            zone,
            on,
            slot: None,
        })
    }

    /// A minion's or a card in play's copy.
    fn copy(&mut self, h: Held) -> Option<u32> {
        match h {
            Held::Minion(m) => Some(self.minion(m)),
            Held::Card(c) => self.in_play(c).copy,
            Held::Slot { .. } => unreachable!("a lock or control is a minion's or a card's"),
        }
    }

    /// What counters are on: its copy, or an uncontrolled vampire's
    /// place.
    fn held(&mut self, h: Held) -> Option<(Option<u32>, Option<SlotRef>)> {
        Some(match h {
            Held::Minion(_) => unreachable!("counters are a card's or a slot's"),
            Held::Card(c) => (Some(self.in_play(c).copy?), None),
            Held::Slot { seat, slot } => (None, Some(SlotRef { seat, slot })),
        })
    }

    fn action(&mut self, a: ActionFact) -> ActionRef {
        ActionRef {
            kind: action_kind(a.kind),
            card: a.card.map(|(card, copy)| self.card(copy, card, false)),
            source: a.source.map(|s| match s {
                AbilitySource::Card(c) => self.in_play(c),
                AbilitySource::Vampire(m) => self.minion_card(m),
            }),
            target: match (a.bleed_target, a.target) {
                (Some(s), _) | (None, zvtes::cards::Target::Seat(s)) => {
                    Some(zvtes_api::view::Target::Seat { seat: s.0 })
                }
                (None, zvtes::cards::Target::Minion(m)) => Some(zvtes_api::view::Target::Card {
                    copy: self.minion(m),
                }),
                (None, zvtes::cards::Target::Card(c)) => self
                    .in_play(c)
                    .copy
                    .map(|copy| zvtes_api::view::Target::Card { copy }),
                (None, _) => None,
            },
        }
    }

    fn event(&mut self, fact: Fact) -> Option<EventKind> {
        let st = &self.e.state;
        Some(match fact {
            Fact::Decided(_) => return None,
            Fact::Turn { turn, active } => EventKind::Turn {
                turn,
                active: active.0,
            },
            Fact::TurnOrder(reversed) => EventKind::TurnOrder { reversed },
            Fact::Phase(p) => EventKind::Phase {
                phase: crate::view::phase(p),
            },
            Fact::Transfers(left) => EventKind::Transfers { left },
            Fact::Draw {
                seat,
                n,
                crypt,
                cause,
            } => EventKind::Draw {
                seat: seat.0,
                n,
                crypt,
                cause: cause.map(|c| self.cause(c)),
            },
            Fact::Revealed { seat, card, crypt } => EventKind::Revealed {
                seat: seat.0,
                card: self.card(CopyId::NONE, card, crypt),
            },
            Fact::Looked(l) => {
                if self.viewer.seat() != Some(l.viewer) {
                    return None;
                }
                EventKind::Looked {
                    seat: l.seat.0,
                    cards: l
                        .cards
                        .iter()
                        .map(|&c| {
                            let crypt = matches!(
                                l.zone,
                                LookedZone::Crypt | LookedZone::Uncontrolled { crypt: true }
                            );
                            self.card(CopyId::NONE, c, crypt)
                        })
                        .collect(),
                    zone: match l.zone {
                        LookedZone::Hand => None,
                        LookedZone::Library => Some(Zone::Library),
                        LookedZone::Crypt => Some(Zone::Crypt),
                        LookedZone::Uncontrolled { .. } => Some(Zone::Uncontrolled),
                    },
                }
            }
            Fact::Played(p) if p.canceled => EventKind::Canceled {
                seat: p.seat.0,
                card: self.card(p.copy, p.card, false),
            },
            Fact::Played(p) => {
                let card = self.card(p.copy, p.card, false);
                // An uncontrolled target is not named: a hidden region, its
                // slot perhaps moved by now.
                let target = match p.target {
                    zvtes::cards::Target::Minion(m) => Some(self.minion(m)),
                    zvtes::cards::Target::Card(c) => self.in_play(c).copy,
                    _ => None,
                };
                let whom = crate::effects::Whom {
                    target,
                    host: None,
                    actor: p.actor.map(|m| self.minion(m)),
                    card: card.copy,
                    id: card.id,
                };
                // Pool and blood (life) it moves at once: told by their
                // events, the card their cause.
                let mut effects: Vec<_> = zvtes::cards::lookup(p.card)
                    .and_then(|d| d.modes.get(p.mode as usize))
                    .filter(|_| !p.no_effect)
                    .map_or(Vec::new(), |m| crate::effects::mode(m, whom))
                    .into_iter()
                    .filter(|e| !(e.when.is_none() && told_by_events(e.kind)))
                    .collect();
                if let Some(r) = p.range {
                    crate::effects::maneuver_to(&mut effects, crate::effects::away(r));
                }
                EventKind::Resolved {
                    seat: p.seat.0,
                    card,
                    effects,
                }
            }
            Fact::Pool {
                seat,
                delta,
                pool,
                cause,
            } => EventKind::Pool {
                seat: seat.0,
                delta,
                pool,
                cause: cause.map(|c| self.cause(c)),
            },
            Fact::Ousted { seat } => EventKind::Ousted { seat: seat.0 },
            Fact::WithdrawalAnnounced { seat } => EventKind::WithdrawalAnnounced { seat: seat.0 },
            Fact::WithdrawalBroken { seat } => EventKind::WithdrawalBroken { seat: seat.0 },
            Fact::Withdrew { seat } => EventKind::Withdrew { seat: seat.0 },
            Fact::Edge { seat } => EventKind::Edge {
                seat: seat.map(|s| s.0),
            },
            Fact::MinionEnters { minion } => {
                let m = &st.minions[minion.index()];
                let mode = match m.kind {
                    zvtes::state::MinionKind::Ally { card, id: cid, .. } if !m.contested => {
                        crate::view::card_mode(card, st.cards[cid.index()].mode)
                    }
                    _ => None,
                };
                EventKind::EntersPlay {
                    card: self.minion_named(minion),
                    seat: m.owner.0,
                    on: None,
                    minion: Some(self.minion_kind(minion)),
                    effect: false,
                    owner: Some(m.owner_seat().0).filter(|&o| o != m.owner.0),
                    mode,
                }
            }
            Fact::MinionLeaves {
                minion,
                contested,
                to,
            } => EventKind::LeavesPlay {
                card: self.minion_named(minion),
                to: to.and_then(zone),
                minion: Some(self.minion_kind(minion)),
                contested,
                effect: false,
                seat: None,
            },
            Fact::Torpor { minion, enters } => EventKind::Torpor {
                minion: self.minion(minion),
                enters,
            },
            Fact::Incapacitated { minion, enters } => EventKind::Incapacitated {
                minion: self.minion(minion),
                enters,
            },
            Fact::Blood {
                minion,
                delta,
                blood,
                cause,
            } => EventKind::Blood {
                minion: self.minion(minion),
                delta,
                blood,
                cause: cause.map(|c| self.cause(c)),
            },
            Fact::Locked { what, locked } => EventKind::Locked {
                copy: self.copy(what)?,
                locked,
            },
            Fact::Counters {
                what,
                delta,
                counters,
                cause,
            } => {
                let (copy, slot) = self.held(what)?;
                EventKind::Counters {
                    copy,
                    slot,
                    delta,
                    counters,
                    cause: cause.map(|c| self.cause(c)),
                }
            }
            Fact::VandalCounters {
                card,
                delta,
                vandal,
                cause,
            } => EventKind::VandalCounters {
                copy: self.copy(Held::Card(card))?,
                delta,
                vandal,
                cause: cause.map(|c| self.cause(c)),
            },
            Fact::Controller { what, seat } => EventKind::Controller {
                copy: self.copy(what)?,
                seat: seat.0,
            },
            // Told the viewers it turned face up or down for.
            Fact::HandSeen { seat, seen, cards } => {
                let shown = match self.viewer.kind {
                    crate::view::ViewerKind::Omniscient => return None,
                    crate::view::ViewerKind::Public => {
                        let n = st.seats.len();
                        let mask = if n >= 8 { u8::MAX } else { (1u8 << n) - 1 };
                        let was = (seen[0] & mask) == mask;
                        let now = (seen[1] & mask) == mask;
                        if was == now {
                            return None;
                        }
                        now
                    }
                    crate::view::ViewerKind::Seat(v) => {
                        let bit = 1 << v.0;
                        if seen[0] & bit == seen[1] & bit {
                            return None;
                        }
                        seen[1] & bit != 0
                    }
                };
                let cards = cards
                    .into_iter()
                    .map(|(copy, card)| match shown {
                        true => self.card(copy, card, false),
                        false => Card {
                            copy: None,
                            id: None,
                            crypt: false,
                            nth: None,
                            numbered: None,
                        },
                    })
                    .collect();
                EventKind::Hand {
                    seat: seat.0,
                    open: shown,
                    cards,
                }
            }
            Fact::Capacity { minion, capacity } => EventKind::Capacity {
                minion: self.minion(minion),
                capacity,
            },
            Fact::Title { minion, title } => EventKind::Title {
                minion: self.minion(minion),
                title: crate::view::title(title),
            },
            Fact::CardEnters { card, on } => {
                let c = &st.cards[card.index()];
                let mode = (!c.effect_only
                    && !c.contested
                    && c.in_play
                    && !c.host.is_some_and(|h| st.minions[h.index()].contested))
                .then(|| crate::view::card_mode(c.card, c.mode))
                .flatten();
                EventKind::EntersPlay {
                    card: self.in_play(card),
                    seat: c.controller.0,
                    on: on.map(|m| self.minion(m)),
                    minion: None,
                    effect: c.effect_only,
                    owner: None,
                    mode,
                }
            }
            Fact::CardLeaves {
                card,
                to,
                contested,
            } => {
                let k = &st.cards[card.index()];
                EventKind::LeavesPlay {
                    card: self.in_play(card),
                    to: to.and_then(zone),
                    minion: None,
                    contested,
                    effect: k.effect_only,
                    seat: (k.effect_only && k.host.is_none()).then_some(k.controller.0),
                }
            }
            Fact::Zoned {
                copy,
                card,
                crypt,
                from,
                to,
                at: [was, now],
                slots: [out_of, into],
            } => {
                let card = if self.sees(was) || self.sees(now) {
                    let mut c = self.card(copy, card, crypt);
                    // Into play as a minion (a merged vampire, its name's
                    // number told by no `enters_play`): numbered by its name.
                    let minion = match to {
                        Place::Minion { id, merged: false } => Some(MinionId(id)),
                        Place::Card { id, stored: false } => st.cards[id as usize].body,
                        _ => None,
                    };
                    if let (Some(m), Some(w)) = (minion, c.copy) {
                        let token = self.minion_kind(m) == MinionKind::Token;
                        let base = minion_base(&st.minions[m.index()]);
                        c.numbered = self.viewer.names.label(w, &base, token);
                    }
                    c
                } else {
                    Card {
                        copy: None,
                        id: None,
                        crypt,
                        nth: None,
                        numbered: None,
                    }
                };
                let face_down = match (from, to) {
                    (
                        Place::Minion { merged: false, .. } | Place::Card { stored: false, .. },
                        Place::Uncontrolled(s),
                    ) => st.seats[s as usize]
                        .uncontrolled
                        .iter()
                        .any(|u| *u.copy == copy && u.banished.is_none()),
                    // Banished there (face up to all), face down now.
                    (Place::Uncontrolled(_), Place::Uncontrolled(_)) => {
                        was.shown == crate::narrate::ALL && now.shown != crate::narrate::ALL
                    }
                    _ => false,
                };
                EventKind::CardMoves {
                    card,
                    from: ZoneRef {
                        slot: out_of,
                        ..self.zone_ref(from, was)?
                    },
                    to: ZoneRef {
                        slot: into,
                        ..self.zone_ref(to, now)?
                    },
                    face_down,
                }
            }
            Fact::Moves { card, on } => EventKind::Moves {
                card: self.in_play(card),
                on: on.map(|m| self.minion(m)),
                effect: st.cards[card.index()].effect_only,
            },
            Fact::BlockFails { minion } => EventKind::BlockFails {
                minion: self.minion(minion),
            },
            Fact::ActionBlocked {
                action,
                blocker,
                joint_blocker,
            } => EventKind::ActionBlocked {
                seat: action.seat.0,
                acting: self.minion(action.acting),
                action: self.action(action),
                blocker: self.minion(blocker),
                joint_blocker: joint_blocker.map(|m| self.minion(m)),
            },
            Fact::Strike {
                minion,
                strike: kind,
                source,
                told,
            } => {
                let card = source.map(|c| LIBRARY[st.cards[c.index()].card as usize].id);
                EventKind::StrikeDeclared {
                    minion: self.minion(minion),
                    strike: kind.map(|k| crate::view::told(strike(k, card), told)),
                }
            }
            Fact::ActionStarts(action) => EventKind::ActionStarts {
                seat: action.seat.0,
                acting: self.minion_named(action.acting),
                minion: self.minion_kind(action.acting),
                action: self.action(action),
            },
            Fact::ActingChanges { seat, minion } => EventKind::ActingChanges {
                seat: seat.0,
                acting: self.minion_named(minion),
                minion: self.minion_kind(minion),
            },
            Fact::ActionEnds {
                action,
                outcome,
                ousted,
                blocker,
            } => EventKind::ActionEnds {
                seat: action.seat.0,
                acting: self.minion(action.acting),
                action: self.action(action),
                outcome: match (ousted, outcome) {
                    (true, _) => ActionOutcome::Ousted,
                    (_, Some(Outcome::Successful)) => ActionOutcome::Succeeds,
                    (_, Some(Outcome::Blocked)) => ActionOutcome::Blocked,
                    (_, Some(Outcome::Failed)) => ActionOutcome::Fails,
                    (_, Some(Outcome::Fizzled)) => ActionOutcome::Fizzles,
                    (_, None) => ActionOutcome::Ends,
                },
                // Out of the game with its ousted Methuselah: none.
                blocker: blocker
                    .filter(|&m| !st.seats[st.minions[m.index()].owner.index()].ousted)
                    .map(|m| self.minion(m)),
            },
            Fact::ReferendumEnds {
                passed,
                canceled,
                votes: (votes_for, votes_against),
                action,
                hunted,
            } => EventKind::ReferendumEnds {
                outcome: if canceled {
                    ReferendumOutcome::Canceled
                } else if passed {
                    ReferendumOutcome::Passes
                } else {
                    ReferendumOutcome::Fails
                },
                votes_for,
                votes_against,
                action: action.map(|a| self.action(a)),
                hunted: hunted.map(|m| self.minion(m)),
            },
            Fact::Combat(CombatNote::Begins { minions: [a, b] }) => EventKind::CombatBegins {
                minions: [self.minion(a), self.minion(b)],
            },
            Fact::Combat(CombatNote::Strikes {
                minions,
                round,
                pair,
                range,
                strikes,
                told,
                damage,
                strike_damage,
            }) => EventKind::Strikes {
                round,
                pair,
                range: match range {
                    R::Close => Range::Close,
                    R::Long => Range::Long,
                },
                sides: (0..2)
                    .map(|i| StruckSide {
                        minion: self.minion(minions[i]),
                        strike: strikes[i].map(|k| crate::view::told(strike(k, None), told[i])),
                        damage: damage[i],
                        strike_damage: strike_damage[i],
                    })
                    .collect(),
            },
            Fact::Combat(CombatNote::Ends { .. }) => EventKind::CombatEnds,
        })
    }
}

/// The zone a card went to, when a seat's.
fn zone(p: Place) -> Option<Zone> {
    Some(match p {
        Place::Zone(_, "crypt") => Zone::Crypt,
        Place::Zone(_, "library") => Zone::Library,
        Place::Zone(_, "hand") => Zone::Hand,
        Place::Zone(_, "ash" | "ash_crypt") => Zone::AshHeap,
        Place::Zone(_, "removed" | "removed_crypt") => Zone::Removed,
        Place::Zone(_, "research") => Zone::Research,
        Place::Uncontrolled(_) => Zone::Uncontrolled,
        _ => return None,
    })
}

impl Viewer {
    /// The table now and what happened since, named for this viewer as
    /// the view numbers it.
    pub fn tell(
        &mut self,
        e: &Engine,
        decks: &Decks,
        names: &[String],
        told: Vec<Told>,
    ) -> (zvtes_api::view::TableView, Vec<(Told, Option<EventKind>)>) {
        let v = self.view(e, decks, names);
        let named = told
            .into_iter()
            .map(|t| {
                let kind = self.event(e, decks, &t);
                (t, kind)
            })
            .collect();
        (v, named)
    }

    /// A fact as this viewer is told it (`None`: a decision taken, told
    /// from its answer), named after the view that took in its change.
    pub(crate) fn event(&mut self, e: &Engine, decks: &Decks, t: &Told) -> Option<EventKind> {
        Namer {
            e,
            decks,
            viewer: self,
            faces: &t.faces,
        }
        .event(t.fact.clone())
    }
}

/// An effect's kind whose change an event tells (`pool`, `blood`).
fn told_by_events(k: zvtes_api::option::EffectKind) -> bool {
    use zvtes_api::option::EffectKind as K;
    matches!(k, K::Pool | K::Blood | K::Life)
}
