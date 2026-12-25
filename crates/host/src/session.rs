//! Stepped session wrapper around `Engine`: tracks who decides next,
//! delegates smart-pass filtering, expands vote/allocation commands, manages
//! undo snapshots, and collects table change facts (`narrate`).

use std::collections::{BTreeMap, HashMap};

use zvtes::copies::{CopyId, Place};

use zvtes::actions::Outcome;
use zvtes::agent::Agent;
use zvtes::combat::CombatNote;
use zvtes::decision::{Choice, DecisionRequest, WindowLabel, Zone};
use zvtes::game::{Engine, RunStep, Step};
use zvtes::ids::SeatId;
use zvtes::notes::Note;
use zvtes::referendum::{Recipient, RefStep};
use zvtes::relevance::SmartDecision;

use crate::deck::Resolved;
use crate::narrate::{changes, ActionFact, Fact, Mark, Told};
use crate::numbering::Decks;
use crate::view::Viewer;

/// Engines kept for undo: past this many human decisions, the oldest is
/// dealt again and replayed instead, or, against bots, no longer undone
/// (a replay would not have the bots answer as they did).
const SNAPSHOTS: usize = 64;

/// How a decision was taken: by bot, human (with visible card knowledge
/// for undo), auto-passed opportunity, or bulk command (`Order`, undone
/// together).
#[derive(Clone, Debug, PartialEq)]
pub enum Taken {
    Bot,
    Human(Knowledge),
    Passed,
    Order,
    /// A decision that showed library or crypt cards: a human's search, or
    /// any decision after which a card was revealed to all (no undo back
    /// past it). Never against bots (`Session::solo`).
    Revealed,
}

/// A human seat that passed a wake/unlock prompt on an action window.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct WakeDeclined {
    seat: SeatId,
    action_serial: u32,
    window: WindowLabel,
    /// Action stealth (`ActionBlock`) or bleed amount (`ActionBlocksDeclined`).
    metric: i32,
    bleed_target: Option<SeatId>,
    blocked_count: usize,
}

/// The game before a human decision, for undo: the history's length
/// then, the engine, the vote orders, (`Session::solo`) each bot's copy
/// and the strikes the view shows resolved.
struct Snapshot {
    at: usize,
    engine: Engine,
    standing: Vec<(SeatId, bool)>,
    bots: Vec<Option<Box<dyn Agent>>>,
    /// The last pair of strikes resolved then (`Session::struck`).
    struck: Option<CombatNote>,
    wake_declined: Vec<WakeDeclined>,
}

/// The cards a seat can see, by (crypt, KRCG id): what undo must not
/// let it learn and forget.
pub type Knowledge = HashMap<(bool, u32), usize>;

/// What the game does next.
pub enum Next {
    /// A human seat decides: the options it is shown (indices), whether
    /// its previous decision can be taken back.
    Ask {
        shown: Vec<usize>,
        undo: bool,
    },
    /// A decision taken without asking: a bot's pick, a standing order's
    /// vote, a lone pass (`Taken::Passed`). Apply it with `take`.
    Take {
        index: usize,
        taken: Taken,
    },
    Over,
}

/// Why an answer is refused.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Refused {
    Stale {
        expected: u64,
    },
    NotYours,
    Option,
    Over,
    NoUndo,
    NoAllocation,
    Allocation,
    NoVotes,
    /// A `name_card` answer's card missing or no library card, or a card
    /// with another option.
    Card(Option<u32>),
}

/// Per-seat prompting mode and Window Stop overrides.
#[derive(Clone, Debug)]
struct SeatPrefs {
    prompt_mode: zvtes_api::spec::PromptMode,
    stops: BTreeMap<zvtes_api::ids::Window, zvtes_api::spec::StopMode>,
}

impl Default for SeatPrefs {
    fn default() -> Self {
        SeatPrefs {
            prompt_mode: zvtes_api::spec::PromptMode::All,
            stops: BTreeMap::new(),
        }
    }
}

pub struct Session {
    seed: u128,
    time_limit: Option<u32>,
    decks: Vec<Resolved>,
    engine: Engine,
    agents: Vec<Option<Box<dyn Agent>>>,
    pending: Option<DecisionRequest>,
    over: Option<Vec<u32>>,
    /// Seats casting all their votes one way (`vote_all`), for the rest of
    /// the referendum's polling.
    standing: Vec<(SeatId, bool)>,
    /// The order `vote_all` gives, standing once its decision is taken
    /// (after the snapshot: an undo there must not bring it back).
    ordered: Option<(SeatId, bool)>,
    /// Per-seat prompting mode & window-stop preferences (`set_seat_settings`).
    prefs: Vec<SeatPrefs>,
    /// The decision a human seat was asked, and the options it was shown:
    /// asked again as it was until taken (a settings change applies from
    /// the next decision, never passing one already shown).
    asked: Option<(u64, Vec<usize>)>,
    /// Seats that explicitly passed a wake/unlock prompt on the current action.
    wake_declined: Vec<WakeDeclined>,
    /// The last pair of strikes resolved: what each side struck with once
    /// the strikes are spent (the view's `resolved`).
    struck: Option<CombatNote>,
    /// The table at the last decision or message, and the facts since.
    mark: Option<Mark>,
    /// Each copy's last place, as the facts told it.
    places: HashMap<CopyId, Place>,
    told: Vec<Told>,
    /// Who took each decision, and how (`undo`).
    history: Vec<(SeatId, Taken)>,
    /// Pre-decision snapshots for undo (dropped past `SNAPSHOTS`). Cleared
    /// when a bot decides except in `solo` games, where bot RNG/state is
    /// saved too.
    snapshots: Vec<Snapshot>,
    /// One human seat (the bots copied by `Agent::fork`): undo takes back
    /// the human's previous decision whatever was decided or revealed
    /// since (owner, 2026-10-18: "cancel anything anytime").
    solo: bool,
    /// The copies dealt (for a seat's knowledge, `undo`).
    dealt: Decks,
}

/// The game as dealt: from the 128-bit seed, nothing decided yet.
pub fn deal(seed: u128, time_limit: Option<u32>, decks: &[Resolved]) -> Engine {
    let lists: Vec<_> = decks
        .iter()
        .map(|d| (d.crypt.as_slice(), d.library.as_slice()))
        .collect();
    let mut engine = Engine::with_lists_128(seed, &lists);
    if let Some(t) = time_limit {
        engine.time_limit = t;
    }
    // What happens told as it happens (`observe`).
    engine.notes = Some(Vec::new());
    engine
}

/// Legacy single-stream SplitMix64 deal for pre-2.42 record replay.
pub fn deal_legacy(seed: u64, time_limit: Option<u32>, decks: &[Resolved]) -> Engine {
    let lists: Vec<_> = decks
        .iter()
        .map(|d| (d.crypt.as_slice(), d.library.as_slice()))
        .collect();
    let mut engine = Engine::with_lists_legacy(seed, &lists);
    if let Some(t) = time_limit {
        engine.time_limit = t;
    }
    engine.notes = Some(Vec::new());
    engine
}

impl Session {
    /// `agents[seat]`: the bot answering it, `None` for a human/external seat.
    pub fn new(
        seed: u128,
        time_limit: Option<u32>,
        decks: Vec<Resolved>,
        agents: Vec<Option<Box<dyn Agent>>>,
    ) -> Session {
        let engine = deal(seed, time_limit, &decks);
        let dealt = Decks::dealt(&engine);
        Self::with_engine(seed, time_limit, decks, agents, engine, dealt, false)
    }

    /// Legacy SplitMix64 session for pre-2.42 record replay.
    pub(crate) fn new_legacy(
        seed: u64,
        time_limit: Option<u32>,
        decks: Vec<Resolved>,
        agents: Vec<Option<Box<dyn Agent>>>,
    ) -> Session {
        let engine = deal_legacy(seed, time_limit, &decks);
        let dealt = Decks::dealt(&engine);
        Self::with_engine(
            u128::from(seed),
            time_limit,
            decks,
            agents,
            engine,
            dealt,
            false,
        )
    }

    /// Session resumed at a restored Unlock-boundary [`Engine`] snapshot.
    pub fn from_engine(
        seed: u128,
        time_limit: Option<u32>,
        decks: Vec<Resolved>,
        agents: Vec<Option<Box<dyn Agent>>>,
        mut engine: Engine,
        dealt: Decks,
    ) -> Session {
        engine.notes = Some(Vec::new());
        Self::with_engine(seed, time_limit, decks, agents, engine, dealt, true)
    }

    fn with_engine(
        seed: u128,
        time_limit: Option<u32>,
        decks: Vec<Resolved>,
        agents: Vec<Option<Box<dyn Agent>>>,
        engine: Engine,
        dealt: Decks,
        marked: bool,
    ) -> Session {
        let solo = agents.iter().filter(|a| a.is_none()).count() == 1;
        let prefs = vec![SeatPrefs::default(); agents.len()];
        let (mark, places) = if marked {
            let m = Mark::of(&engine);
            let p = m.ledger.census.iter().map(|&(c, _, p)| (c, p)).collect();
            (Some(m), p)
        } else {
            (None, HashMap::new())
        };
        Session {
            seed,
            time_limit,
            decks,
            engine,
            agents,
            pending: None,
            over: None,
            standing: Vec::new(),
            ordered: None,
            prefs,
            asked: None,
            wake_declined: Vec::new(),
            struck: None,
            mark,
            places,
            told: Vec::new(),
            history: Vec::new(),
            snapshots: Vec::new(),
            solo,
            dealt,
        }
    }

    pub(crate) fn enable_checkpoints(&mut self) {
        self.engine.enable_checkpoints();
    }

    pub(crate) fn take_checkpoints(&mut self) -> Vec<zvtes::snapshot::TurnSnapshot> {
        self.engine.take_checkpoints()
    }

    /// Keep the engine's short declines (`Engine::short_declines`), for a
    /// record from before rules-qa 82.1.
    pub(crate) fn keep_short_declines(&mut self) {
        self.engine.short_declines = Some(Vec::new());
    }

    /// Keep the engine's elided Passes (`Engine::elided_passes`), for a
    /// record read back.
    pub(crate) fn keep_elided_passes(&mut self) {
        self.engine.elided_passes = Some(Vec::new());
    }

    pub fn engine(&self) -> &Engine {
        &self.engine
    }

    /// The engine, to set a position up (tests).
    #[cfg(test)]
    pub(crate) fn engine_mut(&mut self) -> &mut Engine {
        &mut self.engine
    }

    /// The decision pending (`None` once over).
    pub fn request(&self) -> Option<&DecisionRequest> {
        self.pending.as_ref()
    }

    /// The victory points (in halves) once over.
    pub fn over(&self) -> Option<&[u32]> {
        self.over.as_deref()
    }

    /// The pending decision's number.
    pub fn decision(&self) -> u64 {
        self.engine.log.len() as u64
    }

    /// The last pair of strikes resolved.
    pub fn struck(&self) -> Option<CombatNote> {
        self.struck
    }

    /// Set prompting mode for all interactive seats (helper for unit tests).
    pub fn set_prompt_mode(&mut self, mode: zvtes_api::spec::PromptMode) {
        for (i, pref) in self.prefs.iter_mut().enumerate() {
            if self.agents[i].is_none() {
                pref.prompt_mode = mode;
            }
        }
    }

    /// Update one seat's prompting mode and Window Stop overrides.
    pub fn set_seat_settings(
        &mut self,
        seat: SeatId,
        prompt_mode: zvtes_api::spec::PromptMode,
        stops: BTreeMap<zvtes_api::ids::Window, zvtes_api::spec::StopMode>,
    ) {
        if let Some(pref) = self.prefs.get_mut(seat.index()) {
            pref.prompt_mode = prompt_mode;
            pref.stops = stops;
        }
    }

    /// Whether facts wait to be taken (`take_told`).
    pub fn has_told(&self) -> bool {
        !self.told.is_empty()
    }

    /// The facts since the last call, in order, each decision taken among
    /// them marked (`Fact::Decided`).
    pub fn take_told(&mut self) -> Vec<Told> {
        std::mem::take(&mut self.told)
    }

    fn prune_wake_declined(&mut self) {
        if let Some(a) = self.engine.action() {
            let serial = self.engine.state.action_serial;
            let bleed_target = a.bleed_target;
            let blocked_count = a.blocked_by.len();
            self.wake_declined.retain(|w| {
                w.action_serial == serial
                    && w.bleed_target == bleed_target
                    && w.blocked_count == blocked_count
            });
        } else {
            self.wake_declined.clear();
        }
    }

    fn step(&mut self) {
        if self.pending.is_none() && self.over.is_none() {
            match self.engine.run() {
                Step::Decision(req) => self.pending = Some(req),
                Step::Over(vps) => self.over = Some(vps),
            }
            self.prune_wake_declined();
            self.observe(true);
        }
    }

    /// Like `advance`, but yields `None` at opt-in scene ends (`views: steps`).
    pub(crate) fn advance_stepping(&mut self) -> Option<Next> {
        if self.pending.is_none() && self.over.is_none() {
            match self.engine.run_stepping() {
                RunStep::SceneEnd => {
                    self.prune_wake_declined();
                    self.observe(true);
                    return None;
                }
                RunStep::Decision(req) => self.pending = Some(req),
                RunStep::Over(vps) => self.over = Some(vps),
            }
            self.prune_wake_declined();
            self.observe(true);
        }
        Some(self.advance())
    }

    /// Processes engine notes since the last mark into `Told` facts
    /// (`ran`: emit prose events for engine-driven changes) and records
    /// declared combat strikes.
    fn observe(&mut self, ran: bool) {
        let notes = self.engine.take_notes().unwrap_or_default();
        let now = Mark::of(&self.engine);
        let mut told = Vec::new();
        let mut revealed = false;
        let mut table = self.mark.as_ref().map(|m| &m.ledger);
        let mut open = self.mark.as_ref().and_then(|m| m.action);
        // Block attempt cut short by action end (e.g., acting minion burned),
        // emitted as failed before the action-end event.
        let mut cut: Option<zvtes::ids::MinionId> = None;
        for n in &notes {
            let fact = match n {
                Note::Ledger { ledger, cause } => {
                    let seen = &mut self.places;
                    match table {
                        Some(was) => {
                            let e = &self.engine;
                            let from = told.len();
                            changes(e, (was, ledger), *cause, ran, open, seen, &mut told);
                            if let Some(m) = cut.take() {
                                let failed = |t: &Told| matches!(t.fact, Fact::BlockFails { minion } if minion == m);
                                if let Some(i) = told[from..].iter().position(failed) {
                                    told.remove(from + i);
                                }
                            }
                        }
                        None => seen.extend(ledger.census.iter().map(|&(c, _, p)| (c, p))),
                    }
                    table = Some(ledger);
                    continue;
                }
                Note::Action(a) => {
                    let action = ActionFact::of(&a.action);
                    open = (!a.ended).then_some(action);
                    let attempt = table.and_then(|l| l.attempting);
                    if let Some(m) = attempt.filter(|_| a.ended) {
                        let blocked = a.action.blocker == Some(m)
                            || a.action.joint_blocked.is_some_and(|(j, _)| j == m);
                        if !blocked {
                            told.push(Told::new(Fact::BlockFails { minion: m }, true));
                        }
                        cut = Some(m);
                    }
                    match a.ended {
                        false => Fact::ActionStarts(action),
                        true => {
                            let outcome = a.action.outcome.filter(|_| !a.ousted);
                            Fact::ActionEnds {
                                action,
                                outcome,
                                ousted: a.ousted,
                                blocker: a
                                    .action
                                    .blocker
                                    .filter(|_| outcome == Some(Outcome::Blocked)),
                            }
                        }
                    }
                }
                Note::ActionBlocked {
                    action,
                    blocker,
                    joint_blocker,
                } => Fact::ActionBlocked {
                    action: ActionFact::of(action),
                    blocker: *blocker,
                    joint_blocker: *joint_blocker,
                },
                Note::Acting { seat, minion } => {
                    if let Some(a) = open.as_mut() {
                        a.acting = *minion;
                    }
                    Fact::ActingChanges {
                        seat: *seat,
                        minion: *minion,
                    }
                }
                Note::Play(p) => Fact::Played(*p),
                Note::Reveal(r) => {
                    revealed = true;
                    Fact::Revealed {
                        seat: r.seat,
                        card: r.card,
                        crypt: r.crypt,
                    }
                }
                Note::Look(l) => {
                    revealed = true;
                    Fact::Looked(l.clone())
                }
                Note::Combat(c) => {
                    match c {
                        CombatNote::Strikes { .. } => self.struck = Some(*c),
                        CombatNote::Begins { .. } | CombatNote::Ends { .. } => self.struck = None,
                    }
                    Fact::Combat(*c)
                }
            };
            told.push(Told::new(fact, true));
        }
        // The strikes declared in the combat still under way.
        if let Some(before) = &self.mark {
            let resolved = self
                .engine
                .waiting_strikes()
                .or(self.struck.as_ref())
                .and_then(|n| match *n {
                    CombatNote::Strikes { round, pair, .. } => Some((round, pair)),
                    _ => None,
                });
            before.strikes(&now, resolved, &mut told);
        }
        // A card revealed or a hand looked at: no undo back past it (it
        // would be known and its place restored), but against bots.
        if revealed && !self.solo {
            if let Some(last) = self.history.last_mut() {
                last.1 = Taken::Revealed;
            }
            self.snapshots.clear();
        }
        // Minions merged during this step keep their pre-merge faces for
        // earlier facts in the batch.
        let before = self.mark.as_ref().map(|m| m.faces.clone());
        let mut faces = now.faces.clone();
        for t in told.iter_mut().rev() {
            t.faces = faces.clone();
            if let Fact::Zoned {
                to: Place::Minion { id, merged: true },
                ..
            } = t.fact
            {
                if let Some(&was) = before.as_ref().and_then(|b| b.get(id as usize)) {
                    let mut f = faces.to_vec();
                    f[id as usize] = was;
                    faces = f.into();
                }
            }
        }
        self.told.extend(told);
        self.mark = Some(now);
    }

    /// A standing order to vote ends with the referendum's polling.
    fn polling(&self) -> bool {
        self.engine
            .referendum()
            .is_some_and(|r| r.step == RefStep::Polling)
    }

    /// What the game does next: the engine run to its next decision, then
    /// a human seat asked, or a decision taken without asking (`take` it),
    /// or the end.
    pub fn advance(&mut self) -> Next {
        self.step();
        if !self.polling() {
            self.standing.clear();
        }
        let Some(req) = self.pending.clone() else {
            return Next::Over;
        };
        match self.agents[req.seat.index()].as_mut() {
            Some(agent) => Next::Take {
                index: agent.decide(&self.engine, &req),
                taken: Taken::Bot,
            },
            None => {
                // The seat's standing order casts its next vote.
                if let Some(&(_, favor)) = self.standing.iter().find(|&&(s, _)| s == req.seat) {
                    if let Some(&(i, ..)) = self.casts(&req, favor).first() {
                        return Next::Take {
                            index: i,
                            taken: Taken::Order,
                        };
                    }
                }
                if let Some((d, shown)) = &self.asked {
                    if *d == self.decision() {
                        return Next::Ask {
                            shown: shown.clone(),
                            undo: self.undo_depth().is_some(),
                        };
                    }
                }
                // Explicit per-window AutoPass override: take Pass whenever
                // legal in this window (mandatory windows without Pass still
                // prompt).
                let win = crate::ids::window(req.window);
                let pref = &self.prefs[req.seat.index()];
                if pref.stops.get(&win) == Some(&zvtes_api::spec::StopMode::AutoPass) {
                    if let Some(pass) = req.options.iter().position(|c| *c == Choice::Pass) {
                        return Next::Take {
                            index: pass,
                            taken: Taken::Passed,
                        };
                    }
                }
                if !crate::describe::names_any_card(&self.engine)
                    && pref.prompt_mode == zvtes_api::spec::PromptMode::Smart
                    && pref.stops.get(&win) != Some(&zvtes_api::spec::StopMode::Stop)
                {
                    match self.smart_decision(&req) {
                        SmartDecision::AutoTake(index) => {
                            return Next::Take {
                                index,
                                taken: Taken::Passed,
                            };
                        }
                        SmartDecision::Ask(shown) => {
                            self.asked = Some((self.decision(), shown.clone()));
                            return Next::Ask {
                                shown,
                                undo: self.undo_depth().is_some(),
                            };
                        }
                    }
                }
                let shown = self.shown(&req);
                self.asked = Some((self.decision(), shown.clone()));
                Next::Ask {
                    shown,
                    undo: self.undo_depth().is_some(),
                }
            }
        }
    }

    /// The engine run to its next decision, if it has not been.
    pub fn ready(&mut self) {
        self.step();
    }

    /// A human seat's answer to the pending decision `decision`, with the
    /// card a `name_card` option names: checked, not applied (`take`); the
    /// option to take.
    pub fn check(
        &mut self,
        seat: SeatId,
        decision: u64,
        index: usize,
        card: Option<u32>,
    ) -> Result<usize, Refused> {
        self.seat_asked(seat, decision)?;
        let req = self.pending.as_ref().expect("checked");
        if index >= req.options.len() {
            return Err(Refused::Option);
        }
        match (crate::describe::names_any_card(&self.engine), card) {
            (true, _) if index != 0 => Err(Refused::Option),
            (true, Some(id)) => crate::describe::naming(req, id).ok_or(Refused::Card(Some(id))),
            (false, None) => Ok(index),
            (_, card) => Err(Refused::Card(card)),
        }
    }

    /// The pending decision is `decision`, owned by interactive seat `seat`.
    fn seat_asked(&mut self, seat: SeatId, decision: u64) -> Result<(), Refused> {
        self.step();
        let Some(req) = self.pending.as_ref() else {
            return Err(Refused::Over);
        };
        if req.seat != seat || self.agents[req.seat.index()].is_some() {
            return Err(Refused::NotYours);
        }
        let expected = self.decision();
        if decision != expected {
            return Err(Refused::Stale { expected });
        }
        Ok(())
    }

    /// The human taking option `index` of the pending decision: what it
    /// knew then, for undo (nothing against bots: an undo there does not
    /// ask).
    pub fn human(&self) -> Taken {
        let req = self.pending.as_ref().expect("a decision pending");
        if self.solo {
            Taken::Human(Knowledge::new())
        } else if searched(req).is_empty() {
            Taken::Human(self.knowledge(req.seat))
        } else {
            Taken::Revealed
        }
    }

    /// Apply option `index` of the pending decision, taken as `taken`.
    pub fn take(&mut self, index: usize, taken: Taken) {
        let _ = self.take_inner(index, taken, false);
    }

    /// Like `take`, deferring any post-scene continuation (`views: steps`).
    /// Returns true if a continuation is pending for `resume_scene`.
    pub(crate) fn take_stepping(&mut self, index: usize, taken: Taken) -> bool {
        self.take_inner(index, taken, true)
    }

    /// Advance one post-scene continuation deferred by `take_stepping`.
    /// Returns `(scene_ended, more_deferred)`.
    pub(crate) fn resume_scene(&mut self) -> (bool, bool) {
        if let Some((yielded, more)) = self.engine.resume_pending_scene() {
            self.prune_wake_declined();
            self.observe(true);
            (yielded, more)
        } else {
            (false, false)
        }
    }

    fn take_inner(&mut self, index: usize, taken: Taken, stepping: bool) -> bool {
        let req = self.pending.take().expect("a decision pending");
        let asked_shown = self.asked.take().map(|(_, s)| s);
        let decision = self.decision();
        let replaced = match req.options[index] {
            Choice::DeclareBlock { minion } => self.engine.action().and_then(|a| match a.state {
                zvtes::actions::ActionState::Attempt(prev) if prev != minion => Some(prev),
                _ => None,
            }),
            _ => None,
        };
        let decided_at = self.told.len();
        self.told.push(Told::new(Fact::Decided(decision), false));
        let said = !untold_effects(&req.options[index]);
        match taken {
            Taken::Bot if self.solo => {}
            Taken::Bot | Taken::Revealed => self.snapshots.clear(),
            // Where an undo can land: a human's decision of its own.
            Taken::Human(_) => {
                if self.snapshots.len() == SNAPSHOTS {
                    self.snapshots.remove(0);
                }
                let bots = match self.solo {
                    true => self
                        .agents
                        .iter()
                        .map(|a| a.as_ref().map(|a| a.fork()))
                        .collect(),
                    false => Vec::new(),
                };
                self.snapshots.push(Snapshot {
                    at: self.history.len(),
                    engine: self.engine.clone(),
                    standing: self.standing.clone(),
                    bots,
                    struck: self.struck,
                    wake_declined: self.wake_declined.clone(),
                });
            }
            Taken::Passed | Taken::Order => {}
        }
        let win = crate::ids::window(req.window);
        let pref = &self.prefs[req.seat.index()];
        let smart_active = pref.prompt_mode == zvtes_api::spec::PromptMode::Smart
            && pref.stops.get(&win) != Some(&zvtes_api::spec::StopMode::Stop);
        if smart_active
            && matches!(taken, Taken::Human(_))
            && req.options[index] == Choice::Pass
            && matches!(
                req.window,
                WindowLabel::ActionBlock | WindowLabel::ActionBlocksDeclined
            )
        {
            let offered_wake = asked_shown.as_deref().is_some_and(|shown| {
                shown.iter().any(|&i| {
                    self.engine.is_wake_option(&req, i)
                        && self.engine.classify_option(&req, i)
                            == zvtes::relevance::OptionRelevance::Relevant
                })
            });
            if offered_wake {
                if let Some(a) = self.engine.action() {
                    let metric = match req.window {
                        WindowLabel::ActionBlock => a.stealth(&self.engine.state),
                        WindowLabel::ActionBlocksDeclined => {
                            i32::from(a.bleed_amount(&self.engine.state))
                        }
                        _ => 0,
                    };
                    let entry = WakeDeclined {
                        seat: req.seat,
                        action_serial: self.engine.state.action_serial,
                        window: req.window,
                        metric,
                        bleed_target: a.bleed_target,
                        blocked_count: a.blocked_by.len(),
                    };
                    self.wake_declined.retain(|w| {
                        !(w.seat == entry.seat
                            && w.action_serial == entry.action_serial
                            && w.window == entry.window)
                    });
                    self.wake_declined.push(entry);
                }
            }
        }
        if let Some((seat, favor)) = self.ordered.take() {
            self.standing.retain(|&(s, _)| s != seat);
            self.standing.push((seat, favor));
        }
        if stepping {
            self.engine.choose_stepping(index);
        } else {
            self.engine.choose(index);
        }
        self.prune_wake_declined();
        self.history.push((req.seat, taken));
        // A synchronous self-oust runs oust cascades (predator pool, yielded
        // contests, seized cards) that the option text never narrates.
        let oust_occurred = self.mark.as_ref().is_some_and(|m| {
            m.ledger
                .ousted
                .iter()
                .zip(&self.engine.state.seats)
                .any(|(&was, now)| !was && now.ousted)
        });
        self.observe(!said || oust_occurred);
        if let Some(prev) = replaced {
            if let Some(rel) = self.told[decided_at + 1..]
                .iter()
                .position(|t| matches!(t.fact, Fact::BlockFails { minion } if minion == prev))
            {
                let failed = self.told.remove(decided_at + 1 + rel);
                self.told.insert(decided_at, failed);
            }
        }
        stepping && self.engine.has_scene_resume()
    }

