//! The engine stepped one decision at a time: who decides next (a human
//! seat asked, a bot or a standing order answering), the opportunities a
//! human seat passes on, allocations and vote orders answered whole, undo
//! by snapshots, and the facts the table's changes tell (`narrate`). No
//! words: the game names and describes (`game.rs`, `describe.rs`).

use std::collections::{BTreeMap, HashMap};

use zvtes::copies::{CopyId, Place};

use zvtes::actions::{ActionState, Outcome};
use zvtes::agent::Agent;
use zvtes::cards::{AbilitySource, Effect, ModeDef, Requirement, Target, Terms, Window};
use zvtes::combat::{CombatNote, Step as CombatStep};
use zvtes::decision::{ActionKind, Choice, DecisionRequest, WindowLabel, Zone};
use zvtes::game::{Engine, Phase, Step};
use zvtes::ids::{MinionId, SeatId};
use zvtes::notes::Note;
use zvtes::referendum::{Recipient, RefStep};

use crate::deck::Resolved;
use crate::narrate::{changes, ActionFact, Fact, Mark, Told};
use crate::numbering::Decks;
use crate::view::Viewer;

/// Engines kept for undo: past this many human decisions, the oldest is
/// dealt again and replayed instead, or, against bots, no longer undone
/// (a replay would not have the bots answer as they did).
const SNAPSHOTS: usize = 64;

/// How a decision was taken: by a bot, by a human seat (what it knew of
/// the cards when it was asked), by a human seat passing on an
/// opportunity by itself, or as the rest of a command answered whole (a
/// vote order's casts, an allocation's later steps): undone with it.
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

/// An opportunity offered to a seat passing on them (`shown`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Opportunity {
    /// A wake, in its moment or not.
    Wake(bool),
    /// An ability usable at any time.
    AnyTime,
    /// A denial of a block attempt (Stygian Shroud: -1 intercept, or the
    /// attempt fails), needed or not: the attempt meets the stealth.
    Denial(bool),
    /// A legal no-op: an ability gaining nothing now (`Engine::gains_nothing`:
    /// Powerbase: Madrid's burn with no counter, votes for a vampire that
    /// cannot vote; owner, 2026-10-14: rules-qa 73.3, 73.4).
    Nothing,
    /// A block attempt that cannot reach the action's stealth
    /// (`Engine::block_can_reach`; rules-qa 48.5, 66.2, 73.8).
    Futile,
    /// The acting Methuselah's options other than the pass while the attempt
    /// under way is short of the stealth: the blocker's to answer and the
    /// table's to help (rules-qa 82.1).
    Unmatched,
    /// A strike's damage made aggravated (Claws of the Dead, Bone Spur), in
    /// its moment or not: the strikes chosen, before they resolve.
    Aggravation(bool),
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

/// Per-seat opportunity filtering and Window Stop overrides.
#[derive(Clone, Debug)]
struct SeatPrefs {
    opportunities: bool,
    stops: BTreeMap<zvtes_api::ids::Window, zvtes_api::spec::StopMode>,
}

