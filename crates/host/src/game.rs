//! A game's lifecycle: who may say what, numbering and resending, the
//! bots' run between the human's decisions, the end, the record.

use std::collections::{BTreeMap, HashMap, VecDeque};
use std::panic::{catch_unwind, AssertUnwindSafe};

use zvtes::agent::{Agent, RandomLegal};
use zvtes::decision::{Choice, DecisionRequest, Zone};
use zvtes::library::LIBRARY;
use zvtes::referendum::Recipient as R;
use zvtes_api::event::{Event, EventKind};
use zvtes_api::ids::{OptionKind, Phase, Purpose, SeatKind, Window};
use zvtes_api::message::{AllocationError, EndReason, Error, Joined, Over, SeatInfo, SpecError};
use zvtes_api::option::{Allocation, ChoiceKey, OptionView, Recipient as AllocRecipient};
use zvtes_api::record::{BotRecord, By, Entry, GameRecord, GameResult};
use zvtes_api::view::Target;
use zvtes_api::{Command, Decision, GameSpec, In, Message, Out, Player, Seat, Settings, TableView};
use zvtes_env::bots::{Scripted, Style};

use crate::describe::{self, EngineNames, Names};
use crate::narrate::{Fact, Told as Narrated};
use crate::numbering::Decks;
use crate::session::{searched, Next, Refused, Session, Taken};
use crate::view::Viewer;

/// The built-in scripted bot profiles.
pub const BUILT_IN: [&str; 3] = ["aggro_bleed", "wall", "random"];

/// Who receives messages from a game step.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Recipient {
    Seat(Seat),
    Spectator,
}

/// Messages produced by handling one command, keyed by recipient.
pub type Delivery = BTreeMap<Recipient, Vec<Out>>;

/// An event to tell, or where a decision was taken among them.
enum Told {
    Event(Box<Event>),
    Decided(u64),
}

/// A decision taken and not told yet: what its line needs (the window,
/// what it was for, every option offered).
struct Asked {
    window: Window,
    purpose: Option<Purpose>,
    about: Option<zvtes_api::message::About>,
    seat: Seat,
    offered: Vec<OptionView>,
}

/// Messages kept per seat for a rejoin (`join {after}`).
const KEPT: usize = 4096;

/// A feedback's length cap: a report, not a log.
const FEEDBACK_CHARS: usize = 4000;

/// Engine steps one command may run (bots included) before the game is
/// ended as an engine error: a loop is a bug, not a long game.
const BUDGET: usize = 200_000;

/// Milliseconds, injected so tests and replays are deterministic.
pub trait Clock {
    fn now(&self) -> u64;
}

pub struct SystemClock;

impl Clock for SystemClock {
    fn now(&self) -> u64 {
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map_or(0, |d| d.as_millis() as u64)
    }
}

/// The host's bots beyond the built-in ones: an agent per profile.
pub trait Bots {
    /// The profiles offered, built-in ones aside.
    fn profiles(&self) -> Vec<String>;
    /// The agent for `profile` at `seed`, and how to record it; `None`: no
    /// such profile.
    fn make(&self, profile: &str, seed: u64) -> Option<(Box<dyn Agent>, BotRecord)>;
}

/// Per-viewer state: one per interactive seat (`Human` / `ExternalAgent`) and
/// one shared public spectator stream (`ViewerKind::Public`).
struct ViewerState {
    seat: Option<Seat>,
    viewer: Viewer,
    settings: Settings,
    seq: u64,
    sent: VecDeque<Out>,
    joined: bool,
    connected: bool,
    resumed: bool,
    last_view: Option<TableView>,
    backlog: VecDeque<Told>,
    pending_told: Vec<Narrated>,
    scene_cut: Option<(Vec<Event>, TableView)>,
    numberings: BTreeMap<u64, (crate::numbering::Numbering, crate::numbering::MinionNames)>,
    asked: HashMap<u64, Asked>,
    known: zvtes_text::Names<'static>,
}

impl ViewerState {
    fn new(seat: Option<Seat>, settings: Settings) -> ViewerState {
        let viewer = match seat {
            Some(s) => Viewer::new(Some(zvtes::ids::SeatId(s))),
            None => Viewer::public(),
        };
        ViewerState {
            seat,
            viewer,
            settings,
            seq: 0,
            sent: VecDeque::new(),
            joined: false,
            connected: false,
            resumed: false,
            last_view: None,
            backlog: VecDeque::new(),
            pending_told: Vec::new(),
            scene_cut: None,
            numberings: BTreeMap::new(),
            asked: HashMap::new(),
            known: zvtes_text::Names::new(crate::cards::cards()),
        }
    }

    fn recipient(&self) -> Recipient {
        match self.seat {
            Some(s) => Recipient::Seat(s),
            None => Recipient::Spectator,
        }
    }

    fn resend(&self, after: u64) -> Option<Vec<Out>> {
        if after > self.seq {
            return None;
        }
        let first = self.sent.front().map_or(self.seq + 1, |o| o.seq);
        (after + 1 >= first).then(|| {
            self.sent
                .iter()
                .filter(|o| o.seq > after)
                .cloned()
                .collect()
        })
    }

    fn snapshot_view(
        &mut self,
        e: &zvtes::game::Engine,
        decks: &Decks,
        names: &[String],
        req: Option<&DecisionRequest>,
    ) -> TableView {
        let mut v = self.viewer.view(e, decks, names);
        v.viewer = self.seat;
        if let (Some(seat), Some(req)) = (self.seat, req) {
            searched_view(e, req, seat, &mut v);
        }
        struck_view(e, &mut v);
        self.last_view = Some(v.clone());
        v
    }

    fn update_view(
        &mut self,
        e: &zvtes::game::Engine,
        decks: &Decks,
        names: &[String],
        req: Option<&DecisionRequest>,
        told: &[Narrated],
    ) -> TableView {
        let (mut v, named) = self.viewer.tell(e, decks, names, told.to_vec());
        v.viewer = self.seat;
        if let (Some(seat), Some(req)) = (self.seat, req) {
            searched_view(e, req, seat, &mut v);
        }
        struck_view(e, &mut v);
        let entered: Vec<u32> = named
            .iter()
            .filter_map(|(_, k)| match k {
                Some(EventKind::EntersPlay {
                    card,
                    minion: Some(_),
                    ..
                }) => card.copy,
                _ => None,
            })
            .collect();
        let merged: HashMap<u32, u32> = named
            .iter()
            .filter_map(|(_, k)| match k {
                Some(EventKind::CardMoves { card, from, to, .. })
                    if card.crypt
                        && from.zone == zvtes_api::ids::Zone::Ready
                        && matches!(
                            to.zone,
                            zvtes_api::ids::Zone::Ready | zvtes_api::ids::Zone::Torpor
                        ) =>
                {
                    Some((to.on?, card.copy?))
                }
                _ => None,
            })
            .collect();
        let ended =
            |f: fn(&EventKind) -> bool| named.iter().any(|(_, k)| k.as_ref().is_some_and(f));
        let action_ended = ended(|k| matches!(k, EventKind::ActionEnds { .. }));
        let combat_ended = ended(|k| matches!(k, EventKind::CombatEnds));
        let referendum_ended = ended(|k| matches!(k, EventKind::ReferendumEnds { .. }));
        for (t, kind) in named {
            let told = match kind {
                Some(kind) => Told::Event(Box::new(Event {
                    kind,
                    text: (t.told && self.settings.text).then(String::new),
                })),
                None => match t.fact {
                    Fact::Decided(n) => Told::Decided(n),
                    _ => continue,
                },
            };
            self.backlog.push_back(told);
        }
        let last = self.last_view.as_ref();
        let mut state = Vec::new();
        if let Some(a) = v
            .action
            .as_ref()
            .filter(|&a| action_ended || last.and_then(|l| l.action.as_ref()) != Some(a))
        {
            state.push(EventKind::ActionState {
                action: Box::new(a.clone()),
            });
        }
        if let Some(c) = v
            .combat
            .as_ref()
            .filter(|&c| combat_ended || last.and_then(|l| l.combat.as_ref()) != Some(c))
        {
            state.push(EventKind::CombatState {
                combat: Box::new(c.clone()),
            });
        }
        if let Some(r) = v
            .referendum
            .as_ref()
            .filter(|&r| referendum_ended || last.and_then(|l| l.referendum.as_ref()) != Some(r))
        {
            state.push(EventKind::ReferendumState {
                referendum: Box::new(r.clone()),
            });
        }
        if last.is_some_and(|l| l.active_effects != v.active_effects) {
            state.push(EventKind::ActiveEffects {
                effects: v.active_effects.clone(),
            });
        }
        fn minions(v: &TableView) -> HashMap<u32, &zvtes_api::view::MinionView> {
            v.seats
                .iter()
                .flat_map(|s| s.minions())
                .filter_map(|m| Some((m.card.copy?, m)))
                .collect()
        }
        fn locks(v: &TableView) -> HashMap<u32, (bool, bool)> {
            let minions = v.seats.iter().flat_map(|s| s.minions());
            let on = minions
                .clone()
                .flat_map(|m| m.cards.iter().map(move |c| (c, m.contested)));
            let cards = v
                .seats
                .iter()
                .flat_map(|s| s.in_play.iter().map(|c| (c, false)));
            let cards = cards
                .chain(on)
                .map(|(c, x)| (c.card.copy, (c.contested || x, c.locked)));
            let minions = minions.map(|m| (m.card.copy, (m.contested, m.locked)));
            cards
                .chain(minions)
                .filter_map(|(c, x)| Some((c?, x)))
                .collect()
        }
        if let Some(l) = last {
            for (s, was) in v.seats.iter().zip(&l.seats) {
                if s.vp_halves != was.vp_halves {
                    let (seat, vp_halves) = (s.seat, s.vp_halves);
                    state.push(EventKind::VictoryPoints { seat, vp_halves });
                }
            }
        }
        if let Some(l) = last {
            let had: HashMap<u32, u8> = l
                .seats
                .iter()
                .flat_map(|s| &s.training)
                .filter_map(|c| Some((c.card.copy?, c.counters)))
                .collect();
            for c in v.seats.iter().flat_map(|s| &s.training) {
                let (Some(copy), was) = (c.card.copy, c.card.copy.and_then(|k| had.get(&k))) else {
                    continue;
                };
                let was = was.copied().unwrap_or(0);
                if was != c.counters {
                    state.push(EventKind::Counters {
                        copy: Some(copy),
                        slot: None,
                        delta: i32::from(c.counters) - i32::from(was),
                        counters: c.counters,
                        cause: Some(zvtes_api::event::Cause {
                            kind: zvtes_api::event::CauseKind::Effect,
                            card: Some(c.card),
                            rule: None,
                        }),
                    });
                }
            }
        }
        if let Some(was) = last.map(locks) {
            let mut now: Vec<_> = locks(&v).into_iter().collect();
            now.sort();
            for (copy, (contested, locked)) in now {
                if contested && was.get(&copy).is_some_and(|&(x, k)| x && k != locked) {
                    state.push(EventKind::Locked { copy, locked });
                }
            }
        }
        if let Some(was) = last.map(minions) {
            let mut now: Vec<_> = minions(&v).into_iter().collect();
            now.sort_by_key(|&(c, _)| c);
            for (minion, m) in now {
                let b = was.get(&minion);
                let back = b.is_some_and(|b| b.contested) || entered.contains(&minion);
                if b.is_none() || back && !m.contested {
                    let base = merged.get(&minion).and_then(|c| was.get(c));
                    if let Some(capacity) = m.capacity {
                        let capacity = Some(capacity);
                        state.push(EventKind::Capacity { minion, capacity });
                    }
                    if base.map_or(m.title.is_some(), |x| x.title != m.title) {
                        let title = m.title.clone();
                        state.push(EventKind::Title { minion, title });
                    }
                    if base.map_or(m.sect.is_some(), |x| x.sect != m.sect) {
                        let sect = m.sect;
                        state.push(EventKind::Sect { minion, sect });
                    }
                    if b.is_some() || base.map_or(!m.markers.is_empty(), |x| x.markers != m.markers)
                    {
                        let markers = m.markers.clone();
                        state.push(EventKind::Markers { minion, markers });
                    }
                    if b.is_some() || base.map_or(!m.traits.is_empty(), |x| x.traits != m.traits) {
                        let traits = m.traits.clone();
                        state.push(EventKind::Traits { minion, traits });
                    }
                    if b.is_some()
                        || base.map_or(!m.disciplines.is_empty(), |x| {
                            x.disciplines != m.disciplines
                        })
                    {
                        let disciplines = m.disciplines.clone();
                        state.push(EventKind::Disciplines {
                            minion,
                            disciplines,
                        });
                    }
                    if b.is_some()
                        || base.map_or(m.strength.is_some() || m.bleed.is_some(), |x| {
                            (x.strength, x.bleed) != (m.strength, m.bleed)
                        })
                    {
                        state.push(EventKind::MinionStats {
                            minion,
                            strength: m.strength,
                            bleed: m.bleed,
                        });
                    }
                    continue;
                }
                let Some(b) = b.filter(|b| !b.contested && !m.contested) else {
                    continue;
                };
                if b.sect != m.sect {
                    let sect = m.sect;
                    state.push(EventKind::Sect { minion, sect });
                }
                if b.markers != m.markers {
                    let markers = m.markers.clone();
                    state.push(EventKind::Markers { minion, markers });
                }
                if b.traits != m.traits {
                    let traits = m.traits.clone();
                    state.push(EventKind::Traits { minion, traits });
                }
                if b.disciplines != m.disciplines {
                    let disciplines = m.disciplines.clone();
                    state.push(EventKind::Disciplines {
                        minion,
                        disciplines,
                    });
                }
                if (b.strength, b.bleed) != (m.strength, m.bleed) {
                    state.push(EventKind::MinionStats {
                        minion,
                        strength: m.strength,
                        bleed: m.bleed,
                    });
                }
            }
        }
        for kind in state {
            self.backlog
                .push_back(Told::Event(Box::new(Event { kind, text: None })));
        }
        self.last_view = Some(v.clone());
        v
    }

    fn told_with(&mut self, decision: u64, decided: Option<Event>) -> Vec<Event> {
        let mut events = Vec::new();
        let mut decided = decided;
        let mut passed = false;
        while let Some(t) = self.backlog.pop_front() {
            match t {
                Told::Decided(n) if n == decision && !passed => {
                    passed = true;
                    events.extend(decided.take());
                }
                Told::Decided(n) if passed => {
                    self.backlog.push_front(Told::Decided(n));
                    break;
                }
                Told::Decided(_) => {}
                Told::Event(e) => events.push(*e),
            }
        }
        events.extend(decided);
        events
    }

    fn drain_events(&mut self) -> Vec<Event> {
        self.backlog
            .drain(..)
            .filter_map(|t| match t {
                Told::Event(e) => Some(*e),
                Told::Decided(_) => None,
            })
            .collect()
    }

    fn flush(&mut self) -> Option<Message> {
        let events = self.drain_events();
        (!events.is_empty()).then_some(Message::Events { events, view: None })
    }

    fn tell(&mut self, m: &mut Message, render_panics: bool) {
        #[cfg(test)]
        if render_panics {
            panic!("render");
        }
        #[cfg(not(test))]
        let _ = render_panics;
        let text = self.settings.text;
        let known = &mut self.known;
        match m {
            Message::Joined(j) => {
                known.see(&j.view);
                if text {
                    tell_view(&mut j.view, known);
                }
            }
            Message::Events { events, view } => {
                for e in events {
                    known.hear(&e.kind);
                    if !text {
                        continue;
                    }
                    tell_state(&mut e.kind, known);
                    e.text = match &e.kind {
                        EventKind::Decided {
                            decision, choice, ..
                        } => self.asked.remove(decision).and_then(|a| {
                            let pass = choice.key.kind == OptionKind::Pass;
                            (!pass || !choice.effects.is_empty()).then(|| {
                                zvtes_text::option(
                                    choice,
                                    a.window,
                                    a.purpose,
                                    a.about.as_ref(),
                                    a.seat,
                                    &a.offered,
                                    known,
                                )
                            })?
                        }),
                        EventKind::AutoPassed { decision, .. } => {
                            self.asked.remove(decision);
                            None
                        }
                        k if e.text.is_some() => zvtes_text::event(k, known),
                        _ => None,
                    };
                }
                if let Some(v) = view {
                    known.see(v);
                    if text {
                        tell_view(v, known);
                    }
                }
            }
            Message::Decision(d) => {
                known.see(&d.view);
                if text {
                    tell_view(&mut d.view, known);
                    d.prompt = zvtes_text::prompt(d, known);
                    let offered = d.options.clone();
                    for o in &mut d.options {
                        o.text = zvtes_text::option(
                            o,
                            d.window,
                            d.purpose,
                            d.about.as_ref(),
                            d.seat,
                            &offered,
                            known,
                        );
                    }
                }
            }
            Message::Over(o) => {
                known.see(&o.view);
                if text {
                    tell_view(&mut o.view, known);
                }
            }
            Message::Error(_)
            | Message::Noted { .. }
            | Message::Presence { .. }
            | Message::Replay { .. } => {}
        }
    }

    fn emit_one(
        &mut self,
        id: Option<u64>,
        mut m: Message,
        render: bool,
        render_panics: bool,
    ) -> Out {
        if render {
            self.tell(&mut m, render_panics);
        }
        let reply_to = match &m {
            Message::Error(_) | Message::Noted { .. } => id,
            _ => None,
        };
        self.seq += 1;
        let o = Out {
            seq: self.seq,
            reply_to,
            message: m,
        };
        self.sent.push_back(o.clone());
        if self.sent.len() > KEPT {
            self.sent.pop_front();
        }
        o
    }
}

pub struct Game {
    id: String,
    session: Session,
    /// Interactive (`Human` / `ExternalAgent`) seats in seating order.
    interactive: Vec<Seat>,
    kinds: Vec<SeatKind>,
    names: Vec<String>,
    decks: Decks,
    /// Per-interactive-seat view & message buffer.
    viewers: BTreeMap<Seat, ViewerState>,
    /// Shared public spectator view & message buffer (`ViewerKind::Public`).
    spectator: ViewerState,
    pending: Option<Decision>,
    started: bool,
    over: Option<(Vec<u32>, Option<Seat>, EndReason)>,
    record: GameRecord,
    clock: Box<dyn Clock>,
    t0: u64,
    resuming: Option<Resuming>,
    #[cfg(test)]
    render_panics: bool,
}

struct Resuming {
    entries: Vec<Entry>,
    next: usize,
    failed: Option<String>,
}

impl Resuming {
    fn skip_checkpoints(&mut self) {
        while matches!(self.entries.get(self.next), Some(Entry::Checkpoint { .. })) {
            self.next += 1;
        }
    }

    fn next_entry(&self) -> Option<(usize, &Entry)> {
        let mut i = self.next;
        while matches!(self.entries.get(i), Some(Entry::Checkpoint { .. })) {
            i += 1;
        }
        self.entries.get(i).map(|e| (i, e))
    }
}

impl Game {
    /// A game from its spec: 2 to 5 seats, 1 to 5 interactive seats (`human` or
    /// `external_agent`), the rest bots by profile.
    pub fn new(
        id: String,
        mut spec: GameSpec,
        bots: &dyn Bots,
        clock: Box<dyn Clock>,
    ) -> Result<Game, SpecError> {
        let n = spec.seats.len();
        if !(2..=5).contains(&n) {
            return Err(SpecError::Seats { n: n as u8 });
        }
        let interactive: Vec<Seat> = (0..n)
            .filter(|&i| spec.seats[i].player.is_interactive())
            .map(|i| i as Seat)
            .collect();
        if interactive.is_empty() {
            return Err(SpecError::Humans { n: 0 });
        }
        let t0 = clock.now();
        let seed: u128 = match &spec.seed {
            Some(s) => zvtes_api::parse_seed(s).ok_or(SpecError::Seed)?,
            None => u128::from(t0),
        };
        spec.seed = Some(zvtes_api::format_seed(seed));
        let mut agents: Vec<Option<Box<dyn Agent>>> = Vec::new();
        let mut records = Vec::new();
        let kinds: Vec<SeatKind> = spec.seats.iter().map(|s| s.player.kind()).collect();
        for (seat, s) in spec.seats.iter().enumerate() {
            let Player::Bot { profile } = &s.player else {
                agents.push(None);
                continue;
            };
            // Low-64 formula preserved when seed >> 64 == 0 so resumed 2.x
            // games reproduce identical bot seeds; full 128-bit seeds fold both
            // halves and mask to `SEED_MAX`.
            let s64 = (seed as u64) ^ ((seed >> 64) as u64);
            let low = (s64 as u32)
                .wrapping_mul(0x9e37_79b9)
                .wrapping_add(seat as u32);
            let bot_seed = ((s64 & !0xffff_ffff) | u64::from(low)) & zvtes_api::SEED_MAX;
            let (agent, mut r): (Box<dyn Agent>, BotRecord) = match profile.as_str() {
                "aggro_bleed" | "wall" | "random" => (
                    match profile.as_str() {
                        "aggro_bleed" => Box::new(Scripted::new(Style::AggroBleed, bot_seed)),
                        "wall" => Box::new(Scripted::new(Style::Wall, bot_seed)),
                        _ => Box::new(RandomLegal::new(bot_seed)),
                    },
                    BotRecord {
                        seat: 0,
                        profile: profile.clone(),
                        kind: profile.clone(),
                        weights: None,
                        temperature: None,
                        seed: bot_seed,
                        nudges: Default::default(),
                    },
                ),
                _ => bots
                    .make(profile, bot_seed)
                    .ok_or_else(|| SpecError::Profile {
                        seat: seat as Seat,
                        profile: profile.clone(),
                    })?,
            };
            r.seat = seat as Seat;
            records.push(r);
            agents.push(Some(agent));
        }
        for (seat, s) in spec.seats.iter_mut().enumerate() {
            s.deck = crate::deck::by_id(seat as Seat, &s.deck)?;
        }
        let decks = spec
            .seats
            .iter()
            .enumerate()
            .map(|(seat, s)| crate::deck::playable(seat as Seat, &s.deck, n))
            .collect::<Result<Vec<_>, _>>()?;
        let names = spec.seats.iter().map(|s| s.name.clone()).collect();
        let mut session = Session::new(seed, spec.time_limit, decks, agents);
        session.enable_checkpoints();
        let mut viewers = BTreeMap::new();
        for &seat in &interactive {
            let settings = spec.seats[seat as usize]
                .player
                .settings()
                .cloned()
                .unwrap_or_default();
            session.set_seat_settings(
                zvtes::ids::SeatId(seat),
                settings.prompt_mode,
                settings.stops.clone(),
            );
            viewers.insert(seat, ViewerState::new(Some(seat), settings));
        }
        let spectator = ViewerState::new(
            None,
            Settings {
                prompt_mode: zvtes_api::spec::PromptMode::All,
                views: zvtes_api::spec::Views::Steps,
                text: true,
                stops: BTreeMap::new(),
            },
        );
        let mut recorded = spec.clone();
        for s in &mut recorded.seats {
            match s.player {
                Player::Human { .. } => s.name = "human".into(),
                Player::ExternalAgent { .. } => s.name = "external_agent".into(),
                Player::Bot { .. } => {}
            }
        }
        let decks = Decks::dealt(session.engine());
        Ok(Game {
            id,
            session,
            interactive,
            kinds,
            names,
            decks,
            viewers,
            spectator,
            pending: None,
            started: false,
            over: None,
            record: GameRecord {
                protocol: zvtes_api::PROTOCOL_VERSION.into(),
                engine: crate::ENGINE.into(),
                spec: recorded,
                bots: records,
                started: t0,
                ended: None,
                entries: vec![],
                result: None,
            },
            clock,
            t0,
            resuming: None,
            #[cfg(test)]
            render_panics: false,
        })
    }

    /// Rebuilds an in-progress game from its record by replaying entries
    /// across all interactive seats (requiring identical bots), then
    /// resumes live play.
    pub fn resume(
        id: String,
        record: &GameRecord,
        bots: &dyn Bots,
        clock: Box<dyn Clock>,
    ) -> Result<Game, String> {
        if record
            .result
            .as_ref()
            .is_some_and(|r| !matches!(r.reason, EndReason::IdleTimeout | EndReason::ServerRestart))
        {
            return Err("the game is over".into());
        }
        if record.spec.seed.is_none() {
            return Err("a record without its seed".into());
        }
        let mut g =
            Game::new(id, record.spec.clone(), bots, clock).map_err(|e| format!("{e:?}"))?;
        if g.record.bots != record.bots {
            return Err("its bots are no longer made as recorded".into());
        }
        g.resuming = Some(Resuming {
            entries: record.entries.clone(),
            next: 0,
            failed: None,
        });
        let send = |g: &mut Game, seat: Seat, command: Command| {
            g.handle_all(seat, In { id: None, command });
        };
        for seat in g.interactive.clone() {
            send(
                &mut g,
                seat,
                Command::Join {
                    token: None,
                    after: None,
                },
            );
        }
        loop {
            if let Some(e) = &g.resuming.as_ref().expect("resuming").failed {
                return Err(e.clone());
            }
            g.resume_check()?;
            let r = g.resuming.as_ref().expect("resuming");
            let Some(entry) = r.entries.get(r.next).cloned() else {
                break;
            };
            g.resuming.as_mut().expect("resuming").next += 1;
            match entry {
                Entry::Decision {
                    decision, seat, by, ..
                } => {
                    let Some(req) = g.session.request().cloned() else {
                        return Err(format!("decision {decision}: the game is over"));
                    };
                    let at = g.resuming.as_ref().expect("resuming").next - 1;
                    let d = crate::replay::Recorded::of(at, &entry).expect("a decision");
                    let favor = d.choice.favor;
                    let i = crate::replay::recorded_option(
                        g.session.engine(),
                        &req,
                        &d,
                        crate::replay::Then::default(),
                    )?;
                    let decision = g.session.decision();
                    if by == By::Order && g.session.allocation(&req).is_some() {
                        let mut msgs = BTreeMap::new();
                        g.replay_allocation(seat, i, &mut msgs)?;
                        g.emit_all(None, msgs, true);
                        continue;
                    }
                    if by == By::Order
                        && matches!(
                            d.choice.kind,
                            OptionKind::CastVotes
                                | OptionKind::CastCardVote
                                | OptionKind::CastGrantedVotes
                        )
                    {
                        let Some(favor) = favor else {
                            return Err(format!("decision {decision}: a vote with no side"));
                        };
                        if g.session.casts(&req, favor).first().map(|&(c, ..)| c) != Some(i) {
                            return Err(format!(
                                "decision {decision}: a vote order cast otherwise"
                            ));
                        }
                        send(&mut g, seat, Command::VoteAll { decision, favor });
                        continue;
                    }
                    let (option, card) = match req.options[i] {
                        Choice::FindCard(l) if describe::names_any_card(g.session.engine()) => {
                            (0, Some(zvtes::library::LIBRARY[l as usize].id))
                        }
                        _ => (i as u32, None),
                    };
                    send(
                        &mut g,
                        seat,
                        Command::Answer {
                            decision,
                            option,
                            card,
                        },
                    );
                }
                Entry::Undo { seat, to, .. } => {
                    let decision = g.session.decision();
                    let at = g.record.entries.len();
                    send(&mut g, seat, Command::Undo { decision });
                    if !matches!(g.record.entries.get(at), Some(Entry::Undo { to: t, .. }) if *t == to)
                    {
                        return Err(format!("an undo to decision {to} went elsewhere"));
                    }
                }
                Entry::Settings { seat, settings, .. } => {
                    let mut patch = BTreeMap::new();
                    if let Some(vs) = g.viewers.get(&seat) {
                        for &w in vs.settings.stops.keys() {
                            if !settings.stops.contains_key(&w) {
                                patch.insert(w, None);
                            }
                        }
                    }
                    for (&w, &m) in &settings.stops {
                        patch.insert(w, Some(m));
                    }
                    send(
                        &mut g,
                        seat,
                        Command::Settings(zvtes_api::SettingsPatch {
                            prompt_mode: Some(settings.prompt_mode),
                            views: Some(settings.views),
                            text: Some(settings.text),
                            stops: (!patch.is_empty()).then_some(patch),
                        }),
                    );
                }
                Entry::Feedback { seat, text, .. } => {
                    send(&mut g, seat, Command::Feedback { text })
                }
                Entry::Checkpoint { .. } | Entry::Refused { .. } | Entry::Unknown => {}
            }
        }
        g.resuming = None;
        g.record = GameRecord {
            entries: record.entries.clone(),
            ended: g.record.ended,
            result: g.record.result.clone(),
            ..record.clone()
        };
        g.t0 = record.started;
        for vs in g.viewers.values_mut() {
            vs.sent.clear();
            vs.connected = false;
            vs.resumed = true;
        }
        g.spectator.sent.clear();
        g.spectator.resumed = true;
        Ok(g)
    }

    fn replay_allocation(
        &mut self,
        seat: Seat,
        i: usize,
        msgs: &mut BTreeMap<Recipient, Vec<Message>>,
    ) -> Result<(), String> {
        let left = |g: &Game| g.session.engine().allocation().map(|a| a.recipients.len());
        let mut before = left(self);
        let taken = self.session.human();
        self.take(i, taken, By::Order, msgs);
        loop {
            self.session.ready();
            let now = left(self);
            if !now.is_some_and(|n| before.is_some_and(|b| n < b)) {
                break;
            }
            before = now;
            let Some(req) = self.session.request().cloned() else {
                break;
            };
            self.resume_check()?;
            let r = self.resuming.as_mut().expect("resuming");
            r.skip_checkpoints();
            let step = match r
                .entries
                .get(r.next)
                .and_then(|e| crate::replay::Recorded::of(r.next, e))
            {
                Some(d)
                    if d.by == By::Order
                        && d.seat == seat
                        && req.seat.0 == seat
                        && matches!(
                            d.choice.kind,
                            OptionKind::AllocateTo | OptionKind::AllocateToCard
                        ) =>
                {
                    d
                }
                _ => break,
            };
            self.resuming.as_mut().expect("resuming").next += 1;
            let i = crate::replay::recorded_option(
                self.session.engine(),
                &req,
                &step,
                crate::replay::Then::default(),
            )?;
            self.update_views();
            self.take(i, Taken::Order, By::Order, msgs);
        }
        self.advance(msgs, &mut |_| {});
        Ok(())
    }

    fn recorded_take(&mut self, index: usize) -> usize {
        if self.resuming.as_ref().is_none_or(|r| r.failed.is_some()) {
            return index;
        }
        if let Err(e) = self.resume_check() {
            self.resuming.as_mut().expect("resuming").failed = Some(e);
            return index;
        }
        let r = self.resuming.as_mut().expect("resuming");
        r.skip_checkpoints();
        let Some(d) = r
            .entries
            .get(r.next)
            .and_then(|e| crate::replay::Recorded::of(r.next, e))
        else {
            r.failed = Some(format!(
                "entry {}: a decision taken the record does not hold",
                r.next
            ));
            return index;
        };
        r.next += 1;
        let req = self.session.request().expect("a decision").clone();
        match crate::replay::recorded_option(
            self.session.engine(),
            &req,
            &d,
            crate::replay::Then::default(),
        ) {
            Ok(i) => i,
            Err(e) => {
                self.resuming.as_mut().expect("resuming").failed = Some(e);
                index
            }
        }
    }

    fn resume_check(&self) -> Result<(), String> {
        let (Some(r), Some(req)) = (self.resuming.as_ref(), self.session.request()) else {
            return Ok(());
        };
        let Some(d) = r
            .next_entry()
            .and_then(|(i, e)| crate::replay::Recorded::of(i, e))
        else {
            return Ok(());
        };
        crate::replay::past(self.session.engine(), req, std::slice::from_ref(&d)).map(|_| ())
    }

    pub fn id(&self) -> &str {
        &self.id
    }

    /// The first interactive seat (convenience for single-human callers).
    pub fn human(&self) -> Seat {
        self.interactive[0]
    }

    /// Every interactive (`human` or `external_agent`) seat in seating order.
    pub fn interactive(&self) -> &[Seat] {
        &self.interactive
    }

    pub fn is_over(&self) -> bool {
        self.over.is_some()
    }

    pub fn record(&self) -> &GameRecord {
        &self.record
    }

    pub fn engine(&self) -> &zvtes::game::Engine {
        self.session.engine()
    }

    /// A command as JSON text (`In`), answered as a JSON array of `Out`;
    /// text that is not a command is answered by a `malformed` error.
    pub fn handle_json(&mut self, seat: Seat, text: &str) -> String {
        let outs = match serde_json::from_str::<In>(text) {
            Ok(input) => self.handle(seat, input),
            Err(e) => {
                let mut msgs = BTreeMap::new();
                msgs.insert(
                    Recipient::Seat(seat),
                    vec![Message::Error(Error::Malformed {
                        reason: e.to_string(),
                    })],
                );
                self.emit_all(None, msgs, true)
                    .remove(&Recipient::Seat(seat))
                    .unwrap_or_default()
            }
        };
        serde_json::to_string(&outs).expect("messages serialize")
    }

    /// Handle one seat's command and return only that seat's outgoing messages
    /// (convenience wrapper over [`Game::handle_all`]).
    pub fn handle(&mut self, seat: Seat, input: In) -> Vec<Out> {
        self.handle_all(seat, input)
            .remove(&Recipient::Seat(seat))
            .unwrap_or_default()
    }

    /// Handle one seat's command and return outgoing messages for every
    /// affected recipient (joined interactive seats and the public spectator
    /// stream). A panic ends the game `engine_error`, delivered unrendered.
    pub fn handle_all(&mut self, seat: Seat, input: In) -> Delivery {
        let mut all = Delivery::new();
        self.handle_streaming(seat, input, |delivery| {
            for (recipient, outs) in delivery {
                all.entry(recipient).or_default().extend(outs);
            }
        });
        all
    }

