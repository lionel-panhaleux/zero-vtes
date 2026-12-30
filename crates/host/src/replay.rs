//! Record replay (docs/protocol.md §11): matches recorded `ChoiceKey`s so
//! replays survive option reordering, stopping on rules/digest divergence;
//! skips legacy elided/reopened windows (`Replay::elided`). `Replay` steps
//! the engine; `Replayer` adds viewer narration and Checkpoint resync.

use std::panic::{catch_unwind, AssertUnwindSafe};

use zvtes::decision::{Choice, DecisionRequest};
use zvtes::game::{self, Engine, Reasked};
use zvtes_api::ids::Window;
use zvtes_api::message::EndReason;
use zvtes_api::option::{ChoiceKey, OptionView};
use zvtes_api::record::{By, Entry, GameRecord, GameResult};
use zvtes_api::{Player, Seat};

use crate::deck::Resolved;
use crate::describe::{self, EngineNames};
use crate::numbering::Decks;
use crate::session::{deal, deal_legacy, Next, Session, Taken};
use crate::view::Viewer;

/// Maximum consecutive `Choice::Pass` steps tested when imputing a newly added
/// optional window absent at the record's version.
const MAX_IMPUTE_PASSES: usize = 8;

/// An Unlock-boundary checkpoint recorded at the start of `turn`.
#[derive(Clone, Debug)]
pub struct Checkpoint {
    pub turn: u32,
    pub decision: u64,
    pub state: String,
}

/// A Turn `T+1` resync performed from an `Entry::Checkpoint`.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Resync {
    pub turn: u32,
    pub decision: u64,
}

/// One step resolved by [`Reader::next_step`].
#[derive(Clone, Copy, Debug)]
pub struct Picked {
    pub option: usize,
    pub imputed: bool,
    pub taken: Option<usize>,
}

/// A decision as recorded: its number, seat, option and key, the window
/// and the position's digest (records from 2.4.0).
#[derive(Clone, Debug)]
pub struct Recorded {
    pub decision: u64,
    pub seat: Seat,
    pub option: u32,
    pub choice: ChoiceKey,
    pub by: By,
    pub window: Option<Window>,
    pub digest: Option<String>,
    /// Its index in the record's `entries`.
    pub entry: usize,
}

impl Recorded {
    /// The decision the record's entry `i` records, if it is one.
    pub fn of(i: usize, entry: &Entry) -> Option<Recorded> {
        match entry {
            Entry::Decision {
                decision,
                seat,
                option,
                choice,
                by,
                window,
                digest,
                ..
            } => Some(Recorded {
                decision: *decision,
                seat: *seat,
                option: *option,
                choice: choice.clone(),
                by: *by,
                window: *window,
                digest: digest.clone(),
                entry: i,
            }),
            _ => None,
        }
    }
}

/// A record's game: its deal and its decisions, the ones an undo took
/// back left out.
pub struct Replay {
    seed: u128,
    time_limit: Option<u32>,
    decks: Vec<Resolved>,
    pub decisions: Vec<Recorded>,
    pub checkpoints: Vec<Checkpoint>,
    /// Seat names (the human's as recorded) and the seats a human played.
    pub names: Vec<String>,
    pub humans: Vec<Seat>,
    /// Played on an engine before 2.42.0 (single-stream SplitMix64).
    legacy_rng: bool,
    /// Played on an engine before rules-qa 73.8, which elided the block
    /// windows offering only attempts that cannot reach the stealth: read
    /// past them (`Replay::elided`), as the record reads further so.
    elides: bool,
    /// Before rules-qa 82.1 (protocol 1.9.0), reopened block windows asked
    /// the acting seat through the blocker after a short attempt; its
    /// recorded passes there are read past (`Reader::next`).
    reopens: bool,
    /// The options its engine did not offer yet (`Then`): a window with
    /// one option besides them (elided then) takes it unread
    /// (`Replay::elided`).
    then: Then,
}

/// Choices absent in older protocols (pre-2.12..2.30): Seraph burns,
/// withdrawals, paths, non-combatant combat polls, late wakes (LSJ
/// 20091123), and batch-96 wakes (spec §2.4.2; LSJ 20091021-2; rules-qa 96.4).
#[derive(Clone, Copy, Debug, Default)]
pub(crate) struct Then {
    before_withdrawals: bool,
    before_paths: bool,
    before_combat_poll: bool,
    before_batch_96: bool,
    before_seraph_burn: bool,
    before_late_wake: bool,
    before_target_wake: bool,
}

impl Then {
    fn of(protocol: &str) -> Then {
        Then {
            before_withdrawals: before(protocol, (2, 13)),
            before_paths: before(protocol, (2, 14)),
            before_combat_poll: before(protocol, (2, 15)),
            before_batch_96: before(protocol, (2, 16)),
            before_seraph_burn: before(protocol, (2, 12)),
            before_late_wake: before(protocol, (2, 29)),
            before_target_wake: before(protocol, (2, 30)),
        }
    }

