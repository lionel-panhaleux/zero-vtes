//! Ordered game history (`Engine::notes`) of events and table
//! checkpoints (`Ledger`) with their `Cause`; nothing inside the engine
//! reads the notes.

use crate::actions::{ActionCtx, ActionNote, ActionState};
use crate::cards::AbilitySource;
use crate::combat::CombatNote;
use crate::copies::{census, CopyId, Place};
use crate::crypt::Title;
use crate::game::{Engine, Look, Phase, PlayNote, Reveal};
use crate::ids::{MinionId, SeatId, SeatSet};
use crate::referendum::RefKind;
use crate::state::CardId;

#[derive(Clone, Debug)]
pub enum Note {
    Action(ActionNote),
    /// Current action was successfully blocked, before blocker lock and combat.
    ActionBlocked {
        action: Box<ActionCtx>,
        directed_seats: SeatSet,
        blocker: MinionId,
        joint_blocker: Option<MinionId>,
    },
    Combat(CombatNote),
    Reveal(Reveal),
    Play(PlayNote),
    Look(Look),
    /// Another minion took over the current action; its end is theirs.
    Acting {
        seat: SeatId,
        minion: MinionId,
    },
    /// Table snapshot after changes since the last ledger (`None`: unscoped).
    Ledger {
        ledger: Box<Ledger>,
        cause: Option<Cause>,
    },
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Cause {
    Cost(Source),
    Effect(Source),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Source {
    Played { card: u16, copy: CopyId },
    Card(CardId),
    Minion(MinionId),
    Rule(Rule),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Rule {
    /// Pair of strikes resolving (`CombatNote::Strikes` precedes it).
    Strikes,
    Transfer,
    Oust,
    Edge,
    Contest,
    /// Disease counter's blood burn on unlock.
    Disease,
    Diablerie,
    Capacity,
    /// Pool burned for votes.
    Vote,
    Withdrawal,
}

impl From<AbilitySource> for Source {
    fn from(a: AbilitySource) -> Source {
        match a {
            AbilitySource::Card(c) => Source::Card(c),
            AbilitySource::Vampire(m) => Source::Minion(m),
        }
    }
}

impl crate::cards::PlayCtx {
    pub(crate) fn source(&self) -> Source {
        Source::Played {
            card: self.card,
            copy: *self.copy,
        }
    }
}

impl ActionCtx {
    pub(crate) fn cause_source(&self) -> Source {
        match (&self.card, self.source) {
            (Some(p), _) => Source::Played {
                card: p.card,
                copy: *p.copy,
            },
            (None, Some(s)) => s.into(),
            (None, None) => Source::Minion(self.acting),
        }
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct Ledger {
    pub turn: (u32, SeatId),
    pub turns_reversed: bool,
    pub phase: Phase,
    pub transfers: Option<u8>,
    pub pools: Vec<i32>,
    pub ousted: Vec<bool>,
    /// Per seat: (announced and unbroken, already withdrawn).
    pub withdrawal: Vec<(bool, bool)>,
    pub edge: Option<SeatId>,
    pub minions: Vec<MinionLedger>,
    /// Per card id in play (excludes allies, tracked as minions).
    pub cards: Vec<Option<CardLedger>>,
    /// Uncontrolled vampires: (seat, copy, counters).
    pub slots: Vec<(SeatId, CopyId, u8)>,
    pub banished: Vec<CopyId>,
    /// Bitmask per seat of seats that can see its hand.
    pub hands_seen: Vec<u8>,
    pub census: Vec<(CopyId, u16, Place)>,
    pub referendum: Option<RefLedger>,
    /// Referendum outcome once political action voting ends.
    pub passed: Option<bool>,
    pub attempting: Option<MinionId>,
    /// Current or resolved blocker.
    pub blocker: Option<MinionId>,
    /// Second vampire of a resolved joint block.
    pub joint_blocker: Option<MinionId>,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct MinionLedger {
    pub present: bool,
    pub torpor: bool,
    pub incapacitated: bool,
    pub blood: u8,
    pub locked: bool,
    pub capacity: Option<u8>,
    pub title: Title,
    pub controller: SeatId,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct CardLedger {
    pub card: u16,
    pub host: Option<MinionId>,
    pub locked: bool,
    pub counters: u8,
    pub vandal: u8,
    pub controller: SeatId,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct RefLedger {
    pub kind: RefKind,
    /// `(for, against)`.
    pub votes: (u32, u32),
    pub forced_fail: bool,
    pub canceled: bool,
}

impl Engine {
    pub fn table(&self) -> Ledger {
        let st = &self.state;
        // A handler running parks the flow as the game's end: the phase
        // and transfers it left (the game's end is the host's to tell).
        let parked = self
            .noted
            .as_deref()
            .filter(|_| self.phase() == Phase::Over);
        Ledger {
            turn: (st.turn, st.active),
            turns_reversed: st.turn_reversed.0 > 0,
            phase: parked.map_or(self.phase(), |l| l.phase),
            transfers: parked.map_or(self.transfers_left(), |l| l.transfers),
            pools: st.seats.iter().map(|s| s.pool).collect(),
            ousted: st.seats.iter().map(|s| s.ousted).collect(),
            withdrawal: st
                .seats
                .iter()
                .map(|s| {
                    (
                        s.withdrawal == crate::state::Withdrawal::Announced,
                        s.withdrew,
                    )
                })
                .collect(),
            edge: st
                .seats
                .iter()
                .position(|s| s.has_edge)
                .map(|i| SeatId(i as u8)),
            minions: st
                .minions
                .iter()
                .enumerate()
                .map(|(i, m)| {
                    let id = MinionId(i as u32);
                    let present = m.present();
                    MinionLedger {
                        present,
                        torpor: m.in_torpor,
                        incapacitated: m.incapacitated,
                        blood: m.blood,
                        locked: m.locked,
                        controller: m.owner,
                        capacity: present.then(|| st.capacity_of(id)).flatten(),
                        title: if present && m.is_vampire() {
                            st.title_of(id)
                        } else {
                            Title::None
                        },
                    }
                })
                .collect(),
            cards: st
                .cards
                .iter()
                .enumerate()
                .map(|(i, c)| {
                    let minion = || st.minion_of_card(crate::state::CardId(i as u32));
                    (c.present() && c.body.is_none() && minion().is_none()).then(|| CardLedger {
                        card: c.card,
                        host: c.host,
                        locked: c.locked,
                        counters: c.counters,
                        vandal: c.vandal.0,
                        controller: st.card_controller(CardId(i as u32)),
                    })
                })
                .collect(),
            hands_seen: (0..st.seats.len())
                .map(|s| {
                    (0..st.seats.len())
                        .filter(|&v| st.hand_visible_to(SeatId(s as u8), SeatId(v as u8)))
                        .fold(0u8, |m, v| m | 1 << v)
                })
                .collect(),
            slots: st
                .seats
                .iter()
                .enumerate()
                .flat_map(|(s, seat)| {
                    seat.uncontrolled
                        .iter()
                        .map(move |u| (SeatId(s as u8), *u.copy, u.counters))
                })
                .collect(),
            banished: st
                .seats
                .iter()
                .flat_map(|seat| &seat.uncontrolled)
                .filter(|u| u.banished.is_some())
                .map(|u| *u.copy)
                .collect(),
            census: census(self),
            referendum: self.referendum().map(|r| RefLedger {
                kind: r.kind,
                votes: r.tally(st),
                forced_fail: r.forced_fail,
                canceled: r.canceled,
            }),
            passed: self
                .action()
                .filter(|a| {
                    a.kind == crate::decision::ActionKind::Political && self.referendum().is_none()
                })
                .map(|a| a.referendum_passed),
            attempting: self.action().and_then(|a| match a.state {
                ActionState::Attempt(m) => Some(m),
                _ => None,
            }),
            blocker: self.action().and_then(|a| match a.state {
                ActionState::Attempt(m) | ActionState::Blocked(m) => Some(m),
                _ => a.blocker,
            }),
            joint_blocker: self
                .action()
                .filter(|a| {
                    matches!(
                        a.state,
                        ActionState::Blocked(_) | ActionState::AfterResolution
                    )
                })
                .and_then(|a| a.joint_blocked.map(|(j, _)| j)),
        }
    }

    pub(crate) fn push_note(&mut self, n: Note) {
        if self.notes.is_some() {
            self.checkpoint();
            self.notes.as_mut().expect("noting").push(n);
        }
    }

    pub(crate) fn checkpoint(&mut self) {
        if self.notes.is_none() {
            return;
        }
        let ledger = self.table();
        if self.noted.as_deref() != Some(&ledger) {
            let ledger = Box::new(ledger);
            self.noted = Some(ledger.clone());
            let cause = self.cause;
            self.notes
                .as_mut()
                .expect("noting")
                .push(Note::Ledger { ledger, cause });
        }
    }

    pub(crate) fn caused<T>(&mut self, cause: Cause, f: impl FnOnce(&mut Self) -> T) -> T {
        if self.notes.is_none() {
            return f(self);
        }
        let outer = self.begin_cause(cause);
        let out = f(self);
        self.end_cause(outer);
        out
    }

    /// Run `f` as a cost of the current cause.
    pub(crate) fn paying<T>(&mut self, f: impl FnOnce(&mut Self) -> T) -> T {
        match self.cause {
            Some(Cause::Effect(s) | Cause::Cost(s)) => self.caused(Cause::Cost(s), f),
            None => f(self),
        }
    }

    /// Start cause span until `end_cause`; must not early-return (use
    /// `caused`).
    pub(crate) fn begin_cause(&mut self, cause: Cause) -> Option<Cause> {
        if self.notes.is_none() {
            return self.cause;
        }
        self.checkpoint();
        self.tag_interrupts();
        self.cause.replace(cause)
    }

    pub(crate) fn end_cause(&mut self, outer: Option<Cause>) {
        if self.notes.is_none() {
            return;
        }
        self.checkpoint();
        self.tag_interrupts();
        self.cause = outer;
    }

    /// Record current cause on newly queued interrupts so their handlers
    /// inherit it (`interrupt_cause`).
    fn tag_interrupts(&mut self) {
        let queued = &self.interrupts;
        self.interrupt_causes.retain(|(i, _)| queued.contains(i));
        for &i in queued {
            if !self.interrupt_causes.iter().any(|(j, _)| *j == i) {
                self.interrupt_causes.push((i, self.cause));
            }
        }
    }

    /// Set cause to the front interrupt's queued cause (or `outer`).
    pub(crate) fn cause_front(&mut self, outer: Option<Cause>) {
        if self.notes.is_some() {
            self.checkpoint();
            self.tag_interrupts();
            self.cause = self.interrupt_cause().unwrap_or(outer);
        }
    }

    pub(crate) fn interrupt_cause(&self) -> Option<Option<Cause>> {
        let front = self.interrupts.first()?;
        self.interrupt_causes
            .iter()
            .find(|(i, _)| i == front)
            .map(|&(_, c)| c)
    }

    pub fn take_notes(&mut self) -> Option<Vec<Note>> {
        self.checkpoint();
        self.notes_drained += 1;
        self.notes.as_mut().map(std::mem::take)
    }
}