    /// Handle one seat's command, streaming each step's outgoing messages to
    /// `on_delivery` as soon as it completes (before subsequent bot steps run).
    /// A panic ends the game `engine_error`, delivered unrendered.
    pub fn handle_streaming<F>(&mut self, seat: Seat, input: In, mut on_delivery: F)
    where
        F: FnMut(Delivery),
    {
        let id = input.id;
        let was_over = self.over.is_some();
        let result = catch_unwind(AssertUnwindSafe(|| {
            self.serve(seat, input, &mut on_delivery)
        }));
        if let Err(panic) = result {
            let mut msgs = BTreeMap::new();
            if self.over.is_none() {
                self.fail(panic_text(&panic), &mut msgs);
            } else if !was_over {
                for (&s, vs) in &self.viewers {
                    if vs.joined {
                        msgs.entry(Recipient::Seat(s))
                            .or_default()
                            .push(Message::Over(self.over_for(Recipient::Seat(s))));
                    }
                }
                if self.spectator.joined {
                    msgs.entry(Recipient::Spectator)
                        .or_default()
                        .push(Message::Over(self.over_for(Recipient::Spectator)));
                }
            } else {
                msgs.insert(
                    Recipient::Seat(seat),
                    vec![Message::Over(self.over_for(Recipient::Seat(seat)))],
                );
            }
            let delivery = self.emit_all(id, msgs, false);
            if !delivery.is_empty() {
                on_delivery(delivery);
            }
        }
    }

    /// Handle a public spectator's `join` (with optional `after` sequence for
    /// incremental catch-up). Never mutates game state or reveals hidden zones.
    pub fn spectator_join(&mut self, after: Option<u64>) -> Vec<Out> {
        if let Some(after) = after {
            if self.spectator.joined && !self.spectator.resumed {
                if let Some(rest) = self.spectator.resend(after) {
                    return rest;
                }
            }
        }
        self.spectator.resumed = false;
        self.spectator.joined = true;
        let view = match &self.spectator.last_view {
            Some(v) => v.clone(),
            None => self.spectator.snapshot_view(
                self.session.engine(),
                &self.decks,
                &self.names,
                self.session.request(),
            ),
        };
        let mut msgs = vec![Message::Joined(Joined {
            protocol: zvtes_api::PROTOCOL_VERSION.into(),
            engine: crate::ENGINE.into(),
            game: self.id.clone(),
            seat: None,
            spectator: true,
            seats: self.seat_infos(),
            settings: self.spectator.settings.clone(),
            idle_timeout: None,
            view,
        })];
        if self.over.is_some() {
            msgs.push(Message::Over(self.over_for(Recipient::Spectator)));
        }
        let render_panics = self.render_panics_flag();
        let mut out = Vec::with_capacity(msgs.len());
        for mut m in msgs {
            self.spectator.tell(&mut m, render_panics);
            // Fresh spectator join gets a snapshot without advancing the
            // shared broadcast `seq` so concurrent spectators stay aligned.
            let seq = self.spectator.seq;
            out.push(Out {
                seq,
                reply_to: None,
                message: m,
            });
        }
        out
    }

    fn render_panics_flag(&self) -> bool {
        #[cfg(test)]
        {
            self.render_panics
        }
        #[cfg(not(test))]
        {
            false
        }
    }

    /// Marks an interactive seat disconnected and broadcasts `presence`
    /// to joined seats and spectators; idempotent if non-interactive,
    /// already disconnected, or over.
    pub fn disconnect(&mut self, seat: Seat) -> Delivery {
        let Some(vs) = self.viewers.get_mut(&seat) else {
            return Delivery::new();
        };
        if !vs.connected {
            return Delivery::new();
        }
        vs.connected = false;
        let mut msgs = BTreeMap::new();
        self.push_presence(seat, false, &mut msgs);
        self.emit_all(None, msgs, true)
    }

    fn push_presence(
        &self,
        seat: Seat,
        connected: bool,
        msgs: &mut BTreeMap<Recipient, Vec<Message>>,
    ) {
        if self.over.is_some() || self.resuming.is_some() {
            return;
        }
        for (&s, vs) in &self.viewers {
            if s != seat && vs.joined && !vs.resumed {
                msgs.entry(Recipient::Seat(s))
                    .or_default()
                    .push(Message::Presence { seat, connected });
            }
        }
        if self.spectator.joined && !self.spectator.resumed {
            msgs.entry(Recipient::Spectator)
                .or_default()
                .push(Message::Presence { seat, connected });
        }
    }

    fn seat_infos(&self) -> Vec<SeatInfo> {
        self.names
            .iter()
            .enumerate()
            .map(|(i, name)| {
                let seat = i as Seat;
                SeatInfo {
                    name: name.clone(),
                    kind: self.kinds[i],
                    bot: self
                        .record
                        .bots
                        .iter()
                        .find(|b| b.seat as usize == i)
                        .map(|b| b.profile.clone()),
                    connected: self.viewers.get(&seat).map(|vs| vs.connected),
                }
            })
            .collect()
    }

    /// The whole game resent to a seat, behind the `replay` that ends the past
    /// before the seat's pending decision or the end (even if trailing
    /// `noted`, `presence`, or `error` frames followed it).
    fn replayed(&self, seat: Seat, mut rest: Vec<Out>) -> Vec<Out> {
        let pending = |decision| {
            self.pending
                .as_ref()
                .is_some_and(|p| p.seat == seat && p.decision == decision)
        };
        let live_at = rest.iter().rposition(|o| match &o.message {
            Message::Over(_) => self.over.is_some(),
            Message::Decision(d) => pending(d.decision),
            _ => false,
        });
        let through_at = match live_at {
            Some(i) => i.checked_sub(1),
            None => rest.len().checked_sub(1),
        };
        if let Some(through) = through_at.map(|i| rest[i].seq) {
            rest.insert(
                0,
                Out {
                    seq: 0,
                    reply_to: None,
                    message: Message::Replay { through },
                },
            );
        }
        rest
    }

    fn serve(&mut self, seat: Seat, input: In, on_delivery: &mut dyn FnMut(Delivery)) {
        if let Command::Join {
            after: Some(after), ..
        } = input.command
        {
            if let Some(vs) = self.viewers.get(&seat) {
                if vs.joined && !vs.resumed {
                    if let Some(rest) = vs.resend(after) {
                        let was_connected = vs.connected;
                        self.viewers
                            .get_mut(&seat)
                            .expect("interactive seat")
                            .connected = true;
                        let mut d = if !was_connected {
                            let mut msgs = BTreeMap::new();
                            self.push_presence(seat, true, &mut msgs);
                            self.emit_all(None, msgs, true)
                        } else {
                            Delivery::new()
                        };
                        let rest = if after == 0 {
                            self.replayed(seat, rest)
                        } else {
                            rest
                        };
                        d.insert(Recipient::Seat(seat), rest);
                        on_delivery(d);
                        return;
                    }
                }
            }
        }
        let mut msgs: BTreeMap<Recipient, Vec<Message>> = BTreeMap::new();
        if !self.viewers.contains_key(&seat) {
            msgs.insert(
                Recipient::Seat(seat),
                vec![Message::Error(Error::NotYourTurn)],
            );
        } else {
            let cmd = input.command.clone();
            match catch_unwind(AssertUnwindSafe(|| {
                self.command(seat, cmd, &mut msgs, on_delivery)
            })) {
                Ok(()) => {}
                Err(panic) => {
                    msgs.clear();
                    self.fail(panic_text(&panic), &mut msgs);
                }
            }
        }
        self.flush_delivery(input.id, &mut msgs, on_delivery);
    }

    fn flush_delivery(
        &mut self,
        id: Option<u64>,
        msgs: &mut BTreeMap<Recipient, Vec<Message>>,
        on_delivery: &mut dyn FnMut(Delivery),
    ) {
        if msgs.is_empty() {
            return;
        }
        let taken = std::mem::take(msgs);
        let delivery = self.emit_all(id, taken, true);
        if !delivery.is_empty() {
            on_delivery(delivery);
        }
    }

    /// Number, render, and buffer messages for every recipient; record
    /// refusals.
    fn emit_all(
        &mut self,
        id: Option<u64>,
        msgs: BTreeMap<Recipient, Vec<Message>>,
        render: bool,
    ) -> Delivery {
        let at = self.at();
        let render_panics = self.render_panics_flag();
        let mut out = Delivery::new();
        for (recipient, list) in msgs {
            if list.is_empty() {
                continue;
            }
            let mut rendered = Vec::with_capacity(list.len());
            for m in list {
                if let (Recipient::Seat(seat), Message::Error(e)) = (recipient, &m) {
                    self.record.entries.push(Entry::Refused {
                        seat,
                        at,
                        error: e.clone(),
                    });
                }
                let o = match recipient {
                    Recipient::Seat(seat) => match self.viewers.get_mut(&seat) {
                        Some(vs) => vs.emit_one(id, m, render, render_panics),
                        None => Out {
                            seq: 0,
                            reply_to: id,
                            message: m,
                        },
                    },
                    Recipient::Spectator => self.spectator.emit_one(None, m, render, render_panics),
                };
                rendered.push(o);
            }
            out.insert(recipient, rendered);
        }
        out
    }

    fn at(&self) -> u64 {
        self.clock.now().saturating_sub(self.t0)
    }

    fn by_of(&self, seat: Seat) -> By {
        match self.kinds.get(seat as usize) {
            Some(SeatKind::ExternalAgent) => By::ExternalAgent,
            _ => By::Human,
        }
    }

    fn command(
        &mut self,
        seat: Seat,
        c: Command,
        msgs: &mut BTreeMap<Recipient, Vec<Message>>,
        on_delivery: &mut dyn FnMut(Delivery),
    ) {
        let push = |msgs: &mut BTreeMap<Recipient, Vec<Message>>, m: Message| {
            msgs.entry(Recipient::Seat(seat)).or_default().push(m);
        };
        if let Command::Join { .. } = c {
            if let Some(vs) = self.viewers.get_mut(&seat) {
                vs.resumed = false;
            }
            self.join(seat, msgs, on_delivery);
            return;
        }
        if let Command::Feedback { text } = c {
            if !self.viewers.get(&seat).is_some_and(|v| v.joined) {
                push(msgs, Message::Error(Error::NotJoined));
                return;
            }
            push(msgs, self.feedback(seat, &text));
            return;
        }
        if self.over.is_some() {
            if let Command::Undo { decision } = c {
                if !self.viewers.get(&seat).is_some_and(|v| v.joined) {
                    push(msgs, Message::Error(Error::NotJoined));
                    return;
                }
                if !self.can_undo_over(seat) {
                    push(msgs, Message::Error(Error::Over));
                    return;
                }
                let expected = self.session.decision();
                if decision != expected {
                    push(msgs, Message::Error(Error::Stale { expected }));
                    return;
                }
                match self.session.undo_solo(zvtes::ids::SeatId(seat)) {
                    Ok(_) => {
                        self.over = None;
                        self.record.ended = None;
                        self.record.result = None;
                        self.finish_undo(seat, msgs, on_delivery);
                    }
                    Err(e) => push(msgs, Message::Error(refused(e, 0))),
                }
                return;
            }
            push(msgs, Message::Error(Error::Over));
            return;
        }
        if !self.viewers.get(&seat).is_some_and(|v| v.joined) {
            push(msgs, Message::Error(Error::NotJoined));
            return;
        }
        // Settings and Leave do not require holding the pending decision.
        if let Command::Settings(patch) = c {
            let updated = {
                let vs = self.viewers.get_mut(&seat).expect("interactive seat");
                vs.settings.apply(patch);
                vs.settings.clone()
            };
            self.session.set_seat_settings(
                zvtes::ids::SeatId(seat),
                updated.prompt_mode,
                updated.stops.clone(),
            );
            self.record.entries.push(Entry::Settings {
                seat,
                at: self.at(),
                settings: updated,
            });
            if self.pending.as_ref().is_some_and(|d| d.seat == seat) {
                self.advance(msgs, on_delivery);
            }
            return;
        }
        if let Command::Leave = c {
            let seat_ousted = self.session.engine().state.seats[seat as usize].ousted;
            let others_alive = self
                .interactive
                .iter()
                .any(|&s| s != seat && !self.session.engine().state.seats[s as usize].ousted);
            if seat_ousted && others_alive {
                push(msgs, Message::Error(Error::NotYourTurn));
                return;
            }
            self.end_all(EndReason::Abandoned { seat }, None, msgs);
            return;
        }
        let Some(pending) = self.pending.as_ref().map(|d| (d.decision, d.seat)) else {
            push(msgs, Message::Error(Error::NotYourTurn));
            return;
        };
        if pending.1 != seat {
            push(msgs, Message::Error(Error::NotYourTurn));
            return;
        }
        let sid = zvtes::ids::SeatId(seat);
        match c {
            Command::Join { .. }
            | Command::Feedback { .. }
            | Command::Settings(_)
            | Command::Leave => unreachable!(),
            Command::Answer {
                decision,
                option,
                card,
            } => {
                let index = match self.session.check(sid, decision, option as usize, card) {
                    Ok(i) => i,
                    Err(e) => {
                        push(msgs, Message::Error(refused(e, option)));
                        return;
                    }
                };
                let taken = self.session.human();
                let by = self.by_of(seat);
                self.take(index, taken, by, msgs);
                self.flush_delivery(None, msgs, on_delivery);
                self.advance(msgs, on_delivery);
            }
            Command::Allocate { decision, amounts } => {
                match self.session.allocate(sid, decision, &amounts) {
                    Ok(picks) => {
                        for (step, i) in picks.into_iter().enumerate() {
                            if step > 0 {
                                self.session.ready();
                                self.update_views();
                            }
                            let taken = if step == 0 {
                                self.session.human()
                            } else {
                                Taken::Order
                            };
                            self.take(i, taken, By::Order, msgs);
                        }
                        self.flush_delivery(None, msgs, on_delivery);
                        self.advance(msgs, on_delivery);
                    }
                    Err(e) => push(msgs, Message::Error(refused(e, 0))),
                }
            }
            Command::VoteAll { decision, favor } => {
                match self.session.vote_all(sid, decision, favor) {
                    Ok(i) => {
                        let taken = self.session.human();
                        self.take(i, taken, By::Order, msgs);
                        self.flush_delivery(None, msgs, on_delivery);
                        self.advance(msgs, on_delivery);
                    }
                    Err(e) => push(msgs, Message::Error(refused(e, 0))),
                }
            }
            Command::Undo { decision } => {
                if decision != pending.0 {
                    push(
                        msgs,
                        Message::Error(Error::Stale {
                            expected: pending.0,
                        }),
                    );
                    return;
                }
                match self.session.undo() {
                    Ok(_) => self.finish_undo(seat, msgs, on_delivery),
                    Err(e) => push(msgs, Message::Error(refused(e, 0))),
                }
            }
        }
    }

    fn finish_undo(
        &mut self,
        seat: Seat,
        msgs: &mut BTreeMap<Recipient, Vec<Message>>,
        on_delivery: &mut dyn FnMut(Delivery),
    ) {
        let to = self.session.decision();
        let reset = |vs: &mut ViewerState| {
            vs.backlog.clear();
            vs.pending_told.clear();
            vs.scene_cut = None;
            vs.asked.clear();
            vs.last_view = None;
            let _ = vs.numberings.split_off(&(to + 1));
            if let Some((n, names)) = vs.numberings.get(&to) {
                vs.viewer.numbering.restore(n);
                vs.viewer.names = names.clone();
            }
        };
        for vs in self.viewers.values_mut() {
            if vs.joined {
                reset(vs);
            }
        }
        if self.spectator.joined {
            reset(&mut self.spectator);
        }
        self.record.entries.push(Entry::Undo {
            seat,
            at: self.at(),
            to,
        });
        for (&s, vs) in &self.viewers {
            if vs.joined {
                msgs.entry(Recipient::Seat(s))
                    .or_default()
                    .push(Message::Events {
                        events: vec![undone(seat, to)],
                        view: None,
                    });
            }
        }
        if self.spectator.joined {
            msgs.entry(Recipient::Spectator)
                .or_default()
                .push(Message::Events {
                    events: vec![undone(seat, to)],
                    view: None,
                });
        }
        self.flush_delivery(None, msgs, on_delivery);
        self.advance(msgs, on_delivery);
    }

    fn feedback(&mut self, seat: Seat, text: &str) -> Message {
        let text = text.trim();
        if text.is_empty() || text.chars().count() > FEEDBACK_CHARS {
            return Message::Error(Error::Malformed {
                reason: format!("feedback: 1 to {FEEDBACK_CHARS} characters"),
            });
        }
        let decision = self
            .pending
            .as_ref()
            .map(|d| d.decision)
            .unwrap_or_else(|| {
                self.record
                    .entries
                    .iter()
                    .rev()
                    .find_map(|e| match e {
                        Entry::Decision { decision, .. } => Some(*decision),
                        _ => None,
                    })
                    .unwrap_or(0)
            });
        self.record.entries.push(Entry::Feedback {
            seat,
            at: self.at(),
            decision,
            text: text.into(),
        });
        Message::Noted {
            decision,
            receipt: None,
        }
    }

    /// Attaches a server-minted feedback receipt token to a viewer's buffered
    /// `Noted` frame so reconnect replay keeps it without storing it in
    /// `GameRecord`.
    pub fn attach_feedback_receipt(&mut self, seat: Seat, seq: u64, receipt: String) {
        if let Some(v) = self.viewers.get_mut(&seat) {
            if let Some(out) = v.sent.iter_mut().rev().find(|o| o.seq == seq) {
                if let Message::Noted { receipt: r, .. } = &mut out.message {
                    *r = Some(receipt);
                }
            }
        }
    }

    fn join(
        &mut self,
        seat: Seat,
        msgs: &mut BTreeMap<Recipient, Vec<Message>>,
        on_delivery: &mut dyn FnMut(Delivery),
    ) {
        let first_start = !self.started;
        let first_join = !self.viewers[&seat].joined;
        let was_connected = self.viewers[&seat].connected;
        self.viewers
            .get_mut(&seat)
            .expect("interactive seat")
            .connected = true;
        let seats = self.seat_infos();
        let view = if first_start {
            let told = self.session.take_told();
            let e = self.session.engine();
            let req = self.session.request();
            self.spectator.joined = true;
            self.spectator
                .snapshot_view(e, &self.decks, &self.names, req);
            let vs = self.viewers.get_mut(&seat).expect("interactive seat");
            vs.joined = true;
            vs.update_view(e, &self.decks, &self.names, req, &told)
        } else {
            let told = if first_join {
                Vec::new()
            } else {
                self.session.take_told()
            };
            let e = self.session.engine();
            let req = self.session.request();
            let vs = self.viewers.get_mut(&seat).expect("interactive seat");
            vs.joined = true;
            if first_join {
                vs.snapshot_view(e, &self.decks, &self.names, req)
            } else {
                vs.update_view(e, &self.decks, &self.names, req, &told)
            }
        };
        if !was_connected {
            self.push_presence(seat, true, msgs);
        }
        let settings = self.viewers[&seat].settings.clone();
        let entry = msgs.entry(Recipient::Seat(seat)).or_default();
        entry.push(Message::Joined(Joined {
            protocol: zvtes_api::PROTOCOL_VERSION.into(),
            engine: crate::ENGINE.into(),
            game: self.id.clone(),
            seat: Some(seat),
            spectator: false,
            seats,
            settings,
            idle_timeout: None,
            view,
        }));
        if self.over.is_some() {
            let over = self.over_for(Recipient::Seat(seat));
            msgs.entry(Recipient::Seat(seat))
                .or_default()
                .push(Message::Over(over));
        } else if first_start {
            self.started = true;
            self.flush_delivery(None, msgs, on_delivery);
            self.advance(msgs, on_delivery);
        } else if let Some(d) = &self.pending {
            if d.seat == seat {
                // Rebuild the pending decision with this seat's current
                // numbering if they just joined for the first time.
                let pending = if first_join {
                    let p = self.build_decision(seat, d.undo);
                    let vs = self.viewers.get_mut(&seat).expect("interactive seat");
                    vs.numberings
                        .entry(p.decision)
                        .or_insert_with(|| (vs.viewer.numbering.clone(), vs.viewer.names.clone()));
                    p
                } else {
                    d.clone()
                };
                self.pending = Some(pending.clone());
                msgs.entry(Recipient::Seat(seat))
                    .or_default()
                    .push(Message::Decision(pending));
            }
        }
    }

    fn build_decision(&self, seat: Seat, undo: bool) -> Decision {
        let req = self.session.request().expect("asked");
        let shown = self.session.shown(req);
        self.build_decision_shown(seat, &shown, undo)
    }

    fn build_decision_shown(&self, seat: Seat, shown: &[usize], undo: bool) -> Decision {
        let req = self.session.request().expect("asked");
        let e = self.session.engine();
        let vs = &self.viewers[&seat];
        let names = &vs.viewer.numbering;
        let decision = self.session.decision();
        let view = vs
            .last_view
            .clone()
            .unwrap_or_else(|| empty_view(Some(seat)));
        Decision {
            decision,
            seat: req.seat.0,
            window: crate::ids::window(req.window),
            source: describe::source(e, req, names),
            purpose: e.interrupt().map(|i| crate::ids::purpose(&i)),
            about: describe::about(e, req, names),
            play: describe::play(e, req, names).map(Box::new),
            due: describe::dues(e, req, names),
            options: shown
                .iter()
                .map(|&i| {
                    let mut v = option_view(e, req, i, names, Some(seat));
                    unnamed(e, &mut v);
                    if !describe::names_any_card(e)
                        && matches!(
                            e.classify_option(req, i),
                            zvtes::relevance::OptionRelevance::Noise(_)
                        )
                    {
                        v.low_impact = true;
                    }
                    v.count = describe::option_count(e, req, &req.options[i]);
                    v
                })
                .collect(),
            undo,
            allocation: self.allocation(seat, req),
            votes: self.session.votes(req),
            prompt: None,
            unplayable: describe::unplayable(e, req, shown),
            unplayable_by_actor: describe::unplayable_by_actor(e, req, shown, names),
            unplayable_in_play: describe::unplayable_in_play(e, req, shown, names),
            view,
        }
    }

    /// Emit any Unlock-boundary checkpoints captured since the last drain.
    fn record_checkpoints(&mut self) {
        let snaps = self.session.take_checkpoints();
        if self.resuming.is_some() || snaps.is_empty() {
            return;
        }
        let mut collapsed: Vec<zvtes::snapshot::TurnSnapshot> = Vec::new();
        for s in snaps {
            if collapsed
                .last()
                .is_some_and(|prev| prev.decision == s.decision)
            {
                *collapsed.last_mut().unwrap() = s;
            } else {
                collapsed.push(s);
            }
        }
        for snap in collapsed {
            let turn = snap.turn;
            let decision = snap.decision;
            let state = crate::checkpoint::encode(&snap);
            self.record.entries.push(Entry::Checkpoint {
                turn,
                decision,
                state,
            });
        }
    }

    fn all_interactive_ousted(&self) -> bool {
        let seats = &self.session.engine().state.seats;
        !self.interactive.iter().any(|&s| !seats[s as usize].ousted)
    }

    fn collect_told(&mut self) {
        let told = self.session.take_told();
        if told.is_empty() {
            return;
        }
        for vs in self.viewers.values_mut() {
            if vs.joined {
                vs.pending_told.extend(told.iter().cloned());
            }
        }
        if self.spectator.joined {
            self.spectator.pending_told.extend(told);
        }
    }

    fn scene_end_cut(&mut self, msgs: &mut BTreeMap<Recipient, Vec<Message>>) {
        self.collect_told();
        let e = self.session.engine();
        let decks = &self.decks;
        let names = &self.names;
        let mut cut = |vs: &mut ViewerState| {
            if !vs.joined || vs.settings.views != zvtes_api::spec::Views::Steps {
                return;
            }
            let told = std::mem::take(&mut vs.pending_told);
            let v = vs.update_view(e, decks, names, None, &told);
            let has_scene_end = vs.backlog.iter().any(|t| {
                matches!(
                    t,
                    Told::Event(ev)
                        if matches!(
                            ev.kind,
                            EventKind::ActionEnds { .. }
                                | EventKind::CombatEnds
                                | EventKind::ReferendumEnds { .. }
                        )
                )
            });
            if !has_scene_end {
                return;
            }
            let events = vs.drain_events();
            if events.is_empty() {
                return;
            }
            if let Some((prev_events, prev_view)) = vs.scene_cut.replace((events, v)) {
                msgs.entry(vs.recipient())
                    .or_default()
                    .push(Message::Events {
                        events: prev_events,
                        view: Some(prev_view),
                    });
            }
        };
        for vs in self.viewers.values_mut() {
            cut(vs);
        }
        cut(&mut self.spectator);
    }

    fn finish_scene_cuts(
        &mut self,
        msgs: &mut BTreeMap<Recipient, Vec<Message>>,
        has_imminent_view: impl Fn(Recipient) -> bool,
    ) {
        let mut finish = |vs: &mut ViewerState| {
            let Some((cut_events, cut_view)) = vs.scene_cut.take() else {
                return;
            };
            let r = vs.recipient();
            let has_further = vs.backlog.iter().any(|t| matches!(t, Told::Event(_)));
            if has_further || !has_imminent_view(r) {
                msgs.entry(r).or_default().push(Message::Events {
                    events: cut_events,
                    view: Some(cut_view),
                });
            } else {
                for ev in cut_events.into_iter().rev() {
                    vs.backlog.push_front(Told::Event(Box::new(ev)));
                }
            }
        };
        for vs in self.viewers.values_mut() {
            finish(vs);
        }
        finish(&mut self.spectator);
    }

    /// Runs the game to the next interactive decision or the end, flushing each
    /// completed step immediately.
    fn advance(
        &mut self,
        msgs: &mut BTreeMap<Recipient, Vec<Message>>,
        on_delivery: &mut dyn FnMut(Delivery),
    ) {
        self.pending = None;
        if self.all_interactive_ousted() {
            self.end_all(EndReason::HumansOusted, None, msgs);
            return;
        }
        for _ in 0..BUDGET {
            let Some(next) = self.session.advance_stepping() else {
                self.record_checkpoints();
                self.scene_end_cut(msgs);
                self.flush_delivery(None, msgs, on_delivery);
                continue;
            };
            self.record_checkpoints();
            match next {
                Next::Ask { shown, undo } => {
                    self.update_views();
                    let req_seat = self.session.request().expect("asked").seat.0;
                    self.finish_scene_cuts(msgs, |r| r == Recipient::Seat(req_seat));
                    let decision = self.session.decision();
                    for vs in self.viewers.values_mut() {
                        if vs.joined {
                            vs.numberings.insert(
                                decision,
                                (vs.viewer.numbering.clone(), vs.viewer.names.clone()),
                            );
                            if vs.numberings.len() > 256 {
                                vs.numberings.pop_first();
                            }
                        }
                    }
                    if self.spectator.joined {
                        self.spectator.numberings.insert(
                            decision,
                            (
                                self.spectator.viewer.numbering.clone(),
                                self.spectator.viewer.names.clone(),
                            ),
                        );
                        if self.spectator.numberings.len() > 256 {
                            self.spectator.numberings.pop_first();
                        }
                    }
                    let d = self.build_decision_shown(req_seat, &shown, undo);
                    self.pending = Some(d.clone());
                    self.flush_all(msgs);
                    if self.viewers[&req_seat].joined {
                        msgs.entry(Recipient::Seat(req_seat))
                            .or_default()
                            .push(Message::Decision(d));
                    }
                    return;
                }
                Next::Take { index, taken } => {
                    let index = self.recorded_take(index);
                    let by = match taken {
                        Taken::Bot => By::Bot,
                        Taken::Passed => By::Auto,
                        _ => By::Order,
                    };
                    self.take(index, taken, by, msgs);
                    if self.all_interactive_ousted() {
                        self.end_all(EndReason::HumansOusted, None, msgs);
                        return;
                    }
                    self.flush_delivery(None, msgs, on_delivery);
                }
                Next::Over => {
                    self.update_views();
                    let standing = self
                        .session
                        .engine()
                        .state
                        .seats
                        .iter()
                        .filter(|s| !s.ousted)
                        .count();
                    let reason = if standing <= 1 {
                        EndReason::LastStanding
                    } else {
                        EndReason::TimeLimit
                    };
                    self.end_all(reason, None, msgs);
                    return;
                }
            }
        }
        self.end_all(
            EndReason::EngineError,
            Some("step budget exhausted".into()),
            msgs,
        );
    }

    fn allocation(&self, seat: Seat, req: &DecisionRequest) -> Option<Allocation> {
        let a = self.session.allocation(req)?;
        let e = self.session.engine();
        let numbering = &self.viewers[&seat].viewer.numbering;
        Some(Allocation {
            points: a.points,
            recipients: a
                .recipients
                .iter()
                .zip(&a.caps)
                .map(|(&r, &cap)| {
                    let is_card = matches!(r, R::Card(_));
                    AllocRecipient {
                        to: match r {
                            R::Seat(s) => Target::Seat { seat: s.0 },
                            R::Card(k) => Target::Card {
                                copy: numbering
                                    .copy(*e.state.cards[k.index()].copy)
                                    .unwrap_or(u32::MAX),
                            },
                        },
                        cap,
                        effects: describe::allocated_point_effects(e, is_card),
                    }
                })
                .collect(),
            min_nonzero: a.min_nonzero,
        })
    }

    /// Apply the pending decision's option `index`, record it, and push
    /// per-viewer redacted events (preceded by the run before it for `views: steps`).
    fn take(
        &mut self,
        index: usize,
        taken: Taken,
        by: By,
        msgs: &mut BTreeMap<Recipient, Vec<Message>>,
    ) {
        self.session.ready();
        self.tell_run(msgs);
        let req = self.session.request().expect("a decision pending").clone();
        let decision = self.session.decision();
        let seat = req.seat.0;
        let window = crate::ids::window(req.window);
        let digest = crate::digest::digest(self.session.engine());
        let purpose = self
            .session
            .engine()
            .interrupt()
            .map(|i| crate::ids::purpose(&i));
        let key = describe::key(
            self.session.engine(),
            &req,
            &req.options[index],
            &EngineNames,
        );
        let shown = self
            .pending
            .as_ref()
            .filter(|d| {
                by != By::Bot
                    && d.decision == decision
                    && d.options.len() < req.options.len()
                    && !describe::names_any_card(self.session.engine())
            })
            .map(|d| d.options.iter().map(|o| o.index).collect());
        let mut per_viewer: BTreeMap<Recipient, Option<Event>> = BTreeMap::new();
        {
            let e = self.session.engine();
            let decks = &self.decks;
            let mut prepare = |vs: &mut ViewerState| {
                if !vs.joined {
                    return;
                }
                let r = vs.recipient();
                let v_seat = vs.seat;
                // AutoPassed is strictly private to the seat that auto-passed
                // (never broadcast to other seats or spectators).
                if by == By::Auto {
                    let ev = (v_seat == Some(seat)).then_some(Event {
                        kind: EventKind::AutoPassed {
                            decision,
                            seat,
                            window,
                        },
                        text: None,
                    });
                    per_viewer.insert(r, ev);
                    return;
                }
                let (option, source) = {
                    let telling = describe::Telling {
                        numbering: std::cell::RefCell::new(&mut vs.viewer.numbering),
                        decks,
                        e,
                    };
                    (
                        option_view(e, &req, index, &telling, v_seat),
                        describe::source(e, &req, &telling),
                    )
                };
                // Suppress other seats' effectless passes in hidden-hand
                // impulse windows so no player learns who held a playable card.
                if v_seat != Some(seat) && is_silent_hidden_pass(window, &option) {
                    per_viewer.insert(r, None);
                    return;
                }
                if vs.settings.text {
                    let mut scratch = vs.viewer.numbering.clone();
                    let telling = describe::Telling {
                        numbering: std::cell::RefCell::new(&mut scratch),
                        decks,
                        e,
                    };
                    let offered = match describe::names_any_card(e) {
                        true => {
                            let mut v = option_view(e, &req, 0, &telling, v_seat);
                            unnamed(e, &mut v);
                            vec![v]
                        }
                        false => (0..req.options.len())
                            .map(|i| option_view(e, &req, i, &telling, v_seat))
                            .collect::<Vec<_>>(),
                    };
                    let about = describe::about(e, &req, &telling);
                    vs.asked.insert(
                        decision,
                        Asked {
                            window,
                            purpose,
                            about,
                            seat,
                            offered,
                        },
                    );
                }
                per_viewer.insert(
                    r,
                    Some(Event {
                        kind: EventKind::Decided {
                            decision,
                            seat,
                            window,
                            source,
                            purpose,
                            choice: Box::new(option),
                        },
                        text: None,
                    }),
                );
            };
            for vs in self.viewers.values_mut() {
                prepare(vs);
            }
            prepare(&mut self.spectator);
        }
        let deferred = self.session.take_stepping(index, taken);
        if deferred {
            self.collect_told();
            let e = self.session.engine();
            let req = self.session.request();
            let decks = &self.decks;
            let names = &self.names;
            let mut deliver_steps = |vs: &mut ViewerState| {
                if !vs.joined || vs.settings.views != zvtes_api::spec::Views::Steps {
                    return;
                }
                let prev = vs.last_view.clone();
                let told = std::mem::take(&mut vs.pending_told);
                let v = vs.update_view(e, decks, names, req, &told);
                let r = vs.recipient();
                let decided = per_viewer.remove(&r).flatten();
                let events = vs.told_with(decision, decided);
                push_events(msgs.entry(r).or_default(), events, true, prev, Some(v));
            };
            for vs in self.viewers.values_mut() {
                deliver_steps(vs);
            }
            deliver_steps(&mut self.spectator);
            loop {
                let (yielded, more) = self.session.resume_scene();
                if yielded {
                    self.scene_end_cut(msgs);
                } else {
                    self.collect_told();
                }
                if !more {
                    break;
                }
            }
            self.record.entries.push(Entry::Decision {
                decision,
                seat,
                at: self.at(),
                option: index as u32,
                choice: key,
                by,
                forced: false,
                shown,
                window: Some(window),
                digest: Some(digest),
            });
            self.record_checkpoints();
            let e = self.session.engine();
            let req = self.session.request();
            let decks = &self.decks;
            let names = &self.names;
            let mut deliver_decisions = |vs: &mut ViewerState| {
                if !vs.joined || vs.settings.views == zvtes_api::spec::Views::Steps {
                    return;
                }
                let told = std::mem::take(&mut vs.pending_told);
                let _ = vs.update_view(e, decks, names, req, &told);
                let r = vs.recipient();
                let decided = per_viewer.remove(&r).flatten();
                let events = vs.told_with(decision, decided);
                if events.is_empty() {
                    return;
                }
                msgs.entry(r)
                    .or_default()
                    .push(Message::Events { events, view: None });
            };
            for vs in self.viewers.values_mut() {
                deliver_decisions(vs);
            }
            deliver_decisions(&mut self.spectator);
            return;
        }
        let prev_views: BTreeMap<Recipient, TableView> = self
            .viewers
            .values()
            .chain(std::iter::once(&self.spectator))
            .filter(|vs| vs.joined && vs.settings.views == zvtes_api::spec::Views::Steps)
            .filter_map(|vs| Some((vs.recipient(), vs.last_view.clone()?)))
            .collect();
        let views = self.update_views();
        self.record.entries.push(Entry::Decision {
            decision,
            seat,
            at: self.at(),
            option: index as u32,
            choice: key,
            by,
            forced: false,
            shown,
            window: Some(window),
            digest: Some(digest),
        });
        self.record_checkpoints();
        let mut deliver = |vs: &mut ViewerState| {
            if !vs.joined {
                return;
            }
            let r = vs.recipient();
            let decided = per_viewer.remove(&r).flatten();
            let events = vs.told_with(decision, decided);
            let steps = vs.settings.views == zvtes_api::spec::Views::Steps;
            let view = steps.then(|| views.get(&r).cloned()).flatten();
            push_events(
                msgs.entry(r).or_default(),
                events,
                steps,
                prev_views.get(&r).cloned(),
                view,
            );
        };
        for vs in self.viewers.values_mut() {
            deliver(vs);
        }
        deliver(&mut self.spectator);
    }