    /// `c`, offered in `req`, came after the record's engine.
    fn unoffered(self, e: &Engine, req: &DecisionRequest, c: &Choice) -> bool {
        use zvtes::draws::Interrupt as I;
        match c {
            Choice::WithdrawFromGame => self.before_withdrawals,
            Choice::FollowPath { .. } => self.before_paths,
            Choice::Discard(i)
                if self.before_seraph_burn
                    && req.window == zvtes::decision::WindowLabel::UnlockAbilities =>
            {
                e.state.seats[req.seat.index()]
                    .hand
                    .get(*i as usize)
                    .is_some_and(|&card| {
                        zvtes::cards::trait_requirements(card)
                            .any(|r| r == zvtes::cards::Requirement::ControlsReadySeraph)
                    })
            }
            Choice::Play { .. } | Choice::UseAbility { .. }
                if self.before_late_wake
                    && matches!(
                        req.window,
                        zvtes::decision::WindowLabel::ActionAfterCombat
                            | zvtes::decision::WindowLabel::ActionAfterResolution
                    ) =>
            {
                let mode = match *c {
                    Choice::UseAbility {
                        source, ability, ..
                    } => Some(source.mode(&e.state, ability)),
                    Choice::Play { card, mode, .. } => e
                        .virtual_hand(req.seat)
                        .get(card as usize)
                        .and_then(|&(c, _)| zvtes::cards::lookup(c))
                        .and_then(|d| d.modes.get(mode as usize)),
                    _ => None,
                };
                mode.is_some_and(|m| {
                    m.effects.iter().any(|e| {
                        matches!(
                            e,
                            zvtes::cards::Effect::Wake | zvtes::cards::Effect::WakeTarget
                        )
                    })
                })
            }
            // Target wakes in action card's as-played window (rules-qa 96.4).
            Choice::Play { card, mode, .. }
                if self.before_target_wake
                    && req.window == zvtes::decision::WindowLabel::CardAsPlayed
                    && e.action().is_none()
                    && e.virtual_hand(req.seat)
                        .get(*card as usize)
                        .and_then(|&(c, _)| zvtes::cards::lookup(c))
                        .and_then(|d| d.modes.get(*mode as usize))
                        .is_some_and(|m| m.effects == [zvtes::cards::Effect::WakeTarget]) =>
            {
                true
            }
            Choice::ResolvePrinted { .. } if self.before_batch_96 => {
                matches!(e.interrupt(), Some(I::ReductionAtResolution { .. }))
            }
            // The first leaving was kept.
            Choice::ChooseMinion(m) if self.before_batch_96 => {
                matches!(e.interrupt(), Some(I::DualFormKept { first, .. }) if first != *m)
            }
            Choice::Play {
                card,
                mode,
                actor: Some(m),
                ..
            } if self.before_batch_96 => {
                let Some(def) = e
                    .virtual_hand(req.seat)
                    .get(*card as usize)
                    .and_then(|&(c, _)| zvtes::cards::lookup(c))
                else {
                    return false;
                };
                let mode = &def.modes[*mode as usize];
                // A wake as an action card is played, before its action.
                let wake = req.window == zvtes::decision::WindowLabel::CardAsPlayed
                    && e.action().is_none()
                    && mode.effects.contains(&zvtes::cards::Effect::Wake);
                // A woken minion's reaction needing it unlocked.
                let woken = e.state.minions[m.index()].locked
                    && mode
                        .requires
                        .contains(&zvtes::cards::Requirement::ActorUnlocked);
                wake || woken
            }
            _ => false,
        }
    }
}

impl Replay {
    pub fn new(record: &GameRecord) -> Result<Replay, String> {
        let spec = &record.spec;
        let decks = spec
            .seats
            .iter()
            .enumerate()
            .map(|(seat, s)| crate::deck::resolve(seat as Seat, &s.deck))
            .collect::<Result<Vec<_>, _>>()
            .map_err(|e| format!("{e:?}"))?;
        let seed = spec
            .seed
            .as_deref()
            .and_then(zvtes_api::parse_seed)
            .ok_or("a record without a valid seed")?;
        let mut decisions: Vec<Recorded> = Vec::new();
        let mut checkpoints: Vec<Checkpoint> = Vec::new();
        for (i, entry) in record.entries.iter().enumerate() {
            match entry {
                Entry::Decision { .. } => decisions.extend(Recorded::of(i, entry)),
                Entry::Checkpoint {
                    turn,
                    decision,
                    state,
                } => checkpoints.push(Checkpoint {
                    turn: *turn,
                    decision: *decision,
                    state: state.clone(),
                }),
                // The game went on from `to`: what followed is taken back.
                Entry::Undo { to, .. } => {
                    decisions.retain(|d| d.decision < *to);
                    checkpoints.retain(|c| c.decision <= *to);
                }
                Entry::Settings { .. }
                | Entry::Refused { .. }
                | Entry::Feedback { .. }
                | Entry::Unknown => {}
            }
        }
        let mut replay = Replay {
            seed,
            time_limit: spec.time_limit,
            decks,
            decisions,
            checkpoints,
            names: spec.seats.iter().map(|s| s.name.clone()).collect(),
            humans: (0..spec.seats.len())
                .filter(|&i| matches!(spec.seats[i].player, Player::Human { .. }))
                .map(|i| i as Seat)
                .collect(),
            legacy_rng: before(&record.protocol, (2, 42)),
            elides: false,
            reopens: before(&record.protocol, (1, 9)),
            then: Then::of(&record.protocol),
        };
        let plain = replay.read(usize::MAX).1;
        replay.elides = true;
        replay.elides = replay.read(usize::MAX).1 > plain;
        Ok(replay)
    }

    /// The game replayed to decision `at` (or as far as it reads), and the
    /// decisions read.
    pub fn read(&self, at: usize) -> (Engine, usize) {
        let (e, n, _) = self.read_counting(at);
        (e, n)
    }

    /// As `read`, with the record's decisions consumed too (the passes
    /// rules-qa 82.1 moved read past included).
    pub fn read_counting(&self, at: usize) -> (Engine, usize, usize) {
        let mut e = self.deal();
        // Combats, reveals, looks, plays and actions are not told here.
        e.notes = None;
        let mut reader = self.reader();
        let (mut n, mut consumed) = (0, 0);
        while n < at {
            let game::Step::Decision(req) = e.run() else {
                break;
            };
            if let Some(pass) = reader.elided(&e, &req) {
                e.choose(pass);
                continue;
            }
            match reader.next_step(&e, &req) {
                Some(Ok(p)) => {
                    e.choose(p.option);
                    if !p.imputed {
                        n += 1;
                        consumed = reader.position();
                    }
                }
                _ => break,
            }
        }
        // The game goes on from here as any other (`Start::position`).
        e.short_declines = None;
        e.elided_passes = None;
        (e, n, consumed)
    }