    /// The seat's knowledge: the cards its view shows, by id.
    fn knowledge(&self, seat: SeatId) -> Knowledge {
        let mut viewer = Viewer::new(Some(seat));
        let names = vec![String::new(); self.engine.state.seats.len()];
        let view = viewer.view(&self.engine, &self.dealt, &names);
        // Every card the view names: an object with a copy and an id.
        fn walk(v: &serde_json::Value, k: &mut Knowledge) {
            match v {
                serde_json::Value::Object(o) => {
                    if let (Some(_), Some(id)) =
                        (o.get("copy"), o.get("id").and_then(|i| i.as_u64()))
                    {
                        let crypt = o.get("crypt").and_then(|c| c.as_bool()).unwrap_or(false);
                        *k.entry((crypt, id as u32)).or_default() += 1;
                    }
                    o.values().for_each(|v| walk(v, k));
                }
                serde_json::Value::Array(a) => a.iter().for_each(|v| walk(v, k)),
                _ => {}
            }
        }
        let mut k = Knowledge::new();
        walk(
            &serde_json::to_value(&view).expect("views serialize"),
            &mut k,
        );
        k
    }

    /// Decisions to roll back on undo (`None` if forbidden): stops at a
    /// bot, standing vote, or revealed card—except in `solo` games, which
    /// undo back to the seat's previous decision.
    fn undo_depth(&self) -> Option<usize> {
        let req = self.pending.as_ref()?;
        if self.agents[req.seat.index()].is_some()
            || (!self.solo && self.standing.iter().any(|&(s, _)| s == req.seat))
        {
            return None;
        }
        // Against bots: back to the seat's previous decision of its own,
        // the bots', the passes and the orders since with it, while its
        // snapshot is kept (the bots answering again as they did).
        if self.solo {
            let k =
                1 + self.history.iter().rev().position(|(seat, taken)| {
                    *seat == req.seat && matches!(taken, Taken::Human(_))
                })?;
            let at = self.history.len() - k;
            return self.snapshots.iter().any(|s| s.at == at).then_some(k);
        }
        for (k, (seat, taken)) in self.history.iter().rev().enumerate() {
            if *seat != req.seat {
                return None;
            }
            match taken {
                Taken::Passed | Taken::Order => continue,
                Taken::Revealed | Taken::Bot => return None,
                Taken::Human(before) => {
                    let now = self.knowledge(*seat);
                    let learned = now
                        .iter()
                        .any(|(card, &n)| before.get(card).copied().unwrap_or(0) < n);
                    return (!learned).then_some(k + 1);
                }
            }
        }
        None
    }

    /// Reverts the seat's last decision (from snapshot or deal+replay,
    /// except in `solo` games once snapshots expire) and returns the
    /// number of engine decisions rolled back.
    pub fn undo(&mut self) -> Result<usize, Refused> {
        self.step();
        let Some(k) = self.undo_depth() else {
            return Err(Refused::NoUndo);
        };
        self.asked = None;
        let at = self.history.len() - k;
        let kept = self.snapshots.iter().position(|s| s.at == at);
        let mut engine = match kept {
            Some(i) => {
                let s = self.snapshots.swap_remove(i);
                self.snapshots.truncate(i);
                self.standing = s.standing;
                self.struck = s.struck;
                self.wake_declined = s.wake_declined;
                for (seat, bot) in s.bots.into_iter().enumerate() {
                    if bot.is_some() {
                        self.agents[seat] = bot;
                    }
                }
                s.engine
            }
            None => {
                self.snapshots.clear();
                self.wake_declined.clear();
                let log = &self.engine.log[..self.engine.log.len() - k];
                let mut engine = deal(self.seed, self.time_limit, &self.decks);
                for &index in log {
                    match engine.run() {
                        Step::Decision(_) => engine.choose(index),
                        Step::Over(_) => unreachable!("the log replays"),
                    }
                }
                // The strikes the view shows resolved, as replayed.
                self.struck = None;
                for n in engine.take_notes().unwrap_or_default().into_iter().rev() {
                    match n {
                        Note::Combat(c @ CombatNote::Strikes { .. }) => {
                            self.struck = Some(c);
                            break;
                        }
                        Note::Combat(CombatNote::Begins { .. } | CombatNote::Ends { .. }) => break,
                        _ => {}
                    }
                }
                engine
            }
        };
        // Combats, reveals, looks, plays, and actions since were already told.
        engine.notes = Some(Vec::new());
        engine.clear_checkpoints();
        engine.enable_checkpoints();
        self.engine = engine;
        self.history.truncate(at);
        self.pending = None;
        self.over = None;
        // The table as restored: what runs from here is told against it.
        let mark = Mark::of(&self.engine);
        self.places = mark.ledger.census.iter().map(|&(c, _, p)| (c, p)).collect();
        self.mark = Some(mark);
        self.told.clear();
        Ok(k)
    }

    fn wake_suppressed(&self, req: &DecisionRequest) -> bool {
        let Some(a) = self.engine.action() else {
            return false;
        };
        let serial = self.engine.state.action_serial;
        let bleed_target = a.bleed_target;
        let blocked_count = a.blocked_by.len();
        self.wake_declined.iter().any(|w| {
            if w.seat != req.seat
                || w.action_serial != serial
                || w.window != req.window
                || w.bleed_target != bleed_target
                || w.blocked_count != blocked_count
            {
                return false;
            }
            match req.window {
                WindowLabel::ActionBlock => a.stealth(&self.engine.state) >= w.metric,
                WindowLabel::ActionBlocksDeclined => {
                    i32::from(a.bleed_amount(&self.engine.state)) <= w.metric
                }
                _ => true,
            }
        })
    }

    fn smart_decision(&self, req: &DecisionRequest) -> SmartDecision {
        let dec = self.engine.smart_filter(req);
        let SmartDecision::Ask(mut shown) = dec else {
            return dec;
        };
        if !self.wake_suppressed(req) {
            return SmartDecision::Ask(shown);
        }
        let before = shown.len();
        shown.retain(|&i| !self.engine.is_wake_option(req, i));
        if shown.len() == before {
            return SmartDecision::Ask(shown);
        }
        let is_any_time = |i: usize| {
            self.engine.classify_option(req, i)
                == zvtes::relevance::OptionRelevance::Noise(
                    zvtes::relevance::NoiseReason::OutOfMomentAnyTime,
                )
        };
        let pause = shown
            .iter()
            .any(|&i| req.options[i] != Choice::Pass && !is_any_time(i));
        if !pause {
            shown.retain(|&i| !is_any_time(i));
        }
        if shown.len() == 1 && req.options[shown[0]] == Choice::Pass {
            return SmartDecision::AutoTake(shown[0]);
        }
        if shown.is_empty() {
            return SmartDecision::Ask((0..req.options.len()).collect());
        }
        SmartDecision::Ask(shown)
    }

    /// Indices of options shown to a human seat, delegating smart-pass
    /// classification to `Engine::smart_filter` plus per-action wake decline
    /// suppression.
    pub(crate) fn shown(&self, req: &DecisionRequest) -> Vec<usize> {
        if crate::describe::names_any_card(&self.engine) {
            return vec![0];
        }
        let all = (0..req.options.len()).collect::<Vec<_>>();
        let pref = &self.prefs[req.seat.index()];
        let win = crate::ids::window(req.window);
        if pref.stops.get(&win) == Some(&zvtes_api::spec::StopMode::Stop)
            || pref.prompt_mode == zvtes_api::spec::PromptMode::All
        {
            return all;
        }
        match self.smart_decision(req) {
            SmartDecision::Ask(shown) => shown,
            SmartDecision::AutoTake(i) => vec![i],
        }
    }

    /// The pending decision's options casting votes `favor`'s way, with
    /// `(index, votes, ballots)`: the seat's vampires', calling card's, and
    /// card-granted votes.
    pub fn casts(&self, req: &DecisionRequest, favor: bool) -> Vec<(usize, u8, u8)> {
        if !matches!(
            req.window,
            WindowLabel::ReferendumPolling | WindowLabel::BloodHuntPolling
        ) {
            return Vec::new();
        }
        let Some(ctx) = self.engine.referendum() else {
            return Vec::new();
        };
        // Pool-for-votes round: one pool at a time, not a vote order.
        if ctx.pressure.is_some() {
            return Vec::new();
        }
        req.options
            .iter()
            .enumerate()
            .filter_map(|(i, c)| match *c {
                Choice::CastVotes { minion, favor: f } if f == favor => {
                    let v = ctx.votes_cast(&self.engine.state, minion, favor);
                    let b = ctx.ballots_cast(&self.engine.state, minion, favor);
                    (v > 0 || b > 0).then_some((i, v, b))
                }
                Choice::CastCardVote { favor: f } if f == favor => Some((i, 1, 0)),
                Choice::CastGrantedVotes { favor: f } if f == favor => {
                    let n = self.engine.granted_votes(ctx).map_or(0, |(_, n, _)| n);
                    (n > 0).then_some((i, n, 0))
                }
                _ => None,
            })
            .collect()
    }

    /// The votes and prisci ballots castable now each way (`None`: none).
    pub fn votes(&self, req: &DecisionRequest) -> Option<zvtes_api::option::VoteTotals> {
        let sum = |favor| {
            self.casts(req, favor)
                .into_iter()
                .fold((0u8, 0u8), |(v, b), (_, dv, db)| {
                    (v.saturating_add(dv), b.saturating_add(db))
                })
        };
        let (favor, ballots_favor) = sum(true);
        let (against, ballots_against) = sum(false);
        (favor > 0 || against > 0 || ballots_favor > 0 || ballots_against > 0).then_some(
            zvtes_api::option::VoteTotals {
                favor,
                against,
                ballots_favor,
                ballots_against,
            },
        )
    }

    /// Queues a standing `vote_all` order for `seat` during this polling
    /// and returns the first matching vote option index.
    pub fn vote_all(&mut self, seat: SeatId, decision: u64, favor: bool) -> Result<usize, Refused> {
        self.seat_asked(seat, decision)?;
        let req = self.pending.as_ref().expect("checked");
        let Some(&(i, ..)) = self.casts(req, favor).first() else {
            return Err(Refused::NoVotes);
        };
        self.ordered = Some((req.seat, favor));
        Ok(i)
    }

    /// The allocation under way, while the decision asks its first
    /// recipient: (points, recipients with caps, at least how many given
    /// some).
    pub fn allocation(&self, req: &DecisionRequest) -> Option<zvtes::referendum::Allocation> {
        let a = self.engine.allocation()?;
        let asks = |r: Recipient| {
            req.options.iter().any(|c| match (*c, r) {
                (Choice::AllocateTo { seat, .. }, Recipient::Seat(s)) => seat == s,
                (Choice::AllocateToCard { card, .. }, Recipient::Card(k)) => card == k.0,
                _ => false,
            })
        };
        (req.window == WindowLabel::ReferendumTerms && asks(a.recipients[0])).then_some(a)
    }

    /// The options answering the allocation under way with `amounts` (in
    /// its recipients' order), one per step the engine asks — a recipient
    /// with a single possible amount is not asked — found on a copy.
    pub fn allocate(
        &mut self,
        seat: SeatId,
        decision: u64,
        amounts: &[u8],
    ) -> Result<Vec<usize>, Refused> {
        self.seat_asked(seat, decision)?;
        let req = self.pending.clone().expect("checked");
        let a = self.allocation(&req).ok_or(Refused::NoAllocation)?;
        if amounts.len() != a.recipients.len()
            || a.recipients
                .iter()
                .zip(&a.caps)
                .zip(amounts)
                .any(|((_, cap), &n)| cap.is_some_and(|c| n > c))
            || amounts.iter().map(|&n| u32::from(n)).sum::<u32>() != u32::from(a.points)
            || amounts.iter().filter(|&&n| n > 0).count() < usize::from(a.min_nonzero)
        {
            return Err(Refused::Allocation);
        }
        let mut probe = self.engine.clone();
        let mut picks = Vec::new();
        for (&r, &n) in a.recipients.iter().zip(amounts) {
            let Step::Decision(req) = probe.run() else {
                break;
            };
            let asked = req.options.iter().position(|c| match (*c, r) {
                (Choice::AllocateTo { seat, n: m }, Recipient::Seat(s)) => seat == s && m == n,
                (Choice::AllocateToCard { card, n: m }, Recipient::Card(k)) => {
                    card == k.0 && m == n
                }
                _ => false,
            });
            let other = req.options.iter().any(|c| match (*c, r) {
                (Choice::AllocateTo { seat, .. }, Recipient::Seat(s)) => seat == s,
                (Choice::AllocateToCard { card, .. }, Recipient::Card(k)) => card == k.0,
                _ => false,
            });
            match asked {
                Some(i) => {
                    probe.choose(i);
                    picks.push(i);
                }
                None if other => return Err(Refused::Allocation),
                // Not asked: its only amount.
                None => {}
            }
        }
        Ok(picks)
    }
}

/// Library indices the deciding seat may take by name in a search.
pub fn searched(req: &DecisionRequest) -> Vec<u16> {
    req.options
        .iter()
        .filter_map(|c| match *c {
            Choice::FindCard(card) if req.window == WindowLabel::LibrarySearch => Some(card),
            Choice::TakeFrom {
                zone: Zone::Library,
                card,
            } => Some(card),
            _ => None,
        })
        .collect()
}

/// True unless `c`'s option text already states its only synchronous
/// pool/blood/withdrawal change (exhaustive so new variants are audited).
fn untold_effects(c: &Choice) -> bool {
    match c {
        Choice::Transfer { .. }
        | Choice::Withdraw { .. }
        | Choice::BurnEdge
        | Choice::FollowPath { .. }
        | Choice::UnlockInfernal { .. }
        | Choice::BurnBloodForIntercept { .. }
        | Choice::BurnBloodFrom { .. }
        | Choice::WithdrawFromGame
        | Choice::CastCardVote { .. } => false,
        Choice::Pass
        | Choice::PayContest(_)
        | Choice::YieldContest(_)
        | Choice::Play { .. }
        | Choice::UseAbility { .. }
        | Choice::ResolveRider { .. }
        | Choice::ResolvePrinted { .. }
        | Choice::BurnInPlay { .. }
        | Choice::BurnPool
        | Choice::SetX(_)
        | Choice::Discard(_)
        | Choice::FindCard(_)
        | Choice::TakeFrom { .. }
        | Choice::Slot(_)
        | Choice::AshVampire(_)
        | Choice::DrawLibrary
        | Choice::DrawStored { .. }
        | Choice::Bottom(_)
        | Choice::TakeEquipment { .. }
        | Choice::TakeAction { .. }
        | Choice::DeclareBlock { .. }
        | Choice::PayRescue { .. }
        | Choice::CastVotes { .. }
        | Choice::CastEdge { .. }
        | Choice::BurnForVote { .. }
        | Choice::AllocateTo { .. }
        | Choice::ChooseSeat(_)
        | Choice::ChooseMinion(_)
        | Choice::ChooseClan(_)
        | Choice::ChooseCircle(_)
        | Choice::ChooseDiscipline(_)
        | Choice::ChooseCard(_)
        | Choice::AllocateToCard { .. }
        | Choice::DrawCrypt
        | Choice::InfluenceOut { .. }
        | Choice::Merge { .. }
        | Choice::HandStrike
        | Choice::UseManeuver
        | Choice::UsePress
        | Choice::UsePrevent
        | Choice::PayBlockToll
        | Choice::PayToCancel
        | Choice::StrikeCombatEnds
        | Choice::RoundStrike { .. }
        | Choice::TakeDamageAfterResolution
        | Choice::CommittedStrike
        | Choice::BurnWeaponStrike { .. }
        | Choice::EmployFromHand { .. }
        | Choice::UnlockForBlood { .. }
        | Choice::ContinueAction
        | Choice::GainStrength
        | Choice::BurnBloodToAvoid
        | Choice::BurnCorruptionToFail { .. }
        | Choice::BurnCorruptionToUnlock { .. }
        | Choice::Diablerise
        | Choice::CancelCombat
        | Choice::SkipTurn
        | Choice::TorporAfterResolution
        | Choice::MeetAs { .. }
        | Choice::EndCombat
        | Choice::CastGrantedVotes { .. }
        | Choice::Version { .. } => true,
    }
}

#[cfg(test)]
mod tests {
    use zvtes::actions::ActionState;
    use zvtes::cards::{AbilitySource, Target};
    use zvtes::combat::Step as CombatStep;
    use zvtes::copies::CopyId;
    use zvtes::decision::{ActionKind, WindowLabel};
    use zvtes::decks::Deck;
    use zvtes::game::Phase;
    use zvtes::ids::MinionId;
    use zvtes::state::{find_card, find_library, CardId, CardInPlay};
    use zvtes_api::event::EventKind;
    use zvtes_api::spec::PromptMode;

    use super::*;

    /// A session over three precon decks, its engine to be replaced.
    fn session() -> (Session, Vec<(u16, u8)>) {
        let decks: Vec<Resolved> = (0..3)
            .map(|i| {
                let d = Deck::precon(i);
                Resolved {
                    crypt: d.crypt.to_vec(),
                    library: d.library.to_vec(),
                }
            })
            .collect();
        let crypt = decks[0].crypt.clone();
        let s = Session::new(1, None, decks, (0..3).map(|_| None).collect());
        (s, crypt)
    }

    /// A bare table where seat 0 announces a withdrawal at its unlock
    /// phase (its library and hand empty), seat 2's vampire bleeding it
    /// after if `bleed`; the events a viewer is told until seat 0 is out of
    /// the game or its next turn comes, and the last view.
    fn withdrawal_told(bleed: bool) -> (Vec<EventKind>, zvtes_api::view::TableView) {
        let (mut s, crypt) = session();
        let mut e = Engine::bare(3);
        for (seat, &(card, _)) in crypt.iter().take(3).enumerate() {
            e.add_minion(SeatId(seat as u8), card, 4, false);
        }
        e.notes = Some(Vec::new());
        s.engine = e;
        s.observe(false);
        let names = vec![String::new(); 3];
        let mut v = crate::view::Viewer::new(None);
        v.view(&s.engine, &s.dealt, &names);
        let mut told = Vec::new();
        let (mut announced, mut bled) = (false, false);
        for _ in 0..100 {
            let Step::Decision(req) = s.engine.run() else {
                panic!("a decision");
            };
            s.observe(true);
            told.extend(
                s.take_told()
                    .iter()
                    .filter_map(|t| v.event(&s.engine, &s.dealt, t)),
            );
            let at = |c: &Choice| req.options.iter().position(|o| o == c);
            let bleeds = Choice::TakeAction {
                minion: MinionId(2),
                action: ActionKind::Bleed,
                target: None,
            };
            if s.engine.state.seats[0].withdrew {
                break;
            }
            let i = match req.seat {
                SeatId(0) if !announced => at(&Choice::WithdrawFromGame),
                SeatId(0) if req.window == WindowLabel::UnlockAbilities => break,
                SeatId(2) if bleed && announced && !bled => at(&bleeds),
                _ => None,
            };
            announced |= i.is_some() && req.seat == SeatId(0);
            bled |= i.is_some() && req.seat == SeatId(2);
            s.engine
                .choose(i.or_else(|| at(&Choice::Pass)).unwrap_or(0));
        }
        let view = v.view(&s.engine, &s.dealt, &names);
        (told, view)
    }

    /// Two maneuvers told in one batch (a seat's, then its opponent's back)
    /// each name the range it moved to, not where the batch left the
    /// combat (`PlayNote::range`).
    #[test]
    fn maneuvers_told_in_one_batch_name_each_its_range() {
        use zvtes_api::ids::Range;
        let (mut s, _) = session();
        let plain = |clan: &str| {
            (0..zvtes::crypt::CRYPT.len() as u16)
                .find(|&i| {
                    let c = &zvtes::crypt::CRYPT[i as usize];
                    c.clan == clan && c.capacity >= 4 && zvtes::cards::vampire(i).is_none()
                })
                .expect("a vampire")
        };
        let mut e = Engine::bare(3);
        let a = e.add_minion(SeatId(0), plain("Brujah"), 4, false);
        e.add_minion(SeatId(0), plain("Brujah"), 4, false);
        let b = e.add_minion(SeatId(1), plain("Gangrel"), 4, false);
        e.add_minion(SeatId(2), plain("Ventrue"), 4, false);
        for seat in [0, 1] {
            e.state.seats[seat].hand.push(find_library("Fake Out"));
        }
        e.notes = Some(Vec::new());
        s.engine = e;
        s.observe(false);
        let names = vec![String::new(); 3];
        let mut v = crate::view::Viewer::new(None);
        v.view(&s.engine, &s.dealt, &names);
        let bleed = Choice::TakeAction {
            minion: a,
            action: ActionKind::Bleed,
            target: None,
        };
        let mut played = 0;
        for _ in 0..60 {
            let Step::Decision(req) = s.engine.run() else {
                panic!("a decision");
            };
            s.observe(true);
            let at = |c: &Choice| req.options.iter().position(|o| o == c);
            let fake = req.options.iter().position(|o| {
                matches!(o, Choice::Play { card, .. }
                    if s.engine.state.seats[req.seat.index()].hand[*card as usize]
                        == find_library("Fake Out"))
            });
            let i = at(&bleed)
                .or_else(|| at(&Choice::DeclareBlock { minion: b }))
                .or(fake);
            played += usize::from(fake.is_some() && i == fake);
            if played == 2 && i.is_none() {
                break;
            }
            s.engine
                .choose(i.or_else(|| at(&Choice::Pass)).unwrap_or(0));
        }
        assert_eq!(played, 2, "both maneuvers played");
        // Told at once, as a batch of bot decisions is.
        let ranges: Vec<_> = s
            .take_told()
            .iter()
            .filter_map(|t| v.event(&s.engine, &s.dealt, t))
            .filter_map(|k| match k {
                EventKind::Resolved { effects, .. } => effects
                    .iter()
                    .find(|f| f.kind == zvtes_api::option::EffectKind::Maneuver)
                    .map(|f| f.range),
                _ => None,
            })
            .collect();
        assert_eq!(ranges, vec![Some(Range::Long), Some(Range::Close)]);
    }

    #[test]
    fn protected_district_resolves_votes_in_referendum_and_bleed_in_action() {
        use zvtes::decision::WindowLabel;
        use zvtes_api::option::EffectKind;

        let run_case = |referendum: bool| -> (String, Vec<zvtes_api::option::Effect>) {
            let (mut s, _) = session();
            let mut e = Engine::bare(3);
            let caller = e.add_minion(SeatId(0), zvtes::state::find_card("Arika"), 11, false);
            let primogen = zvtes::crypt::CRYPT
                .iter()
                .position(|c| c.title == zvtes::crypt::Title::Primogen)
                .expect("a Primogen") as u16;
            e.add_minion(SeatId(1), primogen, 5, false);
            if referendum {
                e.state.seats[0]
                    .hand
                    .push(find_library("Ancilla Empowerment"));
            }
            e.state.seats[1]
                .hand
                .push(find_library("Protected District"));
            for seat in &mut e.state.seats {
                seat.library.push(find_library("Blood Doll"));
            }
            e.notes = Some(Vec::new());
            s.engine = e;
            s.observe(false);
            let seat_names = vec!["Ann".into(), "Ben".into(), "Cal".into()];
            let mut v = crate::view::Viewer::new(None);
            let view = v.view(&s.engine, &s.dealt, &seat_names);
            let mut known = zvtes_text::Names::new(crate::cards::cards());
            known.see(&view);
            let pd = find_library("Protected District");
            let ae = find_library("Ancilla Empowerment");
            let mut found = None;
            for _ in 0..40 {
                let Step::Decision(req) = s.engine.run() else {
                    break;
                };
                s.observe(true);
                for t in s.take_told() {
                    if let Some(ev) = v.event(&s.engine, &s.dealt, &t) {
                        known.hear(&ev);
                        if let EventKind::Resolved { effects, .. } = &ev {
                            let txt = zvtes_text::event(&ev, &known).unwrap_or_default();
                            if txt.starts_with("Protected District") {
                                found = Some((txt, effects.clone()));
                            }
                        }
                    }
                }
                if found.is_some() {
                    break;
                }
                let pick = req
                    .options
                    .iter()
                    .position(|c| match *c {
                        Choice::Play { card, .. } if referendum && req.seat == SeatId(0) => {
                            s.engine.state.seats[0].hand[card as usize] == ae
                        }
                        Choice::TakeAction {
                            minion,
                            action: ActionKind::Bleed,
                            ..
                        } if !referendum && minion == caller => true,
                        Choice::Play { card, .. } if req.seat == SeatId(1) => {
                            let ok_win = if referendum {
                                req.window == WindowLabel::ReferendumPolling
                            } else {
                                req.window == WindowLabel::ActionBlock
                            };
                            ok_win && s.engine.state.seats[1].hand[card as usize] == pd
                        }
                        _ => false,
                    })
                    .or_else(|| req.options.iter().position(|c| matches!(c, Choice::Pass)))
                    .unwrap_or(0);
                s.engine.choose(pick);
            }
            found.expect("Protected District resolved")
        };

        let (ref_txt, ref_eff) = run_case(true);
        assert_eq!(ref_txt, "Protected District resolves: +3 votes against");
        assert!(ref_eff.iter().any(|ef| {
            ef.kind == EffectKind::Votes && ef.n == Some(3) && ef.favor == Some(false)
        }));
        assert!(!ref_eff.iter().any(|ef| ef.kind == EffectKind::Bleed));

        let (bld_txt, bld_eff) = run_case(false);
        assert_eq!(bld_txt, "Protected District resolves: -3 bleed");
        assert!(bld_eff
            .iter()
            .any(|ef| ef.kind == EffectKind::Bleed && ef.n == Some(-3)));
        assert!(!bld_eff.iter().any(|ef| ef.kind == EffectKind::Votes));
    }