    /// The run before a decision taken, told on its own with the table as the
    /// decision finds it, to the seats that ask `views: steps`; the others get
    /// it with the decision.
    fn tell_run(&mut self, msgs: &mut BTreeMap<Recipient, Vec<Message>>) {
        let steps =
            |vs: &ViewerState| vs.joined && vs.settings.views == zvtes_api::spec::Views::Steps;
        let has_buffered = |vs: &ViewerState| {
            steps(vs)
                && (!vs.pending_told.is_empty() || vs.scene_cut.is_some() || !vs.backlog.is_empty())
        };
        if !(self.viewers.values().any(steps) || steps(&self.spectator)) {
            return;
        }
        if !self.session.has_told()
            && !(self.viewers.values().any(has_buffered) || has_buffered(&self.spectator))
        {
            return;
        }
        let views = self.update_views();
        self.finish_scene_cuts(msgs, |_| true);
        let mut tell = |vs: &mut ViewerState| {
            if !steps(vs) {
                return;
            }
            let Some(Message::Events { events, .. }) = vs.flush() else {
                return;
            };
            let r = vs.recipient();
            let view = views.get(&r).cloned();
            msgs.entry(r)
                .or_default()
                .push(Message::Events { events, view });
        };
        for vs in self.viewers.values_mut() {
            tell(vs);
        }
        tell(&mut self.spectator);
    }

    fn flush_all(&mut self, msgs: &mut BTreeMap<Recipient, Vec<Message>>) {
        for (&s, vs) in &mut self.viewers {
            if vs.joined {
                if let Some(m) = vs.flush() {
                    msgs.entry(Recipient::Seat(s)).or_default().push(m);
                }
            }
        }
        if self.spectator.joined {
            if let Some(m) = self.spectator.flush() {
                msgs.entry(Recipient::Spectator).or_default().push(m);
            }
        }
    }

    fn update_views(&mut self) -> BTreeMap<Recipient, TableView> {
        self.collect_told();
        let e = self.session.engine();
        let req = self.session.request();
        let mut views = BTreeMap::new();
        for (&s, vs) in &mut self.viewers {
            if vs.joined {
                let told = std::mem::take(&mut vs.pending_told);
                let v = vs.update_view(e, &self.decks, &self.names, req, &told);
                views.insert(Recipient::Seat(s), v);
            }
        }
        if self.spectator.joined {
            let told = std::mem::take(&mut self.spectator.pending_told);
            let v = self
                .spectator
                .update_view(e, &self.decks, &self.names, req, &told);
            views.insert(Recipient::Spectator, v);
        }
        views
    }

    #[cfg(test)]
    fn view(&mut self) -> TableView {
        let human = self.human();
        let views = self.update_views();
        views
            .get(&Recipient::Seat(human))
            .cloned()
            .unwrap_or_else(|| empty_view(Some(human)))
    }

    fn can_undo_over(&self, seat: Seat) -> bool {
        let Some((_, _, reason)) = self.over else {
            return false;
        };
        matches!(
            reason,
            EndReason::HumansOusted | EndReason::LastStanding | EndReason::TimeLimit
        ) && self.session.can_undo_solo(zvtes::ids::SeatId(seat))
    }

    fn over_for(&self, r: Recipient) -> Over {
        let (vp_halves, winner, reason) = self.over.clone().expect("game is over");
        let last = match r {
            Recipient::Seat(s) => self.viewers.get(&s).and_then(|v| v.last_view.clone()),
            Recipient::Spectator => self.spectator.last_view.clone(),
        };
        let viewer_seat = match r {
            Recipient::Seat(s) => Some(s),
            Recipient::Spectator => None,
        };
        let mut view = last.unwrap_or_else(|| empty_view(viewer_seat));
        view.phase = Phase::Over;
        view.transfers = None;
        let undo = match r {
            Recipient::Seat(s) => self.can_undo_over(s),
            Recipient::Spectator => false,
        };
        let decision = undo.then(|| self.session.decision());
        Over {
            vp_halves,
            winner,
            reason,
            undo,
            decision,
            view,
        }
    }

    fn end_all(
        &mut self,
        reason: EndReason,
        failure: Option<String>,
        msgs: &mut BTreeMap<Recipient, Vec<Message>>,
    ) {
        if failure.is_none() {
            let _ = catch_unwind(AssertUnwindSafe(|| self.update_views()));
            self.finish_scene_cuts(msgs, |_| true);
            self.flush_all(msgs);
        } else {
            for vs in self.viewers.values_mut() {
                vs.backlog.clear();
                vs.pending_told.clear();
                vs.scene_cut = None;
            }
            self.spectator.backlog.clear();
            self.spectator.pending_told.clear();
            self.spectator.scene_cut = None;
        }
        let vp_halves: Vec<u32> = self
            .session
            .engine()
            .state
            .seats
            .iter()
            .map(|s| s.half_vps)
            .collect();
        let winner = winner(&vp_halves);
        self.pending = None;
        self.over = Some((vp_halves.clone(), winner, reason));
        self.record.ended = Some(self.clock.now());
        let turns = Some(self.session.engine().state.turn);
        self.record.result = Some(GameResult {
            vp_halves,
            winner,
            reason,
            failure,
            turns,
        });
        let recipients: Vec<Recipient> = self
            .viewers
            .iter()
            .filter(|(_, vs)| vs.joined)
            .map(|(&s, _)| Recipient::Seat(s))
            .chain(self.spectator.joined.then_some(Recipient::Spectator))
            .collect();
        for r in recipients {
            msgs.entry(r)
                .or_default()
                .push(Message::Over(self.over_for(r)));
        }
    }

    /// The idle timeout (docs/protocol.md §2): pauses the game (`IdleTimeout`)
    /// so it can be evicted from memory and resumed later on reconnect.
    pub fn abandon(&mut self) -> Delivery {
        if self.over.is_some() {
            return Delivery::new();
        }
        let mut msgs = BTreeMap::new();
        self.end_all(EndReason::IdleTimeout, None, &mut msgs);
        self.emit_all(None, msgs, true)
    }

    fn fail(&mut self, why: String, msgs: &mut BTreeMap<Recipient, Vec<Message>>) {
        self.end_all(EndReason::EngineError, Some(why), msgs);
    }
}

/// The library cards the seat may take, shown to it while it searches (owner:
/// "reveal only the matching cards").
fn searched_view(e: &zvtes::game::Engine, req: &DecisionRequest, seat: Seat, v: &mut TableView) {
    let found = searched(req);
    if req.seat.0 != seat || found.is_empty() {
        return;
    }
    let library = &e.state.seats[seat as usize].library;
    if let Some(s) = v.seats.iter_mut().find(|s| s.seat == seat) {
        for (c, &card) in s.library.iter_mut().zip(library) {
            if found.contains(&card) {
                c.id = Some(LIBRARY[card as usize].id);
            }
        }
    }
}

/// A strike spent as it resolved, kept in the combat's view until the next
/// pair, with the damage it dealt.
fn struck_view(e: &zvtes::game::Engine, v: &mut TableView) {
    let (Some(c), Some(cv)) = (e.combat(), v.combat.as_mut()) else {
        return;
    };
    let Some(resolved) = c.resolved_strikes else {
        return;
    };
    if c.round != resolved.round || c.pair != resolved.pair {
        return;
    }
    let held = c.held_strike.as_ref().map(|&(i, _)| c.sides[i].minion);
    for (side, view) in (0..2).map(|i| c.combatant_side(i)).zip(&mut cv.sides) {
        let Some(j) = resolved.minions.iter().position(|&m| m == side.minion) else {
            continue;
        };
        if let (true, None, Some(k)) = (side.chosen, side.strike, resolved.strikes[j]) {
            let mut s = crate::view::told(crate::view::strike(k, None), resolved.told[j]);
            s.resolved = (held != Some(side.minion)).then_some(resolved.strike_damage[j]);
            view.strike = Some(s);
        }
    }
}

/// The most victory points, at least 2 of them, alone.
pub(crate) fn winner(vp_halves: &[u32]) -> Option<Seat> {
    let best = vp_halves.iter().copied().max().unwrap_or(0);
    (best >= 4 && vp_halves.iter().filter(|&&v| v == best).count() == 1)
        .then(|| vp_halves.iter().position(|&v| v == best).unwrap() as Seat)
}

/// An option as `names` tells it (`viewer`: `Some(seat)` for a player, `None`
/// for a public spectator).
fn option_view(
    e: &zvtes::game::Engine,
    req: &DecisionRequest,
    i: usize,
    names: &impl describe::Names,
    viewer: Option<Seat>,
) -> OptionView {
    let c = &req.options[i];
    let mut key = describe::key(e, req, c, names);
    let own = viewer == Some(req.seat.0);
    // Secret numeric picks: other viewers see that a choice was made,
    // not which value.
    let secret = !own
        && matches!(
            e.interrupt(),
            Some(
                zvtes::draws::Interrupt::SecretNumber { .. }
                    | zvtes::draws::Interrupt::GuessNumber { .. }
            )
        );
    if !own {
        narrated(e, req, &mut key, c);
    }
    if secret {
        key.amount = None;
    }
    // A card named: answered as the one option shown.
    let named = describe::names_any_card(e);
    if named {
        key.kind = OptionKind::NameCard;
    }
    OptionView {
        index: if secret || named { 0 } else { i as u32 },
        key,
        effects: if secret {
            Vec::new()
        } else {
            describe::effects(e, req, c, names)
        },
        abilities: describe::abilities(e, c),
        apart: describe::ability_apart(e, c),
        user: describe::ability_user(e, req, c, names),
        low_impact: false,
        count: None,
        text: None,
    }
}

/// A `name_card` option as offered: the card left to the answer.
fn unnamed(e: &zvtes::game::Engine, view: &mut OptionView) {
    if describe::names_any_card(e) {
        view.key.card = None;
    }
}

/// Redact another seat's hidden-zone choice for viewers who cannot see that
/// card (library searches/reorders, bottoming, face-down storage/research
/// picks, hidden crypt top picks).
fn narrated(e: &zvtes::game::Engine, req: &DecisionRequest, key: &mut ChoiceKey, c: &Choice) {
    use zvtes::draws::Interrupt as I;
    let hidden = match *c {
        Choice::FindCard(_) => {
            req.window == zvtes::decision::WindowLabel::LibrarySearch
                || matches!(
                    e.interrupt(),
                    Some(
                        I::Reorder { .. }
                            | I::LibraryToHand { .. }
                            | I::StoreSearch { .. }
                            | I::LookedToHand { .. }
                            | I::StoreOwnHand { .. }
                            | I::StoreUpTo {
                                from_ash: false,
                                ..
                            }
                            | I::StoredToLibraryTop { .. }
                            | I::ReplaceFromResearch { .. }
                            | I::SearchOnto { .. }
                            | I::ExchangeLooked { .. }
                    )
                )
        }
        Choice::Discard(_) => {
            matches!(e.interrupt(), Some(I::HideOneCard { .. }))
                || e.ability_terms().is_some_and(|(_, m, _)| {
                    m.effects.contains(&zvtes::cards::Effect::StorePickedOnHost)
                })
        }
        Choice::Bottom(_) | Choice::DrawStored { .. } => true,
        Choice::TakeFrom { zone, .. } => zone != Zone::AshHeap,
        Choice::AshVampire(_) => matches!(
            e.interrupt(),
            Some(I::CryptTopPick { .. } | I::CryptSearch { .. })
        ),
        _ => false,
    };
    if hidden {
        if let Some(card) = key.card.as_mut() {
            card.id = None;
            card.copy = None;
        }
    }
}

/// Effectless passes in hidden-hand optional impulse windows are suppressed
/// for other seats and spectators so no player learns who held a playable
/// reaction or cancel (closes the "waiting on seat X" tell).
fn is_silent_hidden_pass(window: Window, choice: &OptionView) -> bool {
    choice.key.kind == OptionKind::Pass
        && choice.effects.is_empty()
        && matches!(
            window,
            Window::CardAsPlayed
                | Window::PhaseImpulse
                | Window::ActionAsAnnounced
                | Window::ActionAfterResolution
                | Window::ActionBlocksDeclined
                | Window::ActionBlocked
                | Window::ActionAfterCombat
                | Window::CombatBeforeRange
                | Window::CombatBeforeStrikes
                | Window::CombatBeforeResolution
                | Window::CombatEndOfRound
        )
}

fn undone(seat: Seat, to: u64) -> Event {
    Event {
        kind: EventKind::Undone { seat, to },
        text: None,
    }
}

fn empty_view(viewer: Option<Seat>) -> TableView {
    TableView {
        viewer,
        decision: 0,
        turn: 0,
        active: 0,
        phase: zvtes_api::ids::Phase::Unknown,
        seats: vec![],
        action: None,
        combat: None,
        referendum: None,
        transfers: None,
        turns_reversed: false,
        active_effects: Vec::new(),
    }
}

/// Emits `events`, splitting any pre-`Decided` prefix (e.g. hoisted
/// `BlockFails`) into its own message under `views: steps`.
fn push_events(
    out: &mut Vec<Message>,
    mut events: Vec<Event>,
    steps: bool,
    prev_view: Option<TableView>,
    view: Option<TableView>,
) {
    if events.is_empty() {
        return;
    }
    if steps {
        if let Some(at) = events
            .iter()
            .position(|e| {
                matches!(
                    e.kind,
                    EventKind::Decided { .. } | EventKind::AutoPassed { .. }
                )
            })
            .filter(|&at| at > 0)
        {
            let rest = events.split_off(at);
            out.push(Message::Events {
                events,
                view: prev_view,
            });
            out.push(Message::Events { events: rest, view });
            return;
        }
    }
    out.push(Message::Events { events, view });
}

/// The view's strikes and markers in English (`Strike::text`,
/// `Marker::text`), from their data.
fn tell_view(v: &mut TableView, known: &zvtes_text::Names) {
    v.combat.iter_mut().for_each(|c| tell_combat(c, known));
    for s in &mut v.seats {
        for m in s.minions_mut() {
            tell_markers(&mut m.markers, known);
        }
    }
}

/// A state event's strikes and markers in English, as its view's.
fn tell_state(e: &mut EventKind, known: &zvtes_text::Names) {
    match e {
        EventKind::CombatState { combat } => tell_combat(combat, known),
        EventKind::Markers { markers, .. } => tell_markers(markers, known),
        _ => {}
    }
}

fn tell_combat(c: &mut zvtes_api::view::CombatView, known: &zvtes_text::Names) {
    for side in &mut c.sides {
        for s in [side.strike.as_mut(), side.second_strike.as_mut()]
            .into_iter()
            .flatten()
        {
            s.text = Some(zvtes_text::strike_declared(s, known));
        }
    }
}

fn tell_markers(markers: &mut [zvtes_api::view::Marker], known: &zvtes_text::Names) {
    for k in markers {
        k.text = Some(zvtes_text::marker(k, known));
    }
}

fn panic_text(p: &Box<dyn std::any::Any + Send>) -> String {
    p.downcast_ref::<&str>()
        .map(|s| s.to_string())
        .or_else(|| p.downcast_ref::<String>().cloned())
        .unwrap_or_else(|| "engine panic".into())
}

fn refused(e: Refused, option: u32) -> Error {
    match e {
        Refused::Stale { expected } => Error::Stale { expected },
        Refused::NotYours => Error::NotYourTurn,
        Refused::Option => Error::Option { index: option },
        Refused::Over => Error::Over,
        Refused::NoUndo => Error::NoUndo,
        Refused::NoAllocation => Error::Allocation {
            reason: AllocationError::None,
        },
        Refused::Allocation => Error::Allocation {
            reason: AllocationError::Total,
        },
        Refused::NoVotes => Error::NoVotes,
        Refused::Card(id) => Error::Card { id },
    }
}

#[cfg(test)]
mod tests {
    //! The copy rules (docs/protocol.md §3) at every decision of random
    //! games, and records replaying by key as by index.

    use std::collections::{HashMap, HashSet};

    use zvtes_api::view::{Card, TableView};
    use zvtes_api::{Command, In, Message, Player, SeatSpec, Settings};

    use super::*;

    struct NoBots;

    impl Bots for NoBots {
        fn profiles(&self) -> Vec<String> {
            vec![]
        }
        fn make(&self, _: &str, _: u64) -> Option<(Box<dyn Agent>, BotRecord)> {
            None
        }
    }

    /// The card a sweep names at a `name_card` decision (Precision,
    /// Sibyl's Tongue): the library's first.
    fn named(d: &zvtes_api::Decision) -> Option<u32> {
        (d.options.first()?.key.kind == OptionKind::NameCard).then(|| LIBRARY[0].id)
    }

    fn game(seed: u64) -> Game {
        game_viewed(seed, zvtes_api::spec::Views::Steps)
    }

    fn game_viewed(seed: u64, views: zvtes_api::spec::Views) -> Game {
        let decks = crate::deck::catalog_ref();
        let styles = ["aggro_bleed", "wall", "random"];
        let spec = GameSpec {
            seed: Some(zvtes_api::format_seed(u128::from(seed))),
            time_limit: Some(40),
            spectator_delay: None,
            client: None,
            bot_pool: None,
            seats: (0..4)
                .map(|i| SeatSpec {
                    name: format!("s{i}"),
                    deck: decks[(seed as usize + i * 5) % decks.len()].1.clone(),
                    player: if i == seed as usize % 4 {
                        Player::Human {
                            settings: Settings {
                                views,
                                ..Settings::default()
                            },
                        }
                    } else {
                        Player::Bot {
                            profile: styles[(seed as usize + i) % 3].into(),
                        }
                    },
                })
                .collect(),
        };
        Game::new(format!("t{seed}"), spec, &NoBots, Box::new(SystemClock)).unwrap()
    }

    /// Every card shown, with whether its place is hidden to the viewer.
    fn cards(v: &TableView, viewer: u8) -> Vec<(Card, bool)> {
        let mut out = Vec::new();
        for s in &v.seats {
            for c in s.crypt.iter().chain(&s.library) {
                out.push((*c, true));
            }
            // Another seat's hand is hidden, unless a card reveals it.
            for c in &s.hand {
                out.push((*c, s.seat != viewer && c.id.is_none()));
            }
            for c in s.ash_heap.iter().chain(&s.removed).chain(&s.limbo) {
                out.push((*c, false));
            }
            for u in &s.uncontrolled {
                out.push((u.card, false));
                out.extend(u.cards.iter().map(|c| (*c, false)));
            }
            for m in s.minions() {
                out.push((m.card, false));
                for c in &m.cards {
                    out.push((c.card, false));
                    out.extend(c.stored.iter().map(|x| (*x, false)));
                }
            }
            for c in s.in_play.iter().chain(&s.training) {
                out.push((c.card, false));
                out.extend(c.stored.iter().map(|x| (*x, false)));
            }
        }
        out
    }

    /// A play naming any library card asks one `name_card` option, answered
    /// with the card (docs/protocol.md §4, §7): no card, a crypt card or
    /// another option refused; the card named is the engine's `find_card`
    /// of it, recorded so, and the game resumes from its record.
    #[test]
    fn precision_names_its_card_in_one_answer() {
        use zvtes::crypt::CRYPT;
        let precision = LIBRARY.iter().find(|c| c.name == "Precision").unwrap().id;
        let mut deck: zvtes_api::DeckList = CRYPT
            .iter()
            .filter(|c| c.group == 2 && c.capacity <= 6 && !c.imbued && !c.adv)
            .filter(|c| c.disciplines.iter().any(|d| d.eq_ignore_ascii_case("cel")))
            .take(12)
            .map(|c| (c.id.to_string(), 1))
            .collect();
        deck.insert(precision.to_string(), 40);
        let decks = crate::catalog();
        let spec = GameSpec {
            seed: Some(zvtes_api::format_seed(7)),
            time_limit: Some(40),
            spectator_delay: None,
            client: None,
            bot_pool: None,
            seats: (0..4)
                .map(|i| SeatSpec {
                    name: format!("s{i}"),
                    deck: if i == 0 {
                        deck.clone()
                    } else {
                        decks[i * 5].1.clone()
                    },
                    player: match i {
                        0 => Player::Human {
                            settings: Settings::default(),
                        },
                        _ => Player::Bot {
                            profile: "wall".into(),
                        },
                    },
                })
                .collect(),
        };
        let mut g = Game::new("p".into(), spec, &NoBots, Box::new(SystemClock)).unwrap();
        let send = |g: &mut Game, option: u32, card: Option<u32>| {
            let decision = g.pending.as_ref().expect("a decision").decision;
            g.handle(
                0,
                In {
                    id: None,
                    command: Command::Answer {
                        decision,
                        option,
                        card,
                    },
                },
            )
        };
        let error = |outs: &[Out]| {
            outs.iter().find_map(|o| match &o.message {
                Message::Error(e) => Some(e.clone()),
                _ => None,
            })
        };
        g.handle(
            0,
            In {
                id: None,
                command: Command::Join {
                    token: None,
                    after: None,
                },
            },
        );
        let first = g.pending.clone().expect("a decision");
        assert_eq!(
            error(&send(&mut g, first.options[0].index, Some(precision))),
            Some(Error::Card {
                id: Some(precision)
            }),
            "a card with another option"
        );
        let prey = g.session.engine().state.prey(zvtes::ids::SeatId(0));
        let mut steps = 0;
        let d = loop {
            let d = g.pending.clone().expect("a decision");
            if d.options[0].key.kind == OptionKind::NameCard {
                break d;
            }
            let by = |k: OptionKind| d.options.iter().find(|o| o.key.kind == k);
            let o = d
                .options
                .iter()
                .find(|o| {
                    o.key.kind == OptionKind::Play
                        && o.key.card.as_ref().and_then(|c| c.id) == Some(precision)
                })
                .or_else(|| by(OptionKind::InfluenceOut))
                .or_else(|| by(OptionKind::Transfer))
                .or_else(|| by(OptionKind::Pass))
                .unwrap_or(&d.options[0]);
            send(&mut g, o.index, None);
            steps += 1;
            assert!(steps < 2000, "Precision never played");
        };
        assert_eq!(d.options.len(), 1, "one option for every name");
        assert_eq!(d.options[0].key.card, None);
        assert_eq!(
            error(&send(&mut g, d.options[0].index, None)),
            Some(Error::Card { id: None })
        );
        let vampire = CRYPT[0].id;
        assert_eq!(
            error(&send(&mut g, d.options[0].index, Some(vampire))),
            Some(Error::Card { id: Some(vampire) })
        );
        assert_eq!(
            error(&send(&mut g, 1, Some(precision))),
            Some(Error::Option { index: 1 })
        );
        let held = g.session.engine().state.seats[prey.index()].hand[0];
        let named = LIBRARY[held as usize].id;
        assert_eq!(error(&send(&mut g, d.options[0].index, Some(named))), None);
        let entry = g.record.entries.iter().rev().find_map(|e| match e {
            Entry::Decision {
                decision,
                choice,
                shown,
                ..
            } if *decision == d.decision => Some((choice.clone(), shown.clone())),
            _ => None,
        });
        let (choice, shown) = entry.expect("the naming recorded");
        assert_eq!(choice.kind, OptionKind::FindCard);
        assert_eq!(choice.card.and_then(|c| c.id), Some(named));
        assert_eq!(shown, None, "every name offered");
        let mut record = g.record.clone();
        record.result = None;
        let r = Game::resume("q".into(), &record, &NoBots, Box::new(SystemClock))
            .expect("resumed from its record");
        assert_eq!(
            crate::digest::digest(r.session.engine()),
            crate::digest::digest(g.session.engine())
        );
    }

    /// A minion's traits read live, told when they change (docs/protocol.md
    /// §9 `traits`): a vampire gaining Black Hand between two views.
    #[test]
    fn a_trait_gained_is_told() {
        let mut g = game(1);
        let human = g.human();
        g.handle(
            human,
            In {
                id: None,
                command: Command::Join {
                    token: None,
                    after: None,
                },
            },
        );
        // Played on until a dealt vampire is in play, not Black Hand.
        let vampire = |g: &Game| {
            let st = &g.session.engine().state;
            (0..st.minions.len()).find(|&i| {
                let v = &st.minions[i];
                v.present() && v.is_vampire() && !st.is_black_hand(zvtes::ids::MinionId(i as u32))
            })
        };
        let mut steps = 0;
        let m = loop {
            if let Some(m) = vampire(&g) {
                break m;
            }
            let d = g.pending.as_ref().expect("a decision");
            let (decision, option) = (d.decision, d.options[0].index);
            g.handle(
                human,
                In {
                    id: None,
                    command: Command::Answer {
                        decision,
                        option,
                        card: None,
                    },
                },
            );
            steps += 1;
            assert!(steps < 500, "no vampire came into play");
        };
        g.view();
        g.viewers.get_mut(&human).unwrap().backlog.clear();
        g.session.engine_mut().state.minions[m].gained_black_hand = true;
        g.view();
        let told = g.viewers[&human].backlog.iter().any(|t| {
            matches!(t, Told::Event(e) if matches!(&e.kind, EventKind::Traits { traits, .. }
                if traits.contains(&zvtes_api::ids::Trait::BlackHand)))
        });
        assert!(told, "no traits told");
        // Told once: the next view finds it as the last.
        g.viewers.get_mut(&human).unwrap().backlog.clear();
        g.view();
        assert!(g.viewers[&human].backlog.is_empty(), "told again");
    }

    #[test]
    fn a_sect_change_is_told_once_as_a_sect_event() {
        let mut g = game(1);
        let human = g.human();
        g.handle(
            human,
            In {
                id: None,
                command: Command::Join {
                    token: None,
                    after: None,
                },
            },
        );
        let vampire = |g: &Game| {
            let st = &g.session.engine().state;
            (0..st.minions.len()).find(|&i| {
                let v = &st.minions[i];
                v.present()
                    && v.is_vampire()
                    && st.sect_of(zvtes::ids::MinionId(i as u32))
                        != Some(zvtes::crypt::Sect::Anarch)
            })
        };
        let mut steps = 0;
        let m = loop {
            if let Some(m) = vampire(&g) {
                break m;
            }
            let d = g.pending.as_ref().expect("a decision");
            let (decision, option) = (d.decision, d.options[0].index);
            g.handle(
                human,
                In {
                    id: None,
                    command: Command::Answer {
                        decision,
                        option,
                        card: None,
                    },
                },
            );
            steps += 1;
            assert!(steps < 500, "no non-Anarch vampire came into play");
        };
        g.view();
        g.viewers.get_mut(&human).unwrap().backlog.clear();
        g.session.engine_mut().state.minions[m].sect_override = Some(zvtes::crypt::Sect::Anarch);
        g.view();
        let told = g.viewers[&human].backlog.iter().any(|t| {
            matches!(
                t,
                Told::Event(e) if matches!(
                    &e.kind,
                    EventKind::Sect {
                        sect: Some(zvtes_api::ids::Sect::Anarch),
                        ..
                    }
                )
            )
        });
        assert!(told, "no sect event told");
        g.viewers.get_mut(&human).unwrap().backlog.clear();
        g.view();
        assert!(
            g.viewers[&human].backlog.is_empty(),
            "sect event told again"
        );
    }

    fn join(g: &mut Game) -> Vec<Out> {
        let human = g.human();
        g.handle(
            human,
            In {
                id: None,
                command: Command::Join {
                    token: None,
                    after: None,
                },
            },
        )
    }

    fn answer(g: &mut Game, option: usize) -> Vec<Out> {
        let human = g.human();
        let decision = g.pending.as_ref().expect("a decision").decision;
        g.handle(
            human,
            In {
                id: None,
                command: Command::Answer {
                    decision,
                    option: option as u32,
                    card: None,
                },
            },
        )
    }

    fn events(outs: &[Out]) -> Vec<EventKind> {
        outs.iter()
            .filter_map(|o| match &o.message {
                Message::Events { events, .. } => Some(events.iter().map(|e| e.kind.clone())),
                _ => None,
            })
            .flatten()
            .collect()
    }

    /// `views: steps` (docs/protocol.md §8): the run before a decision taken
    /// is a message of its own with its view, a decision's message starts with
    /// `decided`, and a view is the table after exactly its events. With
    /// `decisions`, the run is told with the decision.
    #[test]
    fn the_run_before_a_decision_is_told_with_its_own_view() {
        use zvtes_api::spec::Views;
        let mut runs = 0;
        for views in [Views::Steps, Views::Decisions] {
            let mut g = game_viewed(1, views);
            let mut outs = join(&mut g);
            let mut merged = false;
            for _ in 0..60 {
                for o in &outs {
                    let Message::Events { events, view } = &o.message else {
                        continue;
                    };
                    let decided = events.iter().position(|e| {
                        matches!(
                            e.kind,
                            EventKind::Decided { .. } | EventKind::AutoPassed { .. }
                        )
                    });
                    if views == Views::Decisions {
                        assert!(view.is_none());
                        merged |= decided.is_some_and(|at| at > 0);
                        continue;
                    }
                    assert!(
                        decided.is_none_or(|at| at == 0),
                        "events told before a decision: {events:?}"
                    );
                    let Some(view) = view else { continue };
                    runs += usize::from(decided.is_none());
                    let mut pools = BTreeMap::new();
                    for e in events {
                        if let EventKind::Pool { seat, pool, .. } = e.kind {
                            pools.insert(seat, pool);
                        }
                    }
                    for (seat, pool) in pools {
                        assert_eq!(
                            view.seats[seat as usize].pool, pool,
                            "a view past its events"
                        );
                    }
                    if let Some(phase) = events.iter().rev().find_map(|e| match e.kind {
                        EventKind::Phase { phase } => Some(phase),
                        _ => None,
                    }) {
                        assert_eq!(view.phase, phase, "a view past its events");
                    }
                }
                if g.is_over() {
                    break;
                }
                outs = answer(&mut g, 0);
            }
            if views == Views::Decisions {
                assert!(merged, "no run told with its decision");
            }
        }
        assert!(runs > 0, "no run told on its own");
    }