    /// The game as dealt, keeping its elided Passes for the reader
    /// (`Engine::elided_passes`).
    pub fn deal(&self) -> Engine {
        let mut e = if self.legacy_rng {
            deal_legacy(self.seed as u64, self.time_limit, &self.decks)
        } else {
            deal(self.seed, self.time_limit, &self.decks)
        };
        e.elided_passes = Some(Vec::new());
        if self.reopens {
            e.short_declines = Some(Vec::new());
        }
        e
    }

    /// Returns the pass/lone-option index for windows or options added
    /// after the record's protocol (`elides`, `then`, `unasked`), without
    /// consuming a recorded decision.
    fn elided(&self, e: &Engine, req: &DecisionRequest) -> Option<usize> {
        if let Some(pass) = unasked(self.then, e, req) {
            return Some(pass);
        }
        let old: Vec<usize> = (0..req.options.len())
            .filter(|&i| !self.then.unoffered(e, req, &req.options[i]))
            .collect();
        if let [only] = old[..] {
            if old.len() < req.options.len() {
                return Some(only);
            }
        }
        if !self.elides || !e.futile_blocks(req) {
            return None;
        }
        req.options.iter().position(|o| *o == Choice::Pass)
    }

    /// Like [`Replay::elided`], preserving pre-`rules-qa 73.8` futile block
    /// windows that the record actually asked and recorded at `next`.
    fn elided_at(&self, e: &Engine, req: &DecisionRequest, next: usize) -> Option<usize> {
        let pass = self.elided(e, req)?;
        if self.elides
            && e.futile_blocks(req)
            && self.decisions.get(next).is_some_and(|d| {
                d.seat == req.seat.0
                    && (d.choice.kind == zvtes_api::ids::OptionKind::DeclareBlock
                        || d.window
                            .is_some_and(|w| window_matches(w, crate::ids::window(req.window))))
                    && offered(e, req, d)
            })
        {
            return None;
        }
        Some(pass)
    }

    /// The record's decisions read in order.
    pub fn reader(&self) -> Reader<'_> {
        Reader {
            replay: self,
            next: 0,
            declines: 0,
            elided: 0,
            elided_futile: Vec::new(),
            round: None,
            deferred: Vec::new(),
            taken: 0,
        }
    }

    pub fn seats(&self) -> usize {
        self.decks.len()
    }
}

/// A game its host lost (a server restart) ended as its record stands: the
/// victory points where the record reads to on this engine (none when it
/// does not read at all), and why it did not read to its end.
pub fn ended(record: &GameRecord, reason: EndReason) -> GameResult {
    let read = catch_unwind(AssertUnwindSafe(|| {
        let replay = Replay::new(record)?;
        let (e, _, n) = replay.read_counting(usize::MAX);
        let all = replay.decisions.len();
        let vp: Vec<u32> = e.state.seats.iter().map(|s| s.half_vps).collect();
        Ok::<_, String>((
            vp,
            (n < all).then(|| format!("the record reads {n} of its {all} decisions")),
            Some(e.state.turn),
        ))
    }));
    let none = vec![0; record.spec.seats.len()];
    let (vp_halves, failure, turns) = match read {
        Ok(Ok(read)) => read,
        Ok(Err(why)) => (none, Some(format!("the record does not read: {why}")), None),
        Err(_) => (none, Some("the record's replay panicked".into()), None),
    };
    GameResult {
        winner: crate::game::winner(&vp_halves),
        vp_halves,
        reason,
        failure,
        turns,
    }
}

/// A record's decisions, answered one at a time as a game replaying it
/// asks them (`Replay::reader`).
pub struct Reader<'a> {
    replay: &'a Replay,
    next: usize,
    /// The engine's short declines read past so far
    /// (`Engine::short_declines`).
    declines: usize,
    /// The engine's elided Passes looked at so far
    /// (`Engine::elided_passes`).
    elided: usize,
    /// Pre-`rules-qa 73.8` futile block seats elided since the last read.
    elided_futile: Vec<zvtes::ids::SeatId>,
    /// A reopened block window's round a play interrupted (`Reader::next`).
    round: Option<Vec<Reasked>>,
    /// Recorded passes an undirected action's old order took before the
    /// seat now asked (`Reader::reordered`), read when their seats are.
    deferred: Vec<usize>,
    /// The record's decision the last answer took.
    taken: usize,
}