impl Default for SeatPrefs {
    fn default() -> Self {
        SeatPrefs {
            opportunities: true,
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
    /// Per-seat opportunity & window-stop preferences (`set_seat_settings`).
    prefs: Vec<SeatPrefs>,
    /// The decision a human seat was asked, and the options it was shown:
    /// asked again as it was until taken (a settings change applies from
    /// the next decision, never passing one already shown).
    asked: Option<(u64, Vec<usize>)>,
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
    /// The engine before each human decision undo may take back, by the
    /// history's length then: restored, not replayed; with the bots as they
    /// stood then in a game against bots (`solo`). Cleared when a bot
    /// decides (but in such a game); the oldest dropped past `SNAPSHOTS`.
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

fn wakes(mode: &ModeDef) -> bool {
    mode.effects
        .iter()
        .any(|f| matches!(f, Effect::Wake | Effect::WakeTarget))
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
    pub(crate) fn from_engine(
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

    /// Whether all interactive seats are asked on their opportunities (helper
    /// for unit tests).
    pub fn set_opportunities(&mut self, on: bool) {
        for (i, pref) in self.prefs.iter_mut().enumerate() {
            if self.agents[i].is_none() {
                pref.opportunities = on;
            }
        }
    }

    /// Update one seat's opportunity filtering and Window Stop overrides.
    pub fn set_seat_settings(
        &mut self,
        seat: SeatId,
        opportunities: bool,
        stops: BTreeMap<zvtes_api::ids::Window, zvtes_api::spec::StopMode>,
    ) {
        if let Some(pref) = self.prefs.get_mut(seat.index()) {
            pref.opportunities = opportunities;
            pref.stops = stops;
        }
    }

    /// The facts since the last call, in order, each decision taken among
    /// them marked (`Fact::Decided`).
    pub fn take_told(&mut self) -> Vec<Told> {
        std::mem::take(&mut self.told)
    }

    fn step(&mut self) {
        if self.pending.is_none() && self.over.is_none() {
            match self.engine.run() {
                Step::Decision(req) => self.pending = Some(req),
                Step::Over(vps) => self.over = Some(vps),
            }
            self.observe(true);
        }
    }

    /// Mark the table, telling what happened since the last mark: the
    /// engine's notes in their order, each change to the table told by
    /// the ledger after it, with its cause (`ran`: across the engine's
    /// run, not a decision's own effect, in words), then the strikes
    /// declared in the combat still under way.
    fn observe(&mut self, ran: bool) {
        let notes = self.engine.take_notes().unwrap_or_default();
        let now = Mark::of(&self.engine);
        let mut told = Vec::new();
        let mut revealed = false;
        let mut table = self.mark.as_ref().map(|m| &m.ledger);
        let mut open = self.mark.as_ref().and_then(|m| m.action);
        // A block attempt the action's end cut short (its acting minion
        // gone: Shadow Play burning Nocturn), told failed before the end.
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
                    if let Some(m) = attempt.filter(|&m| a.ended && a.action.blocker != Some(m)) {
                        told.push(Told::new(Fact::BlockFails { minion: m }, true));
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
                    if matches!(c, CombatNote::Strikes { .. }) {
                        self.struck = Some(*c);
                    }
                    Fact::Combat(*c)
                }
            };
            told.push(Told::new(fact, true));
        }
        // The strikes declared in the combat still under way.
        if let Some(before) = &self.mark {
            before.strikes(&now, &mut told);
        }
        // A card revealed or a hand looked at: no undo back past it (it
        // would be known and its place restored), but against bots.
        if revealed && !self.solo {
            if let Some(last) = self.history.last_mut() {
                last.1 = Taken::Revealed;
            }
            self.snapshots.clear();
        }
        // A minion merged in this run (Epiphany's acting vampire) is named
        // as it was by the facts before its merge.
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
                    if let Some(&(i, _)) = self.casts(&req, favor).first() {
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
                if self.prefs[req.seat.index()].stops.get(&win)
                    == Some(&zvtes_api::spec::StopMode::AutoPass)
                {
                    if let Some(pass) = req.options.iter().position(|c| *c == Choice::Pass) {
                        return Next::Take {
                            index: pass,
                            taken: Taken::Passed,
                        };
                    }
                }
                // Engine keeps 0-pool Dragonbound legal (rules-qa 57.5, 17.4).
                let pref = &self.prefs[req.seat.index()];
                if !pref.opportunities
                    && pref.stops.get(&win) != Some(&zvtes_api::spec::StopMode::Stop)
                {
                    if let Some(index) = self.zero_torpor_dragonbound(&req) {
                        return Next::Take {
                            index,
                            taken: Taken::Passed,
                        };
                    }
                }
                let shown = self.shown(&req);
                // Only a pass left: the seat passes on the opportunity.
                if shown.len() < req.options.len()
                    && shown.len() == 1
                    && req.options[shown[0]] == Choice::Pass
                {
                    return Next::Take {
                        index: shown[0],
                        taken: Taken::Passed,
                    };
                }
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
        let req = self.pending.take().expect("a decision pending");
        self.asked = None;
        let decision = self.decision();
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
                });
            }
            Taken::Passed | Taken::Order => {}
        }
        if let Some((seat, favor)) = self.ordered.take() {
            self.standing.retain(|&(s, _)| s != seat);
            self.standing.push((seat, favor));
        }
        self.engine.choose(index);
        self.history.push((req.seat, taken));
        self.observe(!said);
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

    /// How many decisions undoing takes back: the pending decision is the
    /// seat's again, right after its previous one, nothing decided since
    /// (by a bot, or a standing order; the opportunities it passed on by
    /// itself go back with it) and nothing hidden revealed to it; against
    /// bots (`solo`), back to its previous one whatever came since.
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