    /// Hukros's stash (docs/protocol.md §9 `card_moves`, §6 `stored`): the
    /// card his ability moves from the hand is told moving from the hand
    /// to `stored` on him, and the next view has it in his `stored[]`, out
    /// of the hand: the last view with the event applied.
    #[test]
    fn a_card_stored_on_a_minion_is_told_and_shown() {
        use zvtes::cards::AbilitySource;
        use zvtes::decision::Choice;
        use zvtes_api::ids::Zone;
        let mut g = game(1);
        join(&mut g);
        let seat = zvtes::ids::SeatId(g.human());
        let hukros = zvtes::state::find_card("Hukros");
        let e = g.session.engine_mut();
        let m = e.add_minion(seat, hukros, 4, false);
        // A copy of its own, numbered on the wire as a dealt one is.
        e.state.minions[m.index()].copy = zvtes::copies::Untracked(zvtes::copies::CopyId(9999));
        let krcg = zvtes::crypt::CRYPT[hukros as usize].id;
        let mut stored = None;
        for _ in 0..3000 {
            let req = g.session.request().expect("a decision").clone();
            let use_it = req.options.iter().position(|o| {
                matches!(o, Choice::UseAbility { source: AbilitySource::Vampire(v), .. } if *v == m)
            });
            if let Some(i) = use_it {
                answer(&mut g, i);
                let req = g.session.request().expect("the card to store").clone();
                let i = req
                    .options
                    .iter()
                    .position(|o| matches!(o, Choice::Discard(_)))
                    .expect("a hand card offered");
                let before = g.pending.as_ref().expect("a decision").view.clone();
                let outs = answer(&mut g, i);
                stored = Some((before, outs));
                break;
            }
            answer(&mut g, 0);
        }
        let (before, outs) = stored.expect("Hukros's ability offered");
        let human = g.human();
        let hk = before
            .seats
            .iter()
            .flat_map(|s| s.minions())
            .find(|v| v.card.id == Some(krcg))
            .expect("Hukros shown");
        let on = hk.card.copy.expect("Hukros numbered");
        let card = events(&outs)
            .into_iter()
            .find_map(|k| match k {
                EventKind::CardMoves { card, from, to, .. }
                    if from.zone == Zone::Hand && to.zone == Zone::Stored =>
                {
                    assert_eq!((from.seat, to.seat, to.on), (human, human, Some(on)));
                    Some(card)
                }
                _ => None,
            })
            .expect("the move told");
        assert!(before.seats[human as usize].hand.contains(&card));
        let after = &g.pending.as_ref().expect("a decision").view;
        let v = after.seats[human as usize]
            .minions()
            .find(|v| v.card.copy == Some(on))
            .expect("Hukros");
        assert_eq!(v.stored, vec![card]);
        assert!(!after.seats[human as usize].hand.contains(&card));
    }

    /// A look at a crypt's top card (Sabbat Inquisitor) is told to the
    /// looking Methuselah as `looked` with `zone: crypt`, the card a crypt
    /// card (docs/protocol.md §9).
    #[test]
    fn a_look_at_a_crypt_is_told_with_its_zone() {
        use zvtes_api::ids::Zone;
        let mut g = game(1);
        join(&mut g);
        let seat = zvtes::ids::SeatId(g.human());
        let card = zvtes::state::find_card("Hukros");
        g.session
            .engine_mut()
            .notes
            .as_mut()
            .expect("notes kept")
            .push(zvtes::notes::Note::Look(zvtes::game::Look {
                viewer: seat,
                seat,
                cards: vec![card],
                zone: zvtes::game::LookedZone::Crypt,
            }));
        let outs = answer(&mut g, 0);
        let looked = events(&outs)
            .into_iter()
            .find_map(|k| match k {
                EventKind::Looked { cards, zone, .. } => Some((cards, zone)),
                _ => None,
            })
            .expect("the look told");
        assert_eq!(looked.1, Some(Zone::Crypt));
        let [c] = looked.0[..] else {
            panic!("one card: {:?}", looked.0)
        };
        assert!(c.crypt);
        assert_eq!(c.id, Some(zvtes::crypt::CRYPT[card as usize].id));
    }

    /// A lasting effect whose card is in the ash heap and is on no minion
    /// (Deploy the Hand's target counter) is shown in its Methuselah's
    /// `in_play[]` with no copy (docs/protocol.md §6).
    #[test]
    fn a_lasting_effect_on_no_minion_is_shown_without_a_copy() {
        let mut g = game(1);
        join(&mut g);
        let human = g.human();
        let deploy = zvtes::state::find_library("Deploy the Hand");
        let st = &mut g.session.engine_mut().state;
        let mut c = zvtes::state::CardInPlay::new(deploy, zvtes::ids::SeatId(human), None, 0);
        c.effect_only = true;
        st.cards.push(c);
        let v = g.view();
        let krcg = zvtes::library::LIBRARY[deploy as usize].id;
        let shown: Vec<_> = v.seats[human as usize]
            .in_play
            .iter()
            .filter(|c| c.card.id == Some(krcg))
            .collect();
        assert_eq!(shown.len(), 1, "{:?}", v.seats[human as usize].in_play);
        assert_eq!(shown[0].card.copy, None);
    }

    #[test]
    fn the_views_keep_the_copy_rules() {
        let default = if std::env::var_os("ZVTEST_QUICK").is_some() {
            4
        } else {
            16
        };
        let seeds: u32 = std::env::var("HOST_SEEDS").map_or(default, |s| s.parse().unwrap());
        // 355: a card in training, in sight.
        let all: Vec<u32> = (1..=seeds)
            .chain([355].into_iter().filter(|&s| s > seeds))
            .collect();
        let next = std::sync::atomic::AtomicUsize::new(0);
        let threads = std::thread::available_parallelism()
            .map_or(4, |n| n.get())
            .min(all.len().max(1));
        std::thread::scope(|s| {
            let handles: Vec<_> = (0..threads)
                .map(|_| {
                    s.spawn(|| loop {
                        let i = next.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
                        if i >= all.len() {
                            break;
                        }
                        let seed = all[i];
                        let mut g = game(seed.into());
                        let human = g.human();
                        let mut outs = g.handle(
                            human,
                            In {
                                id: None,
                                command: Command::Join {
                                    token: None,
                                    after: None,
                                },
                            },
                        );
                        // Per wire copy: its card; copies once out of sight.
                        let mut faces: HashMap<u32, (Option<u32>, bool)> = HashMap::new();
                        let mut gone: HashSet<u32> = HashSet::new();
                        let mut last: HashSet<u32> = HashSet::new();
                        let mut n = 0u64;
                        for step in 0..3000 {
                            let views: Vec<TableView> = outs
                                .iter()
                                .filter_map(|o| match &o.message {
                                    Message::Decision(d) => Some(d.view.clone()),
                                    Message::Events { view: Some(v), .. } => Some(v.clone()),
                                    Message::Joined(j) => Some(j.view.clone()),
                                    _ => None,
                                })
                                .collect();
                            for v in &views {
                                let mut now = HashSet::new();
                                for (c, hidden) in cards(v, human) {
                                    if hidden {
                                        assert!(
                                            c.copy.is_none(),
                                            "seed {seed}: a hidden card numbered {c:?}"
                                        );
                                    }
                                    let Some(w) = c.copy else { continue };
                                    assert!(
                                        c.nth.is_some_and(|n| n > 0),
                                        "seed {seed}: {c:?} without its label"
                                    );
                                    assert!(
                                        !gone.contains(&w),
                                        "seed {seed}: copy {w} back after leaving sight"
                                    );
                                    let face = (c.id, c.crypt);
                                    assert_eq!(
                                        *faces.entry(w).or_insert(face),
                                        face,
                                        "seed {seed}: copy {w} changed card"
                                    );
                                    assert!(now.insert(w), "seed {seed}: copy {w} twice in a view");
                                }
                                gone.extend(last.difference(&now));
                                last = now;
                            }
                            if g.is_over() {
                                break;
                            }
                            let Some(d) = outs.iter().rev().find_map(|o| match &o.message {
                                Message::Decision(d) => Some(d.clone()),
                                _ => None,
                            }) else {
                                break;
                            };
                            n += 1;
                            let pick =
                                d.options[(seed as usize * 7 + step * 13) % d.options.len()].index;
                            outs = g.handle(
                                human,
                                In {
                                    id: None,
                                    command: Command::Answer {
                                        decision: d.decision,
                                        option: pick,
                                        card: named(&d),
                                    },
                                },
                            );
                        }
                        assert!(n > 0);
                    })
                })
                .collect();
            for h in handles {
                h.join().unwrap();
            }
        });
    }

    #[test]
    fn a_record_replays_by_key_as_by_index() {
        use crate::describe::{key, EngineNames};
        use zvtes::game::Step;
        let limit = if std::env::var_os("ZVTEST_QUICK").is_some() {
            6u64
        } else {
            24u64
        };
        // A seed past 32 bits too (protocol 2.0.0): the largest.
        let all: Vec<u64> = (1..=limit).chain([zvtes_api::SEED_MAX]).collect();
        let next = std::sync::atomic::AtomicUsize::new(0);
        let threads = std::thread::available_parallelism()
            .map_or(4, |n| n.get())
            .min(all.len());
        let futile: usize = std::thread::scope(|s| {
            let handles: Vec<_> = (0..threads)
                .map(|_| {
                    s.spawn(|| {
                        let mut local = 0usize;
                        loop {
                            let i = next.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
                            if i >= all.len() {
                                break;
                            }
                            let seed = all[i];
                            let mut g = game(seed);
                            let human = g.human();
                            let dealt = g.session.engine().clone();
                            let mut outs = g.handle(
                                human,
                                In {
                                    id: None,
                                    command: Command::Join {
                                        token: None,
                                        after: None,
                                    },
                                },
                            );
                            for step in 0..3000usize {
                                let Some(d) = outs.iter().rev().find_map(|o| match &o.message {
                                    Message::Decision(d) => Some(d.clone()),
                                    _ => None,
                                }) else {
                                    break;
                                };
                                let pick = d.options
                                    [(seed as usize * 11 + step * 7) % d.options.len()]
                                .index;
                                outs = g.handle(
                                    human,
                                    In {
                                        id: None,
                                        command: Command::Answer {
                                            decision: d.decision,
                                            option: pick,
                                            card: named(&d),
                                        },
                                    },
                                );
                            }
                            let mut e = dealt;
                            let mut n = 0;
                            for entry in &g.record().entries {
                                let Entry::Decision {
                                    decision,
                                    option,
                                    choice,
                                    by,
                                    ..
                                } = entry
                                else {
                                    continue;
                                };
                                let req = match e.run() {
                                    Step::Decision(r) => r,
                                    Step::Over(_) => {
                                        panic!("seed {seed}: the replay ended before decision {decision}")
                                    }
                                };
                                assert_eq!(e.log.len() as u64, *decision, "seed {seed}");
                                local += usize::from(e.futile_blocks(&req));
                                let matching: Vec<usize> = (0..req.options.len())
                                    .filter(|&i| {
                                        key(&e, &req, &req.options[i], &EngineNames) == *choice
                                    })
                                    .collect();
                                assert!(
                                    matching.contains(&(*option as usize)),
                                    "seed {seed}, decision {decision} ({by:?}): key {choice:?} matches {matching:?}, recorded {option}"
                                );
                                e.choose(*option as usize);
                                n += 1;
                            }
                            assert!(n > 0, "seed {seed}");
                            // Record reads whole, futile block windows kept
                            // (rules-qa 73.8).
                            let replay = crate::replay::Replay::new(g.record()).unwrap();
                            assert_eq!(replay.read(usize::MAX).1, n, "seed {seed}");
                            assert_eq!(
                                g.record().spec.seed,
                                Some(zvtes_api::format_seed(u128::from(seed)))
                            );
                            assert!(g
                                .record()
                                .bots
                                .iter()
                                .all(|b| b.seed <= zvtes_api::SEED_MAX));
                        }
                        local
                    })
                })
                .collect();
            handles.into_iter().map(|h| h.join().unwrap()).sum()
        });
        assert!(futile > 0, "no futile block window met");
    }

    /// A panic rendering a reply ends the game `engine_error`, recorded
    /// with its text, its `over` sent unrendered; a command after it gets
    /// that end again, the record's first kept.
    #[test]
    fn a_panic_rendering_a_reply_ends_the_game() {
        let mut g = game(1);
        let human = g.human();
        g.render_panics = true;
        let join = || In {
            id: None,
            command: Command::Join {
                token: None,
                after: None,
            },
        };
        let over = |outs: &[Out]| match outs.last().map(|o| &o.message) {
            Some(Message::Over(o)) => o.reason,
            m => panic!("not over: {m:?}"),
        };
        let outs = g.handle(human, join());
        assert_eq!(outs.len(), 1, "the end alone: {outs:?}");
        assert_eq!(over(&outs), EndReason::EngineError);
        let failure = |g: &Game| g.record().result.clone().expect("ended").failure;
        assert_eq!(failure(&g), Some("render".into()));
        let ended = g.record().ended;
        assert_eq!(over(&g.handle(human, join())), EndReason::EngineError);
        assert_eq!(
            (failure(&g), g.record().ended),
            (Some("render".into()), ended)
        );
    }

    fn rejoin(g: &mut Game, after: u64) -> Vec<Out> {
        let human = g.human();
        g.handle(
            human,
            In {
                id: None,
                command: Command::Join {
                    token: None,
                    after: Some(after),
                },
            },
        )
    }

    /// A join `after` 0 tells the game again behind a `replay` that ends the
    /// past before the pending decision or the end (docs/protocol.md §2); a
    /// later `after` has none.
    #[test]
    fn a_join_after_zero_tells_the_past_apart_from_what_is_live() {
        let mut g = game(1);
        join(&mut g);
        for _ in 0..5 {
            let option = g.pending.as_ref().expect("a decision").options[0].index;
            answer(&mut g, option as usize);
        }
        let pending = g.pending.as_ref().expect("a decision").decision;
        let outs = rejoin(&mut g, 0);
        let Message::Replay { through } = outs[0].message else {
            panic!("no replay first: {:?}", outs[0]);
        };
        assert_eq!(outs[0].seq, 0);
        let numbers: Vec<u64> = outs[1..].iter().map(|o| o.seq).collect();
        assert_eq!(numbers, (1..=through + 1).collect::<Vec<_>>());
        assert!(
            matches!(&outs[outs.len() - 1].message, Message::Decision(d) if d.decision == pending),
            "the pending decision is live: {:?}",
            outs[outs.len() - 1]
        );
        let later = rejoin(&mut g, 1);
        assert_eq!(later[0].seq, 2);
        assert!(later
            .iter()
            .all(|o| !matches!(o.message, Message::Replay { .. })));

        let human = g.human();
        // A trailing `noted` (or `presence`/`error`) after the pending
        // decision must not pull the decision into the past.
        g.handle(
            human,
            In {
                id: Some(99),
                command: Command::Feedback {
                    text: "note while pending".into(),
                },
            },
        );
        let with_note = rejoin(&mut g, 0);
        let Message::Replay {
            through: through_with_note,
        } = with_note[0].message
        else {
            panic!("no replay first: {:?}", with_note[0]);
        };
        assert_eq!(through_with_note, through);
        assert!(
            matches!(&with_note[with_note.len() - 2].message, Message::Decision(d) if d.decision == pending),
            "pending decision stays live before trailing noted: {:?}",
            &with_note[with_note.len() - 2..]
        );
        assert!(matches!(
            with_note[with_note.len() - 1].message,
            Message::Noted { .. }
        ));

        g.handle(
            human,
            In {
                id: None,
                command: Command::Leave,
            },
        );
        let ended = rejoin(&mut g, 0);
        let last = &ended[ended.len() - 1];
        assert!(matches!(last.message, Message::Over(_)), "{last:?}");
        let over_seq = last.seq;
        assert!(
            matches!(ended[0].message, Message::Replay { through } if through + 1 == over_seq),
            "the end is live: {:?}",
            ended[0]
        );

        // Feedback after `over` must also keep `over` live.
        g.handle(
            human,
            In {
                id: Some(100),
                command: Command::Feedback {
                    text: "post-game note".into(),
                },
            },
        );
        let ended_with_note = rejoin(&mut g, 0);
        assert!(
            matches!(ended_with_note[0].message, Message::Replay { through } if through + 1 == over_seq),
            "the end stays live before trailing noted: {:?}",
            ended_with_note[0]
        );
    }

    /// A host that no longer holds the first message answers a join `after`
    /// 0 as a fresh start: no replay.
    #[test]
    fn a_join_after_zero_without_the_first_message_is_a_fresh_start() {
        let mut g = game(1);
        join(&mut g);
        let human = g.human();
        g.viewers
            .get_mut(&human)
            .expect("interactive seat")
            .sent
            .pop_front();
        let outs = rejoin(&mut g, 0);
        assert!(
            matches!(outs[0].message, Message::Joined(_)),
            "{:?}",
            outs[0]
        );
        assert!(outs
            .iter()
            .all(|o| !matches!(o.message, Message::Replay { .. })));
    }

    /// An invalid hex seed (non-hex or > 32 chars) is refused.
    #[test]
    fn an_invalid_hex_seed_is_refused() {
        for bad in ["", "not-hex", "0123456789abcdef0123456789abcdef0"] {
            let mut spec = game(1).record().spec.clone();
            spec.seed = Some(bad.into());
            let refused = Game::new("t".into(), spec, &NoBots, Box::new(SystemClock)).err();
            assert_eq!(refused, Some(SpecError::Seed), "bad seed {bad:?}");
        }
    }

    /// A 128-bit seed's upper 64 bits reach the deal (protocol 3.0.0).
    #[test]
    fn a_seeds_high_bits_change_the_deal() {
        let spec = game(1).record().spec.clone();
        let libraries = |seed: u128| {
            let spec = GameSpec {
                seed: Some(zvtes_api::format_seed(seed)),
                ..spec.clone()
            };
            let g = Game::new("t".into(), spec, &NoBots, Box::new(SystemClock)).unwrap();
            g.session
                .engine()
                .state
                .seats
                .iter()
                .map(|s| s.library.clone())
                .collect::<Vec<_>>()
        };
        let high = (1u128 << 100) | 7;
        assert_ne!(libraries(high), libraries(7));
    }

    /// Switching to `PromptMode::Smart` while a decision is shown: it stays the
    /// seat's, as shown, never passed by itself (the client answering it
    /// would be refused as stale); later decisions follow the setting.
    #[test]
    fn a_settings_change_never_takes_the_decision_shown() {
        use zvtes_api::event::EventKind;
        use zvtes_api::spec::SettingsPatch;
        let quick = std::env::var_os("ZVTEST_QUICK").is_some();
        let next = std::sync::atomic::AtomicU32::new(1);
        let found = std::sync::atomic::AtomicBool::new(false);
        let threads = std::thread::available_parallelism()
            .map_or(4, |n| n.get())
            .min(if quick { 6 } else { 24 });
        let kept: usize = std::thread::scope(|s| {
            let handles: Vec<_> = (0..threads)
                .map(|_| {
                    s.spawn(|| {
                        let mut local = 0usize;
                        loop {
                            if quick && found.load(std::sync::atomic::Ordering::Relaxed) {
                                break;
                            }
                            let seed = next.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
                            if seed > 24 {
                                break;
                            }
                            let mut g = game(seed.into());
                            let human = g.human();
                            let cmd = |command| In { id: None, command };
                            let mut outs = g.handle(
                                human,
                                cmd(Command::Join {
                                    token: None,
                                    after: None,
                                }),
                            );
                            let mut on = true;
                            for step in 0..3000usize {
                                if quick
                                    && step.is_multiple_of(16)
                                    && found.load(std::sync::atomic::Ordering::Relaxed)
                                {
                                    break;
                                }
                                let Some(d) = outs.iter().rev().find_map(|o| match &o.message {
                                    Message::Decision(d) => Some(d.clone()),
                                    _ => None,
                                }) else {
                                    break;
                                };
                                // Off at most decisions, on again now and then
                                if on != (step % 4 == 3) {
                                    on = step % 4 == 3;
                                    outs = g.handle(
                                        human,
                                        cmd(Command::Settings(SettingsPatch {
                                            prompt_mode: Some(if on {
                                                zvtes_api::spec::PromptMode::All
                                            } else {
                                                zvtes_api::spec::PromptMode::Smart
                                            }),
                                            ..Default::default()
                                        })),
                                    );
                                    for o in &outs {
                                        if let Message::Events { events, .. } = &o.message {
                                            for e in events {
                                                if let EventKind::Decided { decision, .. }
                                                | EventKind::AutoPassed { decision, .. } = &e.kind
                                                {
                                                    assert_ne!(
                                                        *decision, d.decision,
                                                        "seed {seed}: decision {} taken by a settings change",
                                                        d.decision
                                                    );
                                                }
                                            }
                                        }
                                    }
                                    let again = outs.iter().rev().find_map(|o| match &o.message {
                                        Message::Decision(d) => Some(d.clone()),
                                        _ => None,
                                    });
                                    let again = again.expect("the decision shown again");
                                    assert_eq!(again.decision, d.decision, "seed {seed}");
                                    let indices = |d: &zvtes_api::Decision| -> Vec<u32> {
                                        d.options.iter().map(|o| o.index).collect()
                                    };
                                    assert_eq!(
                                        indices(&again),
                                        indices(&d),
                                        "seed {seed}: options changed"
                                    );
                                    let req = g.session.request().expect("pending").clone();
                                    let shown = g.session.shown(&req);
                                    if !on && shown.len() == 1 && d.options.len() > 1 {
                                        local += 1;
                                        found.store(true, std::sync::atomic::Ordering::Relaxed);
                                    }
                                }
                                let pick =
                                    d.options[(seed as usize * 11 + step * 7) % d.options.len()]
                                        .index;
                                outs = g.handle(
                                    human,
                                    cmd(Command::Answer {
                                        decision: d.decision,
                                        option: pick,
                                        card: named(&d),
                                    }),
                                );
                                assert!(
                                    !outs.iter().any(|o| matches!(o.message, Message::Error(_))),
                                    "seed {seed}: answer to {} refused",
                                    d.decision
                                );
                            }
                        }
                        local
                    })
                })
                .collect();
            handles.into_iter().map(|h| h.join().unwrap()).sum()
        });
        // Decisions an earlier server passed by themselves once shown
        assert!(kept > 0, "no decision left with a lone pass by the setting");
        eprintln!("{kept} decisions shown kept through switching to PromptMode::Smart");
    }

    #[test]
    fn play_continues_until_all_interactive_seats_are_ousted() {
        let decks = crate::catalog();
        let spec = GameSpec {
            seed: Some(zvtes_api::format_seed(99)),
            time_limit: Some(20),
            spectator_delay: None,
            client: Some("test".into()),
            bot_pool: None,
            seats: vec![
                SeatSpec {
                    name: "H0".into(),
                    deck: decks[0].1.clone(),
                    player: Player::Human {
                        settings: Settings::default(),
                    },
                },
                SeatSpec {
                    name: "H1".into(),
                    deck: decks[1].1.clone(),
                    player: Player::Human {
                        settings: Settings::default(),
                    },
                },
                SeatSpec {
                    name: "Bot".into(),
                    deck: decks[2].1.clone(),
                    player: Player::Bot {
                        profile: "wall".into(),
                    },
                },
            ],
        };
        let mut g = Game::new("oust2".into(), spec, &NoBots, Box::new(SystemClock)).unwrap();
        let _ = g.handle_all(
            0,
            In {
                id: None,
                command: Command::Join {
                    token: None,
                    after: None,
                },
            },
        );
        let _ = g.handle_all(
            1,
            In {
                id: None,
                command: Command::Join {
                    token: None,
                    after: None,
                },
            },
        );
        // Oust seat 0 only: seat 1 is still alive, so the game does NOT end
        // HumansOusted, and seat 0 cannot Leave to abort seat 1's game.
        g.session.engine_mut().state.seats[0].ousted = true;
        assert!(!g.all_interactive_ousted());
        let leave = g.handle_all(
            0,
            In {
                id: None,
                command: Command::Leave,
            },
        );
        assert!(matches!(
            leave[&Recipient::Seat(0)][0].message,
            Message::Error(Error::NotYourTurn)
        ));
        assert!(!g.is_over());
        // Oust seat 1 too: now all interactive seats are ousted.
        g.session.engine_mut().state.seats[1].ousted = true;
        assert!(g.all_interactive_ousted());
    }

    #[test]
    fn hidden_discard_picks_redact_card_for_other_viewers() {
        use crate::describe::Telling;
        use zvtes::decision::{Choice, WindowLabel};
        use zvtes::game::{Engine, Step};
        use zvtes::ids::SeatId;
        use zvtes::state::{find_card, find_library};

        // 1. Celestial Harmony (Interrupt::HideOneCard): Choice::Discard hides
        // the chosen card from other seats.
        let mut e = Engine::bare(2);
        e.state.turn = 4;
        e.add_minion(SeatId(0), find_card("Isabel de Leon"), 5, false);
        let ch = find_library("Celestial Harmony");
        let gov = find_library("Govern the Unaligned");
        e.state.seats[0].hand.push(ch);
        e.state.seats[1].hand.push(gov);
        e.state.seats[1].hand.push(find_library("Deflection"));
        e.state.seats[1].hand.push(find_library("Blood Doll"));
        let mut checked_ch = false;
        for _ in 0..80 {
            let Step::Decision(req) = e.run() else {
                break;
            };
            if matches!(
                e.interrupt(),
                Some(zvtes::draws::Interrupt::HideOneCard { .. })
            ) {
                let i = req
                    .options
                    .iter()
                    .position(|c| matches!(c, Choice::Discard(_)))
                    .expect("HideOneCard offers Discard");
                let decks = Decks::dealt(&e);
                let mut viewer = Viewer::new(Some(SeatId(0)));
                let telling = Telling {
                    numbering: std::cell::RefCell::new(&mut viewer.numbering),
                    decks: &decks,
                    e: &e,
                };
                let mut key = describe::key(&e, &req, &req.options[i], &telling);
                assert!(
                    key.card.as_ref().is_some_and(|c| c.id.is_some()),
                    "pre-redaction HideOneCard key carries card id"
                );
                narrated(&e, &req, &mut key, &req.options[i]);
                let card = key.card.as_ref().unwrap();
                assert_eq!(card.id, None, "HideOneCard must redact card id");
                assert_eq!(card.copy, None, "HideOneCard must redact card copy");
                checked_ch = true;
                break;
            }
            if req.window == WindowLabel::MinionPhase {
                if let Some(i) = req.options.iter().position(|c| {
                    matches!(
                        c,
                        Choice::Play {
                            card: 0,
                            target: zvtes::cards::Target::Seat(SeatId(1)),
                            ..
                        }
                    )
                }) {
                    e.choose(i);
                    continue;
                }
            }
            let pass = req.options.iter().position(|c| *c == Choice::Pass);
            e.choose(pass.unwrap_or(0));
        }
        assert!(checked_ch, "Celestial Harmony reached HideOneCard");

        // 2. Hukros (Effect::StorePickedOnHost): Choice::Discard in
        // AbilityTerms hides the face-down stored card from other seats.
        let mut e = Engine::bare(2);
        e.state.turn = 4;
        let hukros = e.add_minion(SeatId(0), find_card("Hukros"), 5, false);
        e.state.seats[0].hand.push(gov);
        e.state.seats[0].hand.push(find_library("Deflection"));
        e.state.seats[0].library.push(gov);
        let mut checked_hukros = false;
        for _ in 0..80 {
            let Step::Decision(req) = e.run() else {
                break;
            };
            if e.ability_terms().is_some_and(|(_, m, _)| {
                m.effects.contains(&zvtes::cards::Effect::StorePickedOnHost)
            }) {
                let i = req
                    .options
                    .iter()
                    .position(|c| matches!(c, Choice::Discard(_)))
                    .expect("Hukros offers Discard");
                let decks = Decks::dealt(&e);
                let mut viewer = Viewer::new(Some(SeatId(1)));
                let telling = Telling {
                    numbering: std::cell::RefCell::new(&mut viewer.numbering),
                    decks: &decks,
                    e: &e,
                };
                let mut key = describe::key(&e, &req, &req.options[i], &telling);
                assert!(
                    key.card.as_ref().is_some_and(|c| c.id.is_some()),
                    "pre-redaction StorePickedOnHost key carries card id"
                );
                narrated(&e, &req, &mut key, &req.options[i]);
                let card = key.card.as_ref().unwrap();
                assert_eq!(card.id, None, "StorePickedOnHost must redact card id");
                assert_eq!(card.copy, None, "StorePickedOnHost must redact card copy");
                checked_hukros = true;
                break;
            }
            if let Some(i) = req.options.iter().position(|c| {
                matches!(
                    c,
                    Choice::UseAbility {
                        source: zvtes::cards::AbilitySource::Vampire(m),
                        ..
                    } if *m == hukros
                )
            }) {
                e.choose(i);
                continue;
            }
            let pass = req.options.iter().position(|c| *c == Choice::Pass);
            e.choose(pass.unwrap_or(0));
        }
        assert!(checked_hukros, "Hukros reached StorePickedOnHost terms");
    }

    #[test]
    fn decision_marks_noise_options_low_impact_and_omits_when_false() {
        use zvtes::decision::{ActionKind, Choice, WindowLabel};
        use zvtes::game::Engine;
        use zvtes::ids::SeatId;
        use zvtes::state::{find_card, find_library};
        use zvtes_api::spec::{DeckList, GameSpec, Player, PromptMode, SeatSpec, Settings};

        let decks = crate::deck::catalog();
        let spec = GameSpec {
            seed: None,
            client: None,
            time_limit: None,
            spectator_delay: None,
            bot_pool: None,
            seats: vec![
                SeatSpec {
                    name: "H0".into(),
                    deck: DeckList::from(decks[0].1.clone()),
                    player: Player::Human {
                        settings: Settings {
                            prompt_mode: PromptMode::All,
                            ..Settings::default()
                        },
                    },
                },
                SeatSpec {
                    name: "H1".into(),
                    deck: DeckList::from(decks[1].1.clone()),
                    player: Player::Human {
                        settings: Settings {
                            prompt_mode: PromptMode::All,
                            ..Settings::default()
                        },
                    },
                },
                SeatSpec {
                    name: "Bot".into(),
                    deck: DeckList::from(decks[2].1.clone()),
                    player: Player::Bot {
                        profile: "wall".into(),
                    },
                },
            ],
        };
        let mut g = Game::new("low-impact".into(), spec, &NoBots, Box::new(SystemClock)).unwrap();
        let mut e = Engine::bare(3);
        let actor = e.add_minion(SeatId(0), find_card("Anita Wainwright"), 4, false);
        let blocker = e.add_minion(SeatId(1), find_card("Anita Wainwright"), 4, false);
        e.state.minions[blocker.index()].gained_levels.push("str");
        e.add_minion(SeatId(2), find_card("Anita Wainwright"), 4, false);
        let scobax = find_library("Scobax");
        e.state.seats[1].hand.push(scobax);
        let dummy = find_library("Dummy Corporation");
        e.state.cards.push(zvtes::state::CardInPlay::entering(
            dummy,
            zvtes::copies::CopyId(100),
            SeatId(1),
            None,
            0,
        ));
        for (i, m) in e.state.minions.iter_mut().enumerate() {
            m.copy = zvtes::copies::Untracked(zvtes::copies::CopyId(i as u16 + 1));
        }

        let bleed = Choice::TakeAction {
            minion: actor,
            action: ActionKind::Bleed,
            target: None,
        };
        let block = Choice::DeclareBlock { minion: blocker };
        *g.session.engine_mut() = e;
        loop {
            let _ = g.session.advance();
            let req = g.session.request().expect("pending decision").clone();
            let e = g.session.engine();
            if req.seat == SeatId(1)
                && req.window == WindowLabel::ActionBlock
                && matches!(
                    e.action().map(|a| a.state),
                    Some(zvtes::actions::ActionState::Attempt(_))
                )
            {
                break;
            }
            let pick = req
                .options
                .iter()
                .position(|o| *o == bleed)
                .or_else(|| req.options.iter().position(|o| *o == block))
                .or_else(|| req.options.iter().position(|o| *o == Choice::Pass))
                .unwrap_or(0);
            let taken = g.session.human();
            g.session.take(pick, taken);
        }

        let dec = g.build_decision(1, false);
        let dummy_opt = dec
            .options
            .iter()
            .find(|o| o.key.kind == OptionKind::UseAbility)
            .expect("Dummy Corporation ability option present");
        assert!(dummy_opt.low_impact);
        let dummy_json = serde_json::to_value(dummy_opt).unwrap();
        assert_eq!(dummy_json.get("low_impact"), Some(&serde_json::json!(true)));

        let scobax_krcg = zvtes::library::LIBRARY[scobax as usize].id;
        let scobax_bleed = dec
            .options
            .iter()
            .find(|o| {
                o.key.kind == OptionKind::Play
                    && o.key.card.and_then(|c| c.id) == Some(scobax_krcg)
                    && o.key.mode.as_ref().map(|m| m.index) == Some(0)
            })
            .expect("Scobax [pre] option present");
        assert!(!scobax_bleed.low_impact);

        let scobax_stealth = dec
            .options
            .iter()
            .find(|o| {
                o.key.kind == OptionKind::Play
                    && o.key.card.and_then(|c| c.id) == Some(scobax_krcg)
                    && o.key.mode.as_ref().map(|m| m.index) == Some(1)
            })
            .expect("Scobax [str] option present");
        assert!(scobax_stealth.low_impact);
        let scobax_json = serde_json::to_value(scobax_stealth).unwrap();
        assert_eq!(
            scobax_json.get("low_impact"),
            Some(&serde_json::json!(true))
        );

        let pass_opt = dec
            .options
            .iter()
            .find(|o| o.key.kind == OptionKind::Pass)
            .expect("Pass option present");
        assert!(!pass_opt.low_impact);
        let pass_json = serde_json::to_value(pass_opt).unwrap();
        assert!(pass_json.get("low_impact").is_none());
    }