impl Reader<'_> {
    /// How many decisions were read.
    pub fn position(&self) -> usize {
        self.next
    }

    /// Like [`Replay::elided`], checking `self.next` so pre-`rules-qa 73.8`
    /// futile block windows the record actually asked are not skipped.
    pub fn elided(&mut self, e: &Engine, req: &DecisionRequest) -> Option<usize> {
        let pass = self.replay.elided_at(e, req, self.next)?;
        if self.replay.elides && e.futile_blocks(req) {
            self.elided_futile.push(req.seat);
        }
        Some(pass)
    }

    /// Reads past recorded passes of a reopened block `round`, skipping
    /// seats not re-asked; if one plays, keeps `round` for passes after
    /// the play (pre-1.9.0 records lack window tags to separate them).
    fn read_round(&mut self, round: Vec<Reasked>) {
        let mut at = 0;
        while at < round.len() {
            let Some(d) = self.replay.decisions.get(self.next) else {
                return;
            };
            let Some(j) = round[at..].iter().position(|r| r.seat.0 == d.seat) else {
                return;
            };
            if d.choice.kind != zvtes_api::ids::OptionKind::Pass {
                self.round = Some(round);
                return;
            }
            self.next += 1;
            at += j + 1;
        }
    }

    /// Returns the matching option index for `req` by recorded `ChoiceKey`
    /// (falling back to recorded index among ties), `None` at EOF, or an
    /// error on rules mismatch.
    pub fn next(&mut self, e: &Engine, req: &DecisionRequest) -> Option<Result<usize, String>> {
        self.next_step(e, req).map(|r| r.map(|p| p.option))
    }

    /// Like [`Reader::next`], returning whether an optional newly-added window
    /// was resolved by generic `Pass`-imputation (`Picked::imputed`).
    pub fn next_step(
        &mut self,
        e: &Engine,
        req: &DecisionRequest,
    ) -> Option<Result<Picked, String>> {
        if let Some(k) = self.deferred_pass(req) {
            self.taken = k;
            let d = &self.replay.decisions[k];
            return Some(
                recorded_option(e, req, d, self.replay.then).map(|option| Picked {
                    option,
                    imputed: false,
                    taken: Some(k),
                }),
            );
        }
        // Pre-rules-qa 82.1 reopened block windows at the acting seat after
        // short attempts; plays there returned impulse (spec §2.1.1), so
        // recorded passes after them are consumed in `round`.
        if let Some(round) = self.round.take() {
            self.read_round(round);
        }
        let notes = e.short_declines.as_deref().unwrap_or_default();
        for asked in &notes[self.declines..] {
            // Keep other seats' futile passes in `round` so pre-73.8 records
            // written with looser reachability still read past them; exclude
            // `req.seat` so its current Pass is not consumed early.
            let round = asked
                .iter()
                .filter(|r| !(r.futile && self.replay.elides && r.seat == req.seat))
                .cloned()
                .collect();
            self.read_round(round);
        }
        self.declines = notes.len();
        // Consume recorded Passes in windows this engine now elides (e.g.,
        // single-pass options refused by spec §1.1.3), excluding `req.seat`
        // whose Pass may be this very decision.
        let elided = e.elided_passes.as_deref().unwrap_or_default();
        for &(seat, window) in &elided[self.elided..] {
            let window = crate::ids::window(window);
            if self.replay.decisions.get(self.next).is_some_and(|d| {
                d.seat == seat.0
                    && d.seat != req.seat.0
                    && d.window.is_some_and(|w| window_matches(w, window))
                    && d.choice.kind == zvtes_api::ids::OptionKind::Pass
            }) {
                self.next += 1;
            }
        }
        self.elided = elided.len();
        for seat in std::mem::take(&mut self.elided_futile) {
            if self.replay.decisions.get(self.next).is_some_and(|d| {
                d.seat == seat.0
                    && d.seat != req.seat.0
                    && d.window.is_none()
                    && d.choice.kind == zvtes_api::ids::OptionKind::Pass
            }) {
                self.next += 1;
            }
        }
        // Before LSJ 20080106, an unlock burn was ordered among riders; read
        // past any recorded rider ordering no longer offered.
        while let Some(d) = self.replay.decisions.get(self.next) {
            if d.choice.kind != zvtes_api::ids::OptionKind::ResolveRider || offered(e, req, d) {
                break;
            }
            self.next += 1;
        }
        // Before rules-qa 48.3, a card unlocking another minion to block
        // during an attempt left the attempt to declare: recorded for the
        // minion the card now made the blocker, it is read past.
        let blocker = e.action().and_then(|a| match a.state {
            zvtes::actions::ActionState::Attempt(x) => Some(x),
            _ => None,
        });
        if let (Some(x), Some(d)) = (blocker, self.replay.decisions.get(self.next)) {
            let made = describe::key(e, req, &Choice::DeclareBlock { minion: x }, &EngineNames);
            if d.seat == e.state.minions[x.index()].owner.0 && covers(&d.choice, &made) {
                self.next += 1;
            }
        }
        // Pre-2.4.0 records (`window: None`) predate the between-actions
        // `PhaseImpulse` window (ANK 20210608); impute Pass without consuming
        // a recorded decision.
        if e.is_between_actions()
            && self
                .replay
                .decisions
                .get(self.next)
                .is_some_and(|d| d.window.is_none())
        {
            if let Some(pass) = req.options.iter().position(|o| *o == Choice::Pass) {
                return Some(Ok(Picked {
                    option: pass,
                    imputed: true,
                    taken: None,
                }));
            }
        }
        let saved_next = self.next;
        let saved_deferred = self.deferred.clone();
        self.reordered(e, req);
        let rest = self.replay.decisions.get(self.next..).unwrap_or_default();
        match past(e, req, rest) {
            Ok(n) => self.next += n,
            Err(why) => {
                if let Some(d) = self.replay.decisions.get(saved_next) {
                    if let Some(pass) = impute_pass(e, req, d) {
                        self.next = saved_next;
                        self.deferred = saved_deferred;
                        return Some(Ok(Picked {
                            option: pass,
                            imputed: true,
                            taken: None,
                        }));
                    }
                    // Gone window's passes immediately ahead of the new
                    // between-actions PhaseImpulse (e.g. collapsed
                    // ActionAfterCombat).
                    let tail = &self.replay.decisions[saved_next..];
                    if e.is_between_actions() {
                        if let Some(w) = d.window {
                            let gone = tail
                                .iter()
                                .take_while(|r| {
                                    r.window == Some(w)
                                        && r.choice.kind == zvtes_api::ids::OptionKind::Pass
                                })
                                .count();
                            if gone > 0 {
                                if let Some(target) = tail.get(gone) {
                                    if let Some(pass) = impute_pass(e, req, target) {
                                        self.next = saved_next + gone;
                                        self.deferred = saved_deferred;
                                        return Some(Ok(Picked {
                                            option: pass,
                                            imputed: true,
                                            taken: None,
                                        }));
                                    }
                                }
                            }
                        }
                    }
                }
                return Some(Err(why));
            }
        }
        let d = self.replay.decisions.get(self.next)?;
        match recorded_option(e, req, d, self.replay.then) {
            Ok(option) => {
                let taken = self.next;
                self.taken = taken;
                self.next += 1;
                Some(Ok(Picked {
                    option,
                    imputed: false,
                    taken: Some(taken),
                }))
            }
            Err(why) => {
                if let Some(target) = self.replay.decisions.get(saved_next) {
                    if let Some(pass) = impute_pass(e, req, target) {
                        self.next = saved_next;
                        self.deferred = saved_deferred;
                        return Some(Ok(Picked {
                            option: pass,
                            imputed: true,
                            taken: None,
                        }));
                    }
                }
                Some(Err(why))
            }
        }
    }

    /// Returns the next deferred pass matching `req`'s seat and window;
    /// any other decision clears the rest (a play returned impulse,
    /// voiding earlier recorded passes too).
    fn deferred_pass(&mut self, req: &DecisionRequest) -> Option<usize> {
        let &k = self.deferred.first()?;
        let d = &self.replay.decisions[k];
        let window = crate::ids::window(req.window);
        if d.seat == req.seat.0 && d.window.is_none_or(|w| window_matches(w, window)) {
            self.deferred.remove(0);
            Some(k)
        } else {
            self.deferred.clear();
            None
        }
    }

    /// Before spec §3.7.6 (2026-11-13), undirected actions went
    /// clockwise instead of prey-first (rulebook "Sequencing"); defers
    /// earlier-asked seats' non-mutating passes until their turn.
    fn reordered(&mut self, e: &Engine, req: &DecisionRequest) {
        let Some(a) = e.action() else {
            return;
        };
        let old = e.state.clockwise_from(a.seat);
        if old == a.order {
            return;
        }
        let at = |order: &[zvtes::ids::SeatId], s: u8| order.iter().position(|x| x.0 == s);
        let (Some(was), Some(now)) = (at(&old, req.seat.0), at(&a.order, req.seat.0)) else {
            return;
        };
        let window = crate::ids::window(req.window);
        let here = |d: &Recorded| d.window.is_none_or(|w| window_matches(w, window));
        let rest = self.replay.decisions.get(self.next..).unwrap_or_default();
        let run = rest
            .iter()
            .take_while(|d| {
                here(d)
                    && d.choice.kind == zvtes_api::ids::OptionKind::Pass
                    && at(&old, d.seat).is_some_and(|i| i < was)
                    && at(&a.order, d.seat).is_some_and(|i| i > now)
            })
            .count();
        if run > 0
            && rest
                .get(run)
                .is_some_and(|d| d.seat == req.seat.0 && here(d))
        {
            self.deferred = (self.next..self.next + run).collect();
            self.next += run;
        }
    }
}