    /// An optional maneuver (Darkness Within [OBT]) is banked, taken later
    /// either way: offered, it names no range.
    #[test]
    fn an_optional_maneuver_names_no_range() {
        let find = |clan: &str, disc: Option<&str>| {
            (0..zvtes::crypt::CRYPT.len() as u16)
                .find(|&i| {
                    let c = &zvtes::crypt::CRYPT[i as usize];
                    c.capacity >= 4
                        && zvtes::cards::vampire(i).is_none()
                        && disc.map_or(c.clan == clan, |d| c.disciplines.contains(&d))
                })
                .expect("a vampire")
        };
        let mut e = Engine::bare(3);
        let a = e.add_minion(SeatId(0), find("", Some("OBT")), 4, false);
        e.add_minion(SeatId(0), find("Brujah", None), 4, false);
        let b = e.add_minion(SeatId(1), find("Gangrel", None), 4, false);
        e.add_minion(SeatId(2), find("Ventrue", None), 4, false);
        e.state.seats[0].hand.push(find_library("Darkness Within"));
        let bleed = Choice::TakeAction {
            minion: a,
            action: ActionKind::Bleed,
            target: None,
        };
        let within = Choice::Play {
            card: 0,
            mode: 1,
            actor: Some(a),
            target: Target::None,
        };
        let names = crate::describe::EngineNames;
        for _ in 0..60 {
            let Step::Decision(req) = e.run() else {
                panic!("a decision");
            };
            let at = |c: &Choice| req.options.iter().position(|o| o == c);
            if at(&within).is_some() {
                let m: Vec<_> = crate::describe::effects(&e, &req, &within, &names)
                    .into_iter()
                    .filter(|f| f.kind == zvtes_api::option::EffectKind::Maneuver)
                    .collect();
                assert_eq!(m.len(), 1, "{m:?}");
                assert_eq!(
                    (m[0].detail.as_deref(), m[0].range),
                    (Some("optional"), None)
                );
                assert_eq!(
                    zvtes_text::label(&m, &zvtes_text::Names::new(crate::cards::cards())),
                    "an optional maneuver"
                );
                return;
            }
            let i = at(&bleed).or_else(|| at(&Choice::DeclareBlock { minion: b }));
            e.choose(i.or_else(|| at(&Choice::Pass)).unwrap_or(0));
        }
        panic!("Darkness Within [OBT] offered");
    }

    /// A blocker whose Methuselah a combat card's cost ousted (Pack Alpha
    /// employing a Dog Pack with the last pool) is named nowhere after: the
    /// action's end tells no blocker, no view an unnumbered one.
    #[test]
    fn a_blocker_ousted_with_its_methuselah_is_told_as_none() {
        let (mut s, _) = session();
        let vampire = |clan: &str, disc: &str| {
            (0..zvtes::crypt::CRYPT.len() as u16)
                .find(|&i| {
                    let c = &zvtes::crypt::CRYPT[i as usize];
                    c.clan == clan
                        && c.capacity >= 4
                        && c.disciplines.contains(&disc)
                        && zvtes::cards::vampire(i).is_none()
                })
                .expect("a vampire")
        };
        let mut e = Engine::bare(3);
        let a = e.add_minion(SeatId(0), vampire("Brujah", "pot"), 4, false);
        e.add_minion(SeatId(0), vampire("Brujah", "pot"), 4, false);
        let b = e.add_minion(SeatId(1), vampire("Gangrel", "ani"), 4, false);
        e.add_minion(SeatId(2), vampire("Ventrue", "dom"), 4, false);
        for name in ["Pack Alpha", "Dog Pack"] {
            e.state.seats[1].hand.push(find_library(name));
        }
        e.state.seats[1].pool = 2;
        for (i, m) in e.state.minions.iter_mut().enumerate() {
            m.copy = zvtes::copies::Untracked(CopyId(i as u16 + 1));
        }
        e.notes = Some(Vec::new());
        s.engine = e;
        s.observe(false);
        let names = vec![String::new(); 3];
        let mut v = crate::view::Viewer::new(None);
        v.view(&s.engine, &s.dealt, &names);
        let mut told = Vec::new();
        for _ in 0..40 {
            let Step::Decision(req) = s.engine.run() else {
                panic!("a decision");
            };
            s.observe(true);
            told.extend(
                s.take_told()
                    .iter()
                    .filter_map(|t| v.event(&s.engine, &s.dealt, t)),
            );
            let view = v.view(&s.engine, &s.dealt, &names);
            assert!(
                view.action
                    .as_ref()
                    .is_none_or(|x| x.blocker != Some(u32::MAX)),
                "an unnumbered blocker shown"
            );
            if s.engine.state.seats[1].ousted && s.engine.action().is_none() {
                break;
            }
            let at = |c: &Choice| req.options.iter().position(|o| o == c);
            let i = at(&Choice::TakeAction {
                minion: a,
                action: ActionKind::Bleed,
                target: None,
            })
            .or_else(|| at(&Choice::DeclareBlock { minion: b }))
            .or_else(|| {
                req.options.iter().position(|o| {
                    matches!(o, Choice::Play { card: 0, mode: 0, actor: Some(m), .. } if *m == b)
                })
            });
            s.engine
                .choose(i.or_else(|| at(&Choice::Pass)).unwrap_or(0));
        }
        assert!(s.engine.state.seats[1].ousted, "ousted");
        let end = told
            .iter()
            .find_map(|t| match t {
                EventKind::ActionEnds { blocker, .. } => Some(*blocker),
                _ => None,
            })
            .expect("the action told ended");
        assert_eq!(end, None, "no blocker named");
    }

    /// A withdrawal kept is told `withdrawal_announced` then `withdrew`,
    /// never `ousted`; the view shows the seat out of the game, withdrawn
    /// (protocol.md §9; ANK 20180813; rules-qa 90.9).
    #[test]
    fn a_withdrawal_is_told() {
        let (told, view) = withdrawal_told(false);
        let at = |k: &EventKind| told.iter().position(|t| t == k);
        let announced = at(&EventKind::WithdrawalAnnounced { seat: 0 }).expect("announced");
        let withdrew = at(&EventKind::Withdrew { seat: 0 }).expect("withdrew");
        assert!(announced < withdrew);
        assert!(!told.iter().any(|t| matches!(t, EventKind::Ousted { .. })));
        let s = &view.seats[0];
        assert!(s.ousted && s.withdrew && !s.withdrawing);
    }

    /// A withdrawal broken by a pool loss is told `withdrawal_broken`, the
    /// seat still in the game (ANK 20180813).
    #[test]
    fn a_broken_withdrawal_is_told() {
        let (told, view) = withdrawal_told(true);
        assert!(
            told.contains(&EventKind::WithdrawalBroken { seat: 0 }),
            "{told:?}"
        );
        let s = &view.seats[0];
        assert!(!s.ousted && !s.withdrew && !s.withdrawing);
    }

    /// A card an effect reveals is told to every seat with its id, no copy
    /// number (it stays in its hidden place): a crypt's top, as Mesu
    /// Bedshet reveals it (the engine's `Note::Reveal`).
    #[test]
    fn a_revealed_card_is_told_to_every_seat() {
        let (mut s, _) = session();
        s.observe(false);
        let top = *s.engine.state.seats[0].crypt.last().expect("a crypt");
        s.engine
            .notes
            .as_mut()
            .expect("noting")
            .push(Note::Reveal(zvtes::game::Reveal {
                seat: SeatId(0),
                card: top,
                crypt: true,
            }));
        s.observe(true);
        let fact = s
            .told
            .iter()
            .find(|t| matches!(t.fact, Fact::Revealed { .. }))
            .expect("the reveal observed")
            .clone();
        for seat in 0..3 {
            let mut v = crate::view::Viewer::new(Some(SeatId(seat)));
            let told = v.event(&s.engine, &s.dealt, &fact);
            let Some(zvtes_api::event::EventKind::Revealed { seat: from, card }) = told else {
                panic!("seat {seat}: {told:?}");
            };
            assert_eq!(from, 0);
            assert_eq!(
                card.id,
                Some(zvtes::crypt::CRYPT[top as usize].id),
                "seat {seat}"
            );
            assert!(card.crypt && card.copy.is_none(), "seat {seat}: {card:?}");
        }
    }

    /// The game to the next human decision a seat can take back: its
    /// first options taken until one is undoable.
    fn to_undoable(s: &mut Session) {
        for _ in 0..200 {
            match s.advance() {
                Next::Ask { undo: true, .. } => return,
                Next::Ask { shown, .. } => {
                    let t = s.human();
                    s.take(shown[0], t);
                }
                Next::Take { index, taken } => s.take(index, taken),
                Next::Over => panic!("over"),
            }
        }
        panic!("no undoable decision");
    }

    /// No undo past a revealed card (its place restored, the card known);
    /// and the replay an undo deals again tells no reveal anew.
    #[test]
    fn a_reveal_bars_the_undo() {
        let (mut s, _) = session();
        to_undoable(&mut s);
        let top = *s.engine.state.seats[0].crypt.last().expect("a crypt");
        s.engine
            .notes
            .as_mut()
            .expect("noting")
            .push(Note::Reveal(zvtes::game::Reveal {
                seat: SeatId(0),
                card: top,
                crypt: true,
            }));
        s.observe(true);
        assert!(matches!(s.undo(), Err(Refused::NoUndo)), "barred");
    }

    /// Grendel's crypt top, seen by his controller (round 33): a top newly
    /// seen bars the undo as a reveal does; one he does not see (in
    /// torpor) does not.
    #[test]
    fn a_crypt_top_seen_bars_the_undo() {
        let (mut s, _) = session();
        to_undoable(&mut s);
        let seat = s.pending.as_ref().expect("a decision").seat;
        let grendel = find_card("Grendel the Worm-Eaten");
        let g = s.engine.add_minion(seat, grendel, 4, true);
        assert!(s.undo_depth().is_some(), "in torpor: unseen");
        s.engine.state.minions[g.index()].in_torpor = false;
        assert!(s.undo_depth().is_none(), "barred");
    }

    /// Tusk's library top, likewise.
    #[test]
    fn a_library_top_seen_bars_the_undo() {
        let (mut s, _) = session();
        to_undoable(&mut s);
        let seat = s.pending.as_ref().expect("a decision").seat;
        let tusk = zvtes::crypt::CRYPT
            .iter()
            .position(|c| c.name == "Tusk, The Talebearer" && !c.adv)
            .expect("Tusk") as u16;
        let t = s.engine.add_minion(seat, tusk, 4, true);
        assert!(s.undo_depth().is_some(), "in torpor: unseen");
        s.engine.state.minions[t.index()].in_torpor = false;
        assert!(s.undo_depth().is_none(), "barred");
    }

    /// A fact names its minion by the copy it had when told: a merge
    /// before the next view (the bots' turns between two of the human's)
    /// gives the minion the advanced card's copy, one the viewer never
    /// saw before.
    #[test]
    fn a_fact_names_its_minion_as_it_was_when_told() {
        use zvtes::copies::Untracked;
        use zvtes::state::{Minion, MinionKind};
        let (mut s, crypt) = session();
        s.observe(false);
        let names = vec![String::new(); 3];
        let mut v = crate::view::Viewer::new(Some(SeatId(1)));
        let mut m = Minion::new(SeatId(0), MinionKind::Vampire(crypt[0].0), 3);
        m.copy = Untracked(CopyId(500));
        s.engine.state.minions.push(m);
        let i = s.engine.state.minions.len() - 1;
        s.observe(true);
        v.view(&s.engine, &s.dealt, &names);
        let seen = v.numbering.get(CopyId(500)).expect("in sight").0;
        s.take_told();
        s.engine.state.minions[i].blood = 2;
        s.observe(true);
        s.engine.state.minions[i].merged_copy = Untracked(CopyId(500));
        s.engine.state.minions[i].copy = Untracked(CopyId(501));
        v.view(&s.engine, &s.dealt, &names);
        let told: Vec<_> = s
            .take_told()
            .iter()
            .filter_map(|t| v.event(&s.engine, &s.dealt, t))
            .collect();
        assert!(
            told.iter().any(|k| matches!(
                k,
                zvtes_api::event::EventKind::Blood { minion, delta: -1, .. } if *minion == seen
            )),
            "{told:?}"
        );
    }

    /// A hand looked at is told to its viewer alone, its cards as they
    /// stood: SchreckNET locked after a passed referendum (the look ends
    /// with the action, a view after it hides the hand again).
    #[test]
    fn a_look_at_a_hand_is_told_to_its_viewer_alone() {
        let (mut s, _) = session();
        let mut e = Engine::bare(3);
        for seat in &mut e.state.seats {
            seat.pool = 10;
        }
        e.state.turn = 4;
        let caller = e.add_minion(SeatId(0), find_card("Tara"), 4, false);
        e.add_minion(SeatId(0), find_card("Crystal Lynn"), 4, false);
        e.add_minion(SeatId(1), find_card("Donny Kowalczyk"), 4, false);
        e.add_minion(SeatId(2), find_card("Madison"), 4, false);
        let net = find_library("SchreckNET");
        e.state
            .cards
            .push(CardInPlay::entering(net, CopyId::NONE, SeatId(0), None, 0));
        let net = CardId(e.state.cards.len() as u32 - 1);
        e.state.seats[0]
            .hand
            .push(find_library("Kine Resources Contested"));
        e.state.seats[1].hand.push(find_library("Minion Tap"));
        e.notes = Some(Vec::new());
        s.engine = e;
        s.observe(false);
        let kine = Choice::Play {
            card: 0,
            mode: 0,
            actor: Some(caller),
            target: Target::None,
        };
        let look = Choice::UseAbility {
            source: AbilitySource::Card(net),
            ability: 0,
            actor: None,
            target: Target::Seat(SeatId(1)),
        };
        let wanted = [
            kine,
            Choice::AllocateTo {
                seat: SeatId(0),
                n: 3,
            },
            Choice::CastVotes {
                minion: caller,
                favor: true,
            },
            look,
        ];
        let mut looked = false;
        for _ in 0..200 {
            let Step::Decision(req) = s.engine.run() else {
                panic!("a decision");
            };
            let i = wanted
                .iter()
                .find_map(|w| req.options.iter().position(|o| o == w))
                .or_else(|| {
                    req.options
                        .iter()
                        .position(|o| matches!(o, Choice::Pass | Choice::HandStrike))
                })
                .unwrap_or(0);
            looked = req.options[i] == look;
            s.engine.choose(i);
            if looked {
                break;
            }
        }
        assert!(looked, "SchreckNET used");
        let cards = s.engine.state.seats[1].hand.to_vec();
        assert!(!cards.is_empty());
        s.observe(true);
        let fact = s
            .told
            .iter()
            .find(|t| matches!(t.fact, Fact::Looked(_)))
            .expect("the look observed")
            .clone();
        for seat in [Some(0), Some(1), Some(2), None] {
            let mut v = crate::view::Viewer::new(seat.map(SeatId));
            let told = v.event(&s.engine, &s.dealt, &fact);
            match told {
                Some(zvtes_api::event::EventKind::Looked {
                    seat: of, cards: c, ..
                }) => {
                    assert_eq!((seat, of), (Some(0), 1));
                    let ids: Vec<_> = cards
                        .iter()
                        .map(|&k| Some(zvtes::library::LIBRARY[k as usize].id))
                        .collect();
                    assert_eq!(c.iter().map(|c| c.id).collect::<Vec<_>>(), ids);
                    assert!(c.iter().all(|c| c.copy.is_none() && !c.crypt));
                }
                None => assert_ne!(seat, Some(0), "told to its viewer"),
                other => panic!("seat {seat:?}: {other:?}"),
            }
        }
    }

    /// A hand looked at bars the undo, as a reveal does: undone, the look
    /// would be known.
    #[test]
    fn a_look_bars_the_undo() {
        let (mut s, _) = session();
        to_undoable(&mut s);
        let cards = s.engine.state.seats[1].hand.to_vec();
        s.engine
            .notes
            .as_mut()
            .expect("noting")
            .push(Note::Look(zvtes::game::Look {
                viewer: SeatId(0),
                seat: SeatId(1),
                cards,
                zone: zvtes::game::LookedZone::Hand,
            }));
        s.observe(true);
        assert!(matches!(s.undo(), Err(Refused::NoUndo)), "barred");
    }

    /// The notes told in their order, a change to the table in its
    /// place among them, with its cause (`Note::Ledger`).
    #[test]
    fn the_notes_and_the_table_s_changes_are_told_in_their_order() {
        use zvtes::notes::{Cause, Source};
        let (mut s, _) = session();
        s.observe(false);
        let m = [zvtes::ids::MinionId(0), zvtes::ids::MinionId(1)];
        let top = *s.engine.state.seats[0].crypt.last().expect("a crypt");
        let villein = zvtes::state::find_library("Villein");
        let play = zvtes::game::PlayNote {
            seat: SeatId(0),
            card: villein,
            copy: CopyId::NONE,
            mode: 0,
            actor: None,
            target: Target::None,
            canceled: false,
            no_effect: false,
            range: None,
        };
        let mut paid = s.engine.table();
        paid.pools[0] -= 1;
        let cost = Cause::Cost(Source::Played {
            card: villein,
            copy: CopyId::NONE,
        });
        s.engine.notes = Some(vec![
            Note::Combat(CombatNote::Begins { minions: m }),
            Note::Play(play),
            Note::Reveal(zvtes::game::Reveal {
                seat: SeatId(0),
                card: top,
                crypt: true,
            }),
            Note::Ledger {
                ledger: Box::new(paid),
                cause: Some(cost),
            },
            Note::Combat(CombatNote::Ends { minions: m }),
        ]);
        let before = s.told.len();
        s.observe(true);
        let order: Vec<&str> = s.told[before..]
            .iter()
            .filter_map(|t| match t.fact {
                Fact::Combat(CombatNote::Begins { .. }) => Some("begins"),
                Fact::Revealed { .. } => Some("revealed"),
                Fact::Played(_) => Some("played"),
                Fact::Pool {
                    delta: -1,
                    cause: Some(c),
                    ..
                } if c == cost => Some("paid"),
                Fact::Combat(CombatNote::Ends { .. }) => Some("ends"),
                _ => None,
            })
            .collect();
        assert_eq!(order, vec!["begins", "played", "revealed", "paid", "ends"]);
    }

    /// A legal no-op is hidden under `PromptMode::Smart`, shown under
    /// `PromptMode::All`: Powerbase: Madrid's burn with no counter
    /// (rules-qa 17.4), shown again once the card has a counter.
    #[test]
    fn a_legal_no_op_is_hidden_with_the_opportunities_off() {
        let (mut s, crypt) = session();
        let mut e = Engine::bare(3);
        let m = e.add_minion(SeatId(0), crypt[0].0, 4, false);
        e.add_minion(SeatId(0), crypt[1].0, 4, false);
        e.add_minion(SeatId(1), crypt[2].0, 4, false);
        let madrid = find_library("Powerbase: Madrid");
        e.state.cards.push(CardInPlay::entering(
            madrid,
            CopyId::NONE,
            SeatId(1),
            None,
            0,
        ));
        let id = CardId(e.state.cards.len() as u32 - 1);
        e.notes = Some(Vec::new());
        s.engine = e;
        let Step::Decision(req) = s.engine.run() else {
            panic!("a decision");
        };
        let burn = Choice::UseAbility {
            source: AbilitySource::Card(id),
            ability: 2,
            actor: Some(m),
            target: Target::None,
        };
        let i = req
            .options
            .iter()
            .position(|o| *o == burn)
            .expect("the burn offered");
        assert!(s.shown(&req).contains(&i), "shown under `PromptMode::All`");
        s.set_prompt_mode(PromptMode::Smart);
        let shown = s.shown(&req);
        assert!(!shown.contains(&i), "hidden under `PromptMode::Smart`");
        assert!(shown.len() > 1, "the rest shown: {shown:?}");
        s.engine.state.cards[id.index()].counters = 1;
        assert!(s.shown(&req).contains(&i), "a counter to burn: shown");
    }

    /// Unreachable block attempts stay offered and prompted under
    /// `PromptMode::Smart` (rules-qa 73.8) so players explicitly decline to
    /// block on directed and undirected prey/predator actions (while
    /// `Engine::block_can_reach` stays false for bot masking).
    #[test]
    fn an_unreachable_block_attempt_still_prompts_under_smart_mode() {
        let (mut s, _) = session();
        let mut e = Engine::bare(3);
        let h = e.add_minion(SeatId(0), find_card("Madison"), 4, false);
        e.add_minion(SeatId(0), find_card("Crystal Lynn"), 4, false);
        let z = e.add_minion(SeatId(1), find_card("Donny Kowalczyk"), 4, false);
        e.notes = Some(Vec::new());
        s.engine = e;
        let Step::Decision(req) = s.engine.run() else {
            panic!("a decision");
        };
        let hunt = Choice::TakeAction {
            minion: h,
            action: ActionKind::Hunt,
            target: None,
        };
        let i = req.options.iter().position(|o| *o == hunt).expect("hunt");
        s.engine.choose(i);
        let Step::Decision(req) = s.engine.run() else {
            panic!("a decision");
        };
        assert_eq!(req.window, WindowLabel::ActionBlock);
        let block = Choice::DeclareBlock { minion: z };
        let i = req
            .options
            .iter()
            .position(|o| *o == block)
            .expect("the attempt offered");
        assert!(!s.engine.block_can_reach(req.seat, z));
        assert!(s.shown(&req).contains(&i), "shown under `PromptMode::All`");
        s.set_prompt_mode(PromptMode::Smart);
        let shown = s.shown(&req);
        assert!(shown.contains(&i), "still shown under `PromptMode::Smart`");
        assert!(matches!(s.advance(), Next::Ask { .. }));
    }
    /// A wake as an action card is played is shown under
    /// `PromptMode::Smart` only when the woken minion could then cancel the
    /// card (owner, 2026-10-25; rules-qa 96.4): with Rewind Time in hand, not
    /// without, nor with it the wake's replacement to come.
    #[test]
    fn a_wake_as_a_card_is_played_is_hidden_with_the_opportunities_off_unless_it_cancels() {
        // A V5 vampire with `disc` and no printed text (no more decisions).
        let with = |disc: &str| {
            (0..zvtes::crypt::CRYPT.len() as u16)
                .find(|&i| {
                    zvtes::crypt::CRYPT[i as usize].disciplines.contains(&disc)
                        && zvtes::cards::vampire(i).is_none()
                })
                .expect("a vampire")
        };
        // Rewind Time in hand; on the library alone, drawn as the wake's
        // replacement: not yet the seat's to know of.
        // A third seat able to answer the wake itself (Direct Intervention
        // as it is played) changes nothing.
        for (rewind, top, answer) in [
            (true, false, false),
            (true, false, true),
            (false, false, false),
            (false, true, false),
        ] {
            let (mut s, _) = session();
            let mut e = Engine::bare(3);
            if answer {
                e.add_minion(SeatId(2), with("dom"), 4, false);
                let di = find_library("Direct Intervention");
                e.state.seats[2].hand.put(di, CopyId::NONE);
            }
            let a = e.add_minion(SeatId(0), with("dom"), 4, false);
            e.add_minion(SeatId(0), find_card("Madison"), 4, false);
            let t = e.add_minion(SeatId(1), with("dom"), 4, false);
            // Temporis, for Rewind Time (a free beast slot).
            let slots = &mut e.state.minions[t.index()].beast_disciplines;
            *slots.iter_mut().find(|d| d.is_none()).expect("a free slot") = Some("tem");
            e.state.minions[t.index()].locked = true;
            let govern = find_library("Govern the Unaligned");
            e.state.seats[0].hand.put(govern, CopyId::NONE);
            let mut hand = vec!["On the Qui Vive", "Eluding the Arms of Morpheus"];
            if rewind {
                hand.push("Rewind Time");
            }
            for c in hand {
                e.state.seats[1].hand.put(find_library(c), CopyId::NONE);
            }
            s.engine = e;
            let Step::Decision(req) = s.engine.run() else {
                panic!("a decision");
            };
            let i = req
                .options
                .iter()
                .position(|o| matches!(o, Choice::Play { actor: Some(x), .. } if *x == a))
                .expect("Govern the Unaligned offered");
            s.engine.choose(i);
            let Step::Decision(req) = s.engine.run() else {
                panic!("a decision");
            };
            assert_eq!(
                (req.seat, req.window),
                (SeatId(1), WindowLabel::CardAsPlayed)
            );
            if top {
                (s.engine.state.seats[1].library).put(find_library("Rewind Time"), CopyId::NONE);
            }
            let wake = req
                .options
                .iter()
                .copied()
                .find(|o| matches!(o, Choice::Play { actor: Some(x), .. } if *x == t))
                .expect("On the Qui Vive offered");
            if rewind {
                let i = req.options.iter().position(|o| *o == wake).unwrap();
                s.set_prompt_mode(PromptMode::All);
                assert!(s.shown(&req).contains(&i), "shown under `PromptMode::All`");
                s.set_prompt_mode(PromptMode::Smart);
                assert!(s.shown(&req).contains(&i), "the cancel to come: shown");
            } else {
                hidden_off(&mut s, &req, wake);
            }
        }
    }

    /// Shown under `PromptMode::All`, hidden under `PromptMode::Smart`.
    fn hidden_off(s: &mut Session, req: &DecisionRequest, want: Choice) {
        let i = req
            .options
            .iter()
            .position(|o| *o == want)
            .unwrap_or_else(|| panic!("{want:?} offered in {:?}", req.options));
        s.set_prompt_mode(PromptMode::All);
        assert!(s.shown(req).contains(&i), "shown under `PromptMode::All`");
        s.set_prompt_mode(PromptMode::Smart);
        assert!(
            !s.shown(req).contains(&i),
            "hidden under `PromptMode::Smart`"
        );
        s.set_prompt_mode(PromptMode::All);
    }