    #[test]
    fn gain_strength_attaches_source_card_and_strength_bonus() {
        use zvtes::decision::{Choice, WindowLabel};
        use zvtes::game::Engine;
        use zvtes::ids::SeatId;
        use zvtes::state::{find_card, find_library};
        use zvtes_api::option::{EffectKind, On};
        use zvtes_api::spec::{DeckList, GameSpec, Player, PromptMode, SeatSpec, Settings};

        let decks = crate::deck::catalog();
        let spec = GameSpec {
            seed: None,
            client: None,
            time_limit: None,
            spectator_delay: None,
            bot_pool: None,
            seats: vec![
                SeatSpec {
                    name: "H0".into(),
                    deck: DeckList::from(decks[0].1.clone()),
                    player: Player::Human {
                        settings: Settings {
                            prompt_mode: PromptMode::All,
                            ..Settings::default()
                        },
                    },
                },
                SeatSpec {
                    name: "H1".into(),
                    deck: DeckList::from(decks[1].1.clone()),
                    player: Player::Human {
                        settings: Settings {
                            prompt_mode: PromptMode::All,
                            ..Settings::default()
                        },
                    },
                },
                SeatSpec {
                    name: "Bot".into(),
                    deck: DeckList::from(decks[2].1.clone()),
                    player: Player::Bot {
                        profile: "wall".into(),
                    },
                },
            ],
        };
        let mut g =
            Game::new("gain-strength".into(), spec, &NoBots, Box::new(SystemClock)).unwrap();
        let mut e = Engine::bare(3);
        let actor = e.add_minion(SeatId(0), find_card("Anita Wainwright"), 4, false);
        e.state.minions[actor.index()]
            .gained_levels
            .extend(["pot", "pre"]);
        let blocker = e.add_minion(SeatId(1), find_card("Anita Wainwright"), 4, false);
        e.add_minion(SeatId(2), find_card("Anita Wainwright"), 4, false);
        let show = find_library("Show of Force");
        e.state.seats[0].hand.push(show);
        for (i, m) in e.state.minions.iter_mut().enumerate() {
            m.copy = zvtes::copies::Untracked(zvtes::copies::CopyId(i as u16 + 1));
        }

        let block = Choice::DeclareBlock { minion: blocker };
        *g.session.engine_mut() = e;
        loop {
            let _ = g.session.advance();
            let req = g.session.request().expect("pending decision").clone();
            if req.seat == SeatId(0) && req.window == WindowLabel::CombatBeforeRange {
                break;
            }
            let pick = req
                .options
                .iter()
                .position(|o| matches!(o, Choice::Play { actor: Some(a), .. } if *a == actor))
                .or_else(|| req.options.iter().position(|o| *o == block))
                .or_else(|| req.options.iter().position(|o| *o == Choice::Pass))
                .unwrap_or(0);
            let taken = g.session.human();
            g.session.take(pick, taken);
        }

        let dec = g.build_decision(0, false);
        let show_krcg = zvtes::library::LIBRARY[show as usize].id;
        let gs = dec
            .options
            .iter()
            .find(|o| o.key.kind == OptionKind::GainStrength)
            .expect("GainStrength option offered");
        assert!(gs.key.actor.is_some());
        assert_eq!(gs.key.card.and_then(|c| c.id), Some(show_krcg));
        let eff = gs
            .effects
            .iter()
            .find(|ef| ef.kind == EffectKind::Strength)
            .expect("strength effect attached");
        assert_eq!(eff.n, Some(1));
        assert_eq!(eff.on, Some(On::Actor));
        assert_eq!(eff.copy, gs.key.actor);
    }

    #[test]
    fn find_card_options_report_copy_count_on_duplicates_and_omit_singletons() {
        use zvtes::decision::Choice;
        use zvtes::draws::Interrupt;
        use zvtes::game::Engine;
        use zvtes::ids::SeatId;
        use zvtes::state::{find_card, find_library, CardInPlay};
        use zvtes_api::spec::{DeckList, GameSpec, Player, PromptMode, SeatSpec, Settings};

        let decks = crate::deck::catalog();
        let spec = GameSpec {
            seed: None,
            client: None,
            time_limit: None,
            spectator_delay: None,
            bot_pool: None,
            seats: vec![
                SeatSpec {
                    name: "H0".into(),
                    deck: DeckList::from(decks[0].1.clone()),
                    player: Player::Human {
                        settings: Settings {
                            prompt_mode: PromptMode::All,
                            ..Settings::default()
                        },
                    },
                },
                SeatSpec {
                    name: "H1".into(),
                    deck: DeckList::from(decks[1].1.clone()),
                    player: Player::Human {
                        settings: Settings {
                            prompt_mode: PromptMode::All,
                            ..Settings::default()
                        },
                    },
                },
                SeatSpec {
                    name: "H2".into(),
                    deck: DeckList::from(decks[2].1.clone()),
                    player: Player::Human {
                        settings: Settings {
                            prompt_mode: PromptMode::All,
                            ..Settings::default()
                        },
                    },
                },
            ],
        };
        let mut g = Game::new("find-count".into(), spec, &NoBots, Box::new(SystemClock)).unwrap();
        let mut e = Engine::bare(3);
        e.add_minion(SeatId(0), find_card("Anita Wainwright"), 4, false);
        e.add_minion(SeatId(1), find_card("Anita Wainwright"), 4, false);
        e.add_minion(SeatId(2), find_card("Anita Wainwright"), 4, false);
        let cathedral = find_library("St. Patrick's Cathedral, New York");
        let deflection = find_library("Deflection");
        let wake = find_library("Wake with Evening's Freshness");
        let mut card = CardInPlay::new(cathedral, SeatId(0), None, 0);
        card.copy = zvtes::copies::Untracked(zvtes::copies::CopyId(100));
        e.state.cards.push(card);
        // Full hand so draw-up does not take from the library before Unlock.
        for _ in 0..7 {
            e.state.seats[0].hand.push(wake);
        }
        // Library top is last: buried Deflection below top-3 is not counted.
        e.state.seats[0]
            .library
            .extend([deflection, wake, deflection, deflection]);
        e.state.seats[1].library.push(wake);
        e.state.seats[2].library.push(wake);
        for (i, m) in e.state.minions.iter_mut().enumerate() {
            m.copy = zvtes::copies::Untracked(zvtes::copies::CopyId(i as u16 + 1));
        }

        *g.session.engine_mut() = e;
        loop {
            let _ = g.session.advance();
            let req = g.session.request().expect("pending decision").clone();
            if matches!(
                g.session.engine().interrupt(),
                Some(Interrupt::Reorder { placed: 0, .. })
            ) {
                break;
            }
            let pick = req
                .options
                .iter()
                .position(|o| matches!(o, Choice::UseAbility { .. }))
                .or_else(|| req.options.iter().position(|o| *o == Choice::Pass))
                .unwrap_or(0);
            let taken = g.session.human();
            g.session.take(pick, taken);
        }

        let deflection_krcg = zvtes::library::LIBRARY[deflection as usize].id;
        let wake_krcg = zvtes::library::LIBRARY[wake as usize].id;

        let dec = g.build_decision(0, false);
        let def_opt = dec
            .options
            .iter()
            .find(|o| {
                o.key.kind == OptionKind::FindCard
                    && o.key.card.and_then(|c| c.id) == Some(deflection_krcg)
            })
            .expect("Deflection FindCard option present");
        assert_eq!(def_opt.count, Some(2));
        let def_json = serde_json::to_value(def_opt).unwrap();
        assert_eq!(def_json.get("count"), Some(&serde_json::json!(2)));

        let wake_opt = dec
            .options
            .iter()
            .find(|o| {
                o.key.kind == OptionKind::FindCard
                    && o.key.card.and_then(|c| c.id) == Some(wake_krcg)
            })
            .expect("Wake FindCard option present");
        assert_eq!(wake_opt.count, None);
        let wake_json = serde_json::to_value(wake_opt).unwrap();
        assert!(wake_json.get("count").is_none());

        // Picking one Deflection leaves 1 Deflection + 1 Wake unplaced.
        let taken = g.session.human();
        g.session.take(def_opt.index as usize, taken);
        let _ = g.session.advance();
        let next_dec = g.build_decision(0, false);
        let remaining_def = next_dec
            .options
            .iter()
            .find(|o| {
                o.key.kind == OptionKind::FindCard
                    && o.key.card.and_then(|c| c.id) == Some(deflection_krcg)
            })
            .expect("remaining Deflection option present");
        assert_eq!(remaining_def.count, None);
    }

    #[test]
    fn barrens_discard_and_replace_emits_discard_before_draw_for_active_and_opponent() {
        use zvtes::copies::{CopyId, Untracked};
        use zvtes::decision::Choice;
        use zvtes::game::Engine;
        use zvtes::ids::SeatId;
        use zvtes::library::LIBRARY;
        use zvtes::state::{find_card, find_library, CardInPlay};
        use zvtes_api::ids::{OptionKind, Zone};
        use zvtes_api::spec::{DeckList, GameSpec, Player, PromptMode, SeatSpec, Settings, Views};

        let decks = crate::deck::two_player_catalog();
        let settings = Settings {
            prompt_mode: PromptMode::All,
            views: Views::Steps,
            ..Settings::default()
        };
        let spec = GameSpec {
            seed: Some(zvtes_api::format_seed(42)),
            client: None,
            time_limit: None,
            spectator_delay: None,
            bot_pool: None,
            seats: vec![
                SeatSpec {
                    name: "H0".into(),
                    deck: DeckList::from(decks[0].1.clone()),
                    player: Player::Human {
                        settings: settings.clone(),
                    },
                },
                SeatSpec {
                    name: "H1".into(),
                    deck: DeckList::from(decks[1].1.clone()),
                    player: Player::Human { settings },
                },
            ],
        };
        let mut g =
            Game::new("barrens-order".into(), spec, &NoBots, Box::new(SystemClock)).unwrap();
        let mut e = Engine::bare(2);
        e.notes = Some(Vec::new());
        e.add_minion(SeatId(0), find_card("Anita Wainwright"), 4, false);
        e.add_minion(SeatId(1), find_card("Anita Wainwright"), 4, false);
        for (i, m) in e.state.minions.iter_mut().enumerate() {
            m.copy = Untracked(CopyId(i as u16 + 1));
        }
        let barrens = find_library("Barrens, The");
        let wake = find_library("Wake with Evening's Freshness");
        let laptop = find_library("Laptop Computer");
        let deflection = find_library("Deflection");
        let mut card = CardInPlay::new(barrens, SeatId(0), None, 0);
        card.copy = Untracked(CopyId(100));
        e.state.cards.push(card);
        for i in 0..6 {
            e.state.seats[0].hand.put(wake, CopyId(200 + i));
        }
        e.state.seats[0].hand.put(laptop, CopyId(206));
        e.state.seats[0].library.put(deflection, CopyId(300));
        e.state.seats[1].library.put(wake, CopyId(301));
        *g.session.engine_mut() = e;
        let _ = g.handle_all(
            0,
            In {
                id: None,
                command: Command::Join {
                    token: None,
                    after: None,
                },
            },
        );
        let _ = g.handle_all(
            1,
            In {
                id: None,
                command: Command::Join {
                    token: None,
                    after: None,
                },
            },
        );

        let mut barrens_dec = None;
        for _ in 0..50 {
            let Some(req) = g.session.request().cloned() else {
                panic!("expected decision");
            };
            let seat = req.seat.0;
            let dec = g.session.decision();
            if let Some(idx) = req
                .options
                .iter()
                .position(|o| matches!(o, Choice::UseAbility { .. }) && req.seat == SeatId(0))
            {
                let _ = g.handle_all(
                    seat,
                    In {
                        id: None,
                        command: Command::Answer {
                            decision: dec,
                            option: idx as u32,
                            card: None,
                        },
                    },
                );
                barrens_dec = g.pending.clone();
                break;
            }
            let pass = req
                .options
                .iter()
                .position(|o| *o == Choice::Pass)
                .unwrap_or(0);
            let _ = g.handle_all(
                seat,
                In {
                    id: None,
                    command: Command::Answer {
                        decision: dec,
                        option: pass as u32,
                        card: None,
                    },
                },
            );
        }
        let wake_id = LIBRARY[wake as usize].id;
        let deflection_id = LIBRARY[deflection as usize].id;
        let d = barrens_dec.expect("Barrens discard terms decision");
        let discard_opt = d
            .options
            .iter()
            .find(|o| {
                o.key.kind == OptionKind::Discard && o.key.card.and_then(|c| c.id) == Some(wake_id)
            })
            .expect("Discard option offered");
        let delivery = g.handle_all(
            0,
            In {
                id: None,
                command: Command::Answer {
                    decision: d.decision,
                    option: discard_opt.index,
                    card: None,
                },
            },
        );
        for (recipient, is_active) in [(Recipient::Seat(0), true), (Recipient::Seat(1), false)] {
            let step_events: Vec<_> = delivery
                .get(&recipient)
                .expect("recipient received events")
                .iter()
                .flat_map(|o| match &o.message {
                    Message::Events { events, .. } => events.iter().map(|e| &e.kind).collect(),
                    _ => Vec::new(),
                })
                .collect();
            let discard_idx = step_events
                .iter()
                .position(|k| {
                    matches!(
                        k,
                        EventKind::CardMoves { card, from, to, .. }
                            if from.seat == 0
                                && from.zone == Zone::Hand
                                && to.seat == 0
                                && to.zone == Zone::AshHeap
                                && card.id == Some(wake_id)
                                && card.copy.is_some()
                    )
                })
                .expect("discard card_moves");
            let draw_idx = step_events
                .iter()
                .position(|k| {
                    matches!(
                        k,
                        EventKind::Draw {
                            seat: 0,
                            n: 1,
                            crypt: false,
                            ..
                        }
                    )
                })
                .expect("replacement draw");
            let replace_idx = step_events
                .iter()
                .position(|k| {
                    matches!(
                        k,
                        EventKind::CardMoves { from, to, .. }
                            if from.seat == 0
                                && from.zone == Zone::Library
                                && to.seat == 0
                                && to.zone == Zone::Hand
                    )
                })
                .expect("replacement card_moves");
            assert!(
                discard_idx < draw_idx && draw_idx < replace_idx,
                "recipient={recipient:?}: {step_events:?}"
            );
            let EventKind::CardMoves { card, .. } = step_events[replace_idx] else {
                unreachable!();
            };
            if is_active {
                assert_eq!(card.id, Some(deflection_id));
                assert!(card.copy.is_some());
            } else {
                assert_eq!(card.id, None);
                assert_eq!(card.copy, None);
            }
        }
    }

    #[test]
    fn continue_action_reports_blood_cost_and_stealth_effects() {
        use zvtes::copies::{CopyId, Untracked};
        use zvtes::decision::{ActionKind, Choice, WindowLabel};
        use zvtes::game::Engine;
        use zvtes::ids::SeatId;
        use zvtes::state::{find_card, find_library};
        use zvtes_api::ids::OptionKind;
        use zvtes_api::option::EffectKind;
        use zvtes_api::spec::{DeckList, GameSpec, Player, PromptMode, SeatSpec, Settings, Views};

        let decks = crate::deck::two_player_catalog();
        let settings = Settings {
            prompt_mode: PromptMode::All,
            views: Views::Steps,
            ..Settings::default()
        };
        let spec = GameSpec {
            seed: Some(zvtes_api::format_seed(42)),
            client: None,
            time_limit: None,
            spectator_delay: None,
            bot_pool: None,
            seats: vec![
                SeatSpec {
                    name: "H0".into(),
                    deck: DeckList::from(decks[0].1.clone()),
                    player: Player::Human {
                        settings: settings.clone(),
                    },
                },
                SeatSpec {
                    name: "H1".into(),
                    deck: DeckList::from(decks[1].1.clone()),
                    player: Player::Human { settings },
                },
            ],
        };
        let mut g = Game::new(
            "continue-action-effects".into(),
            spec,
            &NoBots,
            Box::new(SystemClock),
        )
        .unwrap();
        let mut e = Engine::bare(2);
        e.notes = Some(Vec::new());
        // Beckett has [PRO] for superior Form of Mist (1 blood, +1 stealth).
        let a = e.add_minion(SeatId(0), find_card("Beckett"), 4, false);
        let b = e.add_minion(SeatId(1), find_card("Anita Wainwright"), 4, false);
        for (i, m) in e.state.minions.iter_mut().enumerate() {
            m.copy = Untracked(CopyId(i as u16 + 1));
        }
        let form_of_mist = find_library("Form of Mist");
        e.state.seats[0].hand.put(form_of_mist, CopyId(200));
        e.state.seats[0].library.put(form_of_mist, CopyId(201));
        e.state.seats[1].library.put(form_of_mist, CopyId(202));
        *g.session.engine_mut() = e;
        for seat in [0, 1] {
            let _ = g.handle_all(
                seat,
                In {
                    id: None,
                    command: Command::Join {
                        token: None,
                        after: None,
                    },
                },
            );
        }

        // Beckett bleeds, Anita blocks, Form of Mist [PRO] offers continuation.
        let mut continue_dec = None;
        for _ in 0..60 {
            let req = g.session.request().cloned().expect("decision");
            if req.window == WindowLabel::ActionAfterResolution
                && req.options.contains(&Choice::ContinueAction)
            {
                continue_dec = g.pending.clone();
                break;
            }
            let dec = g.session.decision();
            let seat = req.seat.0;
            let pick = req
                .options
                .iter()
                .position(|c| {
                    matches!(c, Choice::TakeAction { minion, action: ActionKind::Bleed, .. } if *minion == a)
                })
                .or_else(|| {
                    req.options
                        .iter()
                        .position(|c| matches!(c, Choice::DeclareBlock { minion } if *minion == b))
                })
                .or_else(|| {
                    req.options.iter().position(|c| {
                        matches!(
                            c,
                            Choice::Play {
                                mode: 1,
                                actor: Some(actor),
                                ..
                            } if *actor == a
                        )
                    })
                })
                .or_else(|| req.options.iter().position(|c| matches!(c, Choice::Pass)))
                .unwrap_or(0);
            let _ = g.handle_all(
                seat,
                In {
                    id: None,
                    command: Command::Answer {
                        decision: dec,
                        option: pick as u32,
                        card: None,
                    },
                },
            );
        }
        let dec = continue_dec.expect("ContinueAction decision after Form of Mist [PRO]");
        let cont = dec
            .options
            .iter()
            .find(|o| o.key.kind == OptionKind::ContinueAction)
            .expect("continue_action option");
        assert!(
            cont.effects
                .iter()
                .any(|ef| ef.kind == EffectKind::Blood && ef.cost && ef.n == Some(-1)),
            "expected -1 blood cost effect on ContinueAction, got {:?}",
            cont.effects
        );
        assert!(
            cont.effects
                .iter()
                .any(|ef| ef.kind == EffectKind::Stealth && ef.n == Some(1)),
            "expected +1 stealth effect on ContinueAction, got {:?}",
            cont.effects
        );
    }

    #[test]
    fn views_steps_cuts_scene_ends_and_preserves_after_zero_replay() {
        use zvtes::copies::{CopyId, Untracked};
        use zvtes::decision::{ActionKind, Choice};
        use zvtes::game::Engine;
        use zvtes::ids::SeatId;
        use zvtes::state::{find_card, find_library};
        use zvtes_api::event::EventKind;
        use zvtes_api::ids::Phase;
        use zvtes_api::spec::{DeckList, GameSpec, Player, PromptMode, SeatSpec, Settings, Views};

        let decks = crate::deck::two_player_catalog();
        let steps_settings = Settings {
            prompt_mode: PromptMode::Smart,
            views: Views::Steps,
            ..Settings::default()
        };
        let dec_settings = Settings {
            prompt_mode: PromptMode::Smart,
            views: Views::Decisions,
            ..Settings::default()
        };
        let make_game = |s0: Settings, s1: Settings, engine: Engine| {
            let spec = GameSpec {
                seed: Some(zvtes_api::format_seed(42)),
                client: None,
                time_limit: None,
                spectator_delay: None,
                bot_pool: None,
                seats: vec![
                    SeatSpec {
                        name: "H0".into(),
                        deck: DeckList::from(decks[0].1.clone()),
                        player: Player::Human { settings: s0 },
                    },
                    SeatSpec {
                        name: "H1".into(),
                        deck: DeckList::from(decks[1].1.clone()),
                        player: Player::Human { settings: s1 },
                    },
                ],
            };
            let mut g =
                Game::new("scene-cuts".into(), spec, &NoBots, Box::new(SystemClock)).expect("game");
            *g.session.engine_mut() = engine;
            let mut live0 = Vec::new();
            let mut live1 = Vec::new();
            for seat in [0u8, 1] {
                let d = g.handle_all(
                    seat,
                    In {
                        id: None,
                        command: Command::Join {
                            token: None,
                            after: None,
                        },
                    },
                );
                live0.extend(d.get(&Recipient::Seat(0)).cloned().unwrap_or_default());
                live1.extend(d.get(&Recipient::Seat(1)).cloned().unwrap_or_default());
            }
            (g, live0, live1)
        };

        // 1. Blocked bleed -> combat ends -> action ends -> Influence phase:
        //    Seat 0 (views: steps) gets separate TableView cuts at combat_ends
        //    and action_ends before Phase::Influence; Seat 1 (views: decisions)
        //    never receives Events.view and sees them unsplit.
        let mut e = Engine::bare(2);
        e.notes = Some(Vec::new());
        let a = e.add_minion(SeatId(0), find_card("Beckett"), 4, false);
        let b = e.add_minion(SeatId(1), find_card("Anita Wainwright"), 4, false);
        for (i, m) in e.state.minions.iter_mut().enumerate() {
            m.copy = Untracked(CopyId(i as u16 + 1));
        }
        let filler = find_library("Wake with Evening's Freshness");
        e.state.seats[0].library.put(filler, CopyId(201));
        e.state.seats[1].library.put(filler, CopyId(202));
        let (mut g, mut live0, mut live1) =
            make_game(steps_settings.clone(), dec_settings.clone(), e.clone());
        let (mut g_base, _, mut live1_base) =
            make_game(dec_settings.clone(), dec_settings.clone(), e);
        let drive_combat = |g: &mut Game, out0: &mut Vec<Out>, out1: &mut Vec<Out>| {
            for _ in 0..80 {
                if g.session.engine().state.turn > 1
                    || g.session.engine().phase() == zvtes::game::Phase::Influence
                {
                    break;
                }
                let req = g.session.request().cloned().expect("decision");
                let dec = g.session.decision();
                let seat = req.seat.0;
                let pick = req
                    .options
                    .iter()
                    .position(|c| {
                        matches!(c, Choice::TakeAction { minion, action: ActionKind::Bleed, .. } if *minion == a)
                    })
                    .or_else(|| {
                        req.options
                            .iter()
                            .position(|c| matches!(c, Choice::DeclareBlock { minion } if *minion == b))
                    })
                    .or_else(|| req.options.iter().position(|c| matches!(c, Choice::Pass)))
                    .unwrap_or(0);
                let d = g.handle_all(
                    seat,
                    In {
                        id: None,
                        command: Command::Answer {
                            decision: dec,
                            option: pick as u32,
                            card: None,
                        },
                    },
                );
                out0.extend(d.get(&Recipient::Seat(0)).cloned().unwrap_or_default());
                out1.extend(d.get(&Recipient::Seat(1)).cloned().unwrap_or_default());
            }
        };
        drive_combat(&mut g, &mut live0, &mut live1);
        drive_combat(&mut g_base, &mut Vec::new(), &mut live1_base);
        assert!(
            g.session.engine().state.turn > 1
                || g.session.engine().phase() == zvtes::game::Phase::Influence
        );

        let combat_cut = live0
            .iter()
            .position(|o| {
                matches!(
                    &o.message,
                    Message::Events { events, view: Some(v) }
                        if events.iter().any(|ev| matches!(ev.kind, EventKind::CombatEnds))
                            && !events.iter().any(|ev| matches!(ev.kind, EventKind::ActionEnds { .. } | EventKind::Phase { .. }))
                            && v.combat.is_none()
                            && v.action.is_some()
                            && v.phase == Phase::Minion
                )
            })
            .expect("combat_ends cut with TableView");
        let action_cut = live0
            .iter()
            .position(|o| {
                matches!(
                    &o.message,
                    Message::Events { events, view: Some(v) }
                        if events.iter().any(|ev| matches!(ev.kind, EventKind::ActionEnds { .. }))
                            && !events.iter().any(|ev| matches!(ev.kind, EventKind::Phase { .. }))
                            && v.action.is_none()
                            && v.combat.is_none()
                            && v.phase == Phase::Minion
                )
            })
            .expect("action_ends cut with TableView");
        let influence_ev = live0
            .iter()
            .position(|o| {
                matches!(
                    &o.message,
                    Message::Events { events, .. }
                        if events.iter().any(|ev| matches!(ev.kind, EventKind::Phase { phase: Phase::Influence }))
                )
            })
            .expect("influence phase event");
        assert!(combat_cut < action_cut && action_cut < influence_ev);

        // Seat 1 (views: decisions) keeps ActionEnds + Phase::Influence unsplit
        // in one frame and matches a pure views: decisions baseline.
        assert!(
            live1
                .iter()
                .all(|o| !matches!(&o.message, Message::Events { view: Some(_), .. })),
            "views: decisions must never receive Events.view"
        );
        assert!(
            live1.iter().any(|o| matches!(
                &o.message,
                Message::Events { events, view: None }
                    if events.iter().any(|ev| matches!(ev.kind, EventKind::ActionEnds { .. }))
                        && events.iter().any(|ev| matches!(ev.kind, EventKind::Phase { phase: Phase::Influence }))
            )),
            "views: decisions must keep ActionEnds and Phase::Influence unsplit"
        );
        assert_eq!(
            serde_json::to_value(&live1).unwrap(),
            serde_json::to_value(&live1_base).unwrap(),
            "views: decisions stream changed when paired with a views: steps viewer"
        );

        // join { after: 0 } preserves every scene-end cut verbatim.
        let replay0 = g.handle(
            0,
            In {
                id: None,
                command: Command::Join {
                    token: None,
                    after: Some(0),
                },
            },
        );
        assert!(matches!(
            replay0.first().map(|o| &o.message),
            Some(Message::Replay { .. })
        ));
        assert_eq!(replay0.len() - 1, live0.len());
        for (got, want) in replay0[1..].iter().zip(&live0) {
            assert_eq!(got.seq, want.seq);
            assert_eq!(
                serde_json::to_value(&got.message).unwrap(),
                serde_json::to_value(&want.message).unwrap()
            );
        }

        // 2. Political action -> referendum_ends -> action_ends -> Influence,
        //    plus an earlier action with a second minion ready (no trailing
        //    events before Decision, so no duplicate TableView on action_ends).
        let mut e2 = Engine::bare(2);
        e2.notes = Some(Vec::new());
        let p = e2.add_minion(SeatId(0), find_card("Marcus Vitel"), 6, false);
        let q = e2.add_minion(SeatId(0), find_card("Beckett"), 4, false);
        let _r = e2.add_minion(SeatId(1), find_card("Anita Wainwright"), 4, false);
        for (i, m) in e2.state.minions.iter_mut().enumerate() {
            m.copy = Untracked(CopyId(i as u16 + 1));
        }
        let vote_card = find_library("Consanguineous Boon");
        e2.state.seats[0].hand.put(vote_card, CopyId(300));
        e2.state.seats[0].library.put(filler, CopyId(301));
        e2.state.seats[1].library.put(filler, CopyId(302));
        let (mut g2, mut live_ref, _) = make_game(steps_settings, dec_settings, e2);
        for _ in 0..100 {
            if g2.session.engine().state.turn > 1
                || g2.session.engine().phase() == zvtes::game::Phase::Influence
            {
                break;
            }
            let req = g2.session.request().cloned().expect("decision");
            let dec = g2.session.decision();
            let seat = req.seat.0;
            let pick = req
                .options
                .iter()
                .position(|c| {
                    matches!(c, Choice::TakeAction { minion, action: ActionKind::Bleed, .. } if *minion == q)
                })
                .or_else(|| {
                    req.options.iter().position(|c| {
                        matches!(c, Choice::Play { actor: Some(actor), .. } if *actor == p)
                    })
                })
                .or_else(|| req.options.iter().position(|c| matches!(c, Choice::Pass)))
                .unwrap_or(0);
            let d = g2.handle_all(
                seat,
                In {
                    id: None,
                    command: Command::Answer {
                        decision: dec,
                        option: pick as u32,
                        card: None,
                    },
                },
            );
            live_ref.extend(d.get(&Recipient::Seat(0)).cloned().unwrap_or_default());
        }
        assert!(
            g2.session.engine().state.turn > 1
                || g2.session.engine().phase() == zvtes::game::Phase::Influence
        );

        // First action (Beckett's bleed) ends with Marcus Vitel still ready:
        // no further events before Decision, so action_ends carries view: None
        // and is followed immediately by Decision.
        let unsplit_action_end = live_ref.windows(2).any(|w| {
            matches!(
                (&w[0].message, &w[1].message),
                (
                    Message::Events { events, view: None },
                    Message::Decision(d)
                ) if events.iter().any(|ev| matches!(ev.kind, EventKind::ActionEnds { .. }))
                    && d.view.action.is_none()
            )
        });
        assert!(
            unsplit_action_end,
            "action_ends right before Decision must not duplicate TableView"
        );

        // Political action cuts at referendum_ends and action_ends first.
        let ref_cut = live_ref
            .iter()
            .position(|o| {
                matches!(
                    &o.message,
                    Message::Events { events, view: Some(v) }
                        if events.iter().any(|ev| matches!(ev.kind, EventKind::ReferendumEnds { .. }))
                            && !events.iter().any(|ev| matches!(ev.kind, EventKind::ActionEnds { .. } | EventKind::Phase { .. }))
                            && v.referendum.is_none()
                            && v.action.is_some()
                            && v.phase == Phase::Minion
                )
            })
            .expect("referendum_ends cut with TableView");
        let pol_action_cut = live_ref
            .iter()
            .skip(ref_cut + 1)
            .position(|o| {
                matches!(
                    &o.message,
                    Message::Events { events, view: Some(v) }
                        if events.iter().any(|ev| matches!(ev.kind, EventKind::ActionEnds { .. }))
                            && !events.iter().any(|ev| matches!(ev.kind, EventKind::Phase { .. }))
                            && v.action.is_none()
                            && v.phase == Phase::Minion
                )
            })
            .map(|i| ref_cut + 1 + i)
            .expect("political action_ends cut with TableView");
        let inf_ev = live_ref
            .iter()
            .skip(pol_action_cut + 1)
            .position(|o| {
                matches!(
                    &o.message,
                    Message::Events { events, .. }
                        if events.iter().any(|ev| matches!(ev.kind, EventKind::Phase { phase: Phase::Influence }))
                )
            })
            .map(|i| pol_action_cut + 1 + i)
            .expect("influence phase event after political action");
        assert!(ref_cut < pol_action_cut && pol_action_cut < inf_ev);

        let replay_ref = g2.handle(
            0,
            In {
                id: None,
                command: Command::Join {
                    token: None,
                    after: Some(0),
                },
            },
        );
        assert!(matches!(
            replay_ref.first().map(|o| &o.message),
            Some(Message::Replay { .. })
        ));
        assert_eq!(replay_ref.len() - 1, live_ref.len());
        assert_eq!(
            serde_json::to_value(&replay_ref[1 + ref_cut].message).unwrap(),
            serde_json::to_value(&live_ref[ref_cut].message).unwrap()
        );
    }