/// Matches recorded window against current window: pre-ANK 20250716
/// records wrote `ActionAfterCombat` for decisions now in
/// `ActionAfterResolution`.
fn window_matches(recorded: Window, now: Window) -> bool {
    recorded == now
        || (recorded == Window::ActionAfterCombat && now == Window::ActionAfterResolution)
}

/// Skips recorded passes from windows no longer asked and verifies
/// seat, window, and position digest match `req` (pre-2.4.0 records
/// omit window and digest).
pub(crate) fn past(e: &Engine, req: &DecisionRequest, rest: &[Recorded]) -> Result<usize, String> {
    let Some(d) = rest.first() else {
        return Ok(0);
    };
    let window = crate::ids::window(req.window);
    let digest = || crate::digest::digest(e);
    if let Some(w) = d.window.filter(|&w| !window_matches(w, window)) {
        let gone = rest
            .iter()
            .take_while(|r| {
                r.window == Some(w) && r.choice.kind == zvtes_api::ids::OptionKind::Pass
            })
            .count();
        let asked = rest.get(gone).is_some_and(|n| {
            n.seat == req.seat.0
                && n.window.is_some_and(|nw| window_matches(nw, window))
                && n.digest.as_ref().is_none_or(|x| *x == digest())
        });
        return if gone > 0 && asked {
            Ok(gone)
        } else {
            Err(format!(
                "decision {}: seat {} asked in {window:?}, the record's in {w:?}",
                d.decision, req.seat.0
            ))
        };
    }
    match &d.digest {
        Some(x) if *x != digest() => Err(format!(
            "decision {}: the position differs from the record's",
            d.decision
        )),
        _ => Ok(0),
    }
}

/// Resolves `d` to an option index in `req` by `ChoiceKey` (breaking
/// ties by recorded index), or errors if the rules no longer offer it.
pub(crate) fn recorded_option(
    e: &Engine,
    req: &DecisionRequest,
    d: &Recorded,
    then: Then,
) -> Result<usize, String> {
    // A record by index alone (its keys unknown): the index, among the
    // options of its time (`Then`).
    if d.choice.kind == zvtes_api::ids::OptionKind::Unknown {
        let i = d.option as usize;
        let then: Vec<usize> = (0..req.options.len())
            .filter(|&j| !then.unoffered(e, req, &req.options[j]))
            .collect();
        return if let Some(&i) = then.get(i) {
            Ok(i)
        } else {
            Err(format!(
                "decision {}: option {i} of {} is refused",
                d.decision,
                req.options.len()
            ))
        };
    }
    // A keyed record names its seat.
    if d.seat != req.seat.0 {
        return Err(format!(
            "decision {}: seat {} asked, the record's is seat {}'s",
            d.decision, req.seat.0, d.seat
        ));
    }
    let keys: Vec<ChoiceKey> = req
        .options
        .iter()
        .map(|c| describe::key(e, req, c, &EngineNames))
        .collect();
    let mut alike: Vec<usize> = (0..keys.len()).filter(|&i| keys[i] == d.choice).collect();
    // A key written before its kind's fields grew (2.5.0: a bleed's
    // target, a slot, an actor): every field it has, alike.
    if alike.is_empty() {
        alike = (0..keys.len())
            .filter(|&i| covers(&d.choice, &keys[i]))
            .collect();
    }
    let i = d.option as usize;
    match alike.as_slice() {
        // No key alike (a key written by an earlier engine, its fields
        // since grown): the recorded index, if it is that kind of choice.
        [] if i < req.options.len()
            && describe::key(e, req, &req.options[i], &EngineNames).kind == d.choice.kind =>
        {
            Ok(i)
        }
        [] => Err(format!(
            "decision {}: seat {}'s {:?} is not offered",
            d.decision, d.seat, d.choice.kind
        )),
        many if many.contains(&i) => Ok(i),
        [first, ..] => Ok(*first),
    }
}