    /// Stealth no attempt needs is hidden under `PromptMode::Smart`
    /// (owner, 2026-10-17): Gathii's ability during his bleed, no block
    /// attempt under way.
    #[test]
    fn stealth_no_attempt_needs_is_hidden_with_the_opportunities_off() {
        let (mut s, _) = session();
        let mut e = Engine::bare(3);
        let g = e.add_minion(SeatId(0), find_card("Gathii"), 4, false);
        e.add_minion(SeatId(0), find_card("Madison"), 4, false);
        e.add_minion(SeatId(1), find_card("Donny Kowalczyk"), 4, false);
        e.notes = Some(Vec::new());
        s.engine = e;
        let Step::Decision(req) = s.engine.run() else {
            panic!("a decision");
        };
        let bleed = Choice::TakeAction {
            minion: g,
            action: ActionKind::Bleed,
            target: None,
        };
        let i = req.options.iter().position(|o| *o == bleed).expect("bleed");
        s.engine.choose(i);
        let Step::Decision(req) = s.engine.run() else {
            panic!("a decision");
        };
        assert_eq!(
            (req.seat, req.window),
            (SeatId(0), WindowLabel::ActionBlock)
        );
        let reveal = Choice::UseAbility {
            source: AbilitySource::Vampire(g),
            ability: 0,
            actor: None,
            target: Target::None,
        };
        hidden_off(&mut s, &req, reveal);
    }

    /// The acting Methuselah's play while the block attempt under way is
    /// short of the stealth is hidden under `PromptMode::Smart` (rules-qa
    /// 82.1): Revelation of the Serpent's bleed during Donny's attempt
    /// against Form of the Cobra's stealth.
    #[test]
    fn an_acting_play_against_a_short_attempt_is_hidden_with_the_opportunities_off() {
        let (mut s, _) = session();
        let mut e = Engine::bare(3);
        let p = e.add_minion(SeatId(0), find_card("Crystal Lynn"), 4, false);
        e.add_minion(SeatId(0), find_card("Madison"), 4, false);
        let z = e.add_minion(SeatId(1), find_card("Donny Kowalczyk"), 4, false);
        for c in ["Form of the Cobra", "Revelation of the Serpent"] {
            e.state.seats[0].hand.put(find_library(c), CopyId::NONE);
        }
        e.notes = Some(Vec::new());
        s.engine = e;
        let bleed = Choice::TakeAction {
            minion: p,
            action: ActionKind::Bleed,
            target: None,
        };
        let cobra = Choice::Play {
            card: 0,
            mode: 1,
            actor: Some(p),
            target: Target::None,
        };
        let block = Choice::DeclareBlock { minion: z };
        let mut req = None;
        for _ in 0..20 {
            let Step::Decision(r) = s.engine.run() else {
                panic!("a decision");
            };
            let attempt = s
                .engine
                .action()
                .is_some_and(|a| matches!(a.state, ActionState::Attempt(_)));
            if attempt && r.seat == SeatId(0) {
                req = Some(r);
                break;
            }
            let i = [bleed, cobra, block]
                .iter()
                .find_map(|w| r.options.iter().position(|o| o == w))
                .unwrap_or(0);
            s.engine.choose(i);
        }
        let req = req.expect("the acting seat asked during the attempt");
        let a = s.engine.action().unwrap();
        assert!(a.intercept_of(&s.engine.state, z) < a.stealth(&s.engine.state));
        let revelation = *req
            .options
            .iter()
            .find(|o| matches!(o, Choice::Play { .. }))
            .expect("Revelation of the Serpent offered");
        hidden_off(&mut s, &req, revelation);
    }

    /// Under `PromptMode::Smart`, `aggravates` (an option of seat 0's
    /// `vampire`, holding `card`) is hidden from before range on and shown
    /// once the strikes are chosen (owner, 2026-10-18).
    fn aggravation_waits_for_the_strikes(
        vampire: &str,
        card: Option<&str>,
        aggravates: fn(zvtes::ids::MinionId, &Choice) -> bool,
    ) {
        let (mut s, _) = session();
        let mut e = Engine::bare(3);
        let p = e.add_minion(SeatId(0), find_card(vampire), 4, false);
        e.add_minion(SeatId(0), find_card("Madison"), 4, false);
        let z = e.add_minion(SeatId(1), find_card("Donny Kowalczyk"), 4, false);
        if let Some(c) = card {
            e.state.seats[0].hand.put(find_library(c), CopyId::NONE);
        }
        e.notes = Some(Vec::new());
        s.engine = e;
        let bleed = Choice::TakeAction {
            minion: p,
            action: ActionKind::Bleed,
            target: None,
        };
        let block = Choice::DeclareBlock { minion: z };
        let mut steps = Vec::new();
        for _ in 0..40 {
            let Step::Decision(r) = s.engine.run() else {
                panic!("a decision");
            };
            if let Some(&want) = r.options.iter().find(|o| aggravates(p, o)) {
                assert_eq!(r.seat, SeatId(0));
                let step = s.engine.combat().expect("in combat").step;
                steps.push(step);
                if step == CombatStep::BeforeResolution {
                    s.set_prompt_mode(PromptMode::Smart);
                    let i = r.options.iter().position(|o| *o == want).unwrap();
                    assert!(
                        s.shown(&r).contains(&i),
                        "shown once the strikes are chosen"
                    );
                    s.set_prompt_mode(PromptMode::All);
                    break;
                }
                hidden_off(&mut s, &r, want);
            }
            let i = [bleed, block, Choice::Pass]
                .iter()
                .find_map(|w| r.options.iter().position(|o| o == w))
                .unwrap_or(0);
            s.engine.choose(i);
        }
        assert_eq!(
            steps.first().zip(steps.last()),
            Some((&CombatStep::BeforeRange, &CombatStep::BeforeResolution)),
            "{steps:?}"
        );
    }

    /// A card: Claws of the Dead, untimed.
    #[test]
    fn an_aggravating_card_waits_for_the_strikes_chosen() {
        aggravation_waits_for_the_strikes(
            "Adrino Manauara",
            Some("Claws of the Dead"),
            |p, o| matches!(o, Choice::Play { card: 0, mode: 0, actor: Some(a), .. } if *a == p),
        );
    }

    /// A vampire's ability: Crossbreaker's burn for aggravated hand strikes.
    #[test]
    fn an_aggravating_ability_waits_for_the_strikes_chosen() {
        aggravation_waits_for_the_strikes(
            "Crossbreaker",
            None,
            |p, o| matches!(o, Choice::UseAbility { source: AbilitySource::Vampire(v), .. } if *v == p),
        );
    }

    /// A wake waits for the seat's own block moment: hidden while the prey's
    /// attempt is under way, then shown at the predator's own block moment
    /// (with or without intercept, so the player can wake to block or cycle).
    #[test]
    fn a_wake_waits_for_the_seats_own_block_moment() {
        wake_waits_for_the_block_moment("Malachi", "On the Qui Vive", 0, true, true);
        wake_waits_for_the_block_moment("Malachi", "On the Qui Vive", 0, false, true);
    }

    /// A reaction's unlock waits for a wake's moment (owner, 2026-11-04:
    /// "much less opportunities, the way we do for wakes"): Deep Ecology's
    /// [pro] waits for the seat's block moment as On the Qui Vive does and
    /// stays relevant there because it permanently unlocks the vampire.
    #[test]
    fn a_reaction_unlock_waits_for_the_seats_own_block_moment() {
        wake_waits_for_the_block_moment("Indira", "Deep Ecology", 2, false, true);
    }

    /// The predator's locked `vampire` holding `card`, whose `mode` wakes or
    /// unlocks it: hidden under `PromptMode::Smart` while the prey's attempt
    /// at a hunt is under way, shown under `PromptMode::All`, and at the
    /// predator's own block moment shown iff `expect_at_moment`.
    fn wake_waits_for_the_block_moment(
        vampire: &str,
        card: &str,
        mode: u8,
        with_intercept: bool,
        expect_at_moment: bool,
    ) {
        let (mut s, _) = session();
        let mut e = Engine::bare(3);
        let h = e.add_minion(SeatId(0), find_card("Madison"), 4, false);
        e.add_minion(SeatId(0), find_card("Crystal Lynn"), 4, false);
        let z = e.add_minion(SeatId(1), find_card("Donny Kowalczyk"), 4, false);
        let w = e.add_minion(SeatId(2), find_card(vampire), 3, false);
        e.state.minions[w.index()].locked = true;
        e.state.seats[2].hand.put(find_library(card), CopyId::NONE);
        if with_intercept {
            e.state.minions[w.index()].gained_levels.push("aus");
            e.state.seats[2]
                .hand
                .put(find_library("Enhanced Senses"), CopyId::NONE);
        }
        e.notes = Some(Vec::new());
        s.engine = e;
        let Step::Decision(req) = s.engine.run() else {
            panic!("a decision");
        };
        let hunt = Choice::TakeAction {
            minion: h,
            action: ActionKind::Hunt,
            target: None,
        };
        let i = req.options.iter().position(|o| *o == hunt).expect("hunt");
        s.engine.choose(i);
        // The prey attempts; the impulse goes round the table.
        let mut asked = 0;
        let req = loop {
            asked += 1;
            assert!(asked < 40, "seat 2 never asked");
            let Step::Decision(req) = s.engine.run() else {
                panic!("a decision");
            };
            if let Some(i) = req
                .options
                .iter()
                .position(|o| *o == Choice::DeclareBlock { minion: z })
            {
                s.engine.choose(i);
                continue;
            }
            if req.seat == SeatId(2) {
                break req;
            }
            let pass = req
                .options
                .iter()
                .position(|o| *o == Choice::Pass)
                .expect("pass");
            s.engine.choose(pass);
        };
        assert!(s.engine.block_moment(SeatId(1)));
        assert!(!s.engine.block_moment(SeatId(2)));
        let wake = req
            .options
            .iter()
            .copied()
            .find(|o| matches!(o, Choice::Play { actor: Some(a), mode: m, .. } if *a == w && *m == mode))
            .unwrap_or_else(|| panic!("{card} offered in {:?}", req.options));
        hidden_off(&mut s, &req, wake);
        // The prey's attempt fails, the prey declines: the predator's moment.
        let pass = |req: &DecisionRequest| {
            req.options
                .iter()
                .position(|o| *o == Choice::Pass)
                .expect("pass")
        };
        s.engine.choose(pass(&req));
        let mut asked = 0;
        let req = loop {
            asked += 1;
            assert!(asked < 40, "seat 2's moment never came");
            let Step::Decision(req) = s.engine.run() else {
                panic!("a decision");
            };
            if req.seat == SeatId(2) && s.engine.block_moment(SeatId(2)) {
                break req;
            }
            s.engine.choose(pass(&req));
        };
        let i = req
            .options
            .iter()
            .position(|o| *o == wake)
            .expect("the wake again");
        s.set_prompt_mode(PromptMode::Smart);
        assert_eq!(
            s.shown(&req).contains(&i),
            expect_at_moment,
            "at moment (with_intercept={with_intercept})"
        );
    }

    /// Under `PromptMode::Smart`, a hand wake is shown in `ActionBlock` on a
    /// directed bleed or undirected prey/predator hunt, and once blocks are
    /// declined is shown on a directed bleed (to bounce/reduce or cycle) but
    /// hidden on a hunt with no newly unlocked reaction.
    #[test]
    fn a_wake_after_blocks_are_declined_is_shown_on_a_bleed_at_the_seat() {
        assert_eq!(wake_shown(ActionKind::Bleed, true), (true, true));
        assert_eq!(wake_shown(ActionKind::Bleed, false), (true, true));
        assert_eq!(wake_shown(ActionKind::Hunt, false), (true, false));
    }

    /// Whether the seat's locked vampire's wake is shown in its predator's
    /// referendum, `PromptMode::All` or `PromptMode::Smart` (`None`: never
    /// offered), the seat holding Delaying Tactics too if `delaying`.
    fn referendum_wake_shown(on: bool, delaying: bool) -> Option<bool> {
        let (mut s, _) = session();
        let mut e = Engine::bare(3);
        for seat in &mut e.state.seats {
            seat.pool = 10;
        }
        e.state.turn = 4;
        let caller = e.add_minion(SeatId(0), find_card("Tara"), 4, false);
        e.add_minion(SeatId(0), find_card("Crystal Lynn"), 4, false);
        let z = e.add_minion(SeatId(1), find_card("Donny Kowalczyk"), 4, false);
        e.state.minions[z.index()].locked = true;
        e.state.seats[1]
            .hand
            .put(find_library("On the Qui Vive"), CopyId::NONE);
        if delaying {
            e.state.seats[1]
                .hand
                .put(find_library("Delaying Tactics"), CopyId::NONE);
        }
        e.state.seats[0]
            .hand
            .put(find_library("Kine Resources Contested"), CopyId::NONE);
        e.notes = Some(Vec::new());
        s.engine = e;
        s.set_prompt_mode(if on {
            PromptMode::All
        } else {
            PromptMode::Smart
        });
        let wanted = [
            Choice::Play {
                card: 0,
                mode: 0,
                actor: Some(caller),
                target: Target::None,
            },
            Choice::AllocateTo {
                seat: SeatId(0),
                n: 3,
            },
        ];
        let mut shown = None;
        for _ in 0..60 {
            let Step::Decision(req) = s.engine.run() else {
                break;
            };
            if req.seat == SeatId(1) && s.engine.referendum().is_some() {
                let qui_vive = find_library("On the Qui Vive");
                let hand = s.engine.virtual_hand(SeatId(1));
                if let Some(i) = req.options.iter().position(|o| {
                    matches!(o, Choice::Play { card, actor: Some(a), .. }
                        if *a == z && hand[*card as usize].0 == qui_vive)
                }) {
                    shown = Some(s.shown(&req).contains(&i));
                    break;
                }
            }
            if req.window == WindowLabel::MinionPhase
                && s.engine.referendum().is_none()
                && req.seat != SeatId(0)
            {
                break;
            }
            let i = wanted
                .iter()
                .find_map(|w| req.options.iter().position(|o| o == w))
                .or_else(|| req.options.iter().position(|o| *o == Choice::Pass))
                .unwrap_or(0);
            s.engine.choose(i);
        }
        shown
    }

    /// A wake in a referendum that lets no card be played there is hidden
    /// under `PromptMode::Smart` (owner, 2026-10-19): shown under
    /// `PromptMode::All`.
    #[test]
    fn a_wake_in_a_referendum_is_hidden_with_the_opportunities_off() {
        assert_eq!(
            referendum_wake_shown(true, false),
            Some(true),
            "shown under `PromptMode::All`"
        );
        assert_eq!(
            referendum_wake_shown(false, false),
            Some(false),
            "offered, hidden off"
        );
    }

    /// Under `PromptMode::Smart`, a wake in a referendum is shown when the
    /// woken vampire could then play a card there: Delaying Tactics in
    /// hand (owner, 2026-11-08: "wakes to play Delaying Tactics during an
    /// opponent's political action").
    #[test]
    fn a_wake_in_a_referendum_is_shown_when_it_lets_a_card_be_played() {
        assert_eq!(referendum_wake_shown(false, true), Some(true));
    }

    /// Seat 0's `action` (a bleed is at seat 1) against seat 1's locked
    /// vampire holding a wake (plus Deflection when `with_bounce`): whether
    /// the wake is shown, `PromptMode::Smart`, in seat 1's block moment and
    /// once blocks are declined.
    fn wake_shown(action: ActionKind, with_bounce: bool) -> (bool, bool) {
        let (mut s, _) = session();
        let mut e = Engine::bare(3);
        let p = e.add_minion(SeatId(0), find_card("Madison"), 4, false);
        e.add_minion(SeatId(0), find_card("Crystal Lynn"), 4, false);
        let z = e.add_minion(SeatId(1), find_card("Donny Kowalczyk"), 4, false);
        e.state.minions[z.index()].locked = true;
        e.state.seats[1]
            .hand
            .put(find_library("On the Qui Vive"), CopyId::NONE);
        if with_bounce {
            e.state.minions[z.index()].gained_levels.push("dom");
            e.state.seats[1]
                .hand
                .put(find_library("Deflection"), CopyId::NONE);
        }
        e.notes = Some(Vec::new());
        s.engine = e;
        let Step::Decision(req) = s.engine.run() else {
            panic!("a decision");
        };
        let act = Choice::TakeAction {
            minion: p,
            action,
            target: None,
        };
        let i = req
            .options
            .iter()
            .position(|o| *o == act)
            .expect("the action");
        s.engine.choose(i);
        s.set_prompt_mode(PromptMode::Smart);
        let wake = |req: &DecisionRequest| {
            req.options
                .iter()
                .position(|o| matches!(o, Choice::Play { actor: Some(a), .. } if *a == z))
        };
        let (mut open, mut declined, mut offered) = (false, false, false);
        for _ in 0..40 {
            let Step::Decision(req) = s.engine.run() else {
                break;
            };
            if req.seat == SeatId(1) {
                if let Some(i) = wake(&req) {
                    let state = s.engine.action().map(|a| a.state);
                    match state {
                        Some(ActionState::Open) => open |= s.shown(&req).contains(&i),
                        Some(ActionState::Declined) => {
                            offered = true;
                            declined |= s.shown(&req).contains(&i);
                        }
                        _ => {}
                    }
                }
            }
            if declined || req.window == WindowLabel::MinionPhase {
                break;
            }
            let pass = req
                .options
                .iter()
                .position(|o| *o == Choice::Pass)
                .expect("pass");
            s.engine.choose(pass);
        }
        assert!(offered, "offered once blocks are declined");
        (open, declined)
    }

    /// Caller self-ousting mid-Business Pressure (immediately or after a
    /// declined Life Boon) emits no mid-round `ReferendumEnds`, then emits
    /// `ReferendumEnds { outcome: Canceled }` before
    /// `ActionEnds { outcome: Ousted }`.
    #[test]
    fn business_pressure_caller_oust_emits_canceled_referendum_ends() {
        use zvtes_api::event::{ActionOutcome, ReferendumOutcome};
        for with_boon in [false, true] {
            let (mut s, _) = session();
            let mut e = Engine::bare(3);
            let diana = e.add_minion(SeatId(0), find_card("Diana Iadanza"), 6, false);
            e.add_minion(SeatId(1), find_card("Madison"), 4, false);
            e.add_minion(SeatId(2), find_card("Crystal Lynn"), 4, false);
            e.state.seats[0].pool = 3;
            e.state.seats[0]
                .hand
                .put(find_library("Kine Resources Contested"), CopyId::NONE);
            e.state.seats[0]
                .hand
                .put(find_library("Business Pressure"), CopyId::NONE);
            if with_boon {
                e.state.seats[2]
                    .hand
                    .put(find_library("Life Boon"), CopyId::NONE);
            }
            e.notes = Some(Vec::new());
            s.engine = e;
            s.observe(false);
            let names = vec![String::new(); 3];
            let mut viewer = crate::view::Viewer::new(None);
            viewer.view(&s.engine, &s.dealt, &names);

            let drain = |s: &mut Session, viewer: &mut crate::view::Viewer| -> Vec<EventKind> {
                s.observe(true);
                s.take_told()
                    .iter()
                    .filter_map(|t| viewer.event(&s.engine, &s.dealt, t))
                    .collect()
            };
            let pick_choice = |s: &mut Session, choice: Choice| {
                let Step::Decision(req) = s.engine.run() else {
                    panic!("expected decision for {choice:?}");
                };
                let i = req
                    .options
                    .iter()
                    .position(|o| *o == choice)
                    .unwrap_or_else(|| panic!("{choice:?} not in {:?}", req.options));
                s.engine.choose(i);
            };
            let side = Choice::CastCardVote { favor: true };
            let krc = Choice::Play {
                card: 0,
                mode: 0,
                actor: Some(diana),
                target: zvtes::cards::Target::None,
            };
            let bp = Choice::Play {
                card: 0,
                mode: 1,
                actor: Some(diana),
                target: zvtes::cards::Target::None,
            };
            pick_choice(&mut s, krc);
            loop {
                let Step::Decision(req) = s.engine.run() else {
                    panic!("expected decision before Business Pressure");
                };
                let _ = drain(&mut s, &mut viewer);
                if let Some(i) = req.options.iter().position(|o| *o == bp) {
                    s.engine.choose(i);
                    break;
                }
                let pass = req.options.iter().position(|o| *o == Choice::Pass);
                s.engine.choose(pass.unwrap_or(0));
            }
            let mut mid_events = Vec::new();
            for choice in [
                side,         // seat 0: pool 3 -> 2, +3 votes (3-0)
                side,         // seat 1: pool 30 -> 29, +2 votes (5-0)
                Choice::Pass, // seat 2
                side,         // seat 0: pool 2 -> 1, +3 votes (8-0)
                Choice::Pass, // seat 1
                Choice::Pass, // seat 2
            ] {
                pick_choice(&mut s, choice);
                let _ = s.engine.run();
                mid_events.extend(drain(&mut s, &mut viewer));
            }
            assert!(
                !mid_events
                    .iter()
                    .any(|k| matches!(k, EventKind::ReferendumEnds { .. })),
                "no mid-round ReferendumEnds (with_boon={with_boon}): {mid_events:?}"
            );
            // Caller burns last pool (1 -> 0) and self-ousts with 8-0 in favor.
            pick_choice(&mut s, side);
            let mut end_events = Vec::new();
            if with_boon {
                // Waiting on seat 2's Life Boon: still no ReferendumEnds.
                let Step::Decision(req) = s.engine.run() else {
                    panic!("expected Life Boon decision");
                };
                assert_eq!(req.seat, SeatId(2));
                end_events.extend(drain(&mut s, &mut viewer));
                assert!(
                    !end_events
                        .iter()
                        .any(|k| matches!(k, EventKind::ReferendumEnds { .. })),
                    "no ReferendumEnds while oust waits on Life Boon: {end_events:?}"
                );
                let pass = req
                    .options
                    .iter()
                    .position(|o| *o == Choice::Pass)
                    .expect("pass boon");
                s.engine.choose(pass);
            }
            let _ = s.engine.run();
            end_events.extend(drain(&mut s, &mut viewer));
            let ref_ends: Vec<_> = end_events
                .iter()
                .enumerate()
                .filter_map(|(i, k)| match k {
                    EventKind::ReferendumEnds {
                        outcome,
                        votes_for,
                        votes_against,
                        action,
                        ..
                    } => Some((i, *outcome, *votes_for, *votes_against, action.is_some())),
                    _ => None,
                })
                .collect();
            assert_eq!(
                ref_ends.len(),
                1,
                "expected one ReferendumEnds (with_boon={with_boon}): {end_events:?}"
            );
            let (ref_idx, outcome, votes_for, votes_against, has_action) = ref_ends[0];
            assert_eq!(
                outcome,
                ReferendumOutcome::Canceled,
                "caller oust must emit canceled, not fails (with_boon={with_boon})"
            );
            // Deferred Life Boon: the effect finishes before the Boon is asked
            // (rules-qa 118.4).
            let expected_for = if with_boon { 11 } else { 8 };
            assert_eq!((votes_for, votes_against), (expected_for, 0));
            assert!(has_action, "ReferendumEnds carries the political action");
            let act_idx = end_events
                .iter()
                .position(|k| {
                    matches!(
                        k,
                        EventKind::ActionEnds {
                            outcome: ActionOutcome::Ousted,
                            ..
                        }
                    )
                })
                .expect("ActionEnds { outcome: Ousted }");
            assert!(
                ref_idx < act_idx,
                "ReferendumEnds must precede ActionEnds: {end_events:?}"
            );
        }
    }

    /// Under `PromptMode::Smart`, a wake (`Eyes of Argus` [AUS]) after action
    /// resolution is hidden unless the woken vampire can play a reaction there
    /// (`Burnt Offerings` in hand, never from the top of the library).
    #[test]
    fn eyes_of_argus_wake_after_resolution_is_hidden_unless_it_plays() {
        let aus_vamp = (0..zvtes::crypt::CRYPT.len() as u16)
            .find(|&i| {
                let c = &zvtes::crypt::CRYPT[i as usize];
                c.capacity >= 4
                    && c.disciplines.contains(&"AUS")
                    && zvtes::cards::vampire(i).is_none()
            })
            .expect("plain AUS vampire");
        for (in_hand, on_top) in [(false, false), (false, true), (true, false)] {
            let (mut s, _) = session();
            let mut e = Engine::bare(3);
            let p = e.add_minion(SeatId(0), find_card("Madison"), 4, false);
            e.add_minion(SeatId(0), find_card("Crystal Lynn"), 4, false);
            let z = e.add_minion(SeatId(1), aus_vamp, 4, false);
            e.state.minions[z.index()].locked = true;
            e.state.seats[1]
                .hand
                .put(find_library("Eyes of Argus"), CopyId::NONE);
            if in_hand {
                e.state.seats[1]
                    .hand
                    .put(find_library("Burnt Offerings"), CopyId::NONE);
            }
            e.notes = Some(Vec::new());
            s.engine = e;
            let bleed = Choice::TakeAction {
                minion: p,
                action: ActionKind::Bleed,
                target: None,
            };
            let mut req = None;
            for _ in 0..40 {
                let Step::Decision(r) = s.engine.run() else {
                    panic!("a decision");
                };
                if r.seat == SeatId(1) && r.window == WindowLabel::ActionAfterResolution {
                    req = Some(r);
                    break;
                }
                let i = r
                    .options
                    .iter()
                    .position(|o| *o == bleed)
                    .or_else(|| r.options.iter().position(|o| *o == Choice::Pass))
                    .unwrap_or(0);
                s.engine.choose(i);
            }
            let req = req.expect("ActionAfterResolution offered to seat 1");
            if on_top {
                s.engine.state.seats[1]
                    .library
                    .put(find_library("Burnt Offerings"), CopyId::NONE);
            }
            let wake = req
                .options
                .iter()
                .copied()
                .find(|o| matches!(o, Choice::Play { actor: Some(a), mode: 1, .. } if *a == z))
                .expect("Eyes of Argus [AUS] offered");
            if in_hand {
                let i = req.options.iter().position(|o| *o == wake).unwrap();
                s.set_prompt_mode(PromptMode::Smart);
                assert!(
                    s.shown(&req).contains(&i),
                    "Burnt Offerings in hand: wake shown after resolution"
                );
            } else {
                hidden_off(&mut s, &req, wake);
            }
        }
    }