    #[test]
    fn may_new_combat_cuts_before_new_combat_and_end_blood_hunt_skips_spurious_cut() {
        use zvtes::copies::{CopyId, Untracked};
        use zvtes::decision::{ActionKind, Choice};
        use zvtes::game::Engine;
        use zvtes::ids::SeatId;
        use zvtes::state::{find_card, find_library, CardInPlay};
        use zvtes_api::event::EventKind;
        use zvtes_api::spec::{DeckList, GameSpec, Player, PromptMode, SeatSpec, Settings, Views};

        let decks = crate::deck::two_player_catalog();
        let steps = Settings {
            prompt_mode: PromptMode::Smart,
            views: Views::Steps,
            ..Settings::default()
        };
        let decisions = Settings {
            prompt_mode: PromptMode::Smart,
            views: Views::Decisions,
            ..Settings::default()
        };
        let make_game = |s0: Settings, s1: Settings, engine: Engine| {
            let spec = GameSpec {
                seed: Some(zvtes_api::format_seed(42)),
                client: None,
                time_limit: None,
                spectator_delay: None,
                bot_pool: None,
                seats: vec![
                    SeatSpec {
                        name: "H0".into(),
                        deck: DeckList::from(decks[0].1.clone()),
                        player: Player::Human { settings: s0 },
                    },
                    SeatSpec {
                        name: "H1".into(),
                        deck: DeckList::from(decks[1].1.clone()),
                        player: Player::Human { settings: s1 },
                    },
                ],
            };
            let mut g =
                Game::new("edge-cuts".into(), spec, &NoBots, Box::new(SystemClock)).expect("game");
            *g.session.engine_mut() = engine;
            let mut live0 = Vec::new();
            let mut live1 = Vec::new();
            for seat in [0u8, 1] {
                let d = g.handle_all(
                    seat,
                    In {
                        id: None,
                        command: Command::Join {
                            token: None,
                            after: None,
                        },
                    },
                );
                live0.extend(d.get(&Recipient::Seat(0)).cloned().unwrap_or_default());
                live1.extend(d.get(&Recipient::Seat(1)).cloned().unwrap_or_default());
            }
            (g, live0, live1)
        };

        // 1. MayNewCombat (Haven Hunting) during a Siren's Lure queued combat
        //    (neither combatant is the acting vampire, so Psyche takes the
        //    direct `choose_stepping` -> `SceneResume::NextCombat` path):
        //    Seat 0 (views: steps) splits CombatEnds (view.combat == None)
        //    from CombatBegins, while Seat 1 (views: decisions) receives
        //    Decided + CombatEnds + CombatBegins unsplit in one frame.
        let mut e = Engine::bare(2);
        e.notes = Some(Vec::new());
        let a = e.add_minion(SeatId(0), find_card("Beckett"), 4, false);
        let ally = e.add_minion(SeatId(0), find_card("\"Coach\" Tyrone Soros"), 3, false);
        e.state.minions[ally.index()].gained_levels.push("mel");
        let b = e.add_minion(SeatId(1), find_card("Anita Wainwright"), 4, false);
        for (i, m) in e.state.minions.iter_mut().enumerate() {
            m.copy = Untracked(CopyId(i as u16 + 1));
        }
        let haven = find_library("Haven Hunting");
        let lure = find_library("Siren's Lure");
        e.state
            .cards
            .push(CardInPlay::entering(haven, CopyId(100), SeatId(0), None, 0));
        e.state.seats[0].hand.put(lure, CopyId(101));
        let filler = find_library("Wake with Evening's Freshness");
        e.state.seats[0].library.put(filler, CopyId(201));
        e.state.seats[1].library.put(filler, CopyId(202));

        let (mut g, mut live0, mut live1) = make_game(steps.clone(), decisions.clone(), e.clone());
        let (mut g_base, _, mut live1_base) = make_game(decisions.clone(), decisions.clone(), e);
        let drive_haven = |g: &mut Game, out0: &mut Vec<Out>, out1: &mut Vec<Out>| {
            let mut resolved_haven = false;
            for _ in 0..100 {
                if g.session.engine().state.turn > 1
                    || g.session.engine().phase() == zvtes::game::Phase::Influence
                {
                    break;
                }
                let req = g.session.request().cloned().expect("decision");
                let dec = g.session.decision();
                let seat = req.seat.0;
                let pick = req
                    .options
                    .iter()
                    .position(|c| {
                        matches!(c, Choice::TakeAction { minion, action: ActionKind::Bleed, .. } if *minion == a)
                    })
                    .or_else(|| {
                        req.options
                            .iter()
                            .position(|c| matches!(c, Choice::DeclareBlock { minion } if *minion == b))
                    })
                    .or_else(|| {
                        req.options.iter().position(|c| {
                            matches!(c, Choice::Play { mode: 1, actor: Some(actor), .. } if *actor == ally)
                        })
                    })
                    .or_else(|| {
                        req.options
                            .iter()
                            .position(|c| matches!(c, Choice::ResolveRider { .. }))
                            .inspect(|_| resolved_haven = true)
                    })
                    .or_else(|| req.options.iter().position(|c| matches!(c, Choice::Pass)))
                    .unwrap_or(0);
                let d = g.handle_all(
                    seat,
                    In {
                        id: None,
                        command: Command::Answer {
                            decision: dec,
                            option: pick as u32,
                            card: None,
                        },
                    },
                );
                out0.extend(d.get(&Recipient::Seat(0)).cloned().unwrap_or_default());
                out1.extend(d.get(&Recipient::Seat(1)).cloned().unwrap_or_default());
            }
            resolved_haven
        };
        assert!(drive_haven(&mut g, &mut live0, &mut live1));
        assert!(drive_haven(&mut g_base, &mut Vec::new(), &mut live1_base));

        // Seat 0 saw two separate combats, and Combat 1's MayNewCombat
        // CombatEnds frame carried view.combat == None with no CombatBegins
        // following CombatEnds in any frame.
        let mut combat_begins = 0usize;
        let mut split_may_new_combat = false;
        for o in &live0 {
            if let Message::Events { events, view } = &o.message {
                let has_begin = events
                    .iter()
                    .any(|ev| matches!(ev.kind, EventKind::CombatBegins { .. }));
                if has_begin {
                    combat_begins += 1;
                }
                if let Some(end_idx) = events
                    .iter()
                    .rposition(|ev| matches!(ev.kind, EventKind::CombatEnds))
                {
                    assert!(
                        !events[end_idx + 1..]
                            .iter()
                            .any(|ev| matches!(ev.kind, EventKind::CombatBegins { .. })),
                        "CombatEnds followed by CombatBegins in one frame: {events:?}"
                    );
                    if events
                        .iter()
                        .any(|ev| matches!(ev.kind, EventKind::Decided { .. }))
                    {
                        assert!(
                            !has_begin,
                            "MayNewCombat CombatEnds and CombatBegins merged: {events:?}"
                        );
                        let v = view.as_ref().expect("MayNewCombat cut carries TableView");
                        assert!(v.combat.is_none());
                        split_may_new_combat = true;
                    }
                }
            }
        }
        assert_eq!(combat_begins, 2, "expected Haven Hunting second combat");
        assert!(split_may_new_combat, "expected MayNewCombat CombatEnds cut");
        assert!(
            live1.iter().any(|o| matches!(
                &o.message,
                Message::Events { events, view: None }
                    if events.iter().any(|ev| matches!(ev.kind, EventKind::Decided { .. }))
                        && events.iter().any(|ev| matches!(ev.kind, EventKind::CombatEnds))
                        && events.iter().any(|ev| matches!(ev.kind, EventKind::CombatBegins { .. }))
            )),
            "views: decisions must keep MayNewCombat CombatEnds and CombatBegins unsplit"
        );
        assert_eq!(
            serde_json::to_value(&live1).unwrap(),
            serde_json::to_value(&live1_base).unwrap(),
            "views: decisions must stay identical across MayNewCombat"
        );

        // 2. Deferred blood hunt burn (Lay Low declined -> end_blood_hunt):
        //    ReferendumEnds occurs once before the save decision, and
        //    end_blood_hunt emits no spurious non-scene-end cut.
        let mut e2 = Engine::bare(2);
        e2.notes = Some(Vec::new());
        let diab = e2.add_minion(SeatId(0), find_card("\"Coach\" Tyrone Soros"), 3, false);
        let victim = e2.add_minion(SeatId(1), find_card("Anita Wainwright"), 0, true);
        let _prince = e2.add_minion(SeatId(1), find_card("Marcus Vitel"), 6, false);
        for (i, m) in e2.state.minions.iter_mut().enumerate() {
            m.copy = Untracked(CopyId(i as u16 + 1));
        }
        let lay_low = find_library("Lay Low");
        e2.state.seats[0].hand.put(lay_low, CopyId(300));
        e2.state.seats[0].library.put(filler, CopyId(301));
        e2.state.seats[1].library.put(filler, CopyId(302));

        let (mut g2, mut live_bh, _) = make_game(steps.clone(), decisions.clone(), e2);
        let mut save_dec = None;
        for _ in 0..100 {
            if g2.session.engine().state.turn > 1
                || g2.session.engine().phase() == zvtes::game::Phase::Influence
            {
                break;
            }
            let req = g2.session.request().cloned().expect("decision");
            let dec = g2.session.decision();
            let seat = req.seat.0;
            if g2.session.engine().state.hunt_burn.is_some() {
                save_dec = Some(dec);
            }
            let pick = req
                .options
                .iter()
                .position(|c| {
                    matches!(
                        c,
                        Choice::TakeAction {
                            minion,
                            action: ActionKind::Diablerie,
                            target: Some(t),
                        } if *minion == diab && *t == victim
                    )
                })
                .or_else(|| {
                    req.options
                        .iter()
                        .position(|c| matches!(c, Choice::CastVotes { favor: true, .. }))
                })
                .or_else(|| req.options.iter().position(|c| matches!(c, Choice::Pass)))
                .unwrap_or(0);
            let d = g2.handle_all(
                seat,
                In {
                    id: None,
                    command: Command::Answer {
                        decision: dec,
                        option: pick as u32,
                        card: None,
                    },
                },
            );
            live_bh.extend(d.get(&Recipient::Seat(0)).cloned().unwrap_or_default());
        }
        let save_dec = save_dec.expect("expected deferred hunt-burn save decision");

        let ref_ends: usize = live_bh
            .iter()
            .filter_map(|o| match &o.message {
                Message::Events { events, .. } => Some(
                    events
                        .iter()
                        .filter(|ev| matches!(ev.kind, EventKind::ReferendumEnds { .. }))
                        .count(),
                ),
                _ => None,
            })
            .sum();
        assert_eq!(ref_ends, 1, "ReferendumEnds must fire exactly once");

        // After passing the hunt-burn save, every Events { view: Some(_) }
        // frame without Decided/AutoPassed must carry an actual scene end.
        let save_idx = live_bh
            .iter()
            .position(|o| {
                matches!(
                    &o.message,
                    Message::Decision(d) if d.decision == save_dec
                )
            })
            .expect("hunt-burn save decision");
        for o in &live_bh[save_idx + 1..] {
            if let Message::Events {
                events,
                view: Some(_),
            } = &o.message
            {
                let has_decision = events.iter().any(|ev| {
                    matches!(
                        ev.kind,
                        EventKind::Decided { .. } | EventKind::AutoPassed { .. }
                    )
                });
                let has_scene_end = events.iter().any(|ev| {
                    matches!(
                        ev.kind,
                        EventKind::ActionEnds { .. }
                            | EventKind::CombatEnds
                            | EventKind::ReferendumEnds { .. }
                    )
                });
                assert!(
                    has_decision || has_scene_end,
                    "spurious non-scene-end cut after end_blood_hunt: {events:?}"
                );
            }
        }

        // 3. Voted non-deferred blood hunt during combat (Amaranth with a
        //    titled vampire polling so the referendum closes inside
        //    `choose_stepping`): Seat 0 (views: steps) cuts ReferendumEnds
        //    (referendum == None, combat == Some) before CombatEnds
        //    (combat == None, action == Some) before ActionEnds, while Seat 1
        //    (views: decisions) keeps Decided + ReferendumEnds + CombatEnds
        //    unsplit in one frame.
        let mut e3 = Engine::bare(2);
        e3.notes = Some(Vec::new());
        let hunter = e3.add_minion(SeatId(0), find_card("Beckett"), 4, false);
        let prey = e3.add_minion(SeatId(1), find_card("Anita Wainwright"), 0, false);
        let _voter = e3.add_minion(SeatId(1), find_card("Marcus Vitel"), 6, false);
        for (i, m) in e3.state.minions.iter_mut().enumerate() {
            m.copy = Untracked(CopyId(i as u16 + 1));
        }
        let amaranth = find_library("Amaranth");
        e3.state.seats[0].hand.put(amaranth, CopyId(400));
        e3.state.seats[0].library.put(filler, CopyId(401));
        e3.state.seats[1].library.put(filler, CopyId(402));

        let (mut g3, mut live_am, mut live_am1) = make_game(steps, decisions, e3);
        let mut played_amaranth = false;
        let mut voted_blood_hunt = false;
        for _ in 0..100 {
            if g3.session.engine().state.turn > 1
                || g3.session.engine().phase() == zvtes::game::Phase::Influence
            {
                break;
            }
            let req = g3.session.request().cloned().expect("decision");
            let dec = g3.session.decision();
            let seat = req.seat.0;
            let pick = req
                .options
                .iter()
                .position(|c| {
                    matches!(c, Choice::TakeAction { minion, action: ActionKind::Bleed, .. } if *minion == hunter)
                })
                .or_else(|| {
                    req.options
                        .iter()
                        .position(|c| matches!(c, Choice::DeclareBlock { minion } if *minion == prey))
                })
                .or_else(|| {
                    req.options
                        .iter()
                        .position(|c| matches!(c, Choice::Play { actor: Some(actor), .. } if *actor == hunter))
                        .inspect(|_| played_amaranth = true)
                })
                .or_else(|| {
                    req.options
                        .iter()
                        .position(|c| matches!(c, Choice::CastVotes { favor: false, .. }))
                        .inspect(|_| voted_blood_hunt = true)
                })
                .or_else(|| req.options.iter().position(|c| matches!(c, Choice::Pass)))
                .unwrap_or(0);
            let d = g3.handle_all(
                seat,
                In {
                    id: None,
                    command: Command::Answer {
                        decision: dec,
                        option: pick as u32,
                        card: None,
                    },
                },
            );
            live_am.extend(d.get(&Recipient::Seat(0)).cloned().unwrap_or_default());
            live_am1.extend(d.get(&Recipient::Seat(1)).cloned().unwrap_or_default());
        }
        assert!(played_amaranth, "expected Amaranth play in combat");
        assert!(voted_blood_hunt, "expected voted blood hunt polling");

        let ref_cut = live_am
            .iter()
            .position(|o| {
                matches!(
                    &o.message,
                    Message::Events { events, view: Some(v) }
                        if events.iter().any(|ev| matches!(ev.kind, EventKind::ReferendumEnds { .. }))
                            && !events.iter().any(|ev| matches!(ev.kind, EventKind::CombatEnds | EventKind::ActionEnds { .. }))
                            && v.referendum.is_none()
                            && v.combat.is_some()
                )
            })
            .expect("Amaranth blood hunt must cut ReferendumEnds before CombatEnds");
        let combat_cut = live_am
            .iter()
            .skip(ref_cut + 1)
            .position(|o| {
                matches!(
                    &o.message,
                    Message::Events { events, view: Some(v) }
                        if events.iter().any(|ev| matches!(ev.kind, EventKind::CombatEnds))
                            && !events.iter().any(|ev| matches!(ev.kind, EventKind::ActionEnds { .. }))
                            && v.combat.is_none()
                            && v.action.is_some()
                )
            })
            .map(|i| ref_cut + 1 + i)
            .expect("CombatEnds cut after Amaranth blood hunt");
        let action_cut = live_am
            .iter()
            .skip(combat_cut + 1)
            .position(|o| {
                matches!(
                    &o.message,
                    Message::Events { events, view: Some(v) }
                        if events.iter().any(|ev| matches!(ev.kind, EventKind::ActionEnds { .. }))
                            && v.action.is_none()
                )
            })
            .map(|i| combat_cut + 1 + i)
            .expect("ActionEnds cut after Amaranth combat");
        assert!(ref_cut < combat_cut && combat_cut < action_cut);
        assert!(
            live_am1.iter().any(|o| matches!(
                &o.message,
                Message::Events { events, view: None }
                    if events.iter().any(|ev| matches!(ev.kind, EventKind::ReferendumEnds { .. }))
                        && events.iter().any(|ev| matches!(ev.kind, EventKind::CombatEnds))
            )),
            "views: decisions must keep voted Amaranth ReferendumEnds and CombatEnds unsplit"
        );
    }

    #[test]
    fn resolved_hand_strikes_emit_no_spurious_no_strike_declaration() {
        use zvtes::copies::{CopyId, Untracked};
        use zvtes::decision::{ActionKind, Choice};
        use zvtes::ids::SeatId;
        use zvtes::state::{find_card, find_library};
        use zvtes_api::{
            Command, DeckList, EventKind, GameSpec, In, Message, Player, SeatSpec, Settings,
        };

        let decks = crate::catalog();
        let make_game = |engine: zvtes::game::Engine| {
            let spec = GameSpec {
                seed: Some(zvtes_api::format_seed(42)),
                client: None,
                time_limit: None,
                spectator_delay: None,
                bot_pool: None,
                seats: (0..4)
                    .map(|i| SeatSpec {
                        name: format!("H{i}"),
                        deck: DeckList::from(decks[i].1.clone()),
                        player: Player::Human {
                            settings: Settings::default(),
                        },
                    })
                    .collect(),
            };
            let mut g = Game::new("no-strike-bug".into(), spec, &NoBots, Box::new(SystemClock))
                .expect("game");
            *g.session.engine_mut() = engine;
            let mut evs = Vec::new();
            for seat in 0..4u8 {
                let d = g.handle_all(
                    seat,
                    In {
                        id: None,
                        command: Command::Join {
                            token: None,
                            after: None,
                        },
                    },
                );
                for o in d.get(&Recipient::Seat(0)).into_iter().flatten() {
                    if let Message::Events { events, .. } = &o.message {
                        evs.extend(events.clone());
                    }
                }
            }
            (g, evs)
        };

        let mut e = zvtes::game::Engine::bare(4);
        e.notes = Some(Vec::new());
        let a = e.add_minion(SeatId(0), find_card("Theo Bell"), 6, false);
        let c = e.add_minion(SeatId(0), find_card("Beckett"), 6, false);
        let b = e.add_minion(SeatId(1), find_card("Hardestadt"), 11, false);
        let d_vamp = e.add_minion(SeatId(1), find_card("Stanislava"), 11, false);
        for (i, m) in e.state.minions.iter_mut().enumerate() {
            m.copy = Untracked(CopyId(i as u16 + 1));
        }
        let skin = find_library("Skin of Rock");
        let dodge = find_library("Dodge");
        let filler = find_library("Bum's Rush");
        e.state.seats[1].hand.put(skin, CopyId(200));
        e.state.seats[1].hand.put(dodge, CopyId(204));
        e.state.seats[1].hand.put(skin, CopyId(203));
        e.state.seats[1].hand.put(dodge, CopyId(205));
        e.state.seats[0].library.put(filler, CopyId(201));
        e.state.seats[1].library.put(filler, CopyId(202));

        let (mut g, mut all_events) = make_game(e);
        let mut strikes_count = 0usize;
        let mut declared_first = 0usize;
        let mut declared_second = 0usize;
        for _ in 0..140 {
            if g.session.engine().state.turn > 1
                || g.session.engine().phase() == zvtes::game::Phase::Influence
            {
                break;
            }
            let req = g.session.request().cloned().expect("decision");
            let dec = g.session.decision();
            let seat = req.seat.0;
            let pick = req
                .options
                .iter()
                .position(|ch| {
                    matches!(ch, Choice::TakeAction { minion, action: ActionKind::Bleed, .. } if *minion == a || *minion == c)
                })
                .or_else(|| {
                    req.options.iter().position(|ch| {
                        matches!(ch, Choice::DeclareBlock { minion } if *minion == b || *minion == d_vamp)
                    })
                })
                .or_else(|| req.options.iter().position(|ch| matches!(ch, Choice::HandStrike)))
                .or_else(|| req.options.iter().position(|ch| matches!(ch, Choice::Pass)))
                .unwrap_or(0);
            let d = g.handle_all(
                seat,
                In {
                    id: None,
                    command: Command::Answer {
                        decision: dec,
                        option: pick as u32,
                        card: None,
                    },
                },
            );
            for o in d.get(&Recipient::Seat(0)).into_iter().flatten() {
                if let Message::Events { events, .. } = &o.message {
                    for ev in events {
                        if matches!(ev.kind, EventKind::Strikes { .. }) {
                            strikes_count += 1;
                        } else if matches!(
                            ev.kind,
                            EventKind::StrikeDeclared {
                                strike: Some(_),
                                ..
                            }
                        ) {
                            if strikes_count == 0 {
                                declared_first += 1;
                            } else {
                                declared_second += 1;
                            }
                        }
                        all_events.push(ev.clone());
                    }
                }
            }
        }
        assert_eq!(strikes_count, 2, "expected two resolved combats");
        assert!(declared_first >= 1, "first combat must emit StrikeDeclared");
        assert_eq!(
            declared_second, declared_first,
            "second combat must still emit StrikeDeclared after first combat resolved"
        );
        assert!(
            !all_events
                .iter()
                .any(|ev| matches!(ev.kind, EventKind::StrikeDeclared { strike: None, .. })),
            "must not emit spurious post-resolution StrikeDeclared(None): {all_events:?}"
        );
    }

    #[test]
    fn minion_view_and_in_play_expose_recruited_mode_and_live_base_stats() {
        use zvtes::copies::{CopyId, Untracked};
        use zvtes::decision::Choice;
        use zvtes::ids::SeatId;
        use zvtes::state::{find_card, find_library};
        use zvtes_api::{
            Command, DeckList, EventKind, GameSpec, In, Message, Player, SeatSpec, Settings,
        };

        let decks = crate::catalog();
        let mut e = zvtes::game::Engine::bare(4);
        e.notes = Some(Vec::new());
        let beckett = e.add_minion(SeatId(0), find_card("Beckett"), 6, false);
        let ally2 = e.add_minion(SeatId(0), find_card("Stanislava"), 11, false);
        let _extra = e.add_minion(SeatId(0), find_card("Enkidu, The Noah"), 11, false);
        for (i, m) in e.state.minions.iter_mut().enumerate() {
            m.copy = Untracked(CopyId(i as u16 + 1));
        }
        let stray = find_library("Underbridge Stray");
        let raven = find_library("Raven Spy");
        let filler = find_library("Bum's Rush");
        e.state.seats[0].hand.put(stray, CopyId(300));
        e.state.seats[0].hand.put(stray, CopyId(301));
        e.state.seats[0].hand.put(raven, CopyId(302));
        for k in 0..6u16 {
            e.state.seats[0].library.put(filler, CopyId(310 + k));
        }
        for (s, seat) in e.state.seats.iter_mut().enumerate().skip(1) {
            seat.library.put(filler, CopyId(320 + s as u16));
        }
        let stray_id = zvtes::library::LIBRARY[stray as usize].id;
        let raven_id = zvtes::library::LIBRARY[raven as usize].id;

        let spec = GameSpec {
            seed: Some(zvtes_api::format_seed(42)),
            client: None,
            time_limit: None,
            spectator_delay: None,
            bot_pool: None,
            seats: (0..4)
                .map(|i| SeatSpec {
                    name: format!("H{i}"),
                    deck: DeckList::from(decks[i].1.clone()),
                    player: Player::Human {
                        settings: Settings::default(),
                    },
                })
                .collect(),
        };
        let mut g = Game::new(
            "ally-retainer-mode".into(),
            spec,
            &NoBots,
            Box::new(SystemClock),
        )
        .expect("game");
        *g.session.engine_mut() = e;
        for seat in 0..4u8 {
            g.handle_all(
                seat,
                In {
                    id: None,
                    command: Command::Join {
                        token: None,
                        after: None,
                    },
                },
            );
        }
        let mut recruited_sup = false;
        let mut recruited_inf = false;
        let mut employed_sup = false;
        let mut entered_modes = Vec::new();
        let mut last_view = None;
        for _ in 0..120 {
            if recruited_sup
                && recruited_inf
                && employed_sup
                && g.session.engine().action().is_none()
            {
                break;
            }
            let req = g.session.request().cloned().expect("decision");
            let dec = g.session.decision();
            let seat = req.seat.0;
            let pick = req
                .options
                .iter()
                .position(|c| {
                    !recruited_sup
                        && matches!(*c, Choice::Play { card, mode: 1, actor: Some(m), .. }
                            if m == beckett && g.session.engine().playable_card(SeatId(0), card) == stray)
                })
                .inspect(|_| recruited_sup = true)
                .or_else(|| {
                    req.options
                        .iter()
                        .position(|c| {
                            recruited_sup
                                && !recruited_inf
                                && matches!(*c, Choice::Play { card, mode: 0, actor: Some(m), .. }
                                    if m == ally2 && g.session.engine().playable_card(SeatId(0), card) == stray)
                        })
                        .inspect(|_| recruited_inf = true)
                })
                .or_else(|| {
                    req.options
                        .iter()
                        .position(|c| {
                            recruited_sup
                                && recruited_inf
                                && !employed_sup
                                && matches!(*c, Choice::Play { card, mode: 1, .. }
                                    if g.session.engine().playable_card(SeatId(0), card) == raven)
                        })
                        .inspect(|_| employed_sup = true)
                })
                .or_else(|| req.options.iter().position(|c| matches!(c, Choice::Pass)))
                .unwrap_or(0);
            let d = g.handle_all(
                seat,
                In {
                    id: None,
                    command: Command::Answer {
                        decision: dec,
                        option: pick as u32,
                        card: None,
                    },
                },
            );
            for o in d.get(&Recipient::Seat(0)).into_iter().flatten() {
                match &o.message {
                    Message::Decision(dec) => last_view = Some(dec.view.clone()),
                    Message::Events { events, view } => {
                        if let Some(v) = view {
                            last_view = Some(v.clone());
                        }
                        for ev in events {
                            if let EventKind::EntersPlay { card, mode, .. } = &ev.kind {
                                if let (Some(id), Some(md)) = (card.id, mode) {
                                    entered_modes.push((id, md.line));
                                }
                            }
                        }
                    }
                    _ => {}
                }
            }
        }
        assert!(recruited_sup && recruited_inf && employed_sup);
        let view = last_view.expect("wire view after recruit/employ");
        let seat0 = &view.seats[0];
        let strays: Vec<_> = seat0
            .ready
            .iter()
            .filter(|m| m.card.id == Some(stray_id))
            .collect();
        assert_eq!(strays.len(), 2);
        let sup_stray = strays
            .iter()
            .find(|m| m.mode.as_ref().is_some_and(|md| md.line == 1))
            .expect("[ANI] Underbridge Stray");
        assert_eq!(sup_stray.blood, 2);
        assert_eq!(sup_stray.strength, Some(1));
        assert_eq!(sup_stray.bleed, None);
        assert!(sup_stray.mode.as_ref().unwrap().disciplines[0].superior);
        let inf_stray = strays
            .iter()
            .find(|m| m.mode.as_ref().is_some_and(|md| md.line == 0))
            .expect("[ani] Underbridge Stray");
        assert_eq!(inf_stray.blood, 1);
        assert_eq!(inf_stray.strength, None);
        assert_eq!(inf_stray.bleed, None);
        assert!(!inf_stray.mode.as_ref().unwrap().disciplines[0].superior);
        let raven_card = seat0
            .ready
            .iter()
            .flat_map(|m| &m.cards)
            .find(|c| c.card.id == Some(raven_id))
            .expect("[ANI] Raven Spy in play");
        assert_eq!(raven_card.mode.as_ref().map(|md| md.line), Some(1));
        assert!(entered_modes.contains(&(stray_id, 1)));
        assert!(entered_modes.contains(&(stray_id, 0)));
        assert!(entered_modes.contains(&(raven_id, 1)));
    }

    fn custom_text_game(
        id: &str,
        names: &[&str],
        views: zvtes_api::spec::Views,
        engine: zvtes::game::Engine,
    ) -> Game {
        let decks = crate::deck::catalog();
        let spec = GameSpec {
            seed: Some(zvtes_api::format_seed(42)),
            client: None,
            time_limit: None,
            spectator_delay: None,
            bot_pool: None,
            seats: names
                .iter()
                .enumerate()
                .map(|(i, name)| SeatSpec {
                    name: (*name).into(),
                    deck: zvtes_api::DeckList::from(decks[i % decks.len()].1.clone()),
                    player: Player::Human {
                        settings: Settings {
                            views,
                            text: true,
                            ..Settings::default()
                        },
                    },
                })
                .collect(),
        };
        let mut g = Game::new(id.into(), spec, &NoBots, Box::new(SystemClock)).expect("game");
        *g.session.engine_mut() = engine;
        for seat in 0..names.len() as u8 {
            g.handle_all(
                seat,
                In {
                    id: None,
                    command: Command::Join {
                        token: None,
                        after: None,
                    },
                },
            );
        }
        g
    }

    fn plain_vampire(cap: u8) -> u16 {
        (0..zvtes::crypt::CRYPT.len() as u16)
            .find(|&i| {
                let c = &zvtes::crypt::CRYPT[i as usize];
                c.capacity == cap && !c.imbued && zvtes::cards::vampire(i).is_none()
            })
            .expect("plain vampire")
    }

    fn seat0_events(d: &Delivery) -> Vec<Event> {
        d.get(&Recipient::Seat(0))
            .into_iter()
            .flatten()
            .filter_map(|o| match &o.message {
                Message::Events { events, .. } => Some(events.iter().cloned()),
                _ => None,
            })
            .flatten()
            .collect()
    }

    #[test]
    fn take_from_ally_and_retainer_searches_narrate_pool_enters_and_oust() {
        use zvtes::copies::CopyId;
        use zvtes::decision::Zone as EngineZone;
        use zvtes::game::Engine;
        use zvtes::ids::SeatId;
        use zvtes::state::{find_card, find_library, CardInPlay};
        use zvtes_api::ids::MinionKind;

        let summon = find_library("Summoning, The");
        let carlton = find_library("Carlton Van Wyk");
        let carlton_id = zvtes::library::LIBRARY[carlton as usize].id;
        let filler = find_library("Blood Doll");
        let arika = find_card("Arika");
        let plain4 = plain_vampire(4);

        let mut e = Engine::bare(3);
        e.notes = Some(Vec::new());
        let a = e.add_minion(SeatId(0), arika, 11, false);
        let b = e.add_minion(SeatId(1), plain4, 4, false);
        let c = e.add_minion(SeatId(2), plain4, 4, false);
        for (i, m) in [a, b, c].into_iter().enumerate() {
            e.state.minions[m.index()].copy = zvtes::copies::Untracked(CopyId(10 + i as u16));
        }
        e.state.seats[0].pool = 2;
        e.state.seats[0].hand.put(summon, CopyId(100));
        for k in 0..6u16 {
            e.state.seats[0].hand.put(filler, CopyId(120 + k));
        }
        e.state.seats[0].library.put(carlton, CopyId(101));
        e.state.seats[0].library.put(filler, CopyId(102));
        for (s, seat) in e.state.seats.iter_mut().enumerate().skip(1) {
            seat.library.put(filler, CopyId(110 + s as u16));
        }

        let mut g = custom_text_game(
            "take-from-ally",
            &["Ann", "Ben", "Cal"],
            zvtes_api::spec::Views::Decisions,
            e,
        );
        let mut played = false;
        let mut took = false;
        let mut events = Vec::new();
        for _ in 0..40 {
            if g.is_over() || took {
                break;
            }
            let Some(req) = g.session.request().cloned() else {
                break;
            };
            let dec = g.session.decision();
            let seat = req.seat.0;
            let pick = req
                .options
                .iter()
                .position(|o| {
                    !played
                        && matches!(*o, Choice::Play { card, mode: 1, .. }
                            if g.session.engine().playable_card(SeatId(0), card) == summon)
                })
                .inspect(|_| played = true)
                .or_else(|| {
                    req.options
                        .iter()
                        .position(|o| {
                            matches!(
                                *o,
                                Choice::TakeFrom {
                                    zone: EngineZone::Library,
                                    card
                                } if card == carlton
                            )
                        })
                        .inspect(|_| took = true)
                })
                .or_else(|| req.options.iter().position(|o| *o == Choice::Pass))
                .unwrap_or(0);
            let d = g.handle_all(
                seat,
                In {
                    id: None,
                    command: Command::Answer {
                        decision: dec,
                        option: pick as u32,
                        card: None,
                    },
                },
            );
            events.extend(seat0_events(&d));
        }
        assert!(
            played && took,
            "played Summoning and took Carlton via TakeFrom"
        );
        assert!(
            events.iter().any(|ev| {
                matches!(
                    ev.kind,
                    EventKind::Pool {
                        seat: 0,
                        delta: -2,
                        ..
                    }
                ) && ev.text.as_deref().is_some_and(|t| t.contains("−2 pool"))
            }),
            "ally search pool cost narrated: {events:?}"
        );
        assert!(
            events.iter().any(|ev| {
                matches!(
                    &ev.kind,
                    EventKind::EntersPlay {
                        card,
                        minion: Some(MinionKind::Ally),
                        ..
                    } if card.id == Some(carlton_id)
                ) && ev
                    .text
                    .as_deref()
                    .is_some_and(|t| t.contains("Carlton Van Wyk comes into play"))
            }),
            "ally search minion-enters narrated: {events:?}"
        );
        assert!(
            events.iter().any(|ev| {
                matches!(ev.kind, EventKind::Ousted { seat: 0 })
                    && ev.text.as_deref() == Some("Ann is ousted")
            }),
            "ally search lethal oust narrated: {events:?}"
        );

        let trophy = find_library("Trophy: Retainers");
        let ghoul = find_library("Ghoul Retainer");
        let ghoul_id = zvtes::library::LIBRARY[ghoul as usize].id;
        let mut e2 = Engine::bare(3);
        e2.notes = Some(Vec::new());
        let a2 = e2.add_minion(SeatId(0), arika, 11, false);
        let b2 = e2.add_minion(SeatId(1), plain4, 4, false);
        let c2 = e2.add_minion(SeatId(2), plain4, 4, false);
        for (i, m) in [a2, b2, c2].into_iter().enumerate() {
            e2.state.minions[m.index()].copy = zvtes::copies::Untracked(CopyId(20 + i as u16));
        }
        let mut card_in_play = CardInPlay::new(trophy, SeatId(0), Some(a2), 0);
        card_in_play.copy = zvtes::copies::Untracked(CopyId(200));
        e2.state.cards.push(card_in_play);
        for k in 0..7u16 {
            e2.state.seats[0].hand.put(filler, CopyId(220 + k));
        }
        e2.state.seats[0].library.put(ghoul, CopyId(201));
        e2.state.seats[0].library.put(filler, CopyId(202));
        for (s, seat) in e2.state.seats.iter_mut().enumerate().skip(1) {
            seat.library.put(filler, CopyId(210 + s as u16));
        }
        e2.state.active = SeatId(2);

        let mut g2 = custom_text_game(
            "take-from-retainer",
            &["Ann", "Ben", "Cal"],
            zvtes_api::spec::Views::Decisions,
            e2,
        );
        let mut used = false;
        let mut took_retainer = false;
        let mut events2 = Vec::new();
        for _ in 0..30 {
            if g2.is_over() || took_retainer {
                break;
            }
            let Some(req) = g2.session.request().cloned() else {
                break;
            };
            let dec = g2.session.decision();
            let seat = req.seat.0;
            let pick = req
                .options
                .iter()
                .position(|o| !used && matches!(*o, Choice::UseAbility { .. }))
                .inspect(|_| used = true)
                .or_else(|| {
                    req.options
                        .iter()
                        .position(|o| {
                            matches!(
                                *o,
                                Choice::TakeFrom {
                                    zone: EngineZone::Library,
                                    card
                                } if card == ghoul
                            )
                        })
                        .inspect(|_| took_retainer = true)
                })
                .or_else(|| req.options.iter().position(|o| *o == Choice::Pass))
                .unwrap_or(0);
            let d = g2.handle_all(
                seat,
                In {
                    id: None,
                    command: Command::Answer {
                        decision: dec,
                        option: pick as u32,
                        card: None,
                    },
                },
            );
            events2.extend(seat0_events(&d));
        }
        assert!(
            used && took_retainer,
            "used Trophy: Retainers and took Ghoul Retainer"
        );
        assert!(
            events2.iter().any(|ev| {
                matches!(
                    ev.kind,
                    EventKind::Pool {
                        seat: 0,
                        delta: -2,
                        ..
                    }
                ) && ev.text.as_deref().is_some_and(|t| t.contains("−2 pool"))
            }),
            "retainer search pool cost narrated: {events2:?}"
        );
        assert!(
            events2.iter().any(|ev| {
                matches!(
                    &ev.kind,
                    EventKind::EntersPlay {
                        card,
                        minion: None,
                        ..
                    } if card.id == Some(ghoul_id)
                ) && ev
                    .text
                    .as_deref()
                    .is_some_and(|t| t.contains("Ghoul Retainer comes into play"))
            }),
            "retainer search enters-play narrated: {events2:?}"
        );

        let smith = find_library("Magic of the Smith");
        let bike = find_library("Sport Bike");
        let bike_id = zvtes::library::LIBRARY[bike as usize].id;
        let mut e3 = Engine::bare(3);
        e3.notes = Some(Vec::new());
        let a3 = e3.add_minion(SeatId(0), plain4, 4, false);
        e3.state.minions[a3.index()].gained_levels.push("tha");
        let b3 = e3.add_minion(SeatId(1), plain4, 4, false);
        let c3 = e3.add_minion(SeatId(2), plain4, 4, false);
        for (i, m) in [a3, b3, c3].into_iter().enumerate() {
            e3.state.minions[m.index()].copy = zvtes::copies::Untracked(CopyId(30 + i as u16));
        }
        e3.state.seats[0].hand.put(smith, CopyId(300));
        for k in 0..6u16 {
            e3.state.seats[0].hand.put(filler, CopyId(320 + k));
        }
        e3.state.seats[0].library.put(bike, CopyId(301));
        e3.state.seats[0].library.put(filler, CopyId(302));
        for (s, seat) in e3.state.seats.iter_mut().enumerate().skip(1) {
            seat.library.put(filler, CopyId(310 + s as u16));
        }

        let mut g3 = custom_text_game(
            "find-equip",
            &["Ann", "Ben", "Cal"],
            zvtes_api::spec::Views::Decisions,
            e3,
        );
        let mut played_smith = false;
        let mut found_bike = false;
        let mut events3 = Vec::new();
        for _ in 0..40 {
            if g3.is_over() || found_bike {
                break;
            }
            let Some(req) = g3.session.request().cloned() else {
                break;
            };
            let dec = g3.session.decision();
            let seat = req.seat.0;
            let pick = req
                .options
                .iter()
                .position(|o| {
                    !played_smith
                        && matches!(*o, Choice::Play { card, mode: 0, .. }
                            if g3.session.engine().playable_card(SeatId(0), card) == smith)
                })
                .inspect(|_| played_smith = true)
                .or_else(|| {
                    req.options
                        .iter()
                        .position(|o| *o == Choice::FindCard(bike))
                        .inspect(|_| found_bike = true)
                })
                .or_else(|| req.options.iter().position(|o| *o == Choice::Pass))
                .unwrap_or(0);
            let d = g3.handle_all(
                seat,
                In {
                    id: None,
                    command: Command::Answer {
                        decision: dec,
                        option: pick as u32,
                        card: None,
                    },
                },
            );
            events3.extend(seat0_events(&d));
        }
        assert!(
            played_smith && found_bike,
            "played Magic of the Smith and found Sport Bike"
        );
        assert!(
            events3.iter().any(|ev| {
                matches!(
                    ev.kind,
                    EventKind::Pool {
                        seat: 0,
                        delta: -1,
                        ..
                    }
                ) && ev.text.as_deref().is_some_and(|t| t.contains("−1 pool"))
            }),
            "equipment search pool cost narrated: {events3:?}"
        );
        assert!(
            events3.iter().any(|ev| {
                matches!(
                    &ev.kind,
                    EventKind::EntersPlay {
                        card,
                        minion: None,
                        ..
                    } if card.id == Some(bike_id)
                ) && ev
                    .text
                    .as_deref()
                    .is_some_and(|t| t.contains("Sport Bike comes into play"))
            }),
            "equipment search enters-play narrated: {events3:?}"
        );
    }