/// An option of `req` is `d`'s choice by its key (alike, or the fields an
/// older key has): never by its recorded index alone.
fn offered(e: &Engine, req: &DecisionRequest, d: &Recorded) -> bool {
    req.options.iter().any(|c| {
        let now = describe::key(e, req, c, &EngineNames);
        now == d.choice || covers(&d.choice, &now)
    })
}

/// Every field `recorded` sets, `now` sets alike.
fn covers(recorded: &ChoiceKey, now: &ChoiceKey) -> bool {
    fn same<T: PartialEq>(r: &Option<T>, n: &Option<T>) -> bool {
        r.is_none() || r == n
    }
    let (r, n) = (recorded, now);
    r.kind == n.kind
        && same(&r.card, &n.card)
        && same(&r.actor, &n.actor)
        && same(&r.minion, &n.minion)
        && same(&r.target, &n.target)
        && same(&r.action, &n.action)
        && same(&r.mode, &n.mode)
        && same(&r.amount, &n.amount)
        && same(&r.favor, &n.favor)
        && same(&r.blood, &n.blood)
        && same(&r.zone, &n.zone)
        && same(&r.value, &n.value)
        && same(&r.ability, &n.ability)
        && same(&r.slot, &n.slot)
}

/// A decision read back: what was offered and chosen, told.
#[derive(Clone, Debug)]
pub struct Read {
    pub decision: u64,
    pub seat: Seat,
    pub turn: u32,
    pub window: Window,
    /// Each option told, and the KRCG id of the card it names.
    pub options: Vec<String>,
    pub cards: Vec<Option<u32>>,
    /// What happened since the previous decision, told.
    pub before: Vec<String>,
    /// The record's option (`None` where the record ends or stops).
    pub chosen: Option<usize>,
    /// The record's entry it took (its index in `entries`): not the n-th
    /// decision entry, Passes read past and undos taken back between.
    pub entry: Option<usize>,
    /// True when `Choice::Pass` was auto-imputed on an optional window absent
    /// at the record's version (excluded from BC imitation loss).
    pub imputed: bool,
}

/// Speculatively checks if passing this optional window (up to
/// `MAX_IMPUTE_PASSES` consecutive passes) reaches the exact next recorded
/// `(seat, window, ChoiceKey, digest)`.
fn impute_pass(e: &Engine, req: &DecisionRequest, d: &Recorded) -> Option<usize> {
    if d.choice.kind == zvtes_api::ids::OptionKind::Unknown {
        return None;
    }
    let want_window = d.window?;
    let want_digest = d.digest.as_deref()?;
    let pass = req.options.iter().position(|o| *o == Choice::Pass)?;
    let mut sim = e.clone();
    sim.notes = None;
    sim.short_declines = None;
    sim.elided_passes = None;
    sim.choose(pass);
    for _ in 0..MAX_IMPUTE_PASSES {
        let game::Step::Decision(next_req) = sim.run() else {
            return None;
        };
        if next_req.seat.0 == d.seat
            && window_matches(want_window, crate::ids::window(next_req.window))
            && crate::digest::digest(&sim) == want_digest
            && offered(&sim, &next_req, d)
        {
            return Some(pass);
        }
        let next_pass = next_req.options.iter().position(|o| *o == Choice::Pass)?;
        sim.choose(next_pass);
    }
    None
}

/// What reading a record comes to next.
pub enum Step {
    /// A decision: the engine stands at it (`Replayer::engine`,
    /// `request`) until `take` answers it.
    Decision(Read),
    /// The game's end: victory points in halves, and what led to it.
    Over {
        vp_halves: Vec<u32>,
        before: Vec<String>,
    },
    /// The record stops reading here (the decision is the last `Read`).
    Stopped { why: String, last: Read },
}

/// A record read back and told, every card shown: the decisions in turn,
/// the engine at each (for encodings).
pub struct Replayer {
    replay: Replay,
    next: usize,
    /// `Reader::declines`, `elided`, `round` and `deferred`, kept between
    /// steps.
    declines: usize,
    elided: usize,
    elided_futile: Vec<zvtes::ids::SeatId>,
    round: Option<Vec<Reasked>>,
    deferred: Vec<usize>,
    session: Session,
    viewer: Viewer,
    dealt: Decks,
    known: zvtes_text::Names<'static>,
    pending: Option<usize>,
    last_resync_turn: u32,
    silent: bool,
}

impl Replayer {
    pub fn new(record: &GameRecord) -> Result<Replayer, String> {
        Self::new_inner(record, false)
    }

    /// Silent replayer for ML loading (`winner_only` BC): advances the engine
    /// identically without building narration or `OptionView`s.
    pub fn new_silent(record: &GameRecord) -> Result<Replayer, String> {
        Self::new_inner(record, true)
    }