    /// Under `PromptMode::Smart`, stealth reduction (`Screamer`) is hidden once
    /// blocks are declined, but shown during a block attempt short of stealth.
    #[test]
    fn stealth_reduction_is_hidden_after_blocks_declined() {
        let (mut s, _) = session();
        let mut e = Engine::bare(3);
        let h = e.add_minion(SeatId(0), find_card("Madison"), 4, false);
        e.add_minion(SeatId(0), find_card("Crystal Lynn"), 4, false);
        let z = e.add_minion(SeatId(1), find_card("Donny Kowalczyk"), 4, false);
        let sc_card = find_library("Screamer");
        let sc_id = CardId(e.state.cards.len() as u32);
        let sc_body = MinionId(e.state.minions.len() as u32);
        let body = zvtes::library::LIBRARY[sc_card as usize]
            .body
            .expect("Screamer body");
        e.state.minions.push(zvtes::state::Minion::new(
            SeatId(2),
            zvtes::state::MinionKind::Ally {
                card: sc_card,
                id: sc_id,
                body,
            },
            body.life,
        ));
        let mut card = CardInPlay::entering(sc_card, CopyId::NONE, SeatId(2), None, 0);
        card.body = Some(sc_body);
        e.state.cards.push(card);
        e.notes = Some(Vec::new());
        s.engine = e;
        let hunt = Choice::TakeAction {
            minion: h,
            action: ActionKind::Hunt,
            target: None,
        };
        let block = Choice::DeclareBlock { minion: z };
        let reduce = Choice::UseAbility {
            source: AbilitySource::Card(sc_id),
            ability: 0,
            actor: None,
            target: Target::None,
        };
        let (mut seen_attempt, mut seen_declined) = (false, false);
        for _ in 0..40 {
            let Step::Decision(req) = s.engine.run() else {
                panic!("a decision");
            };
            if req.seat == SeatId(2) && req.options.contains(&reduce) {
                if matches!(
                    s.engine.action().map(|a| a.state),
                    Some(ActionState::Attempt(_))
                ) {
                    let i = req.options.iter().position(|o| *o == reduce).unwrap();
                    s.set_prompt_mode(PromptMode::Smart);
                    assert!(
                        s.shown(&req).contains(&i),
                        "shown during short block attempt"
                    );
                    s.set_prompt_mode(PromptMode::All);
                    seen_attempt = true;
                } else if req.window == WindowLabel::ActionBlocksDeclined {
                    hidden_off(&mut s, &req, reduce);
                    seen_declined = true;
                    break;
                }
            }
            let i = [hunt, block]
                .iter()
                .filter(|w| !seen_attempt || **w != block)
                .find_map(|w| req.options.iter().position(|o| o == w))
                .or_else(|| req.options.iter().position(|o| *o == Choice::Pass))
                .unwrap_or(0);
            s.engine.choose(i);
        }
        assert!(seen_attempt && seen_declined, "both windows observed");
    }

    /// Under `PromptMode::Smart`, an unlocked `The Coven` prompts at the end of
    /// the predator's turn (`PhaseImpulse` closing `Discard`), not during
    /// earlier phases of the predator's turn, not on a non-predator's turn,
    /// and not for non-resource `AnyImpulse` cards (`Sunset Strip, Hollywood`).
    #[test]
    fn the_coven_prompts_at_end_of_predators_turn_with_opportunities_off() {
        for (controller, card_name, expect_prompt) in [
            (SeatId(1), "Coven, The", true),
            (SeatId(2), "Coven, The", false),
            (SeatId(1), "Sunset Strip, Hollywood", false),
        ] {
            let (mut s, _) = session();
            let mut e = Engine::bare(3);
            e.add_minion(SeatId(0), find_card("Madison"), 4, false);
            let v1 = e.add_minion(SeatId(1), find_card("Donny Kowalczyk"), 2, false);
            let v2 = e.add_minion(SeatId(2), find_card("Crystal Lynn"), 2, false);
            for seat in &mut e.state.seats {
                seat.library.put(find_library("Minion Tap"), CopyId::NONE);
            }
            let card_id = CardId(e.state.cards.len() as u32);
            e.state.cards.push(CardInPlay::entering(
                find_library(card_name),
                CopyId::NONE,
                controller,
                None,
                0,
            ));
            e.notes = Some(Vec::new());
            s.engine = e;
            s.set_prompt_mode(PromptMode::Smart);
            let target_v = if controller == SeatId(1) { v1 } else { v2 };
            let use_card = Choice::UseAbility {
                source: AbilitySource::Card(card_id),
                ability: 0,
                actor: None,
                target: Target::Minion(target_v),
            };
            let (mut auto_passed_minion, mut seen_discard_impulse) = (false, false);
            for _ in 0..80 {
                let next = s.advance();
                let req = s.request().expect("pending decision").clone();
                if req.seat == controller && req.window == WindowLabel::PhaseImpulse {
                    match (s.engine.state.active, s.engine.phase()) {
                        (SeatId(0), Phase::Minion) => {
                            assert!(
                                matches!(
                                    next,
                                    Next::Take {
                                        taken: Taken::Passed,
                                        ..
                                    }
                                ),
                                "{card_name} auto-passed during seat 0's MinionPhase"
                            );
                            auto_passed_minion = true;
                        }
                        (SeatId(0), Phase::Discard) => {
                            if expect_prompt {
                                let Next::Ask { shown, .. } = &next else {
                                    panic!("expected Ask for {card_name} at end of pred Discard");
                                };
                                let idx = req
                                    .options
                                    .iter()
                                    .position(|o| *o == use_card)
                                    .expect("ability offered");
                                assert!(
                                    shown.contains(&idx),
                                    "{card_name} shown at end of pred turn"
                                );
                            } else {
                                assert!(
                                    matches!(
                                        next,
                                        Next::Take {
                                            taken: Taken::Passed,
                                            ..
                                        }
                                    ),
                                    "{card_name} ({controller:?}) auto-passed at seat 0's Discard"
                                );
                            }
                            seen_discard_impulse = true;
                            break;
                        }
                        _ => {}
                    }
                }
                match next {
                    Next::Take { index, taken } => s.take(index, taken),
                    Next::Ask { shown, .. } => {
                        let pass = shown
                            .iter()
                            .copied()
                            .find(|&i| req.options[i] == Choice::Pass)
                            .unwrap_or(shown[0]);
                        let t = s.human();
                        s.take(pass, t);
                    }
                    Next::Over => panic!("game ended early"),
                }
            }
            assert!(
                auto_passed_minion && seen_discard_impulse,
                "{card_name} ({controller:?}): minion={auto_passed_minion}, discard={seen_discard_impulse}"
            );
        }
    }

    /// Under `PromptMode::Smart`, an unlocked `Dreams of the Sphinx` prompts at
    /// the controller's own `UnlockAbilities` before `MasterPhase` (not on the
    /// predator's turn), and does not double-prompt in an empty `MasterPhase`
    /// if passed.
    #[test]
    fn dreams_of_the_sphinx_prompts_at_own_unlock_before_master_phase() {
        for use_it in [false, true] {
            let (mut s, _) = session();
            let mut e = Engine::bare(3);
            e.add_minion(SeatId(0), find_card("Madison"), 4, false);
            e.add_minion(SeatId(1), find_card("Donny Kowalczyk"), 4, false);
            e.add_minion(SeatId(2), find_card("Crystal Lynn"), 4, false);
            for seat in &mut e.state.seats {
                for _ in 0..7 {
                    seat.hand
                        .put(find_library("Govern the Unaligned"), CopyId::NONE);
                }
                seat.library.put(find_library("Blood Doll"), CopyId::NONE);
                seat.library.put(find_library("Blood Doll"), CopyId::NONE);
            }
            let dreams = CardId(e.state.cards.len() as u32);
            e.state.cards.push(CardInPlay::entering(
                find_library("Dreams of the Sphinx"),
                CopyId::NONE,
                SeatId(1),
                None,
                0,
            ));
            e.notes = Some(Vec::new());
            s.engine = e;
            s.set_prompt_mode(PromptMode::Smart);
            let use_dreams = Choice::UseAbility {
                source: AbilitySource::Card(dreams),
                ability: 0,
                actor: None,
                target: Target::None,
            };
            let mut pred_discard_auto = false;
            let mut unlock_prompted = false;
            let mut master_prompted = false;
            for _ in 0..80 {
                let next = s.advance();
                let req = s.request().expect("pending decision").clone();
                if req.seat == SeatId(1)
                    && req.window == WindowLabel::PhaseImpulse
                    && s.engine.state.active == SeatId(0)
                    && s.engine.phase() == Phase::Discard
                {
                    assert!(
                        matches!(
                            next,
                            Next::Take {
                                taken: Taken::Passed,
                                ..
                            }
                        ),
                        "Dreams auto-passed at predator's Discard phase"
                    );
                    pred_discard_auto = true;
                }
                if req.seat == SeatId(1) && req.window == WindowLabel::UnlockAbilities {
                    let Next::Ask { shown, .. } = &next else {
                        panic!("expected Ask for Dreams at own UnlockAbilities");
                    };
                    let idx = req
                        .options
                        .iter()
                        .position(|o| *o == use_dreams)
                        .expect("Dreams hand-size ability offered");
                    assert!(shown.contains(&idx), "Dreams shown at UnlockAbilities");
                    unlock_prompted = true;
                    let pick = if use_it {
                        idx
                    } else {
                        req.options.iter().position(|o| *o == Choice::Pass).unwrap()
                    };
                    let t = s.human();
                    s.take(pick, t);
                    continue;
                }
                if req.seat == SeatId(1) && req.window == WindowLabel::MasterPhase {
                    master_prompted = matches!(next, Next::Ask { .. });
                    break;
                }
                if req.seat == SeatId(1) && req.window == WindowLabel::MinionPhase {
                    break;
                }
                match next {
                    Next::Take { index, taken } => s.take(index, taken),
                    Next::Ask { shown, .. } => {
                        let pass = shown
                            .iter()
                            .copied()
                            .find(|&i| req.options[i] == Choice::Pass)
                            .unwrap_or(shown[0]);
                        let t = s.human();
                        s.take(pass, t);
                    }
                    Next::Over => panic!("game ended early"),
                }
            }
            assert!(pred_discard_auto && unlock_prompted);
            assert_eq!(
                master_prompted, use_it,
                "MasterPhase prompts iff Dreams drew a Master card (use_it={use_it})"
            );
        }
    }

    /// Under `PromptMode::Smart`, locked `Nakhthorheb`'s unlock ability is
    /// auto-passed after action resolution, then prompts in his controller's
    /// own `MinionPhase` so he can unlock and act again.
    #[test]
    fn nakhthorheb_unlock_prompts_in_own_minion_phase_with_opportunities_off() {
        let (mut s, _) = session();
        let mut e = Engine::bare(3);
        let nakh = e.add_minion(SeatId(0), find_card("Nakhthorheb"), 10, false);
        e.add_minion(SeatId(1), find_card("Donny Kowalczyk"), 4, false);
        e.add_minion(SeatId(2), find_card("Crystal Lynn"), 4, false);
        for seat in &mut e.state.seats {
            seat.library.put(find_library("Minion Tap"), CopyId::NONE);
        }
        e.notes = Some(Vec::new());
        s.engine = e;
        s.set_prompt_mode(PromptMode::Smart);
        let bleed = Choice::TakeAction {
            minion: nakh,
            action: ActionKind::Bleed,
            target: None,
        };
        let unlock = Choice::UseAbility {
            source: AbilitySource::Vampire(nakh),
            ability: 0,
            actor: None,
            target: Target::None,
        };
        let mut bled = false;
        let mut after_res_auto = false;
        let mut minion_phase_prompted = false;
        for _ in 0..40 {
            let next = s.advance();
            let req = s.request().expect("pending decision").clone();
            if !bled && req.seat == SeatId(0) && req.window == WindowLabel::MinionPhase {
                let i = req.options.iter().position(|o| *o == bleed).expect("bleed");
                let t = s.human();
                s.take(i, t);
                bled = true;
                continue;
            }
            if bled && req.seat == SeatId(0) && req.window == WindowLabel::ActionAfterResolution {
                assert!(
                    matches!(
                        next,
                        Next::Take {
                            taken: Taken::Passed,
                            ..
                        }
                    ),
                    "Nakhthorheb unlock auto-passed in ActionAfterResolution"
                );
                after_res_auto = true;
            }
            if bled && req.seat == SeatId(0) && req.window == WindowLabel::MinionPhase {
                let Next::Ask { shown, .. } = &next else {
                    panic!("expected Ask for Nakhthorheb unlock in own MinionPhase");
                };
                let idx = req
                    .options
                    .iter()
                    .position(|o| *o == unlock)
                    .expect("Nakhthorheb unlock offered");
                assert!(shown.contains(&idx), "Nakhthorheb unlock shown");
                minion_phase_prompted = true;
                let t = s.human();
                s.take(idx, t);
                let next2 = s.advance();
                assert!(matches!(next2, Next::Ask { .. }));
                assert!(!s.engine.state.minions[nakh.index()].locked);
                break;
            }
            match next {
                Next::Take { index, taken } => s.take(index, taken),
                Next::Ask { shown, .. } => {
                    let pass = shown
                        .iter()
                        .copied()
                        .find(|&i| req.options[i] == Choice::Pass)
                        .unwrap_or(shown[0]);
                    let t = s.human();
                    s.take(pass, t);
                }
                Next::Over => panic!("game ended early"),
            }
        }
        assert!(after_res_auto && minion_phase_prompted);
    }

    /// Under `PromptMode::Smart`, waking another vampire (`Eyes of Argus`
    /// [AUS]) during the seat's own block attempt is hidden while that
    /// attempt already meets stealth, and shown while short of stealth (with or
    /// without extra intercept, to switch blockers or cycle).
    #[test]
    fn eyes_of_argus_wake_during_own_attempt_requires_short_stealth() {
        let aus_vamp = (0..zvtes::crypt::CRYPT.len() as u16)
            .find(|&i| {
                let c = &zvtes::crypt::CRYPT[i as usize];
                c.capacity >= 4
                    && c.disciplines.contains(&"AUS")
                    && zvtes::cards::vampire(i).is_none()
            })
            .expect("plain AUS vampire");
        for (action, with_intercept, expect_shown) in [
            (ActionKind::Bleed, true, false),
            (ActionKind::Hunt, false, true),
            (ActionKind::Hunt, true, true),
        ] {
            let (mut s, _) = session();
            let mut e = Engine::bare(3);
            let p = e.add_minion(SeatId(0), find_card("Madison"), 4, false);
            e.add_minion(SeatId(0), find_card("Crystal Lynn"), 4, false);
            let b = e.add_minion(SeatId(1), find_card("Donny Kowalczyk"), 4, false);
            let z = e.add_minion(SeatId(1), aus_vamp, 4, false);
            e.state.minions[z.index()].locked = true;
            e.state.seats[1]
                .hand
                .put(find_library("Eyes of Argus"), CopyId::NONE);
            if with_intercept {
                e.state.seats[1]
                    .hand
                    .put(find_library("Enhanced Senses"), CopyId::NONE);
            }
            e.notes = Some(Vec::new());
            s.engine = e;
            let act = Choice::TakeAction {
                minion: p,
                action,
                target: None,
            };
            let block = Choice::DeclareBlock { minion: b };
            let mut req = None;
            for _ in 0..30 {
                let Step::Decision(r) = s.engine.run() else {
                    panic!("a decision");
                };
                if r.seat == SeatId(1)
                    && matches!(
                        s.engine.action().map(|a| a.state),
                        Some(ActionState::Attempt(x)) if x == b
                    )
                {
                    req = Some(r);
                    break;
                }
                let i = [act, block]
                    .iter()
                    .find_map(|w| r.options.iter().position(|o| o == w))
                    .or_else(|| r.options.iter().position(|o| *o == Choice::Pass))
                    .unwrap_or(0);
                s.engine.choose(i);
            }
            let req = req.expect("seat 1 asked during its own block attempt");
            let wake = req
                .options
                .iter()
                .copied()
                .find(|o| matches!(o, Choice::Play { actor: Some(a), mode: 1, .. } if *a == z))
                .expect("Eyes of Argus [AUS] offered");
            if expect_shown {
                let i = req.options.iter().position(|o| *o == wake).unwrap();
                s.set_prompt_mode(PromptMode::Smart);
                assert!(
                    s.shown(&req).contains(&i),
                    "short attempt: wake shown under `PromptMode::Smart`"
                );
            } else {
                hidden_off(&mut s, &req, wake);
            }
        }
    }

    /// With `PromptMode::Smart` (and no explicit `Stop` on `DiscardPhase`),
    /// `Dragonbound` auto-resolves for 0 pool when the active seat controls 0
    /// vampires in torpor (`spec §1.1.2; rules-qa 17.4`);
    /// `PromptMode::All`, explicit `Stop`, or >=1 vampire in torpor still
    /// prompts.
    #[test]
    fn dragonbound_zero_torpor_auto_resolves_only_under_smart_pause() {
        let setup = |seat0_torpor: bool| -> (Session, CardId) {
            let (mut s, _) = session();
            let mut e = Engine::bare(3);
            e.add_minion(SeatId(0), find_card("Madison"), 4, seat0_torpor);
            e.add_minion(SeatId(1), find_card("Crystal Lynn"), 4, true);
            e.state.seats[0]
                .hand
                .put(find_library("Minion Tap"), CopyId::NONE);
            let dragon = CardId(e.state.cards.len() as u32);
            e.state.cards.push(CardInPlay::new(
                find_library("Dragonbound"),
                SeatId(1),
                None,
                0,
            ));
            e.state.layers.push(zvtes::cards::Layer {
                scope: zvtes::cards::Scope::InPlay,
                modifier: zvtes::cards::Modifier::TorporPoolBurn,
                source: dragon,
            });
            // Advance to seat 0's DiscardPhase.
            for _ in 0..20 {
                let Step::Decision(r) = e.run() else {
                    panic!("expected decision");
                };
                if r.seat == SeatId(0) && r.window == WindowLabel::DiscardPhase {
                    break;
                }
                let pass = r
                    .options
                    .iter()
                    .position(|o| *o == Choice::Pass)
                    .unwrap_or(0);
                e.choose(pass);
            }
            e.notes = Some(Vec::new());
            s.engine = e;
            (s, dragon)
        };

        // 0 torpor + `PromptMode::Smart`: auto-resolves Dragonbound, then
        // prompts
        // discard phase with Pass available and no pool burned.
        let (mut s, dragon) = setup(false);
        s.set_prompt_mode(PromptMode::Smart);
        let next = s.advance();
        let req = s.request().expect("discard decision").clone();
        let resolve = Choice::ResolveRider { card: dragon.0 };
        let idx = req
            .options
            .iter()
            .position(|o| *o == resolve)
            .expect("Dragonbound due in engine");
        assert!(
            matches!(
                next,
                Next::Take {
                    index,
                    taken: Taken::Passed
                } if index == idx
            ),
            "0-torpor Dragonbound auto-resolves under `PromptMode::Smart`"
        );
        let pool_before = s.engine.state.seats[0].pool;
        s.take(idx, Taken::Passed);
        let next = s.advance();
        assert!(matches!(next, Next::Ask { .. }));
        let req = s.request().expect("discard phase after auto-resolve");
        assert!(req.options.contains(&Choice::Pass));
        assert!(!req.options.contains(&resolve));
        assert_eq!(s.engine.state.seats[0].pool, pool_before);

        // 0 torpor + `PromptMode::All`: still prompts manually.
        let (mut s, dragon) = setup(false);
        s.set_prompt_mode(PromptMode::All);
        assert!(matches!(s.advance(), Next::Ask { .. }));
        let req = s.request().unwrap();
        assert!(req
            .options
            .contains(&Choice::ResolveRider { card: dragon.0 }));

        // 0 torpor + `PromptMode::Smart` + explicit DiscardPhase Stop: prompts.
        let (mut s, dragon) = setup(false);
        s.set_seat_settings(
            SeatId(0),
            PromptMode::Smart,
            [(
                zvtes_api::ids::Window::DiscardPhase,
                zvtes_api::spec::StopMode::Stop,
            )]
            .into_iter()
            .collect(),
        );
        assert!(matches!(s.advance(), Next::Ask { .. }));
        let req = s.request().unwrap();
        assert!(req
            .options
            .contains(&Choice::ResolveRider { card: dragon.0 }));

        // >=1 torpor + `PromptMode::Smart`: still prompts.
        let (mut s, dragon) = setup(true);
        s.set_prompt_mode(PromptMode::Smart);
        assert!(matches!(s.advance(), Next::Ask { .. }));
        let req = s.request().unwrap();
        assert!(req
            .options
            .contains(&Choice::ResolveRider { card: dragon.0 }));
        assert!(!req.options.contains(&Choice::Pass));
    }

    /// With `PromptMode::Smart` (and no explicit `Stop` on `UnlockAbilities`),
    /// `Nightmares upon Nightmares` auto-resolves when the active seat controls
    /// no affected minion; `PromptMode::All`, explicit `Stop`, or controlling
    /// an affected minion still prompts.
    #[test]
    fn nightmares_upon_nightmares_auto_resolves_only_when_zero_effect_under_smart_mode() {
        let setup = |affected: bool| -> (Session, CardId) {
            let (mut s, _) = session();
            let mut e = Engine::bare(3);
            e.state.active = SeatId(2);
            if affected {
                e.add_minion(SeatId(0), find_card("Royce"), 1, false);
            } else {
                e.add_minion(SeatId(0), find_card("Madison"), 4, false);
            }
            e.add_minion(SeatId(1), find_card("Crystal Lynn"), 4, false);
            e.add_minion(SeatId(2), find_card("Donny Kowalczyk"), 4, false);
            for seat in &mut e.state.seats {
                seat.library.put(find_library("Minion Tap"), CopyId::NONE);
            }
            e.state.seats[0].has_edge = true;
            let nm = CardId(e.state.cards.len() as u32);
            e.state.cards.push(CardInPlay::new(
                find_library("Nightmares upon Nightmares"),
                SeatId(1),
                None,
                0,
            ));
            for _ in 0..80 {
                let Step::Decision(r) = e.run() else {
                    panic!("expected decision");
                };
                if r.seat == SeatId(0) && r.window == WindowLabel::UnlockAbilities {
                    break;
                }
                let pass = r
                    .options
                    .iter()
                    .position(|o| *o == Choice::Pass)
                    .unwrap_or(0);
                e.choose(pass);
            }
            e.notes = Some(Vec::new());
            s.engine = e;
            (s, nm)
        };

        // No affected minion + `PromptMode::Smart`: auto-resolves Nightmares.
        let (mut s, nm) = setup(false);
        s.set_prompt_mode(PromptMode::Smart);
        let next = s.advance();
        let req = s.request().expect("unlock decision").clone();
        let resolve = Choice::ResolveRider { card: nm.0 };
        let idx = req
            .options
            .iter()
            .position(|o| *o == resolve)
            .expect("Nightmares due in engine");
        assert!(matches!(
            next,
            Next::Take {
                index,
                taken: Taken::Passed
            } if index == idx
        ));

        // No affected minion + `PromptMode::All`: still prompts.
        let (mut s, nm) = setup(false);
        s.set_prompt_mode(PromptMode::All);
        assert!(matches!(s.advance(), Next::Ask { .. }));
        assert!(s
            .request()
            .unwrap()
            .options
            .contains(&Choice::ResolveRider { card: nm.0 }));

        // No affected minion + `PromptMode::Smart` + explicit Stop: prompts.
        let (mut s, nm) = setup(false);
        s.set_seat_settings(
            SeatId(0),
            PromptMode::Smart,
            [(
                zvtes_api::ids::Window::UnlockAbilities,
                zvtes_api::spec::StopMode::Stop,
            )]
            .into_iter()
            .collect(),
        );
        assert!(matches!(s.advance(), Next::Ask { .. }));
        assert!(s
            .request()
            .unwrap()
            .options
            .contains(&Choice::ResolveRider { card: nm.0 }));

        // Affected minion + `PromptMode::Smart`: still prompts.
        let (mut s, nm) = setup(true);
        s.set_prompt_mode(PromptMode::Smart);
        assert!(matches!(s.advance(), Next::Ask { .. }));
        assert!(s
            .request()
            .unwrap()
            .options
            .contains(&Choice::ResolveRider { card: nm.0 }));
    }

    /// With `PromptMode::Smart` (and no explicit `Stop` on `UnlockAbilities`),
    /// `Recalled to the Founder` auto-resolves when the active seat controls
    /// fewer than 3 same-clan vampires, while controlling 3+ same-clan
    /// vampires, explicit `Stop`, or a state-mutating trigger (`Army of Rats`)
    /// still prompts.
    #[test]
    fn recalled_and_state_mutating_triggers_under_smart_mode() {
        let setup_recalled = |crowded: bool| -> (Session, CardId) {
            let (mut s, _) = session();
            let mut e = Engine::bare(3);
            e.state.active = SeatId(2);
            e.add_minion(SeatId(0), find_card("Adelino Da Silva"), 3, false);
            e.add_minion(SeatId(0), find_card("Aline Gädeke"), 3, false);
            if crowded {
                e.add_minion(SeatId(0), find_card("Anita Wainwright"), 3, false);
            }
            e.add_minion(SeatId(1), find_card("Royce"), 1, false);
            e.add_minion(SeatId(2), find_card("Royce"), 1, false);
            for seat in &mut e.state.seats {
                seat.library.put(find_library("Minion Tap"), CopyId::NONE);
            }
            e.state.seats[0].has_edge = true;
            let recalled = CardId(e.state.cards.len() as u32);
            e.state.cards.push(CardInPlay::new(
                find_library("Recalled to the Founder"),
                SeatId(1),
                None,
                0,
            ));
            for _ in 0..80 {
                let Step::Decision(r) = e.run() else {
                    panic!("expected decision");
                };
                if r.seat == SeatId(0) && r.window == WindowLabel::UnlockAbilities {
                    break;
                }
                let pass = r
                    .options
                    .iter()
                    .position(|o| *o == Choice::Pass)
                    .unwrap_or(0);
                e.choose(pass);
            }
            e.notes = Some(Vec::new());
            s.engine = e;
            (s, recalled)
        };

        // 2 same-clan vampires + `PromptMode::Smart`: auto-resolves.
        let (mut s, recalled) = setup_recalled(false);
        s.set_prompt_mode(PromptMode::Smart);
        let next = s.advance();
        let req = s.request().expect("unlock decision").clone();
        let resolve = Choice::ResolveRider { card: recalled.0 };
        let idx = req
            .options
            .iter()
            .position(|o| *o == resolve)
            .expect("Recalled to the Founder due in engine");
        assert!(matches!(
            next,
            Next::Take {
                index,
                taken: Taken::Passed
            } if index == idx
        ));

        // 2 same-clan vampires + `PromptMode::Smart` + explicit Stop: prompts.
        let (mut s, recalled) = setup_recalled(false);
        s.set_seat_settings(
            SeatId(0),
            PromptMode::Smart,
            [(
                zvtes_api::ids::Window::UnlockAbilities,
                zvtes_api::spec::StopMode::Stop,
            )]
            .into_iter()
            .collect(),
        );
        assert!(matches!(s.advance(), Next::Ask { .. }));
        assert!(s
            .request()
            .unwrap()
            .options
            .contains(&Choice::ResolveRider { card: recalled.0 }));

        // 3 same-clan vampires + `PromptMode::Smart`: still prompts.
        let (mut s, recalled) = setup_recalled(true);
        s.set_prompt_mode(PromptMode::Smart);
        assert!(matches!(s.advance(), Next::Ask { .. }));
        assert!(s
            .request()
            .unwrap()
            .options
            .contains(&Choice::ResolveRider { card: recalled.0 }));

        // State-mutating trigger (`Army of Rats`) prompts in Smart mode.
        let (mut s, _) = session();
        let mut e = Engine::bare(3);
        e.state.active = SeatId(2);
        e.add_minion(SeatId(0), find_card("Madison"), 4, false);
        e.add_minion(SeatId(1), find_card("Crystal Lynn"), 4, false);
        e.add_minion(SeatId(2), find_card("Donny Kowalczyk"), 4, false);
        for seat in &mut e.state.seats {
            seat.library.put(find_library("Minion Tap"), CopyId::NONE);
        }
        e.state.seats[0].has_edge = true;
        let rats = CardId(e.state.cards.len() as u32);
        e.state.cards.push(CardInPlay::new(
            find_library("Army of Rats"),
            SeatId(0),
            None,
            0,
        ));
        for _ in 0..80 {
            let Step::Decision(r) = e.run() else {
                panic!("expected decision");
            };
            if r.seat == SeatId(0) && r.window == WindowLabel::UnlockAbilities {
                break;
            }
            let pass = r
                .options
                .iter()
                .position(|o| *o == Choice::Pass)
                .unwrap_or(0);
            e.choose(pass);
        }
        e.notes = Some(Vec::new());
        s.engine = e;
        s.set_prompt_mode(PromptMode::Smart);
        assert!(matches!(s.advance(), Next::Ask { .. }));
        assert!(s
            .request()
            .unwrap()
            .options
            .contains(&Choice::ResolveRider { card: rats.0 }));
    }