    /// Take back the seat's previous decision: the engine as it was
    /// before it (kept; dealt again and replayed when a long run of
    /// decisions dropped it, but against bots: then no undo). The number of
    /// decisions taken back.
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
                for (seat, bot) in s.bots.into_iter().enumerate() {
                    if bot.is_some() {
                        self.agents[seat] = bot;
                    }
                }
                s.engine
            }
            None => {
                self.snapshots.clear();
                let log = &self.engine.log[..self.engine.log.len() - k];
                let mut engine = deal(self.seed, self.time_limit, &self.decks);
                for &index in log {
                    match engine.run() {
                        Step::Decision(_) => engine.choose(index),
                        Step::Over(_) => unreachable!("the log replays"),
                    }
                }
                // The strikes the view shows resolved, as replayed.
                self.struck = engine
                    .take_notes()
                    .unwrap_or_default()
                    .into_iter()
                    .rev()
                    .find_map(|n| match n {
                        Note::Combat(c @ CombatNote::Strikes { .. }) => Some(c),
                        _ => None,
                    });
                engine
            }
        };
        // The combats, reveals, looks, plays and actions since were told already.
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

    /// Option index of `Dragonbound` (`Modifier::TorporPoolBurn`) in
    /// `DiscardPhase` when the deciding seat controls 0 vampires in torpor.
    fn zero_torpor_dragonbound(&self, req: &DecisionRequest) -> Option<usize> {
        if req.window != WindowLabel::DiscardPhase {
            return None;
        }
        let st = &self.engine.state;
        if st.minions_of(req.seat).any(|m| {
            let v = &st.minions[m.index()];
            v.is_vampire() && v.in_torpor
        }) {
            return None;
        }
        req.options.iter().position(|c| match *c {
            Choice::ResolveRider { card } => st.layers.iter().any(|l| {
                l.source == zvtes::state::CardId(card)
                    && l.modifier == zvtes::cards::Modifier::TorporPoolBurn
            }),
            _ => false,
        })
    }

    /// Whether `c` is an opportunity: a wake or a reaction's unlock (in its
    /// moment or not: `wake_moment`; as a card is played, in a referendum, or
    /// after combat/resolution: `wake_cancels`, `wake_plays_in_referendum`,
    /// `wake_plays_after`), an `AnyImpulse` ability outside `any_time_moment`,
    /// a block denial or stealth reduction, a legal no-op, a futile block
    /// attempt, the acting seat's option against a short attempt, or a
    /// strike's damage made aggravated (in its moment or not).
    fn opportunity(&self, req: &DecisionRequest, c: &Choice) -> Option<Opportunity> {
        let e = &self.engine;
        let st = &e.state;
        // A legal no-op (Gathii's reveal before stealth is needed, owner
        // 2026-10-17: "really an uninteresting cornercase").
        if e.gains_nothing(req.seat, c) {
            return Some(Opportunity::Nothing);
        }
        if let Some(a) = e.action() {
            if let ActionState::Attempt(x) = a.state {
                if req.seat == a.seat
                    && req.window == WindowLabel::ActionBlock
                    && *c != Choice::Pass
                    && a.intercept_of(st, x) < a.stealth(st)
                {
                    return Some(Opportunity::Unmatched);
                }
            }
        }
        match *c {
            Choice::Play { card, mode, .. } => {
                let played = e.virtual_hand(req.seat)[card as usize].0;
                let mode = zvtes::cards::lookup(played).and_then(|d| d.modes.get(mode as usize));
                let wakes = mode.is_some_and(wakes);
                // Not as a card is played (owner, 2026-10-12: "more noise
                // than usefulness") unless the woken minion could then
                // cancel it (`wake_cancels`).
                if wakes && req.window == WindowLabel::CardAsPlayed {
                    return Some(Opportunity::Wake(self.wake_cancels(req, c)));
                }
                // Nor in a referendum (owner, 2026-10-19) unless the woken
                // minion could then play a card there (owner, 2026-11-08:
                // "wakes to play Delaying Tactics").
                if wakes && e.referendum().is_some() {
                    return Some(Opportunity::Wake(
                        self.wake_plays_in_referendum(req, c, mode),
                    ));
                }
                // Nor after combat or action resolution unless the woken
                // minion could then play a card or use an ability there.
                if wakes
                    && matches!(
                        req.window,
                        WindowLabel::ActionAfterCombat | WindowLabel::ActionAfterResolution
                    )
                {
                    return Some(Opportunity::Wake(self.wake_plays_after(req, c, mode)));
                }
                // A reaction's unlock keeps a wake's moments (owner,
                // 2026-11-04: "much less opportunities, the way we do for
                // wakes"); never offered as a card is played (rules-qa 2.4).
                let unlocks = mode.is_some_and(|m| m.windows.contains(&Window::ReactionUnlock));
                if wakes || unlocks {
                    return Some(Opportunity::Wake(self.wake_moment(req)));
                }
                mode.and_then(|m| {
                    self.aggravation(m)
                        .or_else(|| self.denial(m.effects))
                        .or_else(|| self.stealth_reduction(req, m.effects))
                })
            }
            Choice::UseAbility {
                source, ability, ..
            } => {
                let mode = source.mode(st, ability);
                if mode.windows.contains(&Window::AnyImpulse) && !self.any_time_moment(req, mode) {
                    return Some(Opportunity::AnyTime);
                }
                self.aggravation(mode)
                    .or_else(|| self.denial(mode.effects))
                    .or_else(|| self.stealth_reduction(req, mode.effects))
            }
            Choice::DeclareBlock { minion } if !e.block_can_reach(req.seat, minion) => {
                Some(Opportunity::Futile)
            }
            _ => None,
        }
    }

    /// Whether a wake or a reaction's unlock is in its moment: an action
    /// directed at the seat, or an undirected one of its prey or predator —
    /// never one directed at another seat (owner, 2026-10-11) — while blocks
    /// are open, only the seat's own block moment (owner, 2026-10-17) and,
    /// during an attempt, only while short of stealth; once blocks are
    /// declined, only on a bleed at the seat (owner, 2026-10-19); never in a
    /// referendum (`wake_plays_in_referendum`) or after combat/resolution
    /// (`wake_plays_after`).
    fn wake_moment(&self, req: &DecisionRequest) -> bool {
        let e = &self.engine;
        let st = &e.state;
        let Some(a) = e.action() else {
            return false;
        };
        if e.referendum().is_some() {
            return false;
        }
        let relevant = match a.directed_seat(st) {
            Some(target) => target == req.seat,
            None => a.seat == st.prey(req.seat) || a.seat == st.predator(req.seat),
        };
        if !relevant {
            return false;
        }
        match a.state {
            ActionState::Open => e.block_moment(req.seat),
            ActionState::Attempt(x) => {
                e.block_moment(req.seat) && a.intercept_of(st, x) < a.stealth(st)
            }
            ActionState::Declined => {
                a.kind == ActionKind::Bleed && a.directed_seat(st) == Some(req.seat)
            }
            _ => false,
        }
    }

    fn woken_minion(mode: Option<&ModeDef>, c: &Choice) -> Option<MinionId> {
        match *c {
            Choice::Play {
                target: Target::Minion(m),
                ..
            } if mode.is_some_and(|m| m.effects.contains(&Effect::WakeTarget)) => Some(m),
            Choice::Play { actor, .. } => actor,
            _ => None,
        }
    }

    /// The wake `c`, in a card's as-played window, lets the woken
    /// minion cancel that card (rules-qa 96.4: Rewind Time, Touch of
    /// Clarity): the seat is then offered a play canceling it (owner,
    /// 2026-10-25).
    fn wake_cancels(&self, req: &DecisionRequest, c: &Choice) -> bool {
        let Some((probe, next)) = self.after_wake(req, c) else {
            return false;
        };
        next.window == WindowLabel::CardAsPlayed
            && next.options.iter().any(|o| {
                let Choice::Play { card, mode, .. } = *o else {
                    return false;
                };
                let played = probe.virtual_hand(next.seat)[card as usize].0;
                zvtes::cards::lookup(played)
                    .and_then(|d| d.modes.get(mode as usize))
                    .is_some_and(|m| {
                        m.effects
                            .iter()
                            .any(|f| matches!(f, Effect::CancelPlayed { .. }))
                    })
            })
    }

    /// The wake `c`, in a referendum, lets the woken minion play a non-wake
    /// card there (Delaying Tactics).
    fn wake_plays_in_referendum(
        &self,
        req: &DecisionRequest,
        c: &Choice,
        mode: Option<&ModeDef>,
    ) -> bool {
        let Some(woken) = Self::woken_minion(mode, c) else {
            return false;
        };
        let Some((probe, next)) = self.after_wake(req, c) else {
            return false;
        };
        probe.referendum().is_some()
            && next.options.iter().any(|o| match *o {
                Choice::Play {
                    card,
                    mode,
                    actor: Some(a),
                    ..
                } if a == woken => {
                    let played = probe.virtual_hand(next.seat)[card as usize].0;
                    zvtes::cards::lookup(played)
                        .and_then(|d| d.modes.get(mode as usize))
                        .is_some_and(|m| !wakes(m))
                }
                _ => false,
            })
    }

    /// The wake `c`, after combat or action resolution, lets the woken minion
    /// play a reaction or use a non-untimed ability there (Burnt Offerings,
    /// Fast Reaction, Political Backlash).
    fn wake_plays_after(&self, req: &DecisionRequest, c: &Choice, mode: Option<&ModeDef>) -> bool {
        let Some(woken) = Self::woken_minion(mode, c) else {
            return false;
        };
        let Some((probe, next)) = self.after_wake(req, c) else {
            return false;
        };
        if next.window != req.window {
            return false;
        }
        let before_hand = self.engine.virtual_hand(req.seat);
        next.options.iter().any(|o| match *o {
            Choice::Play {
                card,
                mode,
                actor: Some(a),
                ..
            } if a == woken => {
                let played = probe.virtual_hand(next.seat)[card as usize].0;
                let already = req.options.iter().any(|p| {
                    matches!(
                        *p,
                        Choice::Play {
                            card: pc,
                            mode: pm,
                            actor: Some(pa),
                            ..
                        } if pa == woken && pm == mode && before_hand[pc as usize].0 == played
                    )
                });
                !already
                    && zvtes::cards::lookup(played)
                        .and_then(|d| d.modes.get(mode as usize))
                        .is_some_and(|m| !wakes(m))
            }
            Choice::UseAbility {
                source,
                ability,
                actor,
                ..
            } if !req.options.contains(o) => {
                let m = source.mode(&probe.state, ability);
                !m.windows.contains(&Window::AnyImpulse)
                    && (actor == Some(woken)
                        || matches!(source, AbilitySource::Vampire(v) if v == woken)
                        || matches!(
                            source,
                            AbilitySource::Card(id) if probe.state.cards[id.index()].host == Some(woken)
                        ))
            }
            _ => false,
        })
    }

    /// The seat's next request once it played the wake `c` and the as-played
    /// window closed, plus the engine then.
    fn after_wake(&self, req: &DecisionRequest, c: &Choice) -> Option<(Engine, DecisionRequest)> {
        let i = req.options.iter().position(|o| o == c)?;
        // Empty the probing seat's library so replacement draws outside
        // `CardAsPlayed` (rules-qa 110.1) never leak hidden library cards.
        let mut probe = self.engine.clone();
        probe.state.seats[req.seat.index()].library = zvtes::copies::Pile::new();
        probe.choose(i);
        for _ in 0..16 {
            let Step::Decision(asked) = probe.run() else {
                return None;
            };
            if asked.seat == req.seat
                && (req.window == WindowLabel::CardAsPlayed
                    || asked.window != WindowLabel::CardAsPlayed)
            {
                return Some((probe, asked));
            }
            let pass = asked.options.iter().position(|o| *o == Choice::Pass)?;
            probe.choose(pass);
        }
        None
    }

    /// `effects` deny the block attempt under way: needed only while the
    /// attempt meets the action's stealth (owner, 2026-10-12: "we should
    /// not propose block denials on attempts not matching stealth with
    /// intercept"); the acting seat is asked again if the blocker gains
    /// intercept.
    fn denial(&self, effects: &[Effect]) -> Option<Opportunity> {
        let a = self.engine.action()?;
        let ActionState::Attempt(x) = a.state else {
            return None;
        };
        let st = &self.engine.state;
        let denies = effects.iter().any(|f| {
            matches!(f, Effect::AttemptFails)
                || matches!(f, Effect::AttemptingIntercept(n) if *n < 0)
                || matches!(
                    f,
                    Effect::AttemptingVampireIntercept(n)
                        if *n < 0 && st.minions[x.index()].is_vampire()
                )
        });
        denies.then(|| Opportunity::Denial(a.intercept_of(st, x) >= a.stealth(st)))
    }

    /// Stealth reduction (`Screamer`, `Night Terrors`, `Aranthebes`), needed
    /// only while blocking may still use it (`docs/human-play.md`).
    fn stealth_reduction(&self, req: &DecisionRequest, effects: &[Effect]) -> Option<Opportunity> {
        let a = self.engine.action()?;
        let reduces = effects
            .iter()
            .any(|f| matches!(f, Effect::ReduceStealth(_) | Effect::ReduceStealthToZero));
        if !reduces {
            return None;
        }
        let has_block_rider = effects.iter().any(|f| matches!(f, Effect::IfBlocks(_)));
        let st = &self.engine.state;
        let needed = match a.state {
            ActionState::Open => self.engine.block_moment(req.seat),
            ActionState::Attempt(x) => has_block_rider || a.intercept_of(st, x) < a.stealth(st),
            _ => false,
        };
        Some(Opportunity::Denial(needed))
    }

    /// Whether an `AnyImpulse` ability belongs in `req`'s window even with
    /// opportunities off (owner, 2026-12-03; `docs/human-play.md`).
    fn any_time_moment(&self, req: &DecisionRequest, mode: &ModeDef) -> bool {
        let e = &self.engine;
        let st = &e.state;
        match req.window {
            WindowLabel::PhaseImpulse
                if e.phase() == Phase::Discard && st.active == st.predator(req.seat) =>
            {
                let locks_self = mode.effects.contains(&Effect::LockSelf);
                let limited = mode
                    .effects
                    .iter()
                    .any(|f| matches!(f, Effect::BurnSelfAtCounters(_)));
                let recurring_value = matches!(mode.terms, Some(Terms::Discard { .. }))
                    || mode.effects.iter().any(|f| {
                        matches!(
                            f,
                            Effect::BloodToTarget(_)
                                | Effect::BloodToTargetToStart(_)
                                | Effect::BloodToUncontrolledTarget(_)
                                | Effect::AddCounterToTargetCard(_)
                                | Effect::BurnPreyLibraryTop(_)
                                | Effect::StoreFromPreyAsh
                                | Effect::StoreFromOwnAsh
                                | Effect::DrawThenDiscardDown(_)
                                | Effect::HandSizeBonusUntilEndOfTurn(_)
                                | Effect::ReorderTopOfLibrary { .. }
                        )
                    });
                locks_self && !limited && recurring_value
            }
            WindowLabel::UnlockAbilities if req.seat == st.active => {
                matches!(mode.terms, Some(Terms::Discard { .. }))
                    || mode.effects.iter().any(|f| {
                        matches!(
                            f,
                            Effect::HandSizeBonusUntilEndOfTurn(_)
                                | Effect::DrawThenDiscardDown(_)
                                | Effect::ShuffleHandDrawUp
                        )
                    })
            }
            WindowLabel::MinionPhase => {
                mode.requires.contains(&Requirement::OwnMinionPhase)
                    || mode.effects.iter().any(|f| {
                        matches!(
                            f,
                            Effect::UnlockHost | Effect::UnlockActor | Effect::UnlockTarget
                        )
                    })
            }
            WindowLabel::MasterPhase => mode.requires.contains(&Requirement::InMasterPhase),
            _ => false,
        }
    }

    /// `mode` makes a strike's damage aggravated and is usable once the
    /// strikes are chosen: offered only then, before they resolve, not at
    /// every untimed step (owner, 2026-10-18: "offer to make damage
    /// aggravated only after choosing strike ... right now it's offered at
    /// many different points during combat (which is correct and legal but
    /// noisy)"). A mode not usable then (Raking Talons, before range) keeps
    /// its moments.
    fn aggravation(&self, mode: &ModeDef) -> Option<Opportunity> {
        let aggravates = mode.effects.iter().any(|f| {
            matches!(
                f,
                Effect::AggravatedHands | Effect::AggravatedHandsThisCombat
            )
        });
        let then = mode
            .windows
            .iter()
            .any(|w| matches!(w, Window::CombatUntimed | Window::CombatBeforeResolution));
        let c = self.engine.combat()?;
        (aggravates && then).then_some(Opportunity::Aggravation(
            c.step == CombatStep::BeforeResolution,
        ))
    }

    /// The options a human seat is shown: all, unless it passes on its
    /// opportunities. Then no wake out of its moment, no denial short of
    /// the stealth, no legal no-op, no block attempt short of it, none of the
    /// acting seat's options but the pass while the attempt under way is
    /// short of it, no aggravation before the strikes are chosen, and the
    /// abilities usable at any time only where the decision pauses anyway,
    /// not held to between actions: one matters mid-action (Alexandra's, a
    /// blocker locked during its attempt failing it, rules-qa 62.3; owner,
    /// 2026-11-13); all if none is left. A play naming any library card
    /// shows its first option alone, as the `name_card` its answer's card
    /// picks among the rest (`check`).
    pub(crate) fn shown(&self, req: &DecisionRequest) -> Vec<usize> {
        if crate::describe::names_any_card(&self.engine) {
            return vec![0];
        }
        let all = (0..req.options.len()).collect::<Vec<_>>();
        let pref = &self.prefs[req.seat.index()];
        let win = crate::ids::window(req.window);
        if pref.stops.get(&win) == Some(&zvtes_api::spec::StopMode::Stop) || pref.opportunities {
            return all;
        }
        let kinds: Vec<_> = req
            .options
            .iter()
            .map(|c| self.opportunity(req, c))
            .collect();
        let mut shown: Vec<usize> = all
            .iter()
            .copied()
            .filter(|&i| {
                kinds[i] != Some(Opportunity::Wake(false))
                    && kinds[i] != Some(Opportunity::Denial(false))
                    && kinds[i] != Some(Opportunity::Nothing)
                    && kinds[i] != Some(Opportunity::Futile)
                    && kinds[i] != Some(Opportunity::Unmatched)
                    && kinds[i] != Some(Opportunity::Aggravation(false))
            })
            .collect();
        let pause = shown
            .iter()
            .any(|&i| req.options[i] != Choice::Pass && kinds[i] != Some(Opportunity::AnyTime));
        if !pause {
            shown.retain(|&i| kinds[i] != Some(Opportunity::AnyTime));
        }
        if shown.is_empty() {
            all
        } else {
            shown
        }
    }

    /// The pending decision's options casting votes `favor`'s way, with
    /// the votes each casts: the seat's vampires' and its calling card's.
    pub fn casts(&self, req: &DecisionRequest, favor: bool) -> Vec<(usize, u8)> {
        let Some(ctx) = self.engine.referendum() else {
            return Vec::new();
        };
        // Business Pressure's round: one pool at a time, not a vote order.
        if ctx.pressure.is_some() {
            return Vec::new();
        }
        req.options
            .iter()
            .enumerate()
            .filter_map(|(i, c)| match *c {
                Choice::CastVotes { minion, favor: f } if f == favor => {
                    Some((i, ctx.votes_cast(&self.engine.state, minion, favor)))
                }
                Choice::CastCardVote { favor: f } if f == favor => Some((i, 1)),
                _ => None,
            })
            .collect()
    }

    /// The votes castable now each way (`None`: none).
    pub fn votes(&self, req: &DecisionRequest) -> Option<(u8, u8)> {
        let total = |favor| self.casts(req, favor).iter().map(|&(_, n)| n).sum::<u8>();
        let t = (total(true), total(false));
        (t.0 > 0 || t.1 > 0).then_some(t)
    }

    /// Cast every vote of the seat's `favor`'s way, now and as its turn
    /// comes in this polling: the first cast's option, to `take` as the
    /// seat's own answer (`human()`); the order stands from then on, its
    /// later casts `Taken::Order`.
    pub fn vote_all(&mut self, seat: SeatId, decision: u64, favor: bool) -> Result<usize, Refused> {
        self.seat_asked(seat, decision)?;
        let req = self.pending.as_ref().expect("checked");
        let Some(&(i, _)) = self.casts(req, favor).first() else {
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

/// The library cards a decision lets its seat take by name: a library
/// search, Childe of the Revolution's library (LIBRARY indices).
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

/// A decision whose option does not tell what it did: a rider resolved,
/// an ability used (Fame's pool, Wider View's +2 pool) — its pool and
/// blood changes are told in words as an engine run's are.
fn untold_effects(c: &Choice) -> bool {
    matches!(
        c,
        Choice::ResolveRider { .. } | Choice::ResolvePrinted { .. } | Choice::UseAbility { .. }
    )
}

#[cfg(test)]
mod tests {
    use zvtes::cards::{AbilitySource, Target};
    use zvtes::copies::CopyId;
    use zvtes::decision::{ActionKind, WindowLabel};
    use zvtes::decks::Deck;
    use zvtes::ids::MinionId;
    use zvtes::state::{find_card, find_library, CardId, CardInPlay};
    use zvtes_api::event::EventKind;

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
    /// (protocol.md §9; rules-qa 95.4, 95.5).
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
    /// seat still in the game (rules-qa 95.4).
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

    /// A legal no-op is hidden with the opportunities off, shown with them
    /// on: Powerbase: Madrid's burn with no counter (rules-qa
    /// 73.3), shown again once the card has a counter.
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
        assert!(
            s.shown(&req).contains(&i),
            "shown with the opportunities on"
        );
        s.set_opportunities(false);
        let shown = s.shown(&req);
        assert!(!shown.contains(&i), "hidden with them off");
        assert!(shown.len() > 1, "the rest shown: {shown:?}");
        s.engine.state.cards[id.index()].counters = 1;
        assert!(s.shown(&req).contains(&i), "a counter to burn: shown");
    }

    /// A block attempt that cannot reach the stealth is offered (rules-qa
    /// 73.8), hidden with the opportunities off: a hunt (+1 stealth)
    /// against a 0-intercept vampire whose Methuselah holds no card; shown
    /// again once an intercept card is in hand, a library to draw from
    /// (48.5).
    #[test]
    fn a_futile_block_attempt_is_hidden_with_the_opportunities_off() {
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
        assert!(
            s.shown(&req).contains(&i),
            "shown with the opportunities on"
        );
        s.set_opportunities(false);
        let shown = s.shown(&req);
        assert!(!shown.contains(&i), "hidden with them off");
        assert_eq!(
            shown.iter().map(|&j| req.options[j]).collect::<Vec<_>>(),
            [Choice::Pass]
        );
        let senses = find_library("Enhanced Senses");
        s.engine.state.seats[1].hand.put(senses, CopyId::NONE);
        s.engine.state.seats[1].library.put(senses, CopyId::NONE);
        assert!(s.shown(&req).contains(&i), "it may reach: shown");
    }
    /// A wake as an action card is played is shown with the opportunities
    /// off only when the woken minion could then cancel the card (owner,
    /// 2026-10-25; rules-qa 96.4): with Rewind Time in hand, not without,
    /// nor with it the wake's replacement to come.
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
                s.set_opportunities(true);
                assert!(
                    s.shown(&req).contains(&i),
                    "shown with the opportunities on"
                );
                s.set_opportunities(false);
                assert!(s.shown(&req).contains(&i), "the cancel to come: shown");
            } else {
                hidden_off(&mut s, &req, wake);
            }
        }
    }

    /// Shown with the opportunities on, hidden with them off.
    fn hidden_off(s: &mut Session, req: &DecisionRequest, want: Choice) {
        let i = req
            .options
            .iter()
            .position(|o| *o == want)
            .unwrap_or_else(|| panic!("{want:?} offered in {:?}", req.options));
        s.set_opportunities(true);
        assert!(s.shown(req).contains(&i), "shown with the opportunities on");
        s.set_opportunities(false);
        assert!(!s.shown(req).contains(&i), "hidden with them off");
        s.set_opportunities(true);
    }

    /// Stealth no attempt needs is hidden with the opportunities off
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
    /// short of the stealth is hidden with the opportunities off (rules-qa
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

    /// With the opportunities off, `aggravates` (an option of seat 0's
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
                    s.set_opportunities(false);
                    let i = r.options.iter().position(|o| *o == want).unwrap();
                    assert!(
                        s.shown(&r).contains(&i),
                        "shown once the strikes are chosen"
                    );
                    s.set_opportunities(true);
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

    /// A wake is shown in the seat's own block moment only (owner,
    /// 2026-10-17): On the Qui Vive for the predator's locked vampire is
    /// hidden while the prey's attempt is under way, the predator's turn to
    /// block not come.
    #[test]
    fn a_wake_waits_for_the_seats_own_block_moment() {
        wake_waits_for_the_block_moment("Malachi", "On the Qui Vive", 0);
    }

    /// A reaction's unlock waits for a wake's moment (owner, 2026-11-04:
    /// "much less opportunities, the way we do for wakes"): Deep Ecology's
    /// [pro] waits for the seat's block moment as On the Qui Vive does.
    #[test]
    fn a_reaction_unlock_waits_for_the_seats_own_block_moment() {
        wake_waits_for_the_block_moment("Indira", "Deep Ecology", 2);
    }

    /// The predator's locked `vampire` holding `card`, whose `mode` wakes
    /// or unlocks it: hidden with the opportunities off while the prey's
    /// attempt at a hunt is under way, shown with them on, and shown in the
    /// predator's own block moment.
    fn wake_waits_for_the_block_moment(vampire: &str, card: &str, mode: u8) {
        let (mut s, _) = session();
        let mut e = Engine::bare(3);
        let h = e.add_minion(SeatId(0), find_card("Madison"), 4, false);
        e.add_minion(SeatId(0), find_card("Crystal Lynn"), 4, false);
        let z = e.add_minion(SeatId(1), find_card("Donny Kowalczyk"), 4, false);
        let w = e.add_minion(SeatId(2), find_card(vampire), 3, false);
        e.state.minions[w.index()].locked = true;
        e.state.seats[2].hand.put(find_library(card), CopyId::NONE);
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
        // The prey's attempt fails, the prey declines: the predator's
        // moment, its wake shown with the opportunities off.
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
        s.set_opportunities(false);
        assert!(s.shown(&req).contains(&i), "shown in its moment");
    }

    /// Once blocks are declined, a wake is shown with the opportunities off
    /// only on a bleed at the seat, to wake and bounce it (owner,
    /// 2026-10-19): an undirected hunt of its predator's hides it then;
    /// both show it in the seat's block moment.
    #[test]
    fn a_wake_after_blocks_are_declined_is_shown_on_a_bleed_at_the_seat() {
        assert_eq!(wake_shown(ActionKind::Bleed), (true, true));
        assert_eq!(wake_shown(ActionKind::Hunt), (true, false));
    }

    /// Whether the seat's locked vampire's wake is shown in its predator's
    /// referendum, the opportunities `on` or off (`None`: never offered),
    /// the seat holding Delaying Tactics too if `delaying`.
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
        s.set_opportunities(on);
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
    /// with the opportunities off (owner, 2026-10-19): shown with them on.
    #[test]
    fn a_wake_in_a_referendum_is_hidden_with_the_opportunities_off() {
        assert_eq!(
            referendum_wake_shown(true, false),
            Some(true),
            "shown with them on"
        );
        assert_eq!(
            referendum_wake_shown(false, false),
            Some(false),
            "offered, hidden off"
        );
    }

    /// With the opportunities off, a wake in a referendum is shown when the
    /// woken vampire could then play a card there: Delaying Tactics in
    /// hand (owner, 2026-11-08: "wakes to play Delaying Tactics during an
    /// opponent's political action").
    #[test]
    fn a_wake_in_a_referendum_is_shown_when_it_lets_a_card_be_played() {
        assert_eq!(referendum_wake_shown(false, true), Some(true));
    }

    /// Seat 0's `action` (a bleed is at seat 1) against seat 1's locked
    /// vampire holding a wake: whether the wake is shown, opportunities
    /// off, in seat 1's block moment and once blocks are declined.
    fn wake_shown(action: ActionKind) -> (bool, bool) {
        let (mut s, _) = session();
        let mut e = Engine::bare(3);
        let p = e.add_minion(SeatId(0), find_card("Madison"), 4, false);
        e.add_minion(SeatId(0), find_card("Crystal Lynn"), 4, false);
        let z = e.add_minion(SeatId(1), find_card("Donny Kowalczyk"), 4, false);
        e.state.minions[z.index()].locked = true;
        e.state.seats[1]
            .hand
            .put(find_library("On the Qui Vive"), CopyId::NONE);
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
        s.set_opportunities(false);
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

    /// With opportunities off, a wake (`Eyes of Argus` [AUS]) after action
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
                s.set_opportunities(false);
                assert!(
                    s.shown(&req).contains(&i),
                    "Burnt Offerings in hand: wake shown after resolution"
                );
            } else {
                hidden_off(&mut s, &req, wake);
            }
        }
    }

    /// With opportunities off, stealth reduction (`Screamer`) is hidden once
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
                    s.set_opportunities(false);
                    assert!(
                        s.shown(&req).contains(&i),
                        "shown during short block attempt"
                    );
                    s.set_opportunities(true);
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

    /// With opportunities off, an unlocked `The Coven` prompts at the end of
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
            s.set_opportunities(false);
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

    /// With opportunities off, an unlocked `Dreams of the Sphinx` prompts at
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
            s.set_opportunities(false);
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

    /// With opportunities off, locked `Nakhthorheb`'s unlock ability is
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
        s.set_opportunities(false);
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

    /// With opportunities off, waking another vampire (`Eyes of Argus` [AUS])
    /// during the seat's own block attempt is hidden while that attempt
    /// already meets stealth and shown while it is short of stealth.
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
        for (action, expect_shown) in [(ActionKind::Bleed, false), (ActionKind::Hunt, true)] {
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
                s.set_opportunities(false);
                assert!(
                    s.shown(&req).contains(&i),
                    "short attempt: wake shown with opportunities off"
                );
            } else {
                hidden_off(&mut s, &req, wake);
            }
        }
    }

    /// With `opportunities: false` (and no explicit `Stop` on `DiscardPhase`),
    /// `Dragonbound` auto-resolves for 0 pool when the active seat controls 0
    /// vampires in torpor (`rules-qa 57.5, 40.5, 17.4`); `opportunities:
    /// true`, explicit `Stop`, or >=1 vampire in torpor still prompts.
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

        // 0 torpor + opportunities off: auto-resolves Dragonbound, then prompts
        // discard phase with Pass available and no pool burned.
        let (mut s, dragon) = setup(false);
        s.set_opportunities(false);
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
            "0-torpor Dragonbound auto-resolves with opportunities off"
        );
        let pool_before = s.engine.state.seats[0].pool;
        s.take(idx, Taken::Passed);
        let next = s.advance();
        assert!(matches!(next, Next::Ask { .. }));
        let req = s.request().expect("discard phase after auto-resolve");
        assert!(req.options.contains(&Choice::Pass));
        assert!(!req.options.contains(&resolve));
        assert_eq!(s.engine.state.seats[0].pool, pool_before);

        // 0 torpor + opportunities on: still prompts manually.
        let (mut s, dragon) = setup(false);
        s.set_opportunities(true);
        assert!(matches!(s.advance(), Next::Ask { .. }));
        let req = s.request().unwrap();
        assert!(req
            .options
            .contains(&Choice::ResolveRider { card: dragon.0 }));

        // 0 torpor + opportunities off + explicit DiscardPhase Stop: prompts.
        let (mut s, dragon) = setup(false);
        s.set_seat_settings(
            SeatId(0),
            false,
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

        // >=1 torpor + opportunities off: still prompts.
        let (mut s, dragon) = setup(true);
        s.set_opportunities(false);
        assert!(matches!(s.advance(), Next::Ask { .. }));
        let req = s.request().unwrap();
        assert!(req
            .options
            .contains(&Choice::ResolveRider { card: dragon.0 }));
        assert!(!req.options.contains(&Choice::Pass));
    }
}