    fn new_inner(record: &GameRecord, silent: bool) -> Result<Replayer, String> {
        let replay = Replay::new(record)?;
        let agents = (0..replay.seats()).map(|_| None).collect();
        let mut session = if replay.legacy_rng {
            Session::new_legacy(
                replay.seed as u64,
                replay.time_limit,
                replay.decks.clone(),
                agents,
            )
        } else {
            Session::new(replay.seed, replay.time_limit, replay.decks.clone(), agents)
        };
        session.keep_elided_passes();
        if replay.reopens {
            session.keep_short_declines();
        }
        let dealt = Decks::dealt(session.engine());
        let mut viewer = Viewer::new(None);
        let mut known = zvtes_text::Names::new(crate::cards::cards());
        if !silent {
            known.see(&viewer.view(session.engine(), &dealt, &replay.names));
        }
        Ok(Replayer {
            replay,
            next: 0,
            declines: 0,
            elided: 0,
            elided_futile: Vec::new(),
            round: None,
            deferred: Vec::new(),
            session,
            viewer,
            dealt,
            known,
            pending: None,
            last_resync_turn: 0,
            silent,
        })
    }

    /// After [`Step::Stopped`], attempt to jump to the next Turn `T+1`
    /// Unlock-boundary `Entry::Checkpoint` so downstream decisions remain
    /// usable for training/evaluation.
    pub fn resync(&mut self) -> Option<Resync> {
        let min_turn = self.session.engine().state.turn.max(self.last_resync_turn);
        for cp in &self.replay.checkpoints {
            if cp.turn <= min_turn {
                continue;
            }
            let Some(next_idx) = self
                .replay
                .decisions
                .iter()
                .position(|d| d.decision >= cp.decision)
            else {
                continue;
            };
            let Ok(snap) = crate::checkpoint::decode(&cp.state) else {
                continue;
            };
            if !snap.is_valid_for(self.replay.seats()) {
                continue;
            }
            let mut engine = Engine::from_snapshot(snap);
            engine.elided_passes = Some(Vec::new());
            if self.replay.reopens {
                engine.short_declines = Some(Vec::new());
            }
            let agents = (0..self.replay.seats()).map(|_| None).collect();
            self.session = Session::from_engine(
                self.replay.seed,
                self.replay.time_limit,
                self.replay.decks.clone(),
                agents,
                engine,
                self.dealt.clone(),
            );
            self.viewer = Viewer::new(None);
            self.known = zvtes_text::Names::new(crate::cards::cards());
            if !self.silent {
                self.known.see(&self.viewer.view(
                    self.session.engine(),
                    &self.dealt,
                    &self.replay.names,
                ));
            }
            self.next = next_idx;
            self.declines = 0;
            self.elided = 0;
            self.elided_futile.clear();
            self.round = None;
            self.deferred.clear();
            self.pending = None;
            self.last_resync_turn = cp.turn;
            return Some(Resync {
                turn: cp.turn,
                decision: cp.decision,
            });
        }
        None
    }

    /// The record's decisions read so far, the passes read past included
    /// (`Reader::next`).
    pub fn position(&self) -> usize {
        self.next
    }

    pub fn names(&self) -> &[String] {
        &self.replay.names
    }

    pub fn humans(&self) -> &[Seat] {
        &self.replay.humans
    }

    pub fn engine(&self) -> &Engine {
        self.session.engine()
    }

    pub fn request(&self) -> Option<&DecisionRequest> {
        self.session.request()
    }

    /// The table seen whole, and what happened since, told.
    fn told(&mut self) -> Vec<String> {
        let told = self.session.take_told();
        if self.silent {
            return Vec::new();
        }
        let e = self.session.engine();
        let (v, named) = self.viewer.tell(e, &self.dealt, &self.replay.names, told);
        let mut before = Vec::new();
        for (t, kind) in named {
            let Some(kind) = kind else {
                continue;
            };
            self.known.hear(&kind);
            if t.told {
                before.extend(zvtes_text::event(&kind, &self.known));
            }
        }
        self.known.see(&v);
        before
    }

    /// The next decision (answer it with `take`), or the end.
    pub fn step(&mut self) -> Step {
        let shown = loop {
            let shown = match self.session.advance() {
                Next::Over => {
                    // Game ended before a final rider order (LSJ 20080106) or
                    // a pre-ANK 20220210 trailing post-game Pass: read past it.
                    let rest = self.replay.decisions.get(self.next..).unwrap_or_default();
                    if rest.iter().all(|d| {
                        matches!(
                            d.choice.kind,
                            zvtes_api::ids::OptionKind::ResolveRider
                                | zvtes_api::ids::OptionKind::Pass
                        )
                    }) {
                        self.next += rest.len();
                    }
                    let before = self.told();
                    let vp_halves = self.session.over().unwrap_or_default().to_vec();
                    return Step::Over { vp_halves, before };
                }
                Next::Ask { shown, .. } => shown,
                Next::Take { .. } => unreachable!("every seat is read from the record"),
            };
            let req = self.session.request().expect("asked");
            match self.replay.elided_at(self.session.engine(), req, self.next) {
                Some(pass) => {
                    if self.replay.elides && self.session.engine().futile_blocks(req) {
                        self.elided_futile.push(req.seat);
                    }
                    self.session.take(pass, Taken::Passed);
                }
                None => break shown,
            }
        };
        let before = self.told();
        let req = self.session.request().expect("asked").clone();
        let e = self.session.engine();
        let window = crate::ids::window(req.window);
        let (options, cards) = if self.silent {
            (Vec::new(), Vec::new())
        } else {
            let names = &self.viewer.numbering;
            let views: Vec<OptionView> = shown
                .iter()
                .map(|&i| {
                    let c = &req.options[i];
                    OptionView {
                        index: i as u32,
                        key: describe::key(e, &req, c, names),
                        effects: describe::effects(e, &req, c, names),
                        abilities: describe::abilities(e, c),
                        apart: describe::ability_apart(e, c),
                        user: describe::ability_user(e, &req, c, names),
                        low_impact: false,
                        count: describe::option_count(e, &req, c),
                        text: None,
                    }
                })
                .collect();
            let purpose = e.interrupt().map(|i| crate::ids::purpose(&i));
            let about = describe::about(e, &req, names);
            let options = views
                .iter()
                .map(|o| {
                    zvtes_text::option(
                        o,
                        window,
                        purpose,
                        about.as_ref(),
                        req.seat.0,
                        &views,
                        &self.known,
                    )
                    .unwrap_or_default()
                })
                .collect();
            let cards = views
                .iter()
                .map(|o| o.key.card.as_ref().and_then(|c| c.id))
                .collect();
            (options, cards)
        };
        let mut read = Read {
            decision: self.session.decision(),
            seat: req.seat.0,
            turn: e.state.turn,
            window,
            options,
            cards,
            before,
            chosen: None,
            entry: None,
            imputed: false,
        };
        let mut reader = Reader {
            replay: &self.replay,
            next: self.next,
            declines: self.declines,
            elided: self.elided,
            elided_futile: std::mem::take(&mut self.elided_futile),
            round: self.round.clone(),
            deferred: self.deferred.clone(),
            taken: 0,
        };
        match reader.next_step(e, &req) {
            None => Step::Decision(read),
            Some(Err(why)) => Step::Stopped { why, last: read },
            Some(Ok(p)) => {
                self.next = reader.next;
                self.declines = reader.declines;
                self.elided = reader.elided;
                self.elided_futile = reader.elided_futile;
                self.round = reader.round;
                self.deferred = reader.deferred;
                self.pending = Some(p.option);
                read.chosen = Some(p.option);
                read.imputed = p.imputed;
                read.entry = p.taken.map(|k| self.replay.decisions[k].entry);
                Step::Decision(read)
            }
        }
    }