    /// Under `PromptMode::Smart`, `The Louvre, Paris` prompts at `PhaseImpulse`
    /// closing the predator's `MasterPhase` right before the predator enters
    /// `MinionPhase`, allowing the controller to lock the predator's minion
    /// before it acts (`ANK 20210608`).
    #[test]
    fn the_louvre_prompts_before_predators_minion_phase_in_smart_mode() {
        let (mut s, _) = session();
        let mut e = Engine::bare(3);
        let pred_v = e.add_minion(SeatId(0), find_card("Osric Vladislav"), 4, false);
        e.add_minion(SeatId(1), find_card("François Villon"), 4, false);
        e.add_minion(SeatId(2), find_card("Aline Gädeke"), 4, false);
        for seat in &mut e.state.seats {
            seat.library.put(find_library("Minion Tap"), CopyId::NONE);
        }
        let louvre = CardId(e.state.cards.len() as u32);
        e.state.cards.push(CardInPlay::entering(
            find_library("Louvre, Paris, The"),
            CopyId::NONE,
            SeatId(1),
            None,
            0,
        ));
        e.state.active = SeatId(2);
        e.notes = Some(Vec::new());
        s.engine = e;
        s.set_prompt_mode(PromptMode::Smart);

        let lock_pred = Choice::UseAbility {
            source: AbilitySource::Card(louvre),
            ability: 1,
            actor: None,
            target: Target::Minion(pred_v),
        };
        let mut used_before_predator_acted = false;
        for _ in 0..80 {
            let next = s.advance();
            let req = s.request().expect("pending decision").clone();
            if req.seat == SeatId(0)
                && req.window == WindowLabel::MinionPhase
                && !used_before_predator_acted
            {
                panic!("predator reached MinionPhase before Louvre prompted");
            }
            if req.seat == SeatId(1)
                && req.window == WindowLabel::PhaseImpulse
                && s.engine.state.active == SeatId(0)
                && s.engine.phase() == Phase::Master
            {
                let Next::Ask { shown, .. } = &next else {
                    panic!("expected Ask for Louvre at end of predator's MasterPhase");
                };
                let idx = req
                    .options
                    .iter()
                    .position(|o| *o == lock_pred)
                    .expect("Louvre on predator's minion offered");
                assert!(shown.contains(&idx));
                let t = s.human();
                s.take(idx, t);
                used_before_predator_acted = true;
                assert!(s.engine.state.minions[pred_v.index()].locked);
                break;
            }
            match next {
                Next::Take { index, taken } => s.take(index, taken),
                Next::Ask { shown, .. } => {
                    let pass = shown
                        .iter()
                        .copied()
                        .find(|&i| req.options[i] == Choice::Pass)
                        .unwrap_or(shown[0]);
                    let t = s.human();
                    s.take(pass, t);
                }
                Next::Over => panic!("game ended early"),
            }
        }
        assert!(used_before_predator_acted);
    }

    /// `François Villon` (G6) in `UnlockAbilities` emits host `OptionView`
    /// entries targeting an opponent's younger vampire (`Aline Gädeke`)
    /// alongside the controller's own younger vampires, with `minion`/`user`
    /// set to Villon and `target` set to each target vampire's copy.
    #[test]
    fn francois_villon_unlock_ability_offers_opponent_target_view() {
        let (mut s, _) = session();
        let mut e = Engine::bare(3);
        e.add_minion(SeatId(0), find_card("François Villon"), 4, false);
        e.add_minion(SeatId(0), find_card("Modius"), 4, false);
        e.add_minion(SeatId(0), find_card("Silvian Popescu"), 0, false);
        e.add_minion(SeatId(1), find_card("Aline Gädeke"), 4, false);
        e.add_minion(SeatId(2), find_card("Anita Wainwright"), 3, false);
        for (i, m) in e.state.minions.iter_mut().enumerate() {
            m.copy = zvtes::copies::Untracked(CopyId(i as u16 + 1));
        }
        for seat in &mut e.state.seats {
            seat.library.put(find_library("Minion Tap"), CopyId::NONE);
        }
        e.state.active = SeatId(2);
        e.notes = Some(Vec::new());
        s.engine = e;
        s.set_prompt_mode(PromptMode::Smart);

        let mut checked = false;
        for _ in 0..80 {
            let next = s.advance();
            let req = s.request().expect("pending decision").clone();
            if req.seat == SeatId(0) && req.window == WindowLabel::UnlockAbilities {
                let Next::Ask { shown, .. } = &next else {
                    panic!("expected Ask at Seat 0 UnlockAbilities");
                };
                let dec = crate::terms_told::told(&s.engine, &req);
                let copy_of = |name: &str| {
                    dec.view
                        .seats
                        .iter()
                        .flat_map(|seat| seat.ready.iter())
                        .find(|m| m.name == name)
                        .and_then(|m| m.card.copy)
                        .unwrap_or_else(|| panic!("{name} copy in view"))
                };
                let villon_copy = copy_of("François Villon");
                let modius_copy = copy_of("Modius");
                let silvian_copy = copy_of("Silvian Popescu");
                let aline_copy = copy_of("Aline Gädeke");
                let villon_targets: Vec<u32> = shown
                    .iter()
                    .map(|&i| &dec.options[i])
                    .filter(|o| {
                        o.key.kind == zvtes_api::ids::OptionKind::UseAbility
                            && o.key.minion == Some(villon_copy)
                            && o.user == Some(zvtes_api::option::User::Minion { copy: villon_copy })
                    })
                    .filter_map(|o| match o.key.target {
                        Some(zvtes_api::view::Target::Card { copy }) => Some(copy),
                        _ => None,
                    })
                    .collect();
                assert!(villon_targets.contains(&aline_copy));
                assert!(villon_targets.contains(&modius_copy));
                assert!(villon_targets.contains(&silvian_copy));
                // Silvian's own unlock ability targets Villon with Silvian as
                // `minion`/`user`.
                assert!(shown.iter().map(|&i| &dec.options[i]).any(|o| {
                    o.key.kind == zvtes_api::ids::OptionKind::UseAbility
                        && o.key.minion == Some(silvian_copy)
                        && o.user == Some(zvtes_api::option::User::Minion { copy: silvian_copy })
                        && o.key.target == Some(zvtes_api::view::Target::Card { copy: villon_copy })
                }));
                checked = true;
                break;
            }
            match next {
                Next::Take { index, taken } => s.take(index, taken),
                Next::Ask { shown, .. } => {
                    let pass = shown
                        .iter()
                        .copied()
                        .find(|&i| req.options[i] == Choice::Pass)
                        .unwrap_or(shown[0]);
                    let t = s.human();
                    s.take(pass, t);
                }
                Next::Over => panic!("game ended early"),
            }
        }
        assert!(checked);
    }

    /// Explicitly passing a `Relevant` wake prompt in `PromptMode::Smart`
    /// suppresses repeat wake prompts across subsequent stealth bumps on the
    /// same action's `ActionBlock` (re-opening on stealth drop), suppresses
    /// repeat `ActionBlocksDeclined` prompts at the same bleed (re-opening on
    /// bleed increase and restoring on undo), clears on bleed redirect, and is
    /// never polluted by piggybacking `OutOfMomentAnyTime` unlocks.
    #[test]
    fn declining_wake_suppresses_repeat_prompts_until_material_change_or_undo() {
        // Part 1a: ActionBlock — stealth bump (1 -> 2) stays auto-passed after
        // explicit wake decline.
        let (mut s, _) = session();
        let mut e = Engine::bare(3);
        let actor = e.add_minion(SeatId(0), find_card("Madison"), 4, false);
        e.state.minions[actor.index()]
            .gained_levels
            .extend(["obf", "obf"]);
        e.add_minion(SeatId(0), find_card("Crystal Lynn"), 4, false);
        let b = e.add_minion(SeatId(1), find_card("Crystal Lynn"), 4, false);
        let z = e.add_minion(SeatId(1), find_card("Malachi"), 5, false);
        e.state.minions[z.index()].locked = true;
        e.add_minion(SeatId(2), find_card("Crystal Lynn"), 4, false);
        let krcg = CardId(e.state.cards.len() as u32);
        e.state.cards.push(CardInPlay::entering(
            find_library("KRCG News Radio"),
            CopyId::NONE,
            SeatId(2),
            None,
            0,
        ));
        e.state.seats[0]
            .hand
            .put(find_library("Cloak the Gathering"), CopyId::NONE);
        e.state.seats[0]
            .hand
            .put(find_library("Faceless Night"), CopyId::NONE);
        e.state.seats[1]
            .hand
            .put(find_library("On the Qui Vive"), CopyId::NONE);
        e.state.seats[1]
            .hand
            .put(find_library("Eyes of Argus"), CopyId::NONE);
        e.notes = Some(Vec::new());
        s.engine = e;
        s.set_seat_settings(
            SeatId(1),
            PromptMode::Smart,
            std::collections::BTreeMap::new(),
        );

        let bleed = Choice::TakeAction {
            minion: actor,
            action: ActionKind::Bleed,
            target: None,
        };
        let block = Choice::DeclareBlock { minion: b };
        let use_krcg = Choice::UseAbility {
            source: AbilitySource::Card(krcg),
            ability: 1,
            actor: None,
            target: Target::None,
        };
        let cloak = find_library("Cloak the Gathering");
        let faceless = find_library("Faceless Night");
        let qui_vive = find_library("On the Qui Vive");

        let mut wake_asks_at_1 = 0;
        let mut played_cloak = false;
        let mut used_krcg = false;
        let mut played_faceless = false;
        let mut auto_passed_at_2 = false;
        for _ in 0..100 {
            let next = s.advance();
            let req = s.request().expect("decision").clone();
            if req.seat == SeatId(0) && req.window == WindowLabel::MinionPhase {
                if let Some(i) = req.options.iter().position(|o| *o == bleed) {
                    let t = s.human();
                    s.take(i, t);
                    continue;
                }
            }
            if req.seat == SeatId(1)
                && req.window == WindowLabel::ActionBlock
                && s.engine
                    .action()
                    .is_some_and(|a| a.state == ActionState::Open)
            {
                if let Some(i) = req.options.iter().position(|o| *o == block) {
                    let t = s.human();
                    s.take(i, t);
                    continue;
                }
            }
            if req.seat == SeatId(0) && req.window == WindowLabel::ActionBlock {
                if !played_cloak {
                    if let Some(i) = req.options.iter().position(|o| {
                        matches!(*o, Choice::Play { card, mode: 0, .. }
                            if s.engine.virtual_hand(SeatId(0))[card as usize].0 == cloak)
                    }) {
                        played_cloak = true;
                        let t = s.human();
                        s.take(i, t);
                        continue;
                    }
                } else if used_krcg && !played_faceless {
                    if let Some(i) = req.options.iter().position(|o| {
                        matches!(*o, Choice::Play { card, mode: 0, .. }
                            if s.engine.virtual_hand(SeatId(0))[card as usize].0 == faceless)
                    }) {
                        played_faceless = true;
                        let t = s.human();
                        s.take(i, t);
                        continue;
                    }
                }
            }
            if req.seat == SeatId(2)
                && req.window == WindowLabel::ActionBlock
                && wake_asks_at_1 == 1
                && !used_krcg
            {
                if let Some(i) = req.options.iter().position(|o| *o == use_krcg) {
                    used_krcg = true;
                    let t = s.human();
                    s.take(i, t);
                    continue;
                }
            }
            if req.seat == SeatId(1)
                && req.window == WindowLabel::ActionBlock
                && matches!(
                    s.engine.action().map(|a| a.state),
                    Some(ActionState::Attempt(_))
                )
            {
                let stealth = s.engine.action().unwrap().stealth(&s.engine.state);
                let has_wake = req.options.iter().any(|o| {
                    matches!(*o, Choice::Play { card, actor: Some(a), .. }
                        if a == z && s.engine.virtual_hand(SeatId(1))[card as usize].0 == qui_vive)
                });
                if has_wake && played_cloak && !used_krcg {
                    assert_eq!(stealth, 1);
                    let Next::Ask { shown, .. } = &next else {
                        panic!("first stealth bump should ask seat 1 to wake");
                    };
                    assert!(shown.iter().any(|&i| s.engine.is_wake_option(&req, i)));
                    wake_asks_at_1 += 1;
                    let pass = req.options.iter().position(|o| *o == Choice::Pass).unwrap();
                    let t = s.human();
                    s.take(pass, t);
                    continue;
                }
                if has_wake && played_faceless {
                    assert_eq!(stealth, 2);
                    assert!(
                        matches!(
                            next,
                            Next::Take {
                                taken: Taken::Passed,
                                ..
                            }
                        ),
                        "stealth bump (1 -> 2) after wake decline must auto-pass"
                    );
                    auto_passed_at_2 = true;
                    break;
                }
            }
            match next {
                Next::Take { index, taken } => s.take(index, taken),
                Next::Ask { shown, .. } => {
                    let pass = shown
                        .iter()
                        .copied()
                        .find(|&i| req.options[i] == Choice::Pass)
                        .unwrap_or(shown[0]);
                    let t = s.human();
                    s.take(pass, t);
                }
                Next::Over => break,
            }
        }
        assert_eq!(wake_asks_at_1, 1);
        assert!(
            auto_passed_at_2,
            "krcg={used_krcg} faceless={played_faceless} auto2={auto_passed_at_2}"
        );

        // Part 1b: ActionBlock — during a short block attempt at stealth 2,
        // declining wake and then having stealth drop (2 -> 1 via Screamer)
        // while the attempt stays short (0 < 1) re-prompts via Next::Ask at
        // Session::advance.
        let (mut s, _) = session();
        let mut e = Engine::bare(3);
        let actor = e.add_minion(SeatId(0), find_card("Madison"), 4, false);
        e.state.minions[actor.index()].timed.push((
            zvtes::cards::Lasting::Stealth(2),
            zvtes::state::Expiry::EndOfTurn,
            SeatId(0),
        ));
        e.add_minion(SeatId(0), find_card("Crystal Lynn"), 4, false);
        let b = e.add_minion(SeatId(1), find_card("Crystal Lynn"), 4, false);
        let z = e.add_minion(SeatId(1), find_card("Malachi"), 5, false);
        e.state.minions[z.index()].locked = true;
        e.add_minion(SeatId(2), find_card("Crystal Lynn"), 4, false);
        let screamer = e.add_ally(SeatId(2), find_library("Screamer"));
        let screamer_id = e.state.minions[screamer.index()].ally_id().unwrap();
        e.state.seats[1]
            .hand
            .put(find_library("On the Qui Vive"), CopyId::NONE);
        e.state.seats[1]
            .hand
            .put(find_library("Eyes of Argus"), CopyId::NONE);
        e.notes = Some(Vec::new());
        s.engine = e;
        s.set_seat_settings(
            SeatId(1),
            PromptMode::Smart,
            std::collections::BTreeMap::new(),
        );

        let bleed = Choice::TakeAction {
            minion: actor,
            action: ActionKind::Bleed,
            target: None,
        };
        let block = Choice::DeclareBlock { minion: b };
        let burn_screamer = Choice::UseAbility {
            source: AbilitySource::Card(screamer_id),
            ability: 0,
            actor: None,
            target: Target::None,
        };
        let mut declined_at_2 = false;
        let mut burned_screamer = false;
        let mut reprompted_at_1 = false;
        for _ in 0..80 {
            let next = s.advance();
            let req = s.request().expect("decision").clone();
            if req.seat == SeatId(0) && req.window == WindowLabel::MinionPhase {
                if let Some(i) = req.options.iter().position(|o| *o == bleed) {
                    let t = s.human();
                    s.take(i, t);
                    continue;
                }
            }
            if req.seat == SeatId(1)
                && req.window == WindowLabel::ActionBlock
                && s.engine
                    .action()
                    .is_some_and(|a| a.state == ActionState::Open)
            {
                if let Some(i) = req.options.iter().position(|o| *o == block) {
                    let t = s.human();
                    s.take(i, t);
                    continue;
                }
            }
            if req.seat == SeatId(1)
                && req.window == WindowLabel::ActionBlock
                && matches!(
                    s.engine.action().map(|a| a.state),
                    Some(ActionState::Attempt(_))
                )
            {
                let stealth = s.engine.action().unwrap().stealth(&s.engine.state);
                if !declined_at_2 && stealth == 2 {
                    let Next::Ask { shown, .. } = &next else {
                        panic!("short attempt at stealth 2 should ask seat 1 to wake");
                    };
                    assert!(shown.iter().any(|&i| s.engine.is_wake_option(&req, i)));
                    declined_at_2 = true;
                    let pass = req.options.iter().position(|o| *o == Choice::Pass).unwrap();
                    let t = s.human();
                    s.take(pass, t);
                    continue;
                }
                if burned_screamer && stealth == 1 {
                    let Next::Ask { shown, .. } = &next else {
                        panic!("stealth drop (2 -> 1) must re-prompt seat 1 via Next::Ask");
                    };
                    assert!(shown.iter().any(|&i| s.engine.is_wake_option(&req, i)));
                    reprompted_at_1 = true;
                    break;
                }
            }
            if req.seat == SeatId(2)
                && req.window == WindowLabel::ActionBlock
                && declined_at_2
                && !burned_screamer
            {
                if let Some(i) = req.options.iter().position(|o| *o == burn_screamer) {
                    burned_screamer = true;
                    let t = s.human();
                    s.take(i, t);
                    continue;
                }
            }
            match next {
                Next::Take { index, taken } => s.take(index, taken),
                Next::Ask { shown, .. } => {
                    let pass = shown
                        .iter()
                        .copied()
                        .find(|&i| req.options[i] == Choice::Pass)
                        .unwrap_or(shown[0]);
                    let t = s.human();
                    s.take(pass, t);
                }
                Next::Over => break,
            }
        }
        assert!(
            declined_at_2 && burned_screamer && reprompted_at_1,
            "declined2={declined_at_2} screamer={burned_screamer} reprompt1={reprompted_at_1}"
        );

        // Part 2: ActionBlocksDeclined — declining wake in ActionBlock still
        // prompts in ActionBlocksDeclined when Deflection [dom] needs wake;
        // declining at bleed 1 auto-passes a same-bleed impulse reset, re-opens
        // when Conditioning raises bleed to 3, and restores on undo.
        let (mut s, _) = session();
        let mut e = Engine::bare(3);
        let actor = e.add_minion(SeatId(0), find_card("Madison"), 4, false);
        e.state.minions[actor.index()]
            .gained_levels
            .extend(["dom", "dom"]);
        e.add_minion(SeatId(0), find_card("Crystal Lynn"), 4, false);
        // Inferior dom only (superior DOM plays Deflection while locked).
        let z = e.add_minion(SeatId(1), find_card("Crystal Lynn"), 4, false);
        e.state.minions[z.index()].locked = true;
        e.state.minions[z.index()].gained_levels.push("dom");
        let w2a = e.add_minion(SeatId(2), find_card("Arika"), 11, false);
        e.state.minions[w2a.index()].locked = true;
        let w2b = e.add_minion(SeatId(2), find_card("Anson"), 8, false);
        e.state.minions[w2b.index()].locked = true;
        e.state.seats[0]
            .hand
            .put(find_library("Conditioning"), CopyId::NONE);
        e.state.seats[1]
            .hand
            .put(find_library("On the Qui Vive"), CopyId::NONE);
        e.state.seats[1]
            .hand
            .put(find_library("Deflection"), CopyId::NONE);
        e.state.seats[2]
            .hand
            .put(find_library("Wake with Evening's Freshness"), CopyId::NONE);
        e.state.seats[2]
            .hand
            .put(find_library("On the Qui Vive"), CopyId::NONE);
        e.notes = Some(Vec::new());
        s.engine = e;
        s.solo = true;
        s.set_seat_settings(
            SeatId(1),
            PromptMode::Smart,
            std::collections::BTreeMap::new(),
        );

        let bleed = Choice::TakeAction {
            minion: actor,
            action: ActionKind::Bleed,
            target: None,
        };
        let cond = find_library("Conditioning");
        let wake_card = find_library("Wake with Evening's Freshness");
        let mut declined_open = false;
        let mut declined_bleed_1 = false;
        let mut seat2_reset_1 = false;
        let mut auto_passed_bleed_1 = false;
        let mut seat2_reset_2 = false;
        let mut played_cond = false;
        let mut prompted_bleed_3 = false;
        for _ in 0..100 {
            let next = s.advance();
            let req = s.request().expect("decision").clone();
            if req.seat == SeatId(0) && req.window == WindowLabel::MinionPhase {
                if let Some(i) = req.options.iter().position(|o| *o == bleed) {
                    let t = s.human();
                    s.take(i, t);
                    continue;
                }
            }
            if req.seat == SeatId(1) && req.window == WindowLabel::ActionBlock {
                if let Next::Ask { shown, .. } = &next {
                    if shown.iter().any(|&i| s.engine.is_wake_option(&req, i)) {
                        declined_open = true;
                        let pass = req.options.iter().position(|o| *o == Choice::Pass).unwrap();
                        let t = s.human();
                        s.take(pass, t);
                        continue;
                    }
                }
            }
            if req.seat == SeatId(2) && req.window == WindowLabel::ActionBlocksDeclined {
                if declined_bleed_1 && !seat2_reset_1 {
                    if let Some(i) = req.options.iter().position(|o| {
                        matches!(*o, Choice::Play { card, actor: Some(a), .. }
                            if a == w2a && s.engine.virtual_hand(SeatId(2))[card as usize].0 == wake_card)
                    }) {
                        seat2_reset_1 = true;
                        let t = s.human();
                        s.take(i, t);
                        continue;
                    }
                } else if auto_passed_bleed_1 && !seat2_reset_2 {
                    if let Some(i) = req.options.iter().position(|o| {
                        matches!(*o, Choice::Play { card, actor: Some(a), .. }
                            if a == w2b && s.engine.virtual_hand(SeatId(2))[card as usize].0 == qui_vive)
                    }) {
                        seat2_reset_2 = true;
                        let t = s.human();
                        s.take(i, t);
                        continue;
                    }
                }
            }
            if req.seat == SeatId(0)
                && req.window == WindowLabel::ActionBlocksDeclined
                && seat2_reset_2
                && !played_cond
            {
                if let Some(i) = req.options.iter().position(|o| {
                    matches!(*o, Choice::Play { card, mode: 0, .. }
                        if s.engine.virtual_hand(SeatId(0))[card as usize].0 == cond)
                }) {
                    played_cond = true;
                    let t = s.human();
                    s.take(i, t);
                    continue;
                }
            }
            if req.seat == SeatId(1) && req.window == WindowLabel::ActionBlocksDeclined {
                let amt = s.engine.action().unwrap().bleed_amount(&s.engine.state);
                if amt == 1 && !declined_bleed_1 {
                    let Next::Ask { shown, .. } = &next else {
                        panic!("expected initial Ask in ActionBlocksDeclined at bleed 1");
                    };
                    assert!(shown.iter().any(|&i| s.engine.is_wake_option(&req, i)));
                    declined_bleed_1 = true;
                    let pass = req.options.iter().position(|o| *o == Choice::Pass).unwrap();
                    let t = s.human();
                    s.take(pass, t);
                    continue;
                } else if amt == 1 && seat2_reset_1 && !auto_passed_bleed_1 {
                    assert!(
                        matches!(
                            next,
                            Next::Take {
                                taken: Taken::Passed,
                                ..
                            }
                        ),
                        "same-bleed impulse reset must auto-pass after wake decline"
                    );
                    auto_passed_bleed_1 = true;
                } else if amt > 1 && played_cond {
                    let Next::Ask { shown, .. } = &next else {
                        panic!("bleed increase must re-prompt wake in ActionBlocksDeclined");
                    };
                    assert!(shown.iter().any(|&i| s.engine.is_wake_option(&req, i)));
                    prompted_bleed_3 = true;
                    // Undo rolls back to seat 1's bleed-1 decision and restores
                    // `wake_declined`, so the wake prompt returns at bleed 1.
                    s.undo().expect("undo back to bleed-1 wake decline");
                    let Next::Ask {
                        shown: after_undo, ..
                    } = s.advance()
                    else {
                        panic!("undo must restore bleed-1 wake prompt");
                    };
                    let req_again = s.request().expect("decision").clone();
                    assert_eq!(req_again.seat, SeatId(1));
                    assert_eq!(req_again.window, WindowLabel::ActionBlocksDeclined);
                    assert_eq!(s.engine.action().unwrap().bleed_amount(&s.engine.state), 1);
                    assert!(after_undo
                        .iter()
                        .any(|&i| s.engine.is_wake_option(&req_again, i)));
                    break;
                }
            }
            match next {
                Next::Take { index, taken } => s.take(index, taken),
                Next::Ask { shown, .. } => {
                    let pass = shown
                        .iter()
                        .copied()
                        .find(|&i| req.options[i] == Choice::Pass)
                        .unwrap_or(shown[0]);
                    let t = s.human();
                    s.take(pass, t);
                }
                Next::Over => break,
            }
        }
        assert!(
            declined_open
                && declined_bleed_1
                && auto_passed_bleed_1
                && played_cond
                && prompted_bleed_3
        );

        // Part 3: Bleed redirect (Seat 1 -> Seat 2 -> Seat 1) clears
        // `wake_declined`, so Seat 1 is re-prompted in `ActionBlock`.
        let (mut s, _) = session();
        let mut e = Engine::bare(3);
        let actor = e.add_minion(SeatId(0), find_card("Madison"), 4, false);
        e.add_minion(SeatId(0), find_card("Crystal Lynn"), 4, false);
        let z1 = e.add_minion(SeatId(1), find_card("Crystal Lynn"), 4, false);
        e.state.minions[z1.index()].locked = true;
        let d1 = e.add_minion(SeatId(1), find_card("Anson"), 8, false);
        e.state.minions[d1.index()].gained_levels.push("dom");
        let d2 = e.add_minion(SeatId(2), find_card("Arika"), 11, false);
        e.state.minions[d2.index()].gained_levels.push("dom");
        e.state.seats[1]
            .hand
            .put(find_library("On the Qui Vive"), CopyId::NONE);
        e.state.seats[1]
            .hand
            .put(find_library("Deflection"), CopyId::NONE);
        e.state.seats[2]
            .hand
            .put(find_library("Deflection"), CopyId::NONE);
        e.notes = Some(Vec::new());
        s.engine = e;
        s.set_seat_settings(
            SeatId(1),
            PromptMode::Smart,
            std::collections::BTreeMap::new(),
        );
        let bleed = Choice::TakeAction {
            minion: actor,
            action: ActionKind::Bleed,
            target: None,
        };
        let defl = find_library("Deflection");
        let (mut declined_first, mut bounced_to_2, mut bounced_back, mut reprompted) =
            (false, false, false, false);
        for _ in 0..80 {
            let next = s.advance();
            let req = s.request().expect("decision").clone();
            if req.seat == SeatId(0) && req.window == WindowLabel::MinionPhase {
                if let Some(i) = req.options.iter().position(|o| *o == bleed) {
                    let t = s.human();
                    s.take(i, t);
                    continue;
                }
            }
            if req.seat == SeatId(1) && req.window == WindowLabel::ActionBlock {
                if !declined_first {
                    let Next::Ask { shown, .. } = &next else {
                        panic!("expected initial ActionBlock Ask on Seat 1");
                    };
                    assert!(shown.iter().any(|&i| s.engine.is_wake_option(&req, i)));
                    declined_first = true;
                    let pass = req.options.iter().position(|o| *o == Choice::Pass).unwrap();
                    let t = s.human();
                    s.take(pass, t);
                    continue;
                } else if bounced_back {
                    let Next::Ask { shown, .. } = &next else {
                        panic!("bounce-back must clear wake_declined and re-prompt Seat 1");
                    };
                    assert!(shown.iter().any(|&i| s.engine.is_wake_option(&req, i)));
                    reprompted = true;
                    break;
                }
            }
            if req.seat == SeatId(1)
                && req.window == WindowLabel::ActionBlocksDeclined
                && declined_first
                && !bounced_to_2
            {
                if let Some(i) = req.options.iter().position(|o| {
                    matches!(*o, Choice::Play { card, target: Target::Seat(SeatId(2)), .. }
                        if s.engine.virtual_hand(SeatId(1))[card as usize].0 == defl)
                }) {
                    bounced_to_2 = true;
                    let t = s.human();
                    s.take(i, t);
                    continue;
                }
            }
            if req.seat == SeatId(2)
                && req.window == WindowLabel::ActionBlocksDeclined
                && bounced_to_2
                && !bounced_back
            {
                if let Some(i) = req.options.iter().position(|o| {
                    matches!(*o, Choice::Play { card, target: Target::Seat(SeatId(1)), .. }
                        if s.engine.virtual_hand(SeatId(2))[card as usize].0 == defl)
                }) {
                    bounced_back = true;
                    let t = s.human();
                    s.take(i, t);
                    continue;
                }
            }
            match next {
                Next::Take { index, taken } => s.take(index, taken),
                Next::Ask { shown, .. } => {
                    let pass = shown
                        .iter()
                        .copied()
                        .find(|&i| req.options[i] == Choice::Pass)
                        .unwrap_or(shown[0]);
                    let t = s.human();
                    s.take(pass, t);
                }
                Next::Over => break,
            }
        }
        assert!(declined_first && bounced_to_2 && bounced_back && reprompted);

        // Part 4: Passing a piggybacking `OutOfMomentAnyTime` unlock during
        // another seat's attempt does not pollute `wake_declined` when the
        // seat's own `block_moment` later opens.
        let (mut s, _) = session();
        let mut e = Engine::bare(3);
        let actor = e.add_minion(SeatId(0), find_card("Madison"), 4, false);
        e.add_minion(SeatId(0), find_card("Crystal Lynn"), 4, false);
        let b1 = e.add_minion(SeatId(1), find_card("Crystal Lynn"), 4, false);
        let shalmath = e.add_minion(SeatId(2), find_card("Shalmath"), 10, false);
        e.state.minions[shalmath.index()].locked = true;
        let _h2 = e.add_minion(SeatId(2), find_card("Doc Martina"), 6, false);
        e.state.seats[2]
            .hand
            .put(find_library("Night Terrors"), CopyId::NONE);
        e.notes = Some(Vec::new());
        s.engine = e;
        s.set_seat_settings(
            SeatId(2),
            PromptMode::Smart,
            std::collections::BTreeMap::new(),
        );
        let hunt = Choice::TakeAction {
            minion: actor,
            action: ActionKind::Hunt,
            target: None,
        };
        let block1 = Choice::DeclareBlock { minion: b1 };
        let unlock_shal = Choice::UseAbility {
            source: AbilitySource::Vampire(shalmath),
            ability: 0,
            actor: None,
            target: Target::None,
        };
        let (mut passed_during_attempt, mut prompted_at_own_moment) = (false, false);
        for _ in 0..80 {
            let next = s.advance();
            let req = s.request().expect("decision").clone();
            if req.seat == SeatId(0) && req.window == WindowLabel::MinionPhase {
                if let Some(i) = req.options.iter().position(|o| *o == hunt) {
                    let t = s.human();
                    s.take(i, t);
                    continue;
                }
            }
            if req.seat == SeatId(1) && req.window == WindowLabel::ActionBlock {
                if let Some(i) = req.options.iter().position(|o| *o == block1) {
                    let t = s.human();
                    s.take(i, t);
                    continue;
                }
            }
            if req.seat == SeatId(2) && req.window == WindowLabel::ActionBlock {
                let si = req.options.iter().position(|o| *o == unlock_shal);
                if !s.engine.block_moment(SeatId(2)) {
                    let Next::Ask { shown, .. } = &next else {
                        panic!("Night Terrors should pause Seat 2 during Seat 1's short attempt");
                    };
                    // Shalmath rides along as OutOfMomentAnyTime alongside
                    // Night Terrors.
                    assert!(si.is_some_and(|i| shown.contains(&i)));
                    passed_during_attempt = true;
                    let pass = req.options.iter().position(|o| *o == Choice::Pass).unwrap();
                    let t = s.human();
                    s.take(pass, t);
                    continue;
                } else if passed_during_attempt {
                    let Next::Ask { shown, .. } = &next else {
                        panic!("Shalmath must still prompt at Seat 2's own block_moment");
                    };
                    assert!(si.is_some_and(|i| shown.contains(&i)));
                    prompted_at_own_moment = true;
                    break;
                }
            }
            match next {
                Next::Take { index, taken } => s.take(index, taken),
                Next::Ask { shown, .. } => {
                    let pass = shown
                        .iter()
                        .copied()
                        .find(|&i| req.options[i] == Choice::Pass)
                        .unwrap_or(shown[0]);
                    let t = s.human();
                    s.take(pass, t);
                }
                Next::Over => break,
            }
        }
        assert!(passed_during_attempt && prompted_at_own_moment);
    }