    #[test]
    fn referendum_choose_and_shortfall_narrate_pool_and_oust() {
        use zvtes::copies::CopyId;
        use zvtes::decision::WindowLabel;
        use zvtes::game::Engine;
        use zvtes::ids::SeatId;
        use zvtes::state::{find_card, find_library};

        let arika = find_card("Arika");
        let plain4 = plain_vampire(4);
        let filler = find_library("Blood Doll");

        {
            let reins = find_library("Reins of Power");
            let mut e = Engine::bare(3);
            e.notes = Some(Vec::new());
            let a = e.add_minion(SeatId(0), arika, 11, false);
            let b = e.add_minion(SeatId(1), plain4, 4, false);
            let c = e.add_minion(SeatId(2), plain4, 4, false);
            for (i, m) in [a, b, c].into_iter().enumerate() {
                e.state.minions[m.index()].copy = zvtes::copies::Untracked(CopyId(10 + i as u16));
            }
            e.state.seats[1].pool = 3;
            e.state.seats[0].hand.put(reins, CopyId(100));
            for (s, seat) in e.state.seats.iter_mut().enumerate() {
                seat.library.put(filler, CopyId(110 + s as u16));
            }

            let mut g = custom_text_game(
                "reins-choose",
                &["Ann", "Ben", "Cal"],
                zvtes_api::spec::Views::Decisions,
                e,
            );
            let mut played = false;
            let mut choices = 0usize;
            let mut events = Vec::new();
            for _ in 0..50 {
                if g.is_over() || choices == 3 && g.session.engine().referendum().is_none() {
                    break;
                }
                let Some(req) = g.session.request().cloned() else {
                    break;
                };
                let dec = g.session.decision();
                let seat = req.seat.0;
                let pick = req
                    .options
                    .iter()
                    .position(|o| {
                        !played
                            && matches!(*o, Choice::Play { card, .. }
                                if g.session.engine().playable_card(SeatId(0), card) == reins)
                    })
                    .inspect(|_| played = true)
                    .or_else(|| {
                        req.options
                            .iter()
                            .position(|o| matches!(*o, Choice::CastVotes { favor: true, .. }))
                    })
                    .or_else(|| {
                        (req.window == WindowLabel::ReferendumTerms)
                            .then(|| {
                                req.options
                                    .iter()
                                    .position(|o| matches!(*o, Choice::ChooseMinion(_)))
                            })
                            .flatten()
                            .inspect(|_| choices += 1)
                    })
                    .or_else(|| req.options.iter().position(|o| *o == Choice::Pass))
                    .unwrap_or(0);
                let d = g.handle_all(
                    seat,
                    In {
                        id: None,
                        command: Command::Answer {
                            decision: dec,
                            option: pick as u32,
                            card: None,
                        },
                    },
                );
                events.extend(seat0_events(&d));
            }
            assert!(
                played && choices == 3,
                "Reins of Power resolved via ChooseMinion"
            );
            assert!(
                events.iter().any(|ev| {
                    matches!(ev.kind, EventKind::Pool { seat: 1, delta, .. } if delta < 0)
                        && ev.text.as_deref().is_some_and(|t| t.contains("Ben:"))
                }),
                "Reins of Power pool burn narrated: {events:?}"
            );
            assert!(
                events.iter().any(|ev| {
                    matches!(ev.kind, EventKind::Ousted { seat: 1 })
                        && ev.text.as_deref() == Some("Ben is ousted")
                }),
                "Reins of Power oust narrated: {events:?}"
            );
        }

        {
            let ancient = find_library("Ancient Influence");
            let mut e = Engine::bare(3);
            e.notes = Some(Vec::new());
            let a = e.add_minion(SeatId(0), arika, 11, false);
            let b = e.add_minion(SeatId(1), plain4, 4, false);
            let c = e.add_minion(SeatId(2), plain4, 4, false);
            for (i, m) in [a, b, c].into_iter().enumerate() {
                e.state.minions[m.index()].copy = zvtes::copies::Untracked(CopyId(20 + i as u16));
            }
            e.state.seats[1].pool = 1;
            e.state.seats[0].hand.put(ancient, CopyId(200));
            for (s, seat) in e.state.seats.iter_mut().enumerate() {
                seat.library.put(filler, CopyId(210 + s as u16));
            }

            let mut g = custom_text_game(
                "ancient-choose",
                &["Ann", "Ben", "Cal"],
                zvtes_api::spec::Views::Decisions,
                e,
            );
            let mut played = false;
            let mut final_pass = false;
            let mut events = Vec::new();
            for _ in 0..50 {
                if g.is_over() || final_pass && g.session.engine().referendum().is_none() {
                    break;
                }
                let Some(req) = g.session.request().cloned() else {
                    break;
                };
                let dec = g.session.decision();
                let seat = req.seat.0;
                let pick = req
                    .options
                    .iter()
                    .position(|o| {
                        !played
                            && matches!(*o, Choice::Play { card, .. }
                                if g.session.engine().playable_card(SeatId(0), card) == ancient)
                    })
                    .inspect(|_| played = true)
                    .or_else(|| {
                        req.options
                            .iter()
                            .position(|o| matches!(*o, Choice::CastVotes { favor: true, .. }))
                    })
                    .or_else(|| {
                        if req.window == WindowLabel::ReferendumTerms && seat < 2 {
                            req.options
                                .iter()
                                .position(|o| matches!(*o, Choice::ChooseMinion(_)))
                        } else if req.window == WindowLabel::ReferendumTerms && seat == 2 {
                            final_pass = true;
                            req.options.iter().position(|o| *o == Choice::Pass)
                        } else {
                            None
                        }
                    })
                    .or_else(|| req.options.iter().position(|o| *o == Choice::Pass))
                    .unwrap_or(0);
                let d = g.handle_all(
                    seat,
                    In {
                        id: None,
                        command: Command::Answer {
                            decision: dec,
                            option: pick as u32,
                            card: None,
                        },
                    },
                );
                events.extend(seat0_events(&d));
            }
            assert!(
                played && final_pass,
                "Ancient Influence resolved via final Pass"
            );
            assert!(
                events.iter().any(|ev| {
                    matches!(
                        ev.kind,
                        EventKind::Pool {
                            seat: 0,
                            delta: 6,
                            ..
                        }
                    ) && ev
                        .text
                        .as_deref()
                        .is_some_and(|t| t.contains("Ann: +6 pool"))
                }),
                "Ancient Influence pool gain narrated: {events:?}"
            );
            assert!(
                events.iter().any(|ev| {
                    matches!(ev.kind, EventKind::Ousted { seat: 1 })
                        && ev.text.as_deref() == Some("Ben is ousted")
                }),
                "Ancient Influence oust narrated: {events:?}"
            );
        }

        {
            let queen_anne = find_card("Queen Anne");
            let parity = find_library("Parity Shift");
            let pressure = find_library("Business Pressure");
            let mut e = Engine::bare(3);
            e.notes = Some(Vec::new());
            let a = e.add_minion(SeatId(0), queen_anne, 10, false);
            let b = e.add_minion(SeatId(1), plain4, 4, false);
            let c = e.add_minion(SeatId(2), plain4, 4, false);
            for (i, m) in [a, b, c].into_iter().enumerate() {
                e.state.minions[m.index()].copy = zvtes::copies::Untracked(CopyId(30 + i as u16));
            }
            e.state.seats[0].pool = 2;
            e.state.seats[1].pool = 3;
            e.state.seats[2].pool = 5;
            e.state.seats[0].hand.put(parity, CopyId(300));
            e.state.seats[0].hand.put(pressure, CopyId(301));
            for (s, seat) in e.state.seats.iter_mut().enumerate() {
                seat.library.put(filler, CopyId(310 + s as u16));
            }

            let mut g = custom_text_game(
                "parity-shortfall",
                &["Ann", "Ben", "Cal"],
                zvtes_api::spec::Views::Decisions,
                e,
            );
            let mut played_parity = false;
            let mut played_pressure = false;
            let mut ben_burned = false;
            let mut saw_shortfall = false;
            let mut events = Vec::new();
            for _ in 0..60 {
                if g.is_over() || saw_shortfall && g.session.engine().referendum().is_none() {
                    break;
                }
                let Some(req) = g.session.request().cloned() else {
                    break;
                };
                let dec = g.session.decision();
                let seat = req.seat.0;
                let in_shortfall = g.session.engine().referendum().is_some_and(|r| {
                    matches!(r.step, zvtes::referendum::RefStep::Shortfall { .. })
                });
                let in_pressure = g
                    .session
                    .engine()
                    .referendum()
                    .is_some_and(|r| r.pressure.is_some());
                let pick = req
                    .options
                    .iter()
                    .position(|o| {
                        !played_parity
                            && matches!(*o, Choice::Play { card, .. }
                                if g.session.engine().playable_card(SeatId(0), card) == parity)
                    })
                    .inspect(|_| played_parity = true)
                    .or_else(|| {
                        (req.window == WindowLabel::ReferendumTerms)
                            .then(|| {
                                req.options
                                    .iter()
                                    .position(|o| *o == Choice::ChooseSeat(SeatId(1)))
                            })
                            .flatten()
                    })
                    .or_else(|| {
                        (!in_shortfall && req.window == WindowLabel::ReferendumTerms)
                            .then(|| {
                                req.options.iter().position(|o| {
                                    *o == Choice::AllocateTo {
                                        seat: SeatId(0),
                                        n: 2,
                                    }
                                })
                            })
                            .flatten()
                    })
                    .or_else(|| {
                        (in_shortfall && req.window == WindowLabel::ReferendumTerms)
                            .then(|| {
                                saw_shortfall = true;
                                req.options.iter().position(|o| {
                                    *o == Choice::AllocateTo {
                                        seat: SeatId(0),
                                        n: 1,
                                    }
                                })
                            })
                            .flatten()
                    })
                    .or_else(|| {
                        (!played_pressure && req.window == WindowLabel::ReferendumPolling && seat == 0)
                            .then(|| {
                                req.options.iter().position(|o| {
                                    matches!(*o, Choice::Play { card, mode: 1, .. }
                                        if g.session.engine().playable_card(SeatId(0), card) == pressure)
                                })
                            })
                            .flatten()
                            .inspect(|_| played_pressure = true)
                    })
                    .or_else(|| {
                        (in_pressure && !ben_burned && seat == 1)
                            .then(|| {
                                req.options
                                    .iter()
                                    .position(|o| *o == Choice::CastCardVote { favor: false })
                            })
                            .flatten()
                            .inspect(|_| ben_burned = true)
                    })
                    .or_else(|| {
                        (!in_pressure && seat == 0 && req.window == WindowLabel::ReferendumPolling)
                            .then(|| {
                                req.options.iter().position(|o| {
                                    matches!(
                                        *o,
                                        Choice::CastVotes { favor: true, .. }
                                            | Choice::CastCardVote { favor: true }
                                    )
                                })
                            })
                            .flatten()
                    })
                    .or_else(|| req.options.iter().position(|o| *o == Choice::Pass))
                    .unwrap_or(0);
                let d = g.handle_all(
                    seat,
                    In {
                        id: None,
                        command: Command::Answer {
                            decision: dec,
                            option: pick as u32,
                            card: None,
                        },
                    },
                );
                events.extend(seat0_events(&d));
            }
            assert!(
                played_parity && played_pressure && ben_burned && saw_shortfall,
                "Parity Shift reached RefStep::Shortfall"
            );
            assert!(
                events.iter().any(|ev| {
                    matches!(
                        ev.kind,
                        EventKind::Pool {
                            seat: 1,
                            delta: -2,
                            ..
                        }
                    ) && ev
                        .text
                        .as_deref()
                        .is_some_and(|t| t.contains("Ben: −2 pool"))
                }),
                "Shortfall pool burn narrated: {events:?}"
            );
            assert!(
                events.iter().any(|ev| {
                    matches!(ev.kind, EventKind::Ousted { seat: 1 })
                        && ev.text.as_deref() == Some("Ben is ousted")
                }),
                "Shortfall oust narrated: {events:?}"
            );
        }
    }

    #[test]
    fn command_allocate_refreshes_viewer_state_between_steps() {
        use zvtes::copies::CopyId;
        use zvtes::decision::WindowLabel;
        use zvtes::game::Engine;
        use zvtes::ids::SeatId;
        use zvtes::state::{find_card, find_library};
        use zvtes_api::spec::Views;

        let arika = find_card("Arika");
        let plain4 = plain_vampire(4);
        let krc = find_library("Kine Resources Contested");
        let filler = find_library("Blood Doll");

        for views in [Views::Decisions, Views::Steps] {
            let mut e = Engine::bare(4);
            e.notes = Some(Vec::new());
            for (s, card) in [arika, plain4, plain4, plain4].into_iter().enumerate() {
                let m = e.add_minion(SeatId(s as u8), card, if s == 0 { 11 } else { 4 }, false);
                e.state.minions[m.index()].copy = zvtes::copies::Untracked(CopyId(10 + s as u16));
                e.state.seats[s].library.put(filler, CopyId(110 + s as u16));
            }
            e.state.seats[0].hand.put(krc, CopyId(100));

            let mut g = custom_text_game("alloc-steps", &["Ann", "Ben", "Cal", "Dan"], views, e);
            let mut played = false;
            let mut alloc_texts = Vec::new();
            for _ in 0..40 {
                let Some(req) = g.session.request().cloned() else {
                    break;
                };
                let dec = g.session.decision();
                let seat = req.seat.0;
                if req.window == WindowLabel::ReferendumTerms
                    && g.session.allocation(&req).is_some()
                {
                    let d = g.handle_all(
                        seat,
                        In {
                            id: None,
                            command: Command::Allocate {
                                decision: dec,
                                amounts: vec![1, 1, 1, 1],
                            },
                        },
                    );
                    for ev in seat0_events(&d) {
                        if let EventKind::Decided { choice, .. } = &ev.kind {
                            if choice.key.kind == OptionKind::AllocateTo {
                                alloc_texts.push(ev.text.clone().expect("allocation text"));
                            }
                        }
                    }
                    break;
                }
                let pick = req
                    .options
                    .iter()
                    .position(|o| {
                        !played
                            && matches!(*o, Choice::Play { card, .. }
                                if g.session.engine().playable_card(SeatId(0), card) == krc)
                    })
                    .inspect(|_| played = true)
                    .or_else(|| req.options.iter().position(|o| *o == Choice::Pass))
                    .unwrap_or(0);
                g.handle_all(
                    seat,
                    In {
                        id: None,
                        command: Command::Answer {
                            decision: dec,
                            option: pick as u32,
                            card: None,
                        },
                    },
                );
            }
            assert_eq!(
                alloc_texts,
                vec![
                    "Allocate 1 to Ann (burns 1 pool) — then Ben, Cal, Dan",
                    "Allocate 1 to Ben (burns 1 pool) — then Cal, Dan",
                    "Allocate 1 to Cal (burns 1 pool) — the rest goes to Dan",
                ],
                "views={views:?}"
            );
        }
    }

    #[test]
    fn political_passed_riders_attribute_to_their_own_ledger_frame() {
        use zvtes::copies::CopyId;
        use zvtes::decision::WindowLabel;
        use zvtes::game::Engine;
        use zvtes::ids::SeatId;
        use zvtes::state::{find_card, find_library};
        use zvtes_api::event::{Cause, CauseKind};

        let lutz_card = find_card("Lutz von Hohenzollern");
        let lutz_id = zvtes::crypt::CRYPT[lutz_card as usize].id;
        let donald_card = find_card("Donald Cargill");
        let donald_id = zvtes::crypt::CRYPT[donald_card as usize].id;
        let plain4 = plain_vampire(4);
        let krc = find_library("Kine Resources Contested");
        let krc_id = zvtes::library::LIBRARY[krc as usize].id;
        let treachery = find_library("Treachery");
        let treachery_id = zvtes::library::LIBRARY[treachery as usize].id;
        let filler = find_library("Blood Doll");

        let mut e = Engine::bare(3);
        e.notes = Some(Vec::new());
        let lutz = e.add_minion(SeatId(0), lutz_card, 11, false);
        let donald = e.add_minion(SeatId(1), donald_card, 1, false);
        e.state.minions[donald.index()].gained_levels.push("pre");
        let cal = e.add_minion(SeatId(2), plain4, 4, false);
        for (i, m) in [lutz, donald, cal].into_iter().enumerate() {
            e.state.minions[m.index()].copy = zvtes::copies::Untracked(CopyId(10 + i as u16));
        }
        e.state.seats[0].hand.put(krc, CopyId(100));
        e.state.seats[1].hand.put(treachery, CopyId(101));
        for (s, seat) in e.state.seats.iter_mut().enumerate() {
            seat.library.put(filler, CopyId(110 + s as u16));
        }

        let mut g = custom_text_game(
            "lutz-riders",
            &["Ann", "Ben", "Cal"],
            zvtes_api::spec::Views::Decisions,
            e,
        );
        let mut played_krc = false;
        let mut played_treachery = false;
        let mut voted = false;
        let mut events = Vec::new();
        for _ in 0..50 {
            let Some(req) = g.session.request().cloned() else {
                break;
            };
            if voted && g.session.engine().action().is_none() {
                break;
            }
            let dec = g.session.decision();
            let seat = req.seat.0;
            if req.window == WindowLabel::ReferendumTerms && g.session.allocation(&req).is_some() {
                let d = g.handle_all(
                    seat,
                    In {
                        id: None,
                        command: Command::Allocate {
                            decision: dec,
                            amounts: vec![0, 2, 2],
                        },
                    },
                );
                events.extend(seat0_events(&d));
                continue;
            }
            let pick = req
                .options
                .iter()
                .position(|o| {
                    !played_krc
                        && matches!(*o, Choice::Play { card, .. }
                            if g.session.engine().playable_card(SeatId(0), card) == krc)
                })
                .inspect(|_| played_krc = true)
                .or_else(|| {
                    (!played_treachery && req.window == WindowLabel::ReferendumPolling && seat == 1)
                        .then(|| {
                            req.options.iter().position(|o| {
                                matches!(*o, Choice::Play { card, mode: 0, .. }
                                    if g.session.engine().playable_card(SeatId(1), card) == treachery)
                            })
                        })
                        .flatten()
                        .inspect(|_| played_treachery = true)
                })
                .or_else(|| {
                    (played_treachery && !voted && req.window == WindowLabel::ReferendumPolling)
                        .then(|| {
                            req.options.iter().position(|o| {
                                matches!(*o, Choice::CastVotes { favor: true, .. })
                            })
                        })
                        .flatten()
                        .inspect(|_| voted = true)
                })
                .or_else(|| req.options.iter().position(|o| *o == Choice::Pass))
                .unwrap_or(0);
            let d = g.handle_all(
                seat,
                In {
                    id: None,
                    command: Command::Answer {
                        decision: dec,
                        option: pick as u32,
                        card: None,
                    },
                },
            );
            events.extend(seat0_events(&d));
        }
        assert!(played_krc && played_treachery && voted);
        assert!(
            events.iter().any(|ev| {
                matches!(
                    &ev.kind,
                    EventKind::Pool {
                        seat: 1,
                        delta: -2,
                        cause: Some(Cause {
                            kind: CauseKind::Effect,
                            card: Some(c),
                            rule: None,
                        }),
                        ..
                    } if c.id == Some(krc_id)
                ) && ev
                    .text
                    .as_deref()
                    .is_some_and(|t| t.contains(", by Kine Resources Contested"))
            }),
            "KRC pool burn attributed to KRC: {events:?}"
        );
        assert!(
            events.iter().any(|ev| {
                matches!(
                    &ev.kind,
                    EventKind::Pool {
                        seat: 1,
                        delta: -1,
                        cause: Some(Cause {
                            kind: CauseKind::Effect,
                            card: Some(c),
                            rule: None,
                        }),
                        ..
                    } if c.id == Some(lutz_id)
                ) && ev
                    .text
                    .as_deref()
                    .is_some_and(|t| t.contains(", by Lutz von Hohenzollern"))
            }),
            "Lutz pool burn in separate frame attributed to Lutz: {events:?}"
        );
        assert!(
            events.iter().any(|ev| {
                matches!(
                    &ev.kind,
                    EventKind::Pool {
                        seat: 0,
                        delta: -1,
                        cause: Some(Cause {
                            kind: CauseKind::Effect,
                            card: Some(c),
                            rule: None,
                        }),
                        ..
                    } if c.id == Some(treachery_id)
                ) && ev
                    .text
                    .as_deref()
                    .is_some_and(|t| t.contains(", by Treachery"))
            }),
            "Treachery caller pool burn attributed to Treachery: {events:?}"
        );
        assert!(
            events.iter().any(|ev| {
                matches!(
                    &ev.kind,
                    EventKind::Blood {
                        delta: -1,
                        cause: Some(Cause {
                            kind: CauseKind::Effect,
                            card: Some(c),
                            rule: None,
                        }),
                        ..
                    } if c.id == Some(donald_id)
                ) && ev
                    .text
                    .as_deref()
                    .is_some_and(|t| t.contains(", by Donald Cargill"))
            }),
            "Donald Cargill blood burn attributed to Donald Cargill: {events:?}"
        );
    }

    #[test]
    fn direct_blocker_switch_emits_block_fails_before_declare_block() {
        use zvtes::copies::CopyId;
        use zvtes::decision::{ActionKind, WindowLabel};
        use zvtes::game::Engine;
        use zvtes::ids::SeatId;
        use zvtes::state::find_library;
        use zvtes_api::spec::Views;

        let plain4 = plain_vampire(4);
        let plain5 = plain_vampire(5);
        let filler = find_library("Blood Doll");

        for views in [Views::Decisions, Views::Steps] {
            let mut e = Engine::bare(3);
            e.notes = Some(Vec::new());
            let acting = e.add_minion(SeatId(0), plain4, 2, false);
            let b1 = e.add_minion(SeatId(1), plain4, 4, false);
            let b2 = e.add_minion(SeatId(1), plain5, 5, false);
            let other = e.add_minion(SeatId(2), plain4, 4, false);
            for (i, m) in [acting, b1, b2, other].into_iter().enumerate() {
                e.state.minions[m.index()].copy = zvtes::copies::Untracked(CopyId(10 + i as u16));
            }
            for (s, seat) in e.state.seats.iter_mut().enumerate() {
                seat.library.put(filler, CopyId(110 + s as u16));
            }

            let mut g = custom_text_game("blocker-switch", &["Ann", "Ben", "Cal"], views, e);
            let mut hunted = false;
            let mut first_block = false;
            let mut switched = false;
            let mut switch_messages: Vec<Vec<Event>> = Vec::new();
            for _ in 0..30 {
                if switched {
                    break;
                }
                let Some(req) = g.session.request().cloned() else {
                    break;
                };
                let dec = g.session.decision();
                let seat = req.seat.0;
                let mut is_switch = false;
                let pick = req
                    .options
                    .iter()
                    .position(|o| {
                        !hunted
                            && *o
                                == Choice::TakeAction {
                                    minion: acting,
                                    action: ActionKind::Hunt,
                                    target: None,
                                }
                    })
                    .inspect(|_| hunted = true)
                    .or_else(|| {
                        (!first_block && req.window == WindowLabel::ActionBlock && seat == 1)
                            .then(|| {
                                req.options
                                    .iter()
                                    .position(|o| *o == Choice::DeclareBlock { minion: b1 })
                            })
                            .flatten()
                            .inspect(|_| first_block = true)
                    })
                    .or_else(|| {
                        (first_block
                            && !switched
                            && req.window == WindowLabel::ActionBlock
                            && seat == 1)
                            .then(|| {
                                req.options
                                    .iter()
                                    .position(|o| *o == Choice::DeclareBlock { minion: b2 })
                            })
                            .flatten()
                            .inspect(|_| {
                                switched = true;
                                is_switch = true;
                            })
                    })
                    .or_else(|| req.options.iter().position(|o| *o == Choice::Pass))
                    .unwrap_or(0);
                let d = g.handle_all(
                    seat,
                    In {
                        id: None,
                        command: Command::Answer {
                            decision: dec,
                            option: pick as u32,
                            card: None,
                        },
                    },
                );
                if is_switch {
                    for o in d.get(&Recipient::Seat(0)).into_iter().flatten() {
                        if let Message::Events { events, .. } = &o.message {
                            switch_messages.push(events.clone());
                        }
                    }
                }
            }
            assert!(
                hunted && first_block && switched,
                "direct blocker switch reached"
            );
            let flat: Vec<Event> = switch_messages.iter().flatten().cloned().collect();
            let fails_at = flat
                .iter()
                .position(|ev| {
                    matches!(ev.kind, EventKind::BlockFails { .. })
                        && ev
                            .text
                            .as_deref()
                            .is_some_and(|t| t.ends_with(" fails to block"))
                })
                .expect("prior BlockFails event");
            let declare_at = flat
                .iter()
                .position(|ev| {
                    matches!(
                        &ev.kind,
                        EventKind::Decided { choice, .. } if choice.key.kind == OptionKind::DeclareBlock
                    ) && ev.text.as_deref().is_some_and(|t| t.starts_with("Block with "))
                })
                .expect("next DeclareBlock event");
            assert!(
                fails_at < declare_at,
                "BlockFails must precede DeclareBlock (views={views:?}): {flat:?}"
            );
            if views == Views::Steps {
                assert!(
                    switch_messages.len() >= 2
                        && matches!(switch_messages[0][0].kind, EventKind::BlockFails { .. })
                        && matches!(switch_messages[1][0].kind, EventKind::Decided { .. }),
                    "views: steps splits BlockFails before Decided: {switch_messages:?}"
                );
            }
        }
    }

    #[test]
    fn lethal_self_oust_transfer_narrates_oust_cascade() {
        use zvtes::copies::CopyId;
        use zvtes::decision::WindowLabel;
        use zvtes::game::Engine;
        use zvtes::ids::SeatId;
        use zvtes::state::{find_library, CardInPlay, UncontrolledSlot};

        let plain4 = plain_vampire(4);
        let dreams = find_library("Dreams of the Sphinx");
        let dreams_id = zvtes::library::LIBRARY[dreams as usize].id;
        let filler = find_library("Blood Doll");

        let mut e = Engine::bare(3);
        e.notes = Some(Vec::new());
        for s in 0..3u8 {
            let m = e.add_minion(SeatId(s), plain4, 4, false);
            e.state.minions[m.index()].copy = zvtes::copies::Untracked(CopyId(10 + u16::from(s)));
            e.state.seats[s as usize]
                .library
                .put(filler, CopyId(110 + u16::from(s)));
        }
        e.state.seats[0].pool = 1;
        e.state.seats[2].pool = 10;
        e.state.seats[0].uncontrolled.push(UncontrolledSlot {
            card: plain4,
            copy: zvtes::copies::Untracked(CopyId(20)),
            counters: 0,
            banished: None,
        });
        for (i, seat) in [SeatId(0), SeatId(1)].into_iter().enumerate() {
            let mut c = CardInPlay::new(dreams, seat, None, 0);
            c.copy = zvtes::copies::Untracked(CopyId(200 + i as u16));
            c.contested = true;
            e.state.cards.push(c);
        }

        let mut g = custom_text_game(
            "lethal-transfer-oust",
            &["Ann", "Ben", "Cal"],
            zvtes_api::spec::Views::Decisions,
            e,
        );
        let mut transferred = false;
        let mut events = Vec::new();
        for _ in 0..30 {
            if g.is_over() || transferred {
                break;
            }
            let Some(req) = g.session.request().cloned() else {
                break;
            };
            let dec = g.session.decision();
            let seat = req.seat.0;
            let pick = (req.window == WindowLabel::InfluenceTransfers && seat == 0)
                .then(|| {
                    req.options
                        .iter()
                        .position(|o| matches!(*o, Choice::Transfer { slot: 0 }))
                })
                .flatten()
                .inspect(|_| transferred = true)
                .or_else(|| req.options.iter().position(|o| *o == Choice::Pass))
                .unwrap_or(0);
            let d = g.handle_all(
                seat,
                In {
                    id: None,
                    command: Command::Answer {
                        decision: dec,
                        option: pick as u32,
                        card: None,
                    },
                },
            );
            events.extend(seat0_events(&d));
        }
        assert!(transferred, "seat 0 transferred last pool");
        assert!(
            events.iter().any(|ev| {
                matches!(ev.kind, EventKind::Ousted { seat: 0 })
                    && ev.text.as_deref() == Some("Ann is ousted")
            }),
            "self-oust narrated: {events:?}"
        );
        assert!(
            events.iter().any(|ev| {
                matches!(
                    ev.kind,
                    EventKind::Pool {
                        seat: 2,
                        delta: 6,
                        pool: 16,
                        ..
                    }
                ) && ev
                    .text
                    .as_deref()
                    .is_some_and(|t| t.contains("Cal: +6 pool (16), by the oust"))
            }),
            "predator +6 oust pool narrated: {events:?}"
        );
        assert!(
            events.iter().any(|ev| {
                matches!(
                    &ev.kind,
                    EventKind::EntersPlay {
                        card,
                        minion: None,
                        ..
                    } if card.id == Some(dreams_id)
                ) && ev
                    .text
                    .as_deref()
                    .is_some_and(|t| t.contains("Dreams of the Sphinx comes into play"))
            }),
            "yielded-contest card re-entry narrated: {events:?}"
        );
    }