    /// Answer the decision `step` read with the record's option.
    pub fn take(&mut self) {
        if let Some(i) = self.pending.take() {
            self.session.take(i, Taken::Bot);
        }
    }
}

/// Pass for a combat ordered window asked of a non-combatant in
/// pre-2.15.0 records (only interrupts and damage-prevention polls were
/// asked then).
fn unasked(then: Then, e: &Engine, req: &DecisionRequest) -> Option<usize> {
    use zvtes::decision::WindowLabel as W;
    let ordered = matches!(
        req.window,
        W::CombatBeforeRange
            | W::CombatDetermineRange
            | W::CombatBeforeStrikes
            | W::CombatBeforeResolution
            | W::CombatAdditionalStrikes
            | W::CombatPress
            | W::CombatEndOfRound
    );
    let outside = e.combat().is_some_and(|c| c.side_of(req.seat).is_none());
    (then.before_combat_poll && ordered && outside)
        .then(|| req.options.iter().position(|o| *o == Choice::Pass))
        .flatten()
}

/// Whether the protocol version `v` ("1.8.0") is before `major.minor`.
fn before(v: &str, (major, minor): (u32, u32)) -> bool {
    let mut parts = v.split('.').map(|p| p.parse::<u32>().unwrap_or(0));
    let (a, b) = (parts.next().unwrap_or(0), parts.next().unwrap_or(0));
    (a, b) < (major, minor)
}

#[cfg(test)]
mod covering {
    use zvtes_api::ids::{ActionKind, OptionKind};
    use zvtes_api::option::ChoiceKey;
    use zvtes_api::view::Target;

    fn bleed(actor: u32, target: Option<Target>) -> ChoiceKey {
        ChoiceKey {
            kind: OptionKind::TakeAction,
            card: None,
            actor: Some(actor),
            minion: None,
            target,
            action: Some(ActionKind::Bleed),
            mode: None,
            amount: None,
            favor: None,
            blood: None,
            zone: None,
            value: None,
            ability: None,
            slot: None,
        }
    }

    /// A key recorded before a bleed named its seat reads as the bleed
    /// it was, not as another minion's.
    #[test]
    fn a_key_recorded_with_fewer_fields_covers_the_option_now() {
        let now = bleed(7, Some(Target::Seat { seat: 1 }));
        assert!(super::covers(&bleed(7, None), &now));
        assert!(!super::covers(&bleed(8, None), &now));
        assert!(!super::covers(
            &bleed(7, Some(Target::Seat { seat: 2 })),
            &now
        ));
    }
}

#[cfg(test)]
mod then {
    use super::*;
    use zvtes::game::Step;
    use zvtes::ids::SeatId;
    use zvtes::state::find_card;

    /// A record from before 2.15.0 passes unread a combat window asked of a
    /// Methuselah outside the combat (spec §2.1.1): seat 2's Maman Boumba,
    /// polled in seat 0's and seat 1's combat.
    #[test]
    fn an_older_record_passes_a_non_combatants_combat_window() {
        let mut e = Engine::bare(3);
        e.state.turn = 4;
        let a = e.add_minion(SeatId(0), find_card("Abraham DuSable"), 4, false);
        e.add_minion(SeatId(0), find_card("Abraham Mellon"), 4, false);
        let z = e.add_minion(SeatId(1), find_card("Abaddon"), 4, false);
        e.add_minion(SeatId(1), find_card("Alexa Draper"), 4, false);
        e.add_minion(SeatId(2), find_card("Maman Boumba"), 4, false);
        let bleed = Choice::TakeAction {
            minion: a,
            action: zvtes::decision::ActionKind::Bleed,
            target: None,
        };
        let block = Choice::DeclareBlock { minion: z };
        let req = loop {
            let Step::Decision(req) = e.run() else {
                panic!("a decision");
            };
            if req.seat == SeatId(2)
                && req.window == zvtes::decision::WindowLabel::CombatBeforeRange
            {
                break req;
            }
            let i = [bleed, block]
                .iter()
                .find_map(|w| req.options.iter().position(|o| o == w))
                .unwrap_or(0);
            e.choose(i);
        };
        let pass = req.options.iter().position(|o| *o == Choice::Pass);
        assert_eq!(unasked(Then::of("2.14.0"), &e, &req), pass);
        assert_eq!(unasked(Then::of("2.15.0"), &e, &req), None);
    }
}