    /// Under `PromptMode::Smart`, marking a torpid Red List minion in
    /// `MasterPhase` auto-passes, while `PromptMode::All` and ready Red List
    /// minions still prompt.
    #[test]
    fn smart_pass_red_list_mark_torpid_vs_ready() {
        for in_torpor in [true, false] {
            for mode in [PromptMode::Smart, PromptMode::All] {
                let (mut s, _) = session();
                let mut e = Engine::bare(2);
                let rl = e.add_minion(SeatId(0), find_card("Enkidu, The Noah"), 6, in_torpor);
                e.add_minion(SeatId(0), find_card("Madison"), 4, false);
                e.add_minion(SeatId(1), find_card("Crystal Lynn"), 4, false);
                e.add_minion(SeatId(1), find_card("Doc Martina"), 6, false);
                e.notes = Some(Vec::new());
                s.engine = e;
                s.set_seat_settings(SeatId(1), mode, std::collections::BTreeMap::new());

                let mut saw_master = false;
                for _ in 0..40 {
                    let next = s.advance();
                    let req = s.request().expect("decision").clone();
                    if req.seat == SeatId(1) && req.window == WindowLabel::MasterPhase {
                        let mark = req
                            .options
                            .iter()
                            .position(|o| *o == Choice::ChooseMinion(rl))
                            .expect("Red List mark offered");
                        let pass = req.options.iter().position(|o| *o == Choice::Pass).unwrap();
                        if in_torpor && mode == PromptMode::Smart {
                            assert!(
                                matches!(
                                    next,
                                    Next::Take {
                                        index,
                                        taken: Taken::Passed,
                                    } if index == pass
                                ),
                                "torpid Red List mark should auto-pass under Smart"
                            );
                        } else {
                            let Next::Ask { shown, .. } = next else {
                                panic!("expected prompt for in_torpor={in_torpor} mode={mode:?}");
                            };
                            assert!(shown.contains(&pass) && shown.contains(&mark));
                        }
                        saw_master = true;
                        break;
                    }
                    match next {
                        Next::Take { index, taken } => s.take(index, taken),
                        Next::Ask { shown, .. } => {
                            let pass = shown
                                .iter()
                                .copied()
                                .find(|&i| req.options[i] == Choice::Pass)
                                .unwrap_or(shown[0]);
                            let t = s.human();
                            s.take(pass, t);
                        }
                        Next::Over => break,
                    }
                }
                assert!(saw_master, "in_torpor={in_torpor} mode={mode:?}");
            }
        }
    }

    /// Under `PromptMode::Smart`, waking a locked vampire (`Eyes of Argus`) on
    /// a cross-table bleed prompts when the vampire can then play
    /// `Eagle's Sight [AUS]`, and auto-passes without `Eagle's Sight` or when
    /// the vampire lacks `[AUS]`.
    #[test]
    fn smart_pass_cross_table_wake_for_eagles_sight() {
        let eyes = find_library("Eyes of Argus");
        let qui_vive = find_library("On the Qui Vive");
        let eagle = find_library("Eagle's Sight");
        let falcon = find_library("Falcon's Eye");
        for (gained, wake_card, block_card, expect_prompt) in [
            (&["aus", "aus"][..], eyes, Some(eagle), true),
            (&["aus", "aus"][..], eyes, None, false),
            (&["aus"][..], qui_vive, Some(eagle), false),
            (&["aus", "aus"][..], eyes, Some(falcon), false),
        ] {
            let (mut s, _) = session();
            let mut e = Engine::bare(3);
            let b = e.add_minion(SeatId(0), find_card("Crystal Lynn"), 4, false);
            e.add_minion(SeatId(0), find_card("Doc Martina"), 4, false);
            e.add_minion(SeatId(1), find_card("Donny Kowalczyk"), 4, false);
            let w = e.add_minion(SeatId(2), find_card("Madison"), 4, false);
            e.state.minions[w.index()].locked = true;
            e.state.minions[w.index()]
                .gained_levels
                .extend_from_slice(gained);
            e.state.seats[2].hand.put(wake_card, CopyId::NONE);
            if let Some(card) = block_card {
                e.state.seats[2].hand.put(card, CopyId::NONE);
            }
            e.notes = Some(Vec::new());
            s.engine = e;
            s.set_seat_settings(
                SeatId(2),
                PromptMode::Smart,
                std::collections::BTreeMap::new(),
            );

            let Next::Ask { .. } = s.advance() else {
                panic!("minion phase");
            };
            let req = s.request().expect("decision").clone();
            let bleed = req
                .options
                .iter()
                .position(|o| {
                    *o == Choice::TakeAction {
                        minion: b,
                        action: ActionKind::Bleed,
                        target: None,
                    }
                })
                .expect("bleed");
            let t = s.human();
            s.take(bleed, t);

            let mut saw_seat2 = false;
            for _ in 0..40 {
                let next = s.advance();
                let req = s.request().expect("decision").clone();
                if req.seat == SeatId(2) && req.window == WindowLabel::ActionBlock {
                    let wake = req
                        .options
                        .iter()
                        .position(|o| matches!(o, Choice::Play { actor: Some(a), .. } if *a == w))
                        .expect("wake offered");
                    let pass = req.options.iter().position(|o| *o == Choice::Pass).unwrap();
                    if expect_prompt {
                        let Next::Ask { shown, .. } = next else {
                            panic!(
                                "expected Smart prompt for gained={gained:?} block_card={block_card:?}"
                            );
                        };
                        assert!(shown.contains(&pass) && shown.contains(&wake));
                    } else {
                        assert!(
                            matches!(
                                next,
                                Next::Take {
                                    index,
                                    taken: Taken::Passed,
                                } if index == pass
                            ),
                            "expected Smart auto-pass for gained={gained:?} block_card={block_card:?}"
                        );
                    }
                    saw_seat2 = true;
                    break;
                }
                match next {
                    Next::Take { index, taken } => s.take(index, taken),
                    Next::Ask { shown, .. } => {
                        let pass = shown
                            .iter()
                            .copied()
                            .find(|&i| req.options[i] == Choice::Pass)
                            .unwrap_or(shown[0]);
                        let t = s.human();
                        s.take(pass, t);
                    }
                    Next::Over => break,
                }
            }
            assert!(
                saw_seat2,
                "gained={gained:?} block_card={block_card:?} expect_prompt={expect_prompt}"
            );
        }
    }

    /// `ReferendumView` exposes the live `r.tally(&e.state)` (including the
    /// 3-vote Prisci block) and Prisci ballot counts; `VoteTotals` and
    /// `vote_all` work even for a 0-vote Priscus.
    #[test]
    fn referendum_view_tracks_prisci_block_ballots_and_vote_totals() {
        let (mut s, _) = session();
        let mut e = Engine::bare(2);
        let khin = e.add_minion(SeatId(0), find_card("Khin Aye"), 4, false);
        e.add_minion(SeatId(0), find_card("Crystal Lynn"), 4, false);
        let gratiano = e.add_minion(SeatId(1), find_card("Gratiano"), 4, false);
        e.state.seats[0]
            .hand
            .put(find_library("Kine Resources Contested"), CopyId::NONE);
        e.notes = Some(Vec::new());
        s.engine = e;

        let names = vec!["A".into(), "B".into()];
        let mut viewer = crate::view::Viewer::new(Some(SeatId(0)));

        // Call KRC and allocate all 4 points to seat 1 to reach polling.
        for _ in 0..40 {
            let Next::Ask { .. } = s.advance() else {
                panic!("expected decision before polling");
            };
            let req = s.request().expect("decision").clone();
            if req.window == WindowLabel::ReferendumPolling {
                break;
            }
            let pick = req
                .options
                .iter()
                .position(|o| {
                    matches!(
                        o,
                        Choice::Play { actor: Some(a), .. } if *a == khin
                    ) || *o
                        == Choice::AllocateTo {
                            seat: SeatId(1),
                            n: 4,
                        }
                        || *o
                            == Choice::AllocateTo {
                                seat: SeatId(0),
                                n: 0,
                            }
                })
                .or_else(|| req.options.iter().position(|o| *o == Choice::Pass))
                .unwrap_or(0);
            let t = s.human();
            s.take(pick, t);
        }

        // Seat 0: calling card (1 vote) + Khin Aye (0 votes, 1 ballot).
        let req0 = s.request().expect("seat 0 polling").clone();
        assert_eq!(req0.seat, SeatId(0));
        assert_eq!(
            s.votes(&req0),
            Some(zvtes_api::option::VoteTotals {
                favor: 1,
                against: 1,
                ballots_favor: 1,
                ballots_against: 1,
            })
        );
        let khin_for = req0
            .options
            .iter()
            .position(|o| {
                *o == Choice::CastVotes {
                    minion: khin,
                    favor: true,
                }
            })
            .expect("Khin Aye cast FOR");
        let khin_opt = crate::describe::effects(
            &s.engine,
            &req0,
            &req0.options[khin_for],
            &crate::describe::EngineNames,
        );
        assert!(khin_opt.iter().any(|ef| {
            ef.kind == zvtes_api::option::EffectKind::Votes
                && ef.detail.as_deref() == Some("prisci_ballot")
                && ef.n == Some(1)
        }));
        let t = s.human();
        s.take(khin_for, t);

        // Seat 1: Gratiano alone (0 votes, 2 ballots). View shows +3 FOR.
        let Next::Ask { .. } = s.advance() else {
            panic!("seat 1 polling");
        };
        let req1 = s.request().expect("seat 1 polling").clone();
        assert_eq!(req1.seat, SeatId(1));
        let rv = viewer
            .view(&s.engine, &s.dealt, &names)
            .referendum
            .expect("referendum view");
        assert_eq!(
            (
                rv.votes_for,
                rv.votes_against,
                rv.ballots_for,
                rv.ballots_against
            ),
            (3, 0, 1, 0)
        );
        assert_eq!(rv.votes.len(), 1);
        assert_eq!(
            (rv.votes[0].n, rv.votes[0].ballots, rv.votes[0].favor),
            (0, 1, true)
        );
        assert_eq!(
            s.votes(&req1),
            Some(zvtes_api::option::VoteTotals {
                favor: 0,
                against: 0,
                ballots_favor: 2,
                ballots_against: 2,
            })
        );

        // `vote_all` casts 0-vote Priscus ballots and flips block AGAINST.
        let dec1 = s.decision();
        let idx = s
            .vote_all(SeatId(1), dec1, false)
            .expect("vote_all with ballots only");
        assert_eq!(
            req1.options[idx],
            Choice::CastVotes {
                minion: gratiano,
                favor: false,
            }
        );
        s.take(idx, Taken::Order);
        let rv2 = viewer
            .view(&s.engine, &s.dealt, &names)
            .referendum
            .expect("referendum view after Gratiano");
        assert_eq!(
            (
                rv2.votes_for,
                rv2.votes_against,
                rv2.ballots_for,
                rv2.ballots_against
            ),
            (0, 3, 1, 2)
        );
        assert_eq!(
            (rv2.votes[1].n, rv2.votes[1].ballots, rv2.votes[1].favor),
            (0, 2, false)
        );
    }

    /// Untitled printed ballots (Gratiano with contested Priscus title), Eat
    /// the Rich ballot/Edge/burn modifiers, and Igoli's Loyalty
    /// (`FavorAuction`).
    #[test]
    fn referendum_audit_untitled_ballots_eat_the_rich_and_igolis_loyalty() {
        let names = vec!["A".into(), "B".into()];

        // 1. Untitled vampire with printed ballot (LSJ 20040519).
        {
            let (mut s, _) = session();
            let mut e = Engine::bare(2);
            let caller = e.add_minion(SeatId(0), find_card("Crystal Lynn"), 4, false);
            e.add_minion(SeatId(0), find_card("Doc Martina"), 4, false);
            let gratiano = e.add_minion(SeatId(1), find_card("Gratiano"), 4, false);
            e.state.minions[gratiano.index()].title_contested = true;
            assert_eq!(e.state.title_of(gratiano), zvtes::crypt::Title::None);
            assert_eq!(e.state.ballots(gratiano), 1);
            e.state.seats[0]
                .hand
                .put(find_library("Kine Resources Contested"), CopyId::NONE);
            e.notes = Some(Vec::new());
            s.engine = e;

            for _ in 0..40 {
                let Next::Ask { .. } = s.advance() else {
                    panic!("expected decision");
                };
                let req = s.request().expect("decision").clone();
                if req.window == WindowLabel::ReferendumPolling && req.seat == SeatId(1) {
                    break;
                }
                let pick = req
                    .options
                    .iter()
                    .position(|o| {
                        matches!(o, Choice::Play { actor: Some(a), .. } if *a == caller)
                            || *o
                                == Choice::AllocateTo {
                                    seat: SeatId(1),
                                    n: 4,
                                }
                            || *o
                                == Choice::AllocateTo {
                                    seat: SeatId(0),
                                    n: 0,
                                }
                    })
                    .or_else(|| req.options.iter().position(|o| *o == Choice::Pass))
                    .unwrap_or(0);
                let t = s.human();
                s.take(pick, t);
            }
            let req1 = s.request().expect("seat 1 polling").clone();
            assert_eq!(
                s.votes(&req1),
                Some(zvtes_api::option::VoteTotals {
                    favor: 0,
                    against: 0,
                    ballots_favor: 1,
                    ballots_against: 1,
                })
            );
            let dec = s.decision();
            let idx = s
                .vote_all(SeatId(1), dec, false)
                .expect("vote_all for untitled printed ballot");
            s.take(idx, Taken::Order);
            let mut viewer = crate::view::Viewer::new(Some(SeatId(1)));
            let rv = viewer
                .view(&s.engine, &s.dealt, &names)
                .referendum
                .expect("referendum");
            assert_eq!(
                (
                    rv.votes_for,
                    rv.votes_against,
                    rv.ballots_for,
                    rv.ballots_against
                ),
                (0, 3, 0, 1)
            );
            assert_eq!((rv.votes[0].n, rv.votes[0].ballots), (0, 1));
        }

        // 2. Eat the Rich: -1 ballot on Prisci, +1 Edge bonus, plus Fiorenza.
        {
            let (mut s, _) = session();
            let mut e = Engine::bare(2);
            let anarch = e.add_minion(SeatId(0), find_card("Anarch Convert"), 4, false);
            e.add_minion(SeatId(0), find_card("Fiorenza Savona"), 4, false);
            let genevieve = e.add_minion(SeatId(1), find_card("Genevieve"), 4, false);
            let gratiano = e.add_minion(SeatId(1), find_card("Gratiano"), 4, false);
            let khin = e.add_minion(SeatId(1), find_card("Khin Aye"), 4, false);
            e.add_minion(SeatId(1), find_card("Fiorenza Savona"), 4, false);
            e.state.seats[0].has_edge = true;
            e.state.seats[0]
                .hand
                .put(find_library("Eat the Rich"), CopyId::NONE);
            e.state.seats[1]
                .hand
                .put(find_library("Kine Resources Contested"), CopyId::NONE);
            e.notes = Some(Vec::new());
            s.engine = e;

            let mut checked_edge = false;
            let mut checked_seat1 = false;
            for _ in 0..40 {
                let Next::Ask { .. } = s.advance() else {
                    panic!("expected decision");
                };
                let req = s.request().expect("decision").clone();
                if req.window == WindowLabel::ReferendumPolling
                    && req.seat == SeatId(0)
                    && !checked_edge
                {
                    let edge_i = req
                        .options
                        .iter()
                        .position(|o| *o == Choice::CastEdge { favor: true })
                        .expect("CastEdge");
                    let effs = crate::describe::effects(
                        &s.engine,
                        &req,
                        &req.options[edge_i],
                        &crate::describe::EngineNames,
                    );
                    // 1 base + 1 Eat the Rich + 1 Fiorenza Savona = 3.
                    assert_eq!(
                        effs.iter()
                            .find(|ef| ef.kind == zvtes_api::option::EffectKind::Votes)
                            .and_then(|ef| ef.n),
                        Some(3)
                    );
                    checked_edge = true;
                    let t = s.human();
                    s.take(
                        req.options.iter().position(|o| *o == Choice::Pass).unwrap(),
                        t,
                    );
                    continue;
                }
                if req.window == WindowLabel::ReferendumPolling && req.seat == SeatId(1) {
                    // Genevieve: 1v/0b; Gratiano: 0v/1b; Khin: 0v/0b.
                    assert!(
                        !req.options.iter().any(
                            |o| matches!(o, Choice::CastVotes { minion, .. } if *minion == khin)
                        ),
                        "Eat the Rich does not offer CastVotes for a 0-vote, 1-ballot Priscus"
                    );
                    assert_eq!(
                        s.votes(&req),
                        Some(zvtes_api::option::VoteTotals {
                            favor: 1,
                            against: 1,
                            ballots_favor: 1,
                            ballots_against: 1,
                        })
                    );
                    let gen_i = req
                        .options
                        .iter()
                        .position(|o| {
                            *o == Choice::CastVotes {
                                minion: genevieve,
                                favor: false,
                            }
                        })
                        .expect("Genevieve cast");
                    let gen_effs = crate::describe::effects(
                        &s.engine,
                        &req,
                        &req.options[gen_i],
                        &crate::describe::EngineNames,
                    );
                    assert!(
                        !gen_effs
                            .iter()
                            .any(|ef| ef.detail.as_deref() == Some("prisci_ballot")),
                        "Eat the Rich removes Genevieve's lone ballot"
                    );
                    let grat_i = req
                        .options
                        .iter()
                        .position(|o| {
                            *o == Choice::CastVotes {
                                minion: gratiano,
                                favor: false,
                            }
                        })
                        .expect("Gratiano cast");
                    let grat_effs = crate::describe::effects(
                        &s.engine,
                        &req,
                        &req.options[grat_i],
                        &crate::describe::EngineNames,
                    );
                    assert_eq!(
                        grat_effs
                            .iter()
                            .find(|ef| ef.detail.as_deref() == Some("prisci_ballot"))
                            .and_then(|ef| ef.n),
                        Some(1)
                    );
                    let burn_i = req
                        .options
                        .iter()
                        .position(|o| matches!(o, Choice::BurnForVote { favor: false, .. }))
                        .expect("BurnForVote");
                    let burn_effs = crate::describe::effects(
                        &s.engine,
                        &req,
                        &req.options[burn_i],
                        &crate::describe::EngineNames,
                    );
                    // 1 base + 1 Fiorenza Savona = 2.
                    assert_eq!(
                        burn_effs
                            .iter()
                            .find(|ef| ef.kind == zvtes_api::option::EffectKind::Votes)
                            .and_then(|ef| ef.n),
                        Some(2)
                    );
                    checked_seat1 = true;
                    break;
                }
                let pick = req
                    .options
                    .iter()
                    .position(|o| {
                        matches!(o, Choice::Play { actor: Some(a), .. } if *a == anarch)
                            || *o == Choice::ChooseSeat(SeatId(1))
                    })
                    .or_else(|| req.options.iter().position(|o| *o == Choice::Pass))
                    .unwrap_or(0);
                let t = s.human();
                s.take(pick, t);
            }
            assert!(checked_edge && checked_seat1);
        }

        // 3. Igoli's Loyalty: Priscus accepts FavorAuction -> +3 block FOR.
        {
            let (mut s, _) = session();
            let mut e = Engine::bare(2);
            let ishtarri = e.add_minion(SeatId(0), find_card("Kenyatta"), 4, false);
            e.add_minion(SeatId(0), find_card("Crystal Lynn"), 4, false);
            e.add_minion(SeatId(1), find_card("Khin Aye"), 4, false);
            e.state.seats[0]
                .hand
                .put(find_library("Kine Resources Contested"), CopyId::NONE);
            e.state.seats[0]
                .hand
                .put(find_library("Igoli's Loyalty"), CopyId::NONE);
            e.notes = Some(Vec::new());
            s.engine = e;

            let mut accepted = false;
            for _ in 0..40 {
                let Next::Ask { .. } = s.advance() else {
                    panic!("expected decision");
                };
                let req = s.request().expect("decision").clone();
                if req.window == WindowLabel::ResolutionChoice && req.seat == SeatId(1) {
                    let accept_i = req
                        .options
                        .iter()
                        .position(|o| matches!(o, Choice::SetX(1)))
                        .expect("accept offer");
                    let effs = crate::describe::effects(
                        &s.engine,
                        &req,
                        &req.options[accept_i],
                        &crate::describe::EngineNames,
                    );
                    assert!(effs.iter().any(|ef| {
                        ef.kind == zvtes_api::option::EffectKind::Pool && ef.n == Some(1)
                    }));
                    assert!(effs.iter().any(|ef| {
                        ef.kind == zvtes_api::option::EffectKind::Votes && ef.favor == Some(true)
                    }));
                    let t = s.human();
                    s.take(accept_i, t);
                    accepted = true;
                    break;
                }
                let pick = req
                    .options
                    .iter()
                    .position(|o| {
                        matches!(o, Choice::Play { actor: Some(a), .. } if *a == ishtarri)
                            || *o
                                == Choice::AllocateTo {
                                    seat: SeatId(1),
                                    n: 4,
                                }
                            || *o
                                == Choice::AllocateTo {
                                    seat: SeatId(0),
                                    n: 0,
                                }
                    })
                    .or_else(|| req.options.iter().position(|o| *o == Choice::Pass))
                    .unwrap_or(0);
                let t = s.human();
                s.take(pick, t);
            }
            assert!(accepted);
            let mut v0 = crate::view::Viewer::new(Some(SeatId(0)));
            let rv = v0
                .view(&s.engine, &s.dealt, &names)
                .referendum
                .expect("referendum after Igoli's Loyalty");
            assert_eq!(
                (
                    rv.votes_for,
                    rv.votes_against,
                    rv.ballots_for,
                    rv.ballots_against
                ),
                (3, 0, 1, 0)
            );
            assert_eq!(
                (rv.votes[0].n, rv.votes[0].ballots, rv.votes[0].favor),
                (0, 1, true)
            );
        }
    }