    /// `ActionView.directed_seats` and `ActionRef.directed_seats` cover
    /// undirected, multi-seat, and redirected actions (protocol §6, §9).
    #[test]
    fn directed_seats_exposed_for_undirected_multi_seat_and_redirected_actions() {
        use zvtes::copies::CopyId;
        use zvtes::decision::{ActionKind as EngActionKind, WindowLabel};
        use zvtes::game::Engine;
        use zvtes::ids::SeatId;
        use zvtes::state::find_library;
        let plain4 = plain_vampire(4);
        let krassimir = zvtes::crypt::CRYPT
            .iter()
            .position(|c| c.name == "Krassimir")
            .expect("Krassimir in CRYPT") as u16;
        let filler = find_library("Blood Doll");
        let deflection = find_library("Deflection");
        let vaticination = find_library("Vaticination");

        let setup = |hunt_actor: bool, with_vaticination: bool, with_deflection: bool| {
            let mut e = Engine::bare(4);
            e.notes = Some(Vec::new());
            let mut next_copy = 10u16;
            for s in 0..4u8 {
                let card = if s == 0 && with_vaticination {
                    krassimir
                } else {
                    plain4
                };
                let blood = if s == 0 && hunt_actor {
                    2
                } else if s == 0 && with_vaticination {
                    7
                } else {
                    4
                };
                let m = e.add_minion(SeatId(s), card, blood, false);
                e.state.minions[m.index()].copy = zvtes::copies::Untracked(CopyId(next_copy));
                next_copy += 1;
                if s == 1 && with_deflection {
                    e.state.minions[m.index()].gained_levels.push("dom");
                }
                for _ in 0..4 {
                    e.state.seats[s as usize]
                        .library
                        .put(filler, CopyId(next_copy));
                    next_copy += 1;
                }
                e.state.seats[s as usize]
                    .hand
                    .put(filler, CopyId(next_copy));
                next_copy += 1;
            }
            if with_vaticination {
                e.state.seats[0].hand.put(vaticination, CopyId(next_copy));
                next_copy += 1;
            }
            if with_deflection {
                e.state.seats[1].hand.put(deflection, CopyId(next_copy));
                next_copy += 1;
            }
            let _ = next_copy;
            custom_text_game(
                "directed-seats",
                &["Ann", "Ben", "Cal", "Dan"],
                zvtes_api::spec::Views::Decisions,
                e,
            )
        };

        // 1. Undirected action (Hunt): empty `directed_seats` everywhere,
        // serialized explicitly as `"directed_seats": []`.
        {
            let mut g = setup(true, false, false);
            let mut events = Vec::new();
            let mut saw_view = false;
            let mut acted = false;
            for _ in 0..25 {
                let Some(req) = g.session.request().cloned() else {
                    break;
                };
                let dec = g.session.decision();
                let seat = req.seat.0;
                if req.window == WindowLabel::ActionBlock && !saw_view {
                    let v = g.view();
                    let act = v.action.as_ref().expect("hunt ActionView");
                    assert_eq!(act.kind, zvtes_api::ids::ActionKind::Hunt);
                    assert_eq!(act.directed_seats, Vec::<u8>::new());
                    let json = serde_json::to_value(act).unwrap();
                    assert_eq!(json["directed_seats"], serde_json::json!([]));
                    saw_view = true;
                }
                let pick = (req.window == WindowLabel::MinionPhase && seat == 0 && !acted)
                    .then(|| {
                        req.options.iter().position(|o| {
                            matches!(
                                *o,
                                Choice::TakeAction {
                                    action: EngActionKind::Hunt,
                                    ..
                                }
                            )
                        })
                    })
                    .flatten()
                    .inspect(|_| acted = true)
                    .or_else(|| req.options.iter().position(|o| *o == Choice::Pass))
                    .unwrap_or(0);
                let d = g.handle_all(
                    seat,
                    In {
                        id: None,
                        command: Command::Answer {
                            decision: dec,
                            option: pick as u32,
                            card: None,
                        },
                    },
                );
                events.extend(seat0_events(&d));
                if acted
                    && events
                        .iter()
                        .any(|ev| matches!(ev.kind, EventKind::ActionEnds { .. }))
                {
                    break;
                }
            }
            assert!(saw_view, "observed undirected Hunt ActionView");
            assert!(events.iter().any(|ev| matches!(
                &ev.kind,
                EventKind::ActionStarts { action, .. }
                    if action.kind == zvtes_api::ids::ActionKind::Hunt
                        && action.directed_seats.is_empty()
            )));
            assert!(events.iter().any(|ev| matches!(
                &ev.kind,
                EventKind::ActionEnds { action, .. }
                    if action.kind == zvtes_api::ids::ActionKind::Hunt
                        && action.directed_seats.is_empty()
            )));
        }

        // 2. Multi-seat directed action (Vaticination): directed at all 3
        // other seats [1, 2, 3] in seating order.
        {
            let mut g = setup(false, true, false);
            let mut events = Vec::new();
            let mut saw_view = false;
            let mut acted = false;
            for _ in 0..30 {
                let Some(req) = g.session.request().cloned() else {
                    break;
                };
                let dec = g.session.decision();
                let seat = req.seat.0;
                if req.window == WindowLabel::ActionBlock && !saw_view {
                    let v = g.view();
                    let act = v.action.as_ref().expect("Vaticination ActionView");
                    assert_eq!(act.directed_seats, vec![1, 2, 3]);
                    saw_view = true;
                }
                let pick = (req.window == WindowLabel::MinionPhase && seat == 0 && !acted)
                    .then(|| {
                        let hand = &g.session.engine().state.seats[0].hand;
                        req.options.iter().position(|o| {
                            matches!(*o, Choice::Play { card, .. } if hand[card as usize] == vaticination)
                        })
                    })
                    .flatten()
                    .inspect(|_| acted = true)
                    .or_else(|| req.options.iter().position(|o| *o == Choice::Pass))
                    .unwrap_or(0);
                let d = g.handle_all(
                    seat,
                    In {
                        id: None,
                        command: Command::Answer {
                            decision: dec,
                            option: pick as u32,
                            card: None,
                        },
                    },
                );
                events.extend(seat0_events(&d));
                if acted
                    && events
                        .iter()
                        .any(|ev| matches!(ev.kind, EventKind::ActionEnds { .. }))
                {
                    break;
                }
            }
            assert!(saw_view, "observed Vaticination ActionView");
            assert!(events.iter().any(|ev| matches!(
                &ev.kind,
                EventKind::ActionStarts { action, .. } if action.directed_seats == vec![1, 2, 3]
            )));
            assert!(events.iter().any(|ev| matches!(
                &ev.kind,
                EventKind::ActionEnds { action, .. } if action.directed_seats == vec![1, 2, 3]
            )));
        }

        // 3. Redirected bleed (Deflection 1 -> 2) then blocked by seat 2:
        // ActionStarts has [1], ActionState updates to [2], ActionBlocked and
        // ActionEnds carry [2].
        {
            let mut g = setup(false, false, true);
            let mut events = Vec::new();
            let mut acted = false;
            let mut deflected = false;
            let mut blocked = false;
            let mut saw_pre_redirect = false;
            let mut saw_post_redirect = false;
            for _ in 0..50 {
                let Some(req) = g.session.request().cloned() else {
                    break;
                };
                let dec = g.session.decision();
                let seat = req.seat.0;
                if req.window == WindowLabel::ActionBlock {
                    let act = g.view().action.expect("bleed ActionView");
                    if !deflected && seat == 1 {
                        assert_eq!(act.directed_seats, vec![1]);
                        saw_pre_redirect = true;
                    } else if deflected && seat == 2 {
                        assert_eq!(act.directed_seats, vec![2]);
                        saw_post_redirect = true;
                    }
                }
                let pick = if req.window == WindowLabel::MinionPhase && seat == 0 && !acted {
                    req.options
                        .iter()
                        .position(|o| {
                            matches!(
                                *o,
                                Choice::TakeAction {
                                    action: EngActionKind::Bleed,
                                    ..
                                }
                            )
                        })
                        .inspect(|_| acted = true)
                } else if seat == 1 && !deflected {
                    let hand = &g.session.engine().state.seats[1].hand;
                    req.options
                        .iter()
                        .position(|o| {
                            matches!(
                                *o,
                                Choice::Play {
                                    card,
                                    target: zvtes::cards::Target::Seat(SeatId(2)),
                                    ..
                                } if hand[card as usize] == deflection
                            )
                        })
                        .inspect(|_| deflected = true)
                } else if req.window == WindowLabel::ActionBlock
                    && seat == 2
                    && deflected
                    && !blocked
                {
                    req.options
                        .iter()
                        .position(|o| matches!(*o, Choice::DeclareBlock { .. }))
                        .inspect(|_| blocked = true)
                } else {
                    None
                };
                let pick = pick
                    .or_else(|| req.options.iter().position(|o| *o == Choice::Pass))
                    .unwrap_or(0);
                let d = g.handle_all(
                    seat,
                    In {
                        id: None,
                        command: Command::Answer {
                            decision: dec,
                            option: pick as u32,
                            card: None,
                        },
                    },
                );
                events.extend(seat0_events(&d));
                if acted
                    && events
                        .iter()
                        .any(|ev| matches!(ev.kind, EventKind::ActionEnds { .. }))
                {
                    break;
                }
            }
            assert!(saw_pre_redirect, "observed pre-redirect directed_seats [1]");
            assert!(deflected, "seat 1 played Deflection to seat 2");
            assert!(
                saw_post_redirect,
                "observed post-redirect directed_seats [2]"
            );
            assert!(blocked, "seat 2 blocked the redirected bleed");
            assert!(events.iter().any(|ev| matches!(
                &ev.kind,
                EventKind::ActionStarts { action, .. } if action.directed_seats == vec![1]
            )));
            assert!(events.iter().any(|ev| matches!(
                &ev.kind,
                EventKind::ActionState { action } if action.directed_seats == vec![2]
            )));
            assert!(events.iter().any(|ev| matches!(
                &ev.kind,
                EventKind::ActionBlocked { action, .. } if action.directed_seats == vec![2]
            )));
            assert!(events.iter().any(|ev| matches!(
                &ev.kind,
                EventKind::ActionEnds { action, .. } if action.directed_seats == vec![2]
            )));
        }

        // 4. Directed granted ActionKind::Ability (Apolonia Czarnecki
        // targeting seat 2's younger vampire): ActionStarts, ActionView, and
        // ActionEnds all carry directed_seats [2] and target.
        {
            let apolonia = zvtes::crypt::CRYPT
                .iter()
                .position(|c| c.name == "Apolonia Czarnecki")
                .expect("Apolonia Czarnecki in CRYPT") as u16;
            let mut e = Engine::bare(4);
            e.notes = Some(Vec::new());
            let mut target_m = None;
            for s in 0..4u8 {
                let (card, blood) = if s == 0 { (apolonia, 7) } else { (plain4, 4) };
                let m = e.add_minion(SeatId(s), card, blood, false);
                e.state.minions[m.index()].copy =
                    zvtes::copies::Untracked(CopyId(10 + u16::from(s)));
                if s == 2 {
                    target_m = Some(m);
                }
                for k in 0..4u16 {
                    e.state.seats[s as usize]
                        .library
                        .put(filler, CopyId(100 + u16::from(s) * 10 + k));
                }
                e.state.seats[s as usize]
                    .hand
                    .put(filler, CopyId(200 + u16::from(s)));
            }
            let target_m = target_m.unwrap();
            let mut g = custom_text_game(
                "directed-granted-ability",
                &["Ann", "Ben", "Cal", "Dan"],
                zvtes_api::spec::Views::Decisions,
                e,
            );
            let mut events = Vec::new();
            let mut saw_view = false;
            let mut acted = false;
            for _ in 0..30 {
                let Some(req) = g.session.request().cloned() else {
                    break;
                };
                let dec = g.session.decision();
                let seat = req.seat.0;
                if req.window == WindowLabel::ActionBlock && seat == 2 && !saw_view {
                    let act = g.view().action.expect("ability ActionView");
                    assert_eq!(act.directed_seats, vec![2]);
                    assert!(act.target.is_some());
                    saw_view = true;
                }
                let pick = (req.window == WindowLabel::MinionPhase && seat == 0 && !acted)
                    .then(|| {
                        req.options.iter().position(|o| {
                            matches!(
                                *o,
                                Choice::UseAbility {
                                    target: zvtes::cards::Target::Minion(t),
                                    ..
                                } if t == target_m
                            )
                        })
                    })
                    .flatten()
                    .inspect(|_| acted = true)
                    .or_else(|| req.options.iter().position(|o| *o == Choice::Pass))
                    .unwrap_or(0);
                let d = g.handle_all(
                    seat,
                    In {
                        id: None,
                        command: Command::Answer {
                            decision: dec,
                            option: pick as u32,
                            card: None,
                        },
                    },
                );
                events.extend(seat0_events(&d));
                if acted
                    && events
                        .iter()
                        .any(|ev| matches!(ev.kind, EventKind::ActionEnds { .. }))
                {
                    break;
                }
            }
            assert!(saw_view, "seat 2 offered block on directed granted ability");
            assert!(events.iter().any(|ev| matches!(
                &ev.kind,
                EventKind::ActionStarts { action, .. }
                    if action.directed_seats == vec![2] && action.target.is_some()
            )));
            assert!(events.iter().any(|ev| matches!(
                &ev.kind,
                EventKind::ActionEnds { action, .. } if action.directed_seats == vec![2]
            )));
        }

        // 5. Cross-table BurnImbued (seat 0 burning seat 2's incapacitated
        // imbued): directed at [2] in ActionStarts, ActionView, and ActionEnds.
        {
            let imbued = zvtes::crypt::CRYPT
                .iter()
                .position(|c| c.imbued)
                .expect("imbued in CRYPT") as u16;
            let mut e = Engine::bare(4);
            e.notes = Some(Vec::new());
            for s in 0..4u8 {
                let m = e.add_minion(SeatId(s), plain4, 4, false);
                e.state.minions[m.index()].copy =
                    zvtes::copies::Untracked(CopyId(10 + u16::from(s)));
                for k in 0..4u16 {
                    e.state.seats[s as usize]
                        .library
                        .put(filler, CopyId(100 + u16::from(s) * 10 + k));
                }
                e.state.seats[s as usize]
                    .hand
                    .put(filler, CopyId(200 + u16::from(s)));
            }
            let victim = e.add_minion(SeatId(2), imbued, 0, false);
            e.state.minions[victim.index()].copy = zvtes::copies::Untracked(CopyId(30));
            e.state.minions[victim.index()].incapacitated = true;
            let mut g = custom_text_game(
                "directed-burn-imbued",
                &["Ann", "Ben", "Cal", "Dan"],
                zvtes_api::spec::Views::Decisions,
                e,
            );
            let mut events = Vec::new();
            let mut saw_view = false;
            let mut acted = false;
            for _ in 0..30 {
                let Some(req) = g.session.request().cloned() else {
                    break;
                };
                let dec = g.session.decision();
                let seat = req.seat.0;
                if req.window == WindowLabel::ActionBlock && seat == 2 && !saw_view {
                    let act = g.view().action.expect("BurnImbued ActionView");
                    assert_eq!(act.directed_seats, vec![2]);
                    assert!(act.target.is_some());
                    saw_view = true;
                }
                let pick = (req.window == WindowLabel::MinionPhase && seat == 0 && !acted)
                    .then(|| {
                        req.options.iter().position(|o| {
                            matches!(
                                *o,
                                Choice::TakeAction {
                                    action: EngActionKind::BurnImbued,
                                    target: Some(t),
                                    ..
                                } if t == victim
                            )
                        })
                    })
                    .flatten()
                    .inspect(|_| acted = true)
                    .or_else(|| req.options.iter().position(|o| *o == Choice::Pass))
                    .unwrap_or(0);
                let d = g.handle_all(
                    seat,
                    In {
                        id: None,
                        command: Command::Answer {
                            decision: dec,
                            option: pick as u32,
                            card: None,
                        },
                    },
                );
                events.extend(seat0_events(&d));
                if acted
                    && events
                        .iter()
                        .any(|ev| matches!(ev.kind, EventKind::ActionEnds { .. }))
                {
                    break;
                }
            }
            assert!(saw_view, "seat 2 offered block on cross-table BurnImbued");
            assert!(events.iter().any(|ev| matches!(
                &ev.kind,
                EventKind::ActionStarts { action, .. }
                    if action.directed_seats == vec![2] && action.target.is_some()
            )));
            assert!(events.iter().any(|ev| matches!(
                &ev.kind,
                EventKind::ActionEnds { action, .. } if action.directed_seats == vec![2]
            )));
        }
    }

    #[test]
    fn solo_undo_after_natural_game_over_and_replay() {
        let decks = crate::deck::catalog_ref();
        let join_cmd = || In {
            id: None,
            command: Command::Join {
                token: None,
                after: None,
            },
        };
        let make_solo = |time_limit: u32, seat_count: usize| {
            let spec = GameSpec {
                seed: Some(zvtes_api::format_seed(42)),
                time_limit: Some(time_limit),
                spectator_delay: None,
                client: None,
                bot_pool: None,
                seats: (0..seat_count)
                    .map(|i| SeatSpec {
                        name: format!("s{i}"),
                        deck: decks[(i * 5) % decks.len()].1.clone(),
                        player: if i == 0 {
                            Player::Human {
                                settings: Settings::default(),
                            }
                        } else {
                            Player::Bot {
                                profile: "wall".into(),
                            }
                        },
                    })
                    .collect(),
            };
            Game::new(
                "solo-over-undo".into(),
                spec,
                &NoBots,
                Box::new(SystemClock),
            )
            .unwrap()
        };

        // 1. TimeLimit: Over exposes undo + decision to solo seat (not
        //    spectator), refuses stale decision, undoes once (double-send
        //    returns Stale), replayed(after=0) points through before the new
        //    live decision, and Game::resume + Replay::new read Entry::Undo.
        {
            let mut g = make_solo(2, 4);
            let _ = g.spectator_join(None);
            let mut outs = g.handle(0, join_cmd());
            let mut last_human_dec = None;
            let mut over_msg = None;
            for _ in 0..400 {
                if let Some(o) = outs.iter().rev().find_map(|x| match &x.message {
                    Message::Over(o) => Some(o.clone()),
                    _ => None,
                }) {
                    over_msg = Some(o);
                    break;
                }
                let d = outs
                    .iter()
                    .rev()
                    .find_map(|x| match &x.message {
                        Message::Decision(d) => Some(d.clone()),
                        _ => None,
                    })
                    .expect("decision before over");
                last_human_dec = Some(d.decision);
                let opt = d.options[0].index;
                let card = named(&d);
                outs = g.handle(
                    0,
                    In {
                        id: None,
                        command: Command::Answer {
                            decision: d.decision,
                            option: opt,
                            card,
                        },
                    },
                );
            }
            let over = over_msg.expect("time_limit over");
            let last_dec = last_human_dec.expect("at least one human decision");
            assert_eq!(over.reason, EndReason::TimeLimit);
            assert!(over.undo, "solo natural end must allow undo");
            let over_dec = over.decision.expect("over decision reference");
            assert_eq!(over_dec, over.view.decision);
            assert!(g.is_over());
            assert!(g.record().ended.is_some());
            assert!(g.record().result.is_some());

            // Spectator Over never exposes undo or decision.
            let spec_outs = g.spectator_join(None);
            let spec_over = spec_outs
                .iter()
                .find_map(|o| match &o.message {
                    Message::Over(ov) => Some(ov),
                    _ => None,
                })
                .expect("spectator over");
            assert!(!spec_over.undo);
            assert_eq!(spec_over.decision, None);

            // Wrong decision reference returns Stale and keeps game over.
            let stale = g.handle(
                0,
                In {
                    id: Some(1),
                    command: Command::Undo {
                        decision: over_dec + 1,
                    },
                },
            );
            assert!(matches!(
                stale.first().map(|o| &o.message),
                Some(Message::Error(Error::Stale { expected })) if *expected == over_dec
            ));
            assert!(g.is_over());

            // Valid undo from Over reopens the game and restores last_dec.
            let undone_outs = g.handle(
                0,
                In {
                    id: Some(2),
                    command: Command::Undo { decision: over_dec },
                },
            );
            assert!(!g.is_over());
            assert!(g.record().ended.is_none());
            assert!(g.record().result.is_none());
            assert!(undone_outs.iter().any(|o| matches!(
                &o.message,
                Message::Events { events, .. }
                    if events.iter().any(|e| matches!(
                        e.kind,
                        EventKind::Undone { seat: 0, to } if to == last_dec
                    ))
            )));
            let restored = undone_outs
                .iter()
                .rev()
                .find_map(|o| match &o.message {
                    Message::Decision(d) => Some(d.clone()),
                    _ => None,
                })
                .expect("restored decision after over-undo");
            assert_eq!(restored.decision, last_dec);

            // Duplicate undo with over_dec returns Stale (undoes once).
            let dup = g.handle(
                0,
                In {
                    id: Some(3),
                    command: Command::Undo { decision: over_dec },
                },
            );
            assert!(matches!(
                dup.first().map(|o| &o.message),
                Some(Message::Error(Error::Stale { expected })) if *expected == last_dec
            ));

            // Full replay (`after: 0`) treats the undone Over as history.
            let replay_outs = g.handle(
                0,
                In {
                    id: None,
                    command: Command::Join {
                        token: None,
                        after: Some(0),
                    },
                },
            );
            let through = match &replay_outs[0].message {
                Message::Replay { through } => *through,
                other => panic!("expected Replay header, got {other:?}"),
            };
            let live_dec_seq = replay_outs
                .iter()
                .rev()
                .find_map(|o| match &o.message {
                    Message::Decision(d) if d.decision == last_dec => Some(o.seq),
                    _ => None,
                })
                .expect("live restored decision in replay");
            assert_eq!(through + 1, live_dec_seq);

            // Game::resume replays past temporary TimeLimit via Entry::Undo.
            let resumed = Game::resume(
                "solo-over-undo-resumed".into(),
                g.record(),
                &NoBots,
                Box::new(SystemClock),
            )
            .expect("resume past post-over undo");
            assert!(!resumed.is_over());
            assert_eq!(resumed.session.decision(), last_dec);

            // Continue playing to completion and verify offline Replay::new.
            let mut cur = restored;
            for _ in 0..200 {
                let opt = cur.options[0].index;
                let card = named(&cur);
                let step = g.handle(
                    0,
                    In {
                        id: None,
                        command: Command::Answer {
                            decision: cur.decision,
                            option: opt,
                            card,
                        },
                    },
                );
                if step.iter().any(|o| matches!(o.message, Message::Over(_))) {
                    break;
                }
                cur = step
                    .iter()
                    .rev()
                    .find_map(|o| match &o.message {
                        Message::Decision(d) => Some(d.clone()),
                        _ => None,
                    })
                    .expect("next decision");
            }
            assert!(g.is_over());
            let r = crate::replay::Replay::new(g.record()).expect("offline replay");
            let (_, n, _) = r.read_counting(usize::MAX);
            assert_eq!(n, r.decisions.len());
        }

        // 2. HumansOusted by misclick: transferring last 1 pool ousts solo
        //    seat, then undo restores the influence decision with 1 pool so
        //    the seat can pass and keep playing.
        {
            let mut g = make_solo(40, 4);
            let mut outs = g.handle(0, join_cmd());
            let mut inf_dec = None;
            for _ in 0..400 {
                let d = outs
                    .iter()
                    .rev()
                    .find_map(|x| match &x.message {
                        Message::Decision(d) => Some(d.clone()),
                        _ => None,
                    })
                    .expect("decision");
                if d.window == zvtes_api::ids::Window::InfluenceTransfers
                    && d.options.iter().any(|o| o.key.kind == OptionKind::Transfer)
                {
                    inf_dec = Some(d);
                    break;
                }
                let pass = d
                    .options
                    .iter()
                    .find(|o| o.key.kind == OptionKind::Pass)
                    .map(|o| o.index)
                    .unwrap_or(d.options[0].index);
                outs = g.handle(
                    0,
                    In {
                        id: None,
                        command: Command::Answer {
                            decision: d.decision,
                            option: pass,
                            card: None,
                        },
                    },
                );
            }
            let d = inf_dec.expect("influence phase with transfer");
            g.session.engine_mut().state.seats[0].pool = 1;
            let transfer_idx = d
                .options
                .iter()
                .find(|o| o.key.kind == OptionKind::Transfer)
                .unwrap()
                .index;
            let oust_outs = g.handle(
                0,
                In {
                    id: None,
                    command: Command::Answer {
                        decision: d.decision,
                        option: transfer_idx,
                        card: None,
                    },
                },
            );
            let over = oust_outs
                .iter()
                .find_map(|o| match &o.message {
                    Message::Over(ov) => Some(ov.clone()),
                    _ => None,
                })
                .expect("HumansOusted over");
            assert_eq!(over.reason, EndReason::HumansOusted);
            assert!(over.undo);
            let over_dec = over.decision.expect("over decision");

            let back = g.handle(
                0,
                In {
                    id: None,
                    command: Command::Undo { decision: over_dec },
                },
            );
            assert!(!g.is_over());
            let restored = back
                .iter()
                .rev()
                .find_map(|o| match &o.message {
                    Message::Decision(dec) => Some(dec.clone()),
                    _ => None,
                })
                .expect("restored influence decision");
            assert_eq!(restored.decision, d.decision);
            assert_eq!(restored.view.seats[0].pool, 1);
            assert!(!restored.view.seats[0].ousted);
            // Pass instead of self-ousting and verify game continues cleanly.
            let pass_idx = restored
                .options
                .iter()
                .find(|o| o.key.kind == OptionKind::Pass)
                .unwrap()
                .index;
            let after_pass = g.handle(
                0,
                In {
                    id: None,
                    command: Command::Answer {
                        decision: restored.decision,
                        option: pass_idx,
                        card: None,
                    },
                },
            );
            assert!(!g.is_over());
            assert!(after_pass
                .iter()
                .any(|o| matches!(o.message, Message::Decision(_))));
        }

        // 3. LastStanding: solo human bleeds the final opponent to 0 pool,
        //    then undoes back to before the ousting bleed.
        {
            let mut g = make_solo(40, 4);
            let mut outs = g.handle(0, join_cmd());
            let mut bleed_dec = None;
            for _ in 0..800 {
                let Some(d) = outs.iter().rev().find_map(|x| match &x.message {
                    Message::Decision(d) => Some(d.clone()),
                    _ => None,
                }) else {
                    break;
                };
                if d.options.iter().any(|o| {
                    o.key.kind == OptionKind::TakeAction
                        && o.key.action == Some(zvtes_api::ids::ActionKind::Bleed)
                }) {
                    bleed_dec = Some(d);
                    break;
                }
                let opt = d
                    .options
                    .iter()
                    .find(|o| matches!(o.key.kind, OptionKind::InfluenceOut | OptionKind::Transfer))
                    .or_else(|| d.options.iter().find(|o| o.key.kind == OptionKind::Pass))
                    .unwrap_or(&d.options[0])
                    .index;
                outs = g.handle(
                    0,
                    In {
                        id: None,
                        command: Command::Answer {
                            decision: d.decision,
                            option: opt,
                            card: named(&d),
                        },
                    },
                );
            }
            let d2 = bleed_dec.expect("minion phase with bleed option");
            for s in 2..4 {
                g.session.engine_mut().state.seats[s].ousted = true;
                g.session.engine_mut().state.seats[s].pool = 0;
            }
            g.session.engine_mut().state.seats[1].pool = 1;
            for m in &mut g.session.engine_mut().state.minions {
                if m.owner == zvtes::ids::SeatId(1) {
                    m.locked = true;
                }
            }
            g.session.engine_mut().state.seats[1].hand.clear();
            let bleed_opt = d2
                .options
                .iter()
                .find(|o| {
                    o.key.kind == OptionKind::TakeAction
                        && o.key.action == Some(zvtes_api::ids::ActionKind::Bleed)
                })
                .unwrap()
                .index;
            let mut step = g.handle(
                0,
                In {
                    id: None,
                    command: Command::Answer {
                        decision: d2.decision,
                        option: bleed_opt,
                        card: None,
                    },
                },
            );
            let mut over = None;
            let mut last_dec = d2.decision;
            for _ in 0..30 {
                if let Some(ov) = step.iter().find_map(|o| match &o.message {
                    Message::Over(ov) => Some(ov.clone()),
                    _ => None,
                }) {
                    over = Some(ov);
                    break;
                }
                let d = step
                    .iter()
                    .rev()
                    .find_map(|o| match &o.message {
                        Message::Decision(d) => Some(d.clone()),
                        _ => None,
                    })
                    .expect("decision during bleed");
                last_dec = d.decision;
                let pass = d
                    .options
                    .iter()
                    .find(|o| o.key.kind == OptionKind::Pass)
                    .unwrap_or(&d.options[0])
                    .index;
                step = g.handle(
                    0,
                    In {
                        id: None,
                        command: Command::Answer {
                            decision: d.decision,
                            option: pass,
                            card: None,
                        },
                    },
                );
            }
            let over = over.expect("LastStanding over");
            assert_eq!(over.reason, EndReason::LastStanding);
            assert!(over.undo);
            let over_dec = over.decision.expect("LastStanding over decision");
            let back = g.handle(
                0,
                In {
                    id: None,
                    command: Command::Undo { decision: over_dec },
                },
            );
            assert!(!g.is_over());
            assert!(back
                .iter()
                .any(|o| matches!(&o.message, Message::Decision(dec) if dec.decision == last_dec)));
        }

        // 4. Abandoned and IdleTimeout omit undo and refuse Command::Undo.
        {
            let mut g = make_solo(40, 4);
            let outs = g.handle(0, join_cmd());
            let d = outs
                .iter()
                .rev()
                .find_map(|x| match &x.message {
                    Message::Decision(d) => Some(d.clone()),
                    _ => None,
                })
                .unwrap();
            let _ = g.handle(
                0,
                In {
                    id: None,
                    command: Command::Answer {
                        decision: d.decision,
                        option: d.options[0].index,
                        card: named(&d),
                    },
                },
            );
            let left = g.handle(
                0,
                In {
                    id: None,
                    command: Command::Leave,
                },
            );
            let over = left
                .iter()
                .find_map(|o| match &o.message {
                    Message::Over(ov) => Some(ov),
                    _ => None,
                })
                .expect("Abandoned over");
            assert!(matches!(over.reason, EndReason::Abandoned { seat: 0 }));
            assert!(!over.undo);
            assert_eq!(over.decision, None);
            let refused = g.handle(
                0,
                In {
                    id: None,
                    command: Command::Undo {
                        decision: over.view.decision,
                    },
                },
            );
            assert!(matches!(
                refused.first().map(|o| &o.message),
                Some(Message::Error(Error::Over))
            ));

            let mut g_idle = make_solo(40, 4);
            let outs = g_idle.handle(0, join_cmd());
            let d = outs
                .iter()
                .rev()
                .find_map(|x| match &x.message {
                    Message::Decision(d) => Some(d.clone()),
                    _ => None,
                })
                .unwrap();
            let _ = g_idle.handle(
                0,
                In {
                    id: None,
                    command: Command::Answer {
                        decision: d.decision,
                        option: d.options[0].index,
                        card: named(&d),
                    },
                },
            );
            let idle_del = g_idle.abandon();
            let idle_over = idle_del
                .get(&Recipient::Seat(0))
                .and_then(|v| {
                    v.iter().find_map(|o| match &o.message {
                        Message::Over(ov) => Some(ov),
                        _ => None,
                    })
                })
                .expect("IdleTimeout over");
            assert_eq!(idle_over.reason, EndReason::IdleTimeout);
            assert!(!idle_over.undo);
            assert_eq!(idle_over.decision, None);
        }

        // 5. Multi-human natural end keeps undo: false and refuses Undo.
        {
            let spec = GameSpec {
                seed: Some(zvtes_api::format_seed(42)),
                time_limit: Some(2),
                spectator_delay: None,
                client: None,
                bot_pool: None,
                seats: (0..4)
                    .map(|i| SeatSpec {
                        name: format!("s{i}"),
                        deck: decks[(i * 5) % decks.len()].1.clone(),
                        player: if i < 2 {
                            Player::Human {
                                settings: Settings::default(),
                            }
                        } else {
                            Player::Bot {
                                profile: "wall".into(),
                            }
                        },
                    })
                    .collect(),
            };
            let mut g = Game::new(
                "multi-over-no-undo".into(),
                spec,
                &NoBots,
                Box::new(SystemClock),
            )
            .unwrap();
            let mut del = g.handle_all(0, join_cmd());
            let del1 = g.handle_all(1, join_cmd());
            for (r, v) in del1 {
                del.entry(r).or_default().extend(v);
            }
            let mut over_seat0 = None;
            for _ in 0..400 {
                if let Some(ov) = del.get(&Recipient::Seat(0)).and_then(|v| {
                    v.iter().find_map(|o| match &o.message {
                        Message::Over(ov) => Some(ov.clone()),
                        _ => None,
                    })
                }) {
                    over_seat0 = Some(ov);
                    break;
                }
                let d = g.pending.clone().expect("pending decision");
                let seat = d.seat;
                del = g.handle_all(
                    seat,
                    In {
                        id: None,
                        command: Command::Answer {
                            decision: d.decision,
                            option: d.options[0].index,
                            card: named(&d),
                        },
                    },
                );
            }
            let over = over_seat0.expect("multi-human over");
            assert_eq!(over.reason, EndReason::TimeLimit);
            assert!(!over.undo);
            assert_eq!(over.decision, None);
            let refused = g.handle(
                0,
                In {
                    id: None,
                    command: Command::Undo {
                        decision: over.view.decision,
                    },
                },
            );
            assert!(matches!(
                refused.first().map(|o| &o.message),
                Some(Message::Error(Error::Over))
            ));
        }
    }
}