    /// `ReferendumView` reflects live tally modifiers (doubled votes,
    /// corrupted/voided casts, coalition withdrawals); `CastGrantedVotes`
    /// populates effects + `VoteTotals`, while Business Pressure and
    /// `CoercedSide` omit `VoteTotals`.
    #[test]
    fn referendum_view_live_tally_modifiers_granted_votes_and_pressure() {
        let names = vec!["A".into(), "B".into()];

        // 1. Live tally: Orlando doubling, Velvet Tongue corruption, coalition.
        {
            let (mut s, _) = session();
            let mut e = Engine::bare(2);
            let orlando = e.add_minion(SeatId(0), find_card("Orlando Oriundus"), 8, false);
            let b0 = e.add_minion(SeatId(0), find_card("Alessandro Garcia"), 4, false);
            e.state.minions[b0.index()].gained_levels.push("ser");
            let khin = e.add_minion(SeatId(1), find_card("Khin Aye"), 4, false);
            let b1 = e.add_minion(SeatId(1), find_card("Fairuza"), 4, false);
            e.state.minions[b1.index()]
                .gained_levels
                .extend_from_slice(&["ser", "ser"]);
            e.state.seats[0]
                .hand
                .put(find_library("Kine Resources Contested"), CopyId::NONE);
            e.state.seats[0]
                .hand
                .put(find_library("Velvet Tongue"), CopyId::NONE);
            e.state.seats[0]
                .hand
                .put(find_library("Unexpected Coalition"), CopyId::NONE);
            e.state.seats[1]
                .hand
                .put(find_library("Velvet Tongue"), CopyId::NONE);
            e.notes = Some(Vec::new());
            s.engine = e;

            let vt = find_library("Velvet Tongue");
            let uc = find_library("Unexpected Coalition");
            let mut viewer = crate::view::Viewer::new(Some(SeatId(0)));

            for _ in 0..40 {
                let Next::Ask { .. } = s.advance() else {
                    panic!("expected decision");
                };
                let req = s.request().expect("decision").clone();
                if req.window == WindowLabel::ReferendumPolling {
                    break;
                }
                let pick = req
                    .options
                    .iter()
                    .position(|o| {
                        matches!(o, Choice::Play { actor: Some(a), .. } if *a == b0)
                            || *o
                                == Choice::AllocateTo {
                                    seat: SeatId(1),
                                    n: 4,
                                }
                            || *o
                                == Choice::AllocateTo {
                                    seat: SeatId(0),
                                    n: 0,
                                }
                    })
                    .or_else(|| req.options.iter().position(|o| *o == Choice::Pass))
                    .unwrap_or(0);
                let t = s.human();
                s.take(pick, t);
            }

            // Step A: Play Velvet Tongue [SER] (mode 1) before votes are cast.
            let play_matching = |s: &mut Session, pred: &dyn Fn(&Choice, &Engine) -> bool| {
                for _ in 0..20 {
                    let Next::Ask { .. } = s.advance() else {
                        panic!("expected decision");
                    };
                    let req = s.request().expect("decision").clone();
                    if let Some(i) = req.options.iter().position(|o| pred(o, &s.engine)) {
                        let t = s.human();
                        s.take(i, t);
                        return;
                    }
                    let pass = req.options.iter().position(|o| *o == Choice::Pass).unwrap();
                    let t = s.human();
                    s.take(pass, t);
                }
                panic!("choice not offered");
            };

            play_matching(&mut s, &|o, e| {
                matches!(o, Choice::Play { card, mode: 1, actor: Some(a), .. }
                    if *a == b1 && e.state.seats[1].hand[*card as usize] == vt)
            });
            // Step B: Play Unexpected Coalition with Brujah antitribu b0, then
            // cast Orlando (1*2 = 2) and b0 (1*2 = 2) FOR.
            play_matching(&mut s, &|o, e| {
                matches!(o, Choice::Play { card, actor: Some(a), .. }
                    if *a == b0 && e.state.seats[0].hand[*card as usize] == uc)
            });
            play_matching(&mut s, &|o, _| {
                *o == Choice::CastVotes {
                    minion: orlando,
                    favor: true,
                }
            });
            play_matching(&mut s, &|o, _| {
                *o == Choice::CastVotes {
                    minion: b0,
                    favor: true,
                }
            });

            // Orlando's doubling: 2 (Orlando) + 2 (b0) = 4 FOR live.
            let rv_dbl = viewer.view(&s.engine, &s.dealt, &names).referendum.unwrap();
            assert_eq!(
                (rv_dbl.votes_for, rv_dbl.votes_against),
                s.engine.referendum().unwrap().tally(&s.engine.state)
            );
            assert_eq!((rv_dbl.votes_for, rv_dbl.votes_against), (4, 0));

            // Step C: Seat 1 casts Khin Aye (1 ballot -> +3) and b1 (coalition
            // Brujah antitribu) AGAINST -> coalition withdraws +1 from FOR &
            // +1 from AGAINST.
            play_matching(&mut s, &|o, _| {
                *o == Choice::CastVotes {
                    minion: khin,
                    favor: false,
                }
            });
            play_matching(&mut s, &|o, _| {
                *o == Choice::CastVotes {
                    minion: b1,
                    favor: false,
                }
            });
            let rv_coal = viewer.view(&s.engine, &s.dealt, &names).referendum.unwrap();
            assert_eq!(
                (rv_coal.votes_for, rv_coal.votes_against),
                s.engine.referendum().unwrap().tally(&s.engine.state)
            );
            assert_eq!(
                (
                    rv_coal.votes_for,
                    rv_coal.votes_against,
                    rv_coal.ballots_against
                ),
                (3, 3, 1)
            );

            // Step D: Corrupt Khin Aye with Velvet Tongue [ser] -> voids ballot
            // and drops the +3 Prisci block live in ReferendumView.
            play_matching(&mut s, &|o, e| {
                matches!(o, Choice::Play { card, mode: 0, target, .. }
                    if *target == zvtes::cards::Target::Minion(khin)
                        && e.state.seats[0].hand[*card as usize] == vt)
            });
            s.advance();
            let rv_corr = viewer.view(&s.engine, &s.dealt, &names).referendum.unwrap();
            assert_eq!(
                (rv_corr.votes_for, rv_corr.votes_against),
                s.engine.referendum().unwrap().tally(&s.engine.state)
            );
            assert_eq!(
                (
                    rv_corr.votes_for,
                    rv_corr.votes_against,
                    rv_corr.ballots_against
                ),
                (3, 0, 0)
            );
        }

        // 2. Trumped-Up Charges (`CastGrantedVotes`) effects + VoteTotals.
        {
            let (mut s, _) = session();
            let mut e = Engine::bare(2);
            let caller = e.add_minion(SeatId(0), find_card("Arika"), 11, false);
            e.add_minion(SeatId(0), find_card("Crystal Lynn"), 4, false);
            let target = e.add_minion(SeatId(1), find_card("Madison"), 4, false);
            let rl = e.add_minion(SeatId(1), find_card("Fairuza"), 4, false);
            e.state.minions[rl.index()].made_red_list = true;
            e.state.seats[0]
                .hand
                .put(find_library("Trumped-Up Charges"), CopyId::NONE);
            e.notes = Some(Vec::new());
            s.engine = e;

            for _ in 0..40 {
                let Next::Ask { .. } = s.advance() else {
                    panic!("expected decision");
                };
                let req = s.request().expect("decision").clone();
                if req.window == WindowLabel::ReferendumPolling && req.seat == SeatId(1) {
                    break;
                }
                let pick = req
                    .options
                    .iter()
                    .position(|o| {
                        matches!(o, Choice::Play { actor: Some(a), .. } if *a == caller)
                            || *o == Choice::ChooseMinion(target)
                    })
                    .or_else(|| req.options.iter().position(|o| *o == Choice::Pass))
                    .unwrap_or(0);
                let t = s.human();
                s.take(pick, t);
            }
            let req1 = s.request().expect("seat 1 polling").clone();
            let grant_i = req1
                .options
                .iter()
                .position(|o| *o == Choice::CastGrantedVotes { favor: false })
                .expect("CastGrantedVotes");
            let effs = crate::describe::effects(
                &s.engine,
                &req1,
                &req1.options[grant_i],
                &crate::describe::EngineNames,
            );
            assert_eq!(
                effs.iter()
                    .find(|ef| ef.kind == zvtes_api::option::EffectKind::Votes)
                    .and_then(|ef| ef.n),
                Some(2)
            );
            assert_eq!(
                s.votes(&req1),
                Some(zvtes_api::option::VoteTotals {
                    favor: 2,
                    against: 2,
                    ballots_favor: 0,
                    ballots_against: 0,
                })
            );
            let dec = s.decision();
            let idx = s
                .vote_all(SeatId(1), dec, false)
                .expect("vote_all casts granted votes");
            assert_eq!(idx, grant_i);
        }

        // 3. Business Pressure omits VoteTotals and emits pool->votes.
        {
            let (mut s, _) = session();
            let mut e = Engine::bare(2);
            let caller = e.add_minion(SeatId(0), find_card("Arika"), 11, false);
            e.add_minion(SeatId(0), find_card("Crystal Lynn"), 4, false);
            e.add_minion(SeatId(1), find_card("Doc Martina"), 4, false);
            e.state.seats[0]
                .hand
                .put(find_library("Kine Resources Contested"), CopyId::NONE);
            e.state.seats[0]
                .hand
                .put(find_library("Business Pressure"), CopyId::NONE);
            e.notes = Some(Vec::new());
            s.engine = e;

            let mut saw_pressure = false;
            for _ in 0..40 {
                let Next::Ask { .. } = s.advance() else {
                    panic!("expected decision");
                };
                let req = s.request().expect("decision").clone();
                if s.engine.referendum().is_some_and(|r| r.pressure.is_some()) {
                    assert_eq!(s.votes(&req), None, "no VoteAll in Business Pressure");
                    let cast_i = req
                        .options
                        .iter()
                        .position(|o| *o == Choice::CastCardVote { favor: true })
                        .expect("pressure cast");
                    let effs = crate::describe::effects(
                        &s.engine,
                        &req,
                        &req.options[cast_i],
                        &crate::describe::EngineNames,
                    );
                    assert!(effs.iter().any(|ef| {
                        ef.kind == zvtes_api::option::EffectKind::Pool
                            && ef.cost
                            && ef.n == Some(-1)
                    }));
                    assert!(effs.iter().any(|ef| {
                        ef.kind == zvtes_api::option::EffectKind::Votes && ef.n == Some(2)
                    }));
                    saw_pressure = true;
                    break;
                }
                let pick = req
                    .options
                    .iter()
                    .position(|o| {
                        matches!(o, Choice::Play { actor: Some(a), .. } if *a == caller)
                            || *o
                                == Choice::AllocateTo {
                                    seat: SeatId(1),
                                    n: 4,
                                }
                            || *o
                                == Choice::AllocateTo {
                                    seat: SeatId(0),
                                    n: 0,
                                }
                    })
                    .or_else(|| req.options.iter().position(|o| *o == Choice::Pass))
                    .unwrap_or(0);
                let t = s.human();
                s.take(pick, t);
            }
            assert!(saw_pressure);
        }

        // 4. Kindred Coercion [DOM] (`CoercedSide` in ResolutionChoice) omits
        // VoteTotals even though its options are `CastVotes`.
        {
            let (mut s, _) = session();
            let mut e = Engine::bare(2);
            let khin = e.add_minion(SeatId(0), find_card("Khin Aye"), 5, false);
            e.add_minion(SeatId(0), find_card("Crystal Lynn"), 4, false);
            let arika = e.add_minion(SeatId(1), find_card("Arika"), 11, false);
            e.state.seats[0]
                .hand
                .put(find_library("Kine Resources Contested"), CopyId::NONE);
            e.state.seats[1]
                .hand
                .put(find_library("Kindred Coercion"), CopyId::NONE);
            e.notes = Some(Vec::new());
            s.engine = e;

            let kc = find_library("Kindred Coercion");
            let mut saw_coerced = false;
            for _ in 0..40 {
                let Next::Ask { .. } = s.advance() else {
                    panic!("expected decision");
                };
                let req = s.request().expect("decision").clone();
                if req.window == WindowLabel::ResolutionChoice {
                    assert!(req.options.contains(&Choice::CastVotes {
                        minion: khin,
                        favor: true,
                    }));
                    assert_eq!(s.votes(&req), None, "no VoteAll on CoercedSide");
                    saw_coerced = true;
                    break;
                }
                let pick = req
                    .options
                    .iter()
                    .position(|o| {
                        matches!(
                            o,
                            Choice::Play { card, mode: 1, actor: Some(a), .. }
                                if *a == arika
                                    && s.engine.state.seats[1].hand[*card as usize] == kc
                        ) || matches!(
                            o,
                            Choice::Play { actor: Some(a), .. } if *a == khin
                        ) || *o == Choice::ChooseMinion(khin)
                            || *o
                                == Choice::AllocateTo {
                                    seat: SeatId(1),
                                    n: 4,
                                }
                            || *o
                                == Choice::AllocateTo {
                                    seat: SeatId(0),
                                    n: 0,
                                }
                    })
                    .or_else(|| req.options.iter().position(|o| *o == Choice::Pass))
                    .unwrap_or(0);
                let t = s.human();
                s.take(pick, t);
            }
            assert!(saw_coerced);
        }
    }

    /// Under `PromptMode::Smart`, `The Rumor Mill` and `Marciana Giovanni`
    /// auto-pass in `ActionState::Open` and `ActionBlocksDeclined` (still
    /// shown in `PromptMode::All`) and prompt on a short `ActionState::Attempt`
    /// targeting the attempting vampire.
    #[test]
    fn smart_pass_pure_intercept_abilities_only_on_short_attempt() {
        let mill = find_library("Rumor Mill, Tabloid Newspaper, The");
        let marciana = find_card("Marciana Giovanni, Investigator");
        let shroud = find_library("Lost in Crowds");
        for use_marciana in [false, true] {
            for mode in [PromptMode::Smart, PromptMode::All] {
                let (mut s, _) = session();
                let mut e = Engine::bare(2);
                let obf = (0..zvtes::crypt::CRYPT.len() as u16)
                    .find(|&i| {
                        zvtes::crypt::CRYPT[i as usize]
                            .disciplines
                            .iter()
                            .any(|&d| d.eq_ignore_ascii_case("obf"))
                            && zvtes::crypt::CRYPT[i as usize].capacity >= 4
                    })
                    .expect("obf vampire");
                let a = e.add_minion(SeatId(0), obf, 4, false);
                let b = e.add_minion(SeatId(1), find_card("Crystal Lynn"), 4, false);
                if use_marciana {
                    e.add_minion(SeatId(0), marciana, 5, false);
                    e.add_minion(SeatId(1), marciana, 5, true);
                } else {
                    for seat in [SeatId(0), SeatId(1)] {
                        e.state
                            .cards
                            .push(CardInPlay::entering(mill, CopyId::NONE, seat, None, 0));
                    }
                }
                e.state.seats[0].hand.put(shroud, CopyId::NONE);
                e.notes = Some(Vec::new());
                s.engine = e;
                s.set_seat_settings(SeatId(0), mode, std::collections::BTreeMap::new());
                s.set_seat_settings(SeatId(1), mode, std::collections::BTreeMap::new());

                let Next::Ask { .. } = s.advance() else {
                    panic!("minion phase");
                };
                let req = s.request().expect("decision").clone();
                let bleed = req
                    .options
                    .iter()
                    .position(|o| {
                        *o == Choice::TakeAction {
                            minion: a,
                            action: ActionKind::Bleed,
                            target: None,
                        }
                    })
                    .expect("bleed");
                let t = s.human();
                s.take(bleed, t);

                let mut saw_seat0_open = false;
                let mut saw_seat0_declined = false;
                let mut declared = false;
                let mut played_stealth = false;
                let mut saw_seat1_short = false;
                for _ in 0..30 {
                    let next = s.advance();
                    let Some(req) = s.request().cloned() else {
                        break;
                    };
                    if req.seat == SeatId(0)
                        && req.window == WindowLabel::ActionBlock
                        && !declared
                        && !saw_seat0_open
                    {
                        let pass = req.options.iter().position(|o| *o == Choice::Pass).unwrap();
                        if mode == PromptMode::Smart {
                            assert!(
                                matches!(next, Next::Take { index, taken: Taken::Passed } if index == pass),
                                "seat 0 open auto-passes in Smart (use_marciana={use_marciana})"
                            );
                        } else {
                            assert!(matches!(next, Next::Ask { .. }));
                        }
                        saw_seat0_open = true;
                        let t = s.human();
                        s.take(pass, t);
                        continue;
                    }
                    if req.seat == SeatId(1) && req.window == WindowLabel::ActionBlock && !declared
                    {
                        let blk = req
                            .options
                            .iter()
                            .position(|o| *o == Choice::DeclareBlock { minion: b })
                            .expect("declare block");
                        declared = true;
                        let t = s.human();
                        s.take(blk, t);
                        continue;
                    }
                    if req.seat == SeatId(0)
                        && req.window == WindowLabel::ActionBlock
                        && declared
                        && !played_stealth
                    {
                        if let Some(p) = req
                            .options
                            .iter()
                            .position(|o| matches!(o, Choice::Play { .. }))
                        {
                            played_stealth = true;
                            let t = s.human();
                            s.take(p, t);
                            continue;
                        }
                    }
                    if req.seat == SeatId(1)
                        && req.window == WindowLabel::ActionBlock
                        && declared
                        && played_stealth
                        && !saw_seat1_short
                    {
                        let on_b = req
                            .options
                            .iter()
                            .position(|o| {
                                matches!(
                                    o,
                                    Choice::UseAbility {
                                        target: Target::Minion(m),
                                        ..
                                    } if *m == b
                                )
                            })
                            .expect("ability on blocker");
                        let Next::Ask { shown, .. } = next else {
                            panic!(
                                "expected prompt on short attempt (use_marciana={use_marciana} mode={mode:?})"
                            );
                        };
                        assert!(shown.contains(&on_b));
                        if mode == PromptMode::Smart {
                            assert_eq!(shown.len(), 2, "only Pass + blocker target in Smart");
                        }
                        saw_seat1_short = true;
                        let pass = req.options.iter().position(|o| *o == Choice::Pass).unwrap();
                        let t = s.human();
                        s.take(pass, t);
                        continue;
                    }
                    if req.seat == SeatId(0)
                        && req.window == WindowLabel::ActionBlocksDeclined
                        && !saw_seat0_declined
                    {
                        let pass = req.options.iter().position(|o| *o == Choice::Pass).unwrap();
                        if mode == PromptMode::Smart {
                            assert!(
                                matches!(next, Next::Take { index, taken: Taken::Passed } if index == pass),
                                "seat 0 declined auto-passes in Smart (use_marciana={use_marciana})"
                            );
                        } else {
                            assert!(matches!(next, Next::Ask { .. }));
                        }
                        saw_seat0_declined = true;
                        break;
                    }
                    match next {
                        Next::Take { index, taken } => s.take(index, taken),
                        Next::Ask { shown, .. } => {
                            let pass = shown
                                .iter()
                                .copied()
                                .find(|&i| req.options[i] == Choice::Pass)
                                .unwrap_or(shown[0]);
                            let t = s.human();
                            s.take(pass, t);
                        }
                        Next::Over => break,
                    }
                }
                assert!(
                    saw_seat0_open && saw_seat1_short && saw_seat0_declined,
                    "use_marciana={use_marciana} mode={mode:?}"
                );
            }
        }
    }

    /// `Regarhagan's Hold` prompts in `UnlockAbilities` during another
    /// Methuselah's unlock phase under both `PromptMode::All` and
    /// `PromptMode::Smart`.
    #[test]
    fn regarhagans_hold_prompts_during_others_unlock_under_all_and_smart() {
        let hold_card = find_library("Regarhagan's Hold");
        let wake = find_library("Wake with Evening's Freshness");
        for mode in [PromptMode::All, PromptMode::Smart] {
            let (mut s, _) = session();
            let mut e = Engine::bare(2);
            e.state.active = SeatId(1);
            e.add_minion(SeatId(0), find_card("Madison"), 4, false);
            e.add_minion(SeatId(1), find_card("Donny Kowalczyk"), 4, false);
            for seat in &mut e.state.seats {
                for _ in 0..4 {
                    seat.library.put(find_library("Blood Doll"), CopyId::NONE);
                }
            }
            e.state.seats[0].ash.put(wake, CopyId::NONE);
            e.state.seats[1].hand.put(hold_card, CopyId::NONE);
            e.notes = Some(Vec::new());
            s.engine = e;
            s.set_prompt_mode(mode);

            let mut prompted = false;
            for _ in 0..40 {
                let next = s.advance();
                let req = s.request().expect("pending decision").clone();
                if req.seat == SeatId(1)
                    && req.window == WindowLabel::UnlockAbilities
                    && s.engine.state.active == SeatId(0)
                {
                    let idx = req
                        .options
                        .iter()
                        .position(|o| {
                            matches!(*o, Choice::Play { card, .. }
                                if s.engine.playable_card(SeatId(1), card) == hold_card)
                        })
                        .expect("Regarhagan's Hold offered in engine");
                    let Next::Ask { shown, .. } = &next else {
                        panic!("expected Ask for Regarhagan's Hold under {mode:?}");
                    };
                    assert!(
                        shown.contains(&idx),
                        "Regarhagan's Hold shown under {mode:?}"
                    );
                    let t = s.human();
                    s.take(idx, t);
                    prompted = true;
                    break;
                }
                match next {
                    Next::Take { index, taken } => s.take(index, taken),
                    Next::Ask { shown, .. } => {
                        let pass = shown
                            .iter()
                            .copied()
                            .find(|&i| req.options[i] == Choice::Pass)
                            .unwrap_or(shown[0]);
                        let t = s.human();
                        s.take(pass, t);
                    }
                    Next::Over => break,
                }
            }
            assert!(prompted, "expected UnlockAbilities prompt under {mode:?}");
            // Advance past elided single-reaction store interrupt.
            let _ = s.advance();
            let h = s
                .engine
                .state
                .cards
                .iter()
                .position(|c| c.in_play && c.card == hold_card)
                .map(|i| CardId(i as u32))
                .expect("Regarhagan's Hold in play");
            assert_eq!(s.engine.state.card_controller(h), SeatId(0));
            assert_eq!(
                s.engine.state.cards[h.index()].stored.to_cards(),
                vec![wake]
            );
        }
    }
}
