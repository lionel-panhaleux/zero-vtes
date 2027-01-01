//! Live games: each on its own thread (the engine is CPU-bound and its
//! bots are not `Send`), reached by a channel; the record streamed to the
//! store as the game goes.

use std::collections::HashMap;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{self, RecvTimeoutError};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use tokio::sync::{
    broadcast,
    mpsc::{UnboundedReceiver, UnboundedSender},
    oneshot, watch, Notify,
};
use zvtes_api::message::{CreatedGame, Message, SeatClaim, SpecError};
use zvtes_api::record::{Entry, GameRecord};
use zvtes_api::{Command, GameSpec, In, Out, Seat};
use zvtes_host::{Game, Recipient, SystemClock};
use zvtes_policy::profiles::{Profiles, Served};

use crate::store::{Put, Store, StoredTokens};

/// Sized to match the host's 4,096-frame `after` buffer so streaming one
/// frame per bot step never lags a spectator during long bursts.
const SPECTATOR_BROADCAST_CAP: usize = 4096;

/// A request to a game's thread.
pub enum Job {
    /// Atomically attaches a WebSocket's ordered push channel on the game
    /// thread and handles its `Join` command.
    Join {
        seat: Seat,
        mine: u64,
        push: UnboundedSender<Vec<Out>>,
        input: In,
    },
    /// Detaches a closing WebSocket if no newer socket has replaced it, and
    /// emits a seat disconnect presence notification.
    Disconnect {
        seat: Seat,
        mine: u64,
    },
    /// Handles a seat command. When `reply` is `None`, all outputs (including
    /// `seat`'s) go through each seat's single ordered push channel.
    Command {
        seat: Seat,
        input: In,
        reply: Option<oneshot::Sender<Vec<Out>>>,
    },
    SpectatorJoin {
        after: Option<u64>,
        reply: oneshot::Sender<Vec<Out>>,
    },
    Record(oneshot::Sender<GameRecord>),
}

/// Seat connection handle returned when a claimed token joins over WebSocket.
pub struct SeatConn {
    pub seat: Seat,
    pub mine: u64,
    pub joins: watch::Receiver<u64>,
    pub push_tx: UnboundedSender<Vec<Out>>,
    pub push_rx: UnboundedReceiver<Vec<Out>>,
}

/// Failure redeeming a seat's one-time claim code.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ClaimError {
    Invalid,
    AlreadyClaimed,
}

/// Auth and live WebSocket state for one interactive seat (`human` or
/// `external_agent`).
pub struct SeatSlot {
    /// One-time claim code SHA-256 (`None` on resumed games).
    claim_hash: Option<String>,
    /// Claimed seat token SHA-256 (`None` until `POST /games/{id}/claim`).
    token_hash: Option<String>,
    /// The seat's joins, counted: the connection holding the latest plays
    /// the seat, an older one is closed (docs/protocol.md §2).
    joins: watch::Sender<u64>,
    /// Active WebSocket push sink keyed by join generation so an old socket
    /// closing never detaches its replacement.
    push: Option<(u64, UnboundedSender<Vec<Out>>)>,
}

impl SeatSlot {
    fn unclaimed(claim_hash: String) -> Self {
        Self {
            claim_hash: Some(claim_hash),
            token_hash: None,
            joins: watch::channel(0).0,
            push: None,
        }
    }

    fn resumed(token_hash: Option<String>) -> Self {
        Self {
            claim_hash: None,
            token_hash,
            joins: watch::channel(0).0,
            push: None,
        }
    }
}

pub struct Handle {
    pub seats: Arc<Mutex<HashMap<Seat, SeatSlot>>>,
    pub spectator_hash: Option<String>,
    pub spectator_delay: Duration,
    /// Broadcast channel for live public spectator frames `(created_at, outs)`.
    pub spectator_tx: broadcast::Sender<(Instant, Vec<Out>)>,
    pub jobs: mpsc::Sender<Job>,
    /// Over: kept for a rejoin or its record, no longer counted live.
    pub over: Arc<AtomicBool>,
}

impl Handle {
    /// Atomically redeems a one-time claim code for a private seat token.
    pub fn claim(
        &self,
        game_id: &str,
        claim_code: &str,
        store: &UnboundedSender<Put>,
    ) -> Result<(Seat, String), ClaimError> {
        let h = crate::store::hash(claim_code);
        let mut seats = self.seats.lock().unwrap();
        let Some((&seat, slot)) = seats
            .iter_mut()
            .find(|(_, s)| s.claim_hash.as_deref() == Some(h.as_str()))
        else {
            return Err(ClaimError::Invalid);
        };
        if slot.token_hash.is_some() {
            return Err(ClaimError::AlreadyClaimed);
        }
        let token = random_hex::<16>();
        let token_hash = crate::store::hash(&token);
        slot.token_hash = Some(token_hash.clone());
        let _ = store.send(Put::Token {
            game: game_id.to_string(),
            seat: Some(seat),
            token_hash,
        });
        Ok((seat, token))
    }

    /// Authenticates a claimed seat token for WebSocket play, replacing any
    /// previous socket on that seat. The returned `push_tx` is attached on the
    /// game thread via `Job::Join` so no live push precedes `Joined` or
    /// duplicates `after` catch-up.
    pub fn join_seat(&self, token_hash: &str) -> Option<SeatConn> {
        let mut seats = self.seats.lock().unwrap();
        let (&seat, slot) = seats
            .iter_mut()
            .find(|(_, s)| s.token_hash.as_deref() == Some(token_hash))?;
        let mut mine = 0;
        slot.joins.send_modify(|n| {
            *n += 1;
            mine = *n;
        });
        let (push_tx, push_rx) = tokio::sync::mpsc::unbounded_channel();
        Some(SeatConn {
            seat,
            mine,
            joins: slot.joins.subscribe(),
            push_tx,
            push_rx,
        })
    }

    /// Detaches a closing WebSocket's push channel if no newer socket has
    /// replaced it, and notifies the game thread to emit disconnect presence.
    pub fn detach_seat(&self, seat: Seat, mine: u64) {
        let should_notify = {
            let mut seats = self.seats.lock().unwrap();
            match seats.get_mut(&seat) {
                Some(slot) => {
                    if slot.push.as_ref().is_some_and(|(g, _)| *g == mine) {
                        slot.push = None;
                    }
                    *slot.joins.borrow() == mine
                }
                None => false,
            }
        };
        if should_notify {
            let _ = self.jobs.send(Job::Disconnect { seat, mine });
        }
    }

    pub fn is_spectator(&self, token_hash: &str) -> bool {
        self.spectator_hash.as_deref() == Some(token_hash)
    }

    /// Whether `token_hash` belongs to any claimed seat or the spectator token.
    pub fn authorize_record(&self, token_hash: &str) -> bool {
        if self.is_spectator(token_hash) {
            return true;
        }
        let seats = self.seats.lock().unwrap();
        seats
            .values()
            .any(|s| s.token_hash.as_deref() == Some(token_hash))
    }
}

#[derive(Default)]
struct Registry {
    map: HashMap<String, Arc<Handle>>,
    draining: bool,
    starting: usize,
}

#[derive(Clone, Default)]
pub struct Games {
    inner: Arc<Mutex<Registry>>,
    notify: Arc<Notify>,
    id_prefix: Option<Arc<str>>,
}

/// Counts an in-flight `start()` so `drain()` cannot race with a new game
/// being spawned before it enters the registry.
pub struct StartGuard(Games);

impl Drop for StartGuard {
    fn drop(&mut self) {
        let mut reg = self.0.inner.lock().unwrap();
        reg.starting = reg.starting.saturating_sub(1);
        drop(reg);
        self.0.notify.notify_waiters();
    }
}

impl Games {
    pub fn new(id_prefix: Option<String>) -> Self {
        Self {
            inner: Arc::new(Mutex::new(Registry::default())),
            notify: Arc::new(Notify::new()),
            id_prefix: id_prefix.filter(|p| !p.is_empty()).map(Arc::from),
        }
    }

    pub fn id_prefix(&self) -> Option<&str> {
        self.id_prefix.as_deref()
    }

    pub fn owns_game(&self, id: &str, stored_slot: Option<&str>) -> bool {
        match stored_slot {
            Some(owner) => self.id_prefix.as_deref() == Some(owner),
            None => self.id_prefix.as_deref().is_none_or(|p| id.starts_with(p)),
        }
    }

    pub fn get(&self, id: &str) -> Option<Arc<Handle>> {
        self.inner.lock().unwrap().map.get(id).cloned()
    }

    /// Games under way (an ended game waiting out its idle time is not).
    pub fn live(&self) -> usize {
        let reg = self.inner.lock().unwrap();
        reg.map
            .values()
            .filter(|h| !h.over.load(Ordering::SeqCst))
            .count()
            + reg.starting
    }

    /// Reserves a start slot unless this server is draining.
    pub fn begin_start(&self) -> Option<StartGuard> {
        let mut reg = self.inner.lock().unwrap();
        if reg.draining {
            return None;
        }
        reg.starting += 1;
        Some(StartGuard(self.clone()))
    }

    pub fn is_draining(&self) -> bool {
        self.inner.lock().unwrap().draining
    }

    /// Refuses new games and returns the current live + starting count.
    pub fn drain(&self) -> usize {
        let live = {
            let mut reg = self.inner.lock().unwrap();
            reg.draining = true;
            reg.map
                .values()
                .filter(|h| !h.over.load(Ordering::SeqCst))
                .count()
                + reg.starting
        };
        self.notify.notify_waiters();
        live
    }

    pub fn is_drained(&self) -> bool {
        let reg = self.inner.lock().unwrap();
        reg.draining && reg.starting == 0 && reg.map.values().all(|h| h.over.load(Ordering::SeqCst))
    }

    pub async fn wait_drained(&self) {
        loop {
            let notified = self.notify.notified();
            if self.is_drained() {
                return;
            }
            notified.await;
        }
    }

    fn mark_over(&self, over: &AtomicBool, is_over: bool) {
        if over.swap(is_over, Ordering::SeqCst) != is_over && is_over {
            self.notify.notify_waiters();
        }
    }

    fn insert(&self, id: String, h: Handle) {
        self.inner.lock().unwrap().map.insert(id, Arc::new(h));
        self.notify.notify_waiters();
    }

    fn remove(&self, id: &str) {
        self.inner.lock().unwrap().map.remove(id);
        self.notify.notify_waiters();
    }
}

/// Starts a game on its thread; returns its id, one-time seat claims, and
/// public spectator token once dealt.
pub async fn start(
    games: &Games,
    spec: GameSpec,
    dealt: Vec<Option<String>>,
    policy: Option<Arc<Served>>,
    store: UnboundedSender<Put>,
    idle: Duration,
) -> Result<CreatedGame, SpecError> {
    let id = match games.id_prefix() {
        Some(prefix) => format!("{prefix}{}", random_hex::<8>()),
        None => random_hex::<8>(),
    };
    let spectator_token = random_hex::<16>();
    let spectator_hash = crate::store::hash(&spectator_token);
    let spectator_delay = Duration::from_secs(spec.spectator_delay.unwrap_or(0) as u64);
    let (ready_tx, ready_rx) = oneshot::channel();
    let (jobs_tx, jobs_rx) = mpsc::channel::<Job>();
    let seats = Arc::new(Mutex::new(HashMap::new()));
    let (spectator_tx, _) = broadcast::channel(SPECTATOR_BROADCAST_CAP);
    let thread_id = id.clone();
    let registry = games.clone();
    let over = Arc::new(AtomicBool::new(false));
    let thread_over = over.clone();
    let thread_seats = seats.clone();
    let thread_spectator_tx = spectator_tx.clone();
    let store_spectator_hash = spectator_hash.clone();
    std::thread::Builder::new()
        .name(format!("game-{id}"))
        .spawn(move || {
            let bots = Profiles(policy);
            let mut game = match Game::new(thread_id.clone(), spec, &bots, Box::new(SystemClock)) {
                Ok(g) => g,
                Err(e) => {
                    let _ = ready_tx.send(Err(e));
                    return;
                }
            };
            let _ = store.send(Put::Start {
                game: thread_id.clone(),
                slot: registry.id_prefix().map(str::to_string),
                token_hash: store_spectator_hash.clone(),
                record: GameRecord {
                    entries: vec![],
                    ..game.record().clone()
                },
            });
            let _ = store.send(Put::Token {
                game: thread_id.clone(),
                seat: None,
                token_hash: store_spectator_hash,
            });
            let _ = ready_tx.send(Ok(game.interactive().to_vec()));
            run(
                &mut game,
                &jobs_rx,
                &store,
                idle,
                &registry,
                &thread_over,
                &thread_seats,
                &thread_spectator_tx,
                0,
            );
            registry.remove(&thread_id);
        })
        .expect("a game thread");
    let interactive = ready_rx.await.expect("the game thread answers")?;
    let mut claims = Vec::with_capacity(interactive.len());
    {
        let mut map = seats.lock().unwrap();
        for seat in interactive {
            let claim = random_hex::<16>();
            map.insert(seat, SeatSlot::unclaimed(crate::store::hash(&claim)));
            claims.push(SeatClaim { seat, claim });
        }
    }
    games.insert(
        id.clone(),
        Handle {
            seats,
            spectator_hash: Some(spectator_hash),
            spectator_delay,
            spectator_tx,
            jobs: jobs_tx,
            over,
        },
    );
    Ok(CreatedGame {
        game: id,
        seats: claims,
        spectator_token,
        dealt,
    })
}

/// A game left going by a previous process, resumed on its thread from
/// its record (`Game::resume`), with its persisted seat and spectator token
/// hashes restored.
pub async fn resume(
    games: &Games,
    id: String,
    record: GameRecord,
    tokens: StoredTokens,
    policy: Option<Arc<Served>>,
    store: UnboundedSender<Put>,
    idle: Duration,
) -> Result<(), String> {
    let spectator_delay = Duration::from_secs(record.spec.spectator_delay.unwrap_or(0) as u64);
    let (ready_tx, ready_rx) = oneshot::channel();
    let (jobs_tx, jobs_rx) = mpsc::channel::<Job>();
    let seats = Arc::new(Mutex::new(HashMap::new()));
    let (spectator_tx, _) = broadcast::channel(SPECTATOR_BROADCAST_CAP);
    let thread_id = id.clone();
    let registry = games.clone();
    let over = Arc::new(AtomicBool::new(false));
    let thread_over = over.clone();
    let thread_seats = seats.clone();
    let thread_spectator_tx = spectator_tx.clone();
    std::thread::Builder::new()
        .name(format!("game-{id}"))
        .spawn(move || {
            let bots = Profiles(policy);
            // A panic in the replay ends this game, not the server's start.
            let resumed = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
                Game::resume(thread_id.clone(), &record, &bots, Box::new(SystemClock))
            }));
            let mut game = match resumed {
                Ok(Ok(g)) => g,
                Ok(Err(e)) => {
                    let _ = ready_tx.send(Err(e));
                    return;
                }
                Err(_) => {
                    let _ = ready_tx.send(Err("the replay panicked".into()));
                    return;
                }
            };
            // Queue `Reopen` before `ready_tx` and `run()` so FIFO ordering
            // places it strictly after any prior `End` and before new writes.
            if record.result.is_some() && !game.is_over() {
                let _ = store.send(Put::Reopen {
                    game: thread_id.clone(),
                    slot: registry.id_prefix().map(str::to_string),
                });
            }
            let _ = ready_tx.send(Ok(game.interactive().to_vec()));
            let flushed = record.entries.len();
            run(
                &mut game,
                &jobs_rx,
                &store,
                idle,
                &registry,
                &thread_over,
                &thread_seats,
                &thread_spectator_tx,
                flushed,
            );
            registry.remove(&thread_id);
        })
        .expect("a game thread");
    let interactive = ready_rx
        .await
        .map_err(|_| "the game thread ended".to_string())??;
    let legacy_single =
        tokens.seats.is_empty() && tokens.spectator.is_none() && interactive.len() == 1;
    let spectator_hash = if legacy_single {
        None
    } else {
        tokens.spectator.or(Some(tokens.legacy.clone()))
    };
    {
        let mut map = seats.lock().unwrap();
        for seat in interactive {
            let hash = if legacy_single {
                Some(tokens.legacy.clone())
            } else {
                tokens.seats.get(&seat).cloned()
            };
            map.insert(seat, SeatSlot::resumed(hash));
        }
    }
    games.insert(
        id,
        Handle {
            seats,
            spectator_hash,
            spectator_delay,
            spectator_tx,
            jobs: jobs_tx,
            over,
        },
    );
    Ok(())
}

/// The games a previous process left going: each its idle time has not
/// run out on resumed from its record (`Game::resume`), the others ended
/// `server_restart`, as one that cannot be resumed (a rules change, its
/// bots no longer served). How many resumed, how many ended, and why some
/// could not be ended.
pub async fn restore(
    games: &Games,
    store: &Store,
    policy: Option<Arc<Served>>,
    put: UnboundedSender<Put>,
    idle: Duration,
) -> (usize, usize, Vec<String>) {
    let going = match store.going().await {
        Ok(g) => g,
        Err(e) => return (0, 0, vec![e]),
    };
    let now = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .expect("after 1970")
        .as_millis() as u64;
    // Each resumed on its own thread at once, all awaited before the
    // server takes connections.
    let mut tasks = tokio::task::JoinSet::new();
    let mut ending = Vec::new();
    for (game, seats, stored_slot) in going {
        // Blue-green slots share Postgres: only restore or end games whose
        // stored owning slot (or legacy ID prefix) belongs to this slot.
        if !games.owns_game(&game, stored_slot.as_deref()) {
            continue;
        }
        let record = store.record(&game, None).await;
        let tokens = store.tokens(&game).await;
        let (Some(record), Some(tokens)) = (record, tokens) else {
            ending.push((game, seats));
            continue;
        };
        let last = record.started + record.entries.iter().map(entry_at).max().unwrap_or(0);
        if now.saturating_sub(last) >= idle.as_millis() as u64 {
            ending.push((game, seats));
            continue;
        }
        let (games, policy, put) = (games.clone(), policy.clone(), put.clone());
        tasks.spawn(async move {
            let done = resume(&games, game.clone(), record, tokens, policy, put, idle).await;
            (game, seats, done)
        });
    }
    let mut resumed = 0;
    while let Some(joined) = tasks.join_next().await {
        let (game, seats, done) = joined.expect("a resume task");
        match done {
            Ok(()) => resumed += 1,
            Err(e) => {
                eprintln!("restart: {game} not resumed: {e}");
                ending.push((game, seats));
            }
        }
    }
    let (mut ended, mut failed) = (0, Vec::new());
    for (game, seats) in ending {
        match store.end_lost_game(&game, seats).await {
            Ok(()) => ended += 1,
            Err(e) => failed.push(format!("{game}: {e}")),
        }
    }
    (resumed, ended, failed)
}

/// When an entry was written, in milliseconds since its game started.
fn entry_at(e: &Entry) -> u64 {
    match e {
        Entry::Decision { at, .. }
        | Entry::Undo { at, .. }
        | Entry::Settings { at, .. }
        | Entry::Refused { at, .. }
        | Entry::Feedback { at, .. } => *at,
        Entry::Checkpoint { .. } | Entry::Unknown => 0,
    }
}

fn deliver(
    delivery: zvtes_host::Delivery,
    seats: &Mutex<HashMap<Seat, SeatSlot>>,
    spectator_tx: &broadcast::Sender<(Instant, Vec<Out>)>,
) {
    let now = Instant::now();
    for (recipient, outs) in delivery {
        if outs.is_empty() {
            continue;
        }
        match recipient {
            Recipient::Seat(seat) => {
                let guard = seats.lock().unwrap();
                if let Some(slot) = guard.get(&seat) {
                    if let Some((_, tx)) = slot.push.as_ref() {
                        let _ = tx.send(outs);
                    }
                }
            }
            Recipient::Spectator => {
                let _ = spectator_tx.send((now, outs));
            }
        }
    }
}

/// Serves a game's jobs until it is idle too long; then it pauses
/// (`idle_timeout` if not over) and the thread exits. `flushed`: the record's
/// entries already stored.
#[allow(clippy::too_many_arguments)]
fn run(
    game: &mut Game,
    jobs: &mpsc::Receiver<Job>,
    store: &UnboundedSender<Put>,
    idle: Duration,
    registry: &Games,
    over: &AtomicBool,
    seats: &Mutex<HashMap<Seat, SeatSlot>>,
    spectator_tx: &broadcast::Sender<(Instant, Vec<Out>)>,
    mut flushed: usize,
) {
    let mut ended = false;
    // A resumed game its replay ended: stored ended at once.
    flush(game, store, registry, &mut flushed, &mut ended);
    registry.mark_over(over, game.is_over());
    loop {
        match jobs.recv_timeout(idle) {
            Ok(Job::Join {
                seat,
                mine,
                push,
                input,
            }) => {
                let attached = {
                    let mut guard = seats.lock().unwrap();
                    match guard.get_mut(&seat) {
                        Some(slot) if *slot.joins.borrow() == mine => {
                            slot.push = Some((mine, push));
                            true
                        }
                        _ => false,
                    }
                };
                if attached {
                    game.handle_streaming(seat, input, |delivery| {
                        deliver(delivery, seats, spectator_tx);
                    });
                }
            }
            Ok(Job::Disconnect { seat, mine }) => {
                let is_latest = {
                    let mut guard = seats.lock().unwrap();
                    match guard.get_mut(&seat) {
                        Some(slot) if *slot.joins.borrow() == mine => {
                            if slot.push.as_ref().is_some_and(|(g, _)| *g == mine) {
                                slot.push = None;
                            }
                            true
                        }
                        _ => false,
                    }
                };
                if is_latest {
                    let delivery = game.disconnect(seat);
                    deliver(delivery, seats, spectator_tx);
                }
            }
            Ok(Job::Command { seat, input, reply }) => {
                let is_feedback = matches!(input.command, Command::Feedback { .. });
                let mut minted: Option<(u64, String)> = None;
                let stamp = |outs: &mut [Out], minted: &mut Option<(u64, String)>| {
                    if !is_feedback {
                        return;
                    }
                    for out in outs.iter_mut() {
                        if let Message::Noted { receipt, .. } = &mut out.message {
                            if receipt.is_none() {
                                let tok = random_hex::<16>();
                                *receipt = Some(tok.clone());
                                *minted = Some((out.seq, tok));
                            }
                        }
                    }
                };
                if let Some(reply) = reply {
                    let mut mine = Vec::new();
                    game.handle_streaming(seat, input, |mut delivery| {
                        if let Some(mut outs) = delivery.remove(&Recipient::Seat(seat)) {
                            stamp(&mut outs, &mut minted);
                            mine.extend(outs);
                        }
                        deliver(delivery, seats, spectator_tx);
                    });
                    let _ = reply.send(mine);
                } else {
                    game.handle_streaming(seat, input, |mut delivery| {
                        if let Some(outs) = delivery.get_mut(&Recipient::Seat(seat)) {
                            stamp(outs, &mut minted);
                        }
                        deliver(delivery, seats, spectator_tx);
                    });
                }
                flush(game, store, registry, &mut flushed, &mut ended);
                if let Some((seq, tok)) = minted {
                    game.attach_feedback_receipt(seat, seq, tok.clone());
                    if let Some(n) = game
                        .record()
                        .entries
                        .iter()
                        .rposition(|e| matches!(e, Entry::Feedback { .. }))
                    {
                        let _ = store.send(Put::FeedbackReceipt {
                            game: game.id().into(),
                            n,
                            receipt_hash: crate::store::hash(&tok),
                        });
                    }
                }
                registry.mark_over(over, game.is_over());
                continue;
            }
            Ok(Job::SpectatorJoin { after, reply }) => {
                let _ = reply.send(game.spectator_join(after));
            }
            Ok(Job::Record(reply)) => {
                let _ = reply.send(game.record().clone());
            }
            Err(RecvTimeoutError::Timeout) | Err(RecvTimeoutError::Disconnected) => {
                let delivery = game.abandon();
                deliver(delivery, seats, spectator_tx);
                flush(game, store, registry, &mut flushed, &mut ended);
                return;
            }
        }
        flush(game, store, registry, &mut flushed, &mut ended);
        registry.mark_over(over, game.is_over());
    }
}

fn flush(
    game: &Game,
    store: &UnboundedSender<Put>,
    registry: &Games,
    flushed: &mut usize,
    ended: &mut bool,
) {
    let r = game.record();
    if !game.is_over() && *ended {
        *ended = false;
        let _ = store.send(Put::Reopen {
            game: game.id().into(),
            slot: registry.id_prefix().map(str::to_string),
        });
    }
    if r.entries.len() > *flushed {
        let _ = store.send(Put::Entries {
            game: game.id().into(),
            from: *flushed,
            entries: r.entries[*flushed..].to_vec(),
        });
        *flushed = r.entries.len();
    }
    if game.is_over() && !*ended {
        *ended = true;
        let _ = store.send(Put::End {
            game: game.id().into(),
            record: GameRecord {
                entries: vec![],
                ..r.clone()
            },
        });
    }
}

/// `N` bytes of the system's randomness.
fn random_bytes<const N: usize>() -> [u8; N] {
    use std::io::Read;
    let mut b = [0u8; N];
    std::fs::File::open("/dev/urandom")
        .and_then(|mut f| f.read_exact(&mut b))
        .expect("random bytes");
    b
}

/// A deal's seed from the system's randomness, 128 bits as 32 lowercase hex
/// digits (protocol 3.0.0).
pub fn random_seed_128() -> String {
    random_hex::<16>()
}

fn random_hex<const N: usize>() -> String {
    random_bytes::<N>()
        .iter()
        .map(|x| format!("{x:02x}"))
        .collect()
}

#[cfg(test)]
mod tests {
    use zvtes_api::message::{Decision, EndReason, Message};
    use zvtes_api::{Command, Player, SeatSpec, Settings};

    use super::*;

    /// The server's seeds are 128-bit lowercase hex strings (protocol 3.0.0):
    /// 32 hex chars, parsing to 128 bits with non-zero high half.
    #[test]
    fn a_seed_is_drawn_from_128_bits() {
        let seeds: Vec<String> = (0..64).map(|_| random_seed_128()).collect();
        assert!(seeds
            .iter()
            .all(|s| s.len() == 32 && zvtes_api::parse_seed(s).is_some()));
        assert!(seeds
            .iter()
            .any(|s| zvtes_api::parse_seed(s).unwrap() > u64::MAX as u128));
    }

    fn spec() -> GameSpec {
        let (_, deck) = zvtes_host::catalog().remove(0);
        GameSpec {
            seed: Some(zvtes_api::format_seed(7)),
            time_limit: None,
            spectator_delay: None,
            client: None,
            bot_pool: None,
            seats: (0..4)
                .map(|i| SeatSpec {
                    name: format!("p{i}"),
                    deck: deck.clone(),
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
        }
    }

    async fn ask(h: &Handle, seat: Seat, command: Command) -> Vec<Out> {
        let (reply, rx) = oneshot::channel();
        h.jobs
            .send(Job::Command {
                seat,
                input: In { id: None, command },
                reply: Some(reply),
            })
            .unwrap();
        rx.await.unwrap()
    }

    fn pending(outs: &[Out]) -> Option<Decision> {
        outs.iter().rev().find_map(|o| match &o.message {
            Message::Decision(d) => Some(d.clone()),
            _ => None,
        })
    }

    // A game never joined pauses at its idle timeout too (docs/protocol.md
    // §2), recorded `idle_timeout`: its seat's leave would be refused, not
    // joined, and the record left going.
    #[tokio::test]
    async fn a_game_never_joined_ends_at_its_idle_timeout() {
        let dir = std::env::temp_dir().join(format!("zvtes-unjoined-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        let store = Store::open(None, dir.clone()).await;
        let (put, rx) = tokio::sync::mpsc::unbounded_channel();
        tokio::spawn(store.clone().run(rx));
        let games = Games::default();
        let created = start(
            &games,
            spec(),
            vec![None; 4],
            None,
            put,
            Duration::from_millis(50),
        )
        .await
        .unwrap();
        let id = created.game;
        let mut ended = None;
        for _ in 0..300 {
            ended = store.record(&id, None).await.filter(|r| r.ended.is_some());
            if ended.is_some() {
                break;
            }
            tokio::time::sleep(Duration::from_millis(10)).await;
        }
        let r = ended.expect("recorded ended");
        assert_eq!(r.result.map(|g| g.reason), Some(EndReason::IdleTimeout));
        assert!(r.entries.is_empty(), "nothing refused: {:?}", r.entries);
        assert!(!store
            .going()
            .await
            .unwrap()
            .iter()
            .any(|(g, _, _)| *g == id));
        let _ = std::fs::remove_dir_all(&dir);
    }

    // A one-time claim succeeds once and refuses a second redeem with
    // AlreadyClaimed (409); a wrong code fails with Invalid (401).
    #[tokio::test]
    async fn a_claim_code_is_redeemed_once() {
        let dir = std::env::temp_dir().join(format!("zvtes-claim-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        let store = Store::open(None, dir.clone()).await;
        let (put, rx) = tokio::sync::mpsc::unbounded_channel();
        tokio::spawn(store.clone().run(rx));
        let games = Games::default();
        let created = start(
            &games,
            spec(),
            vec![None; 4],
            None,
            put.clone(),
            Duration::from_secs(60),
        )
        .await
        .unwrap();
        let h = games.get(&created.game).unwrap();
        assert_eq!(
            h.claim(&created.game, "wrong", &put),
            Err(ClaimError::Invalid)
        );
        let (seat, token) = h
            .claim(&created.game, &created.seats[0].claim, &put)
            .unwrap();
        assert_eq!(seat, created.seats[0].seat);
        assert_eq!(
            h.claim(&created.game, &created.seats[0].claim, &put),
            Err(ClaimError::AlreadyClaimed)
        );
        assert!(h.authorize_record(&crate::store::hash(&token)));
        assert!(h.authorize_record(&crate::store::hash(&created.spectator_token)));
        let _ = std::fs::remove_dir_all(&dir);
    }

    // A server restart resumes a game left going (docs/protocol.md §2): each
    // claimed seat's token joins it again, a fresh start at the decision it
    // was at, the same options, and it plays on; a game past its idle time is
    // ended `server_restart` instead.
    #[tokio::test]
    async fn a_game_left_going_is_resumed_at_its_decision() {
        let dir = std::env::temp_dir().join(format!("zvtes-resume-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        let store = Store::open(None, dir.clone()).await;
        let (put, rx) = tokio::sync::mpsc::unbounded_channel();
        tokio::spawn(store.clone().run(rx));
        let idle = Duration::from_secs(60);
        let games = Games::default();
        let created = start(&games, spec(), vec![None; 4], None, put.clone(), idle)
            .await
            .unwrap();
        let id = created.game;
        let h = games.get(&id).unwrap();
        let (seat, token) = h.claim(&id, &created.seats[0].claim, &put).unwrap();
        let mut outs = ask(
            &h,
            seat,
            Command::Join {
                token: Some(token.clone()),
                after: None,
            },
        )
        .await;
        for _ in 0..12 {
            let d = pending(&outs).expect("a decision");
            outs = ask(
                &h,
                seat,
                Command::Answer {
                    decision: d.decision,
                    option: d.options[0].index,
                    card: None,
                },
            )
            .await;
        }
        let before = pending(&outs).expect("a decision");
        let seq = outs.last().unwrap().seq;
        let (tx, rx) = oneshot::channel();
        h.jobs.send(Job::Record(tx)).unwrap();
        let record = rx.await.unwrap();
        while store.record(&id, None).await.map_or(0, |r| r.entries.len()) < record.entries.len() {
            tokio::time::sleep(Duration::from_millis(10)).await;
        }
        let stale = GameRecord {
            started: record.started - 2 * idle.as_millis() as u64,
            entries: vec![],
            ..record.clone()
        };
        put.send(Put::Start {
            game: "stale".into(),
            slot: None,
            token_hash: crate::store::hash("other"),
            record: stale,
        })
        .unwrap();
        put.send(Put::Entries {
            game: "stale".into(),
            from: 0,
            entries: record.entries.clone(),
        })
        .unwrap();
        while store
            .record("stale", None)
            .await
            .map_or(0, |r| r.entries.len())
            < record.entries.len()
        {
            tokio::time::sleep(Duration::from_millis(10)).await;
        }
        // The restart: a new process's registry.
        let restarted = Games::default();
        let (resumed, ended, failed) = restore(&restarted, &store, None, put, idle).await;
        assert_eq!((resumed, ended, failed), (1, 1, vec![]));
        let h = restarted.get(&id).expect("resumed");
        let joined = h
            .join_seat(&crate::store::hash(&token))
            .expect("claimed seat token restored");
        assert_eq!(joined.seat, seat);
        assert!(h.is_spectator(&crate::store::hash(&created.spectator_token)));
        let outs = ask(
            &h,
            seat,
            Command::Join {
                token: Some(token),
                after: Some(seq),
            },
        )
        .await;
        assert!(
            matches!(outs[0].message, Message::Joined(_)),
            "a fresh start"
        );
        let after = pending(&outs).expect("the decision");
        assert_eq!(after.decision, before.decision);
        let keys = |d: &Decision| d.options.iter().map(|o| o.key.clone()).collect::<Vec<_>>();
        assert_eq!(keys(&after), keys(&before));
        let next = ask(
            &h,
            seat,
            Command::Answer {
                decision: after.decision,
                option: after.options[0].index,
                card: None,
            },
        )
        .await;
        assert!(
            next.iter()
                .any(|o| matches!(o.message, Message::Decision(_) | Message::Over(_))),
            "it plays on"
        );
        let stale = store.record("stale", None).await.expect("the stale game");
        assert_eq!(
            stale.result.expect("ended").reason,
            EndReason::ServerRestart
        );
        std::fs::remove_dir_all(&dir).unwrap();
    }

    // Two-human game: claiming both seats, joining both, answering from the
    // active seat pushes updates to the other seat's push channel and the
    // spectator broadcast channel, and both seat tokens + spectator token
    // survive a server restart.
    #[tokio::test]
    async fn multi_human_push_and_restart_recovery() {
        let dir = std::env::temp_dir().join(format!("zvtes-multi-push-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        let store = Store::open(None, dir.clone()).await;
        let (put, rx) = tokio::sync::mpsc::unbounded_channel();
        tokio::spawn(store.clone().run(rx));
        let idle = Duration::from_secs(60);
        let mut s = spec();
        s.spectator_delay = Some(2);
        s.seats[1].player = Player::Human {
            settings: Settings::default(),
        };
        let games = Games::default();
        let created = start(&games, s, vec![None; 4], None, put.clone(), idle)
            .await
            .unwrap();
        assert_eq!(created.seats.len(), 2);
        let id = created.game.clone();
        let h = games.get(&id).unwrap();
        assert_eq!(h.spectator_delay, Duration::from_secs(2));
        let (s0, t0) = h.claim(&id, &created.seats[0].claim, &put).unwrap();
        let (s1, t1) = h.claim(&id, &created.seats[1].claim, &put).unwrap();
        let mut spec_rx = h.spectator_tx.subscribe();
        let conn0 = h.join_seat(&crate::store::hash(&t0)).unwrap();
        let conn1 = h.join_seat(&crate::store::hash(&t1)).unwrap();
        let mut push0 = conn0.push_rx;
        let mut push1 = conn1.push_rx;

        let (tx, rx_spec) = oneshot::channel();
        h.jobs
            .send(Job::SpectatorJoin {
                after: None,
                reply: tx,
            })
            .unwrap();
        let spec_join = rx_spec.await.unwrap();
        assert!(matches!(
            &spec_join[0].message,
            Message::Joined(j) if j.spectator && j.seat.is_none()
        ));

        h.jobs
            .send(Job::Join {
                seat: s0,
                mine: conn0.mine,
                push: conn0.push_tx,
                input: In {
                    id: None,
                    command: Command::Join {
                        token: Some(t0.clone()),
                        after: None,
                    },
                },
            })
            .unwrap();
        h.jobs
            .send(Job::Join {
                seat: s1,
                mine: conn1.mine,
                push: conn1.push_tx,
                input: In {
                    id: None,
                    command: Command::Join {
                        token: Some(t1.clone()),
                        after: None,
                    },
                },
            })
            .unwrap();
        let mut o0 = push0.recv().await.unwrap();
        let o1 = push1.recv().await.unwrap();
        // `first_start` streams `Joined` separately from the initial
        // `Events`/`Decision`, followed by seat 1's `Presence`.
        let p0_s1 = loop {
            let chunk = push0.recv().await.unwrap();
            if chunk.len() == 1
                && chunk[0].message
                    == (Message::Presence {
                        seat: s1,
                        connected: true,
                    })
            {
                break chunk;
            }
            o0.extend(chunk);
        };
        assert_eq!(
            p0_s1.len(),
            1,
            "seat 0 gets seat 1 connect presence: {p0_s1:?}"
        );
        assert_eq!(
            p0_s1[0].message,
            Message::Presence {
                seat: s1,
                connected: true
            }
        );
        let seq0 = p0_s1.last().unwrap().seq;
        let seq1 = o1.last().unwrap().seq;
        let (active, d) = if let Some(d) = pending(&o0) {
            (s0, d)
        } else {
            (s1, pending(&o1).expect("pending on s0 or s1"))
        };
        // Send an out-of-turn settings command concurrently with the active
        // seat's answer through the single ordered push channel (reply: None),
        // then rejoin with `after` to verify strict monotonic, duplicate-free
        // `seq` ordering.
        let other = if active == s0 { s1 } else { s0 };
        h.jobs
            .send(Job::Command {
                seat: active,
                input: In {
                    id: None,
                    command: Command::Answer {
                        decision: d.decision,
                        option: d.options[0].index,
                        card: None,
                    },
                },
                reply: None,
            })
            .unwrap();
        h.jobs
            .send(Job::Command {
                seat: other,
                input: In {
                    id: None,
                    command: Command::Settings(zvtes_api::SettingsPatch {
                        text: Some(true),
                        ..Default::default()
                    }),
                },
                reply: None,
            })
            .unwrap();
        // Wait for both queued commands to finish on the game thread so every
        // streamed chunk is in the push channels before verifying seq order.
        let (sync_tx, sync_rx) = oneshot::channel();
        h.jobs.send(Job::Record(sync_tx)).unwrap();
        let _ = sync_rx.await.unwrap();
        let (other_push, active_push) = if other == s0 {
            (&mut push0, &mut push1)
        } else {
            (&mut push1, &mut push0)
        };
        let mut other_seq = if other == s0 { seq0 } else { seq1 };
        let mut saw_other = false;
        while let Ok(chunk) = other_push.try_recv() {
            saw_other = true;
            for o in &chunk {
                assert_eq!(o.seq, other_seq + 1, "ordered push seq");
                other_seq = o.seq;
            }
        }
        assert!(saw_other, "other seat received pushed frames");
        let mut active_seq = if active == s0 { seq0 } else { seq1 };
        let mut saw_active = false;
        while let Ok(chunk) = active_push.try_recv() {
            saw_active = true;
            for o in &chunk {
                assert_eq!(o.seq, active_seq + 1, "ordered reply seq");
                active_seq = o.seq;
            }
        }
        assert!(saw_active, "active seat received streamed frames");
        assert!(spec_rx.try_recv().is_ok(), "spectator received broadcast");

        // Reconnect `other` with `after` while another command is queued:
        // atomic Job::Join attach guarantees no duplicate or out-of-order seq.
        let other_token = if other == s0 { &t0 } else { &t1 };
        let conn_re = h.join_seat(&crate::store::hash(other_token)).unwrap();
        let mut push_re = conn_re.push_rx;
        let after_seq = other_seq.saturating_sub(1);
        h.jobs
            .send(Job::Join {
                seat: other,
                mine: conn_re.mine,
                push: conn_re.push_tx,
                input: In {
                    id: None,
                    command: Command::Join {
                        token: Some(other_token.clone()),
                        after: Some(after_seq),
                    },
                },
            })
            .unwrap();
        let resent = push_re.recv().await.unwrap();
        let mut expect = after_seq;
        for o in &resent {
            assert_eq!(o.seq, expect + 1, "rejoin after seq");
            expect = o.seq;
        }
        assert_eq!(expect, other_seq);

        // Flush to store, then verify multi-human restart restores both tokens
        // and spectator token.
        let (tx, rx_rec) = oneshot::channel();
        h.jobs.send(Job::Record(tx)).unwrap();
        let rec = rx_rec.await.unwrap();
        while store.record(&id, None).await.map_or(0, |r| r.entries.len()) < rec.entries.len() {
            tokio::time::sleep(Duration::from_millis(10)).await;
        }
        let restarted = Games::default();
        let (resumed, ended, failed) = restore(&restarted, &store, None, put, idle).await;
        assert_eq!((resumed, ended, failed), (1, 0, vec![]));
        let rh = restarted.get(&id).unwrap();
        assert_eq!(rh.spectator_delay, Duration::from_secs(2));
        assert!(rh.join_seat(&crate::store::hash(&t0)).is_some());
        assert!(rh.join_seat(&crate::store::hash(&t1)).is_some());
        assert!(rh.is_spectator(&crate::store::hash(&created.spectator_token)));
        std::fs::remove_dir_all(&dir).unwrap();
    }

    // Server presence boundary: seat connect/disconnect/reconnect delivers
    // Presence notifications to other seats and spectators, never to self, and
    // socket takeover (`SeatTaken`) never emits a spurious disconnect flicker.
    #[tokio::test]
    async fn seat_disconnect_reconnect_and_takeover_presence() {
        let dir = std::env::temp_dir().join(format!("zvtes-presence-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        let store = Store::open(None, dir.clone()).await;
        let (put, rx) = tokio::sync::mpsc::unbounded_channel();
        tokio::spawn(store.clone().run(rx));
        let idle = Duration::from_secs(60);
        let mut s = spec();
        s.seats[1].player = Player::Human {
            settings: Settings::default(),
        };
        let games = Games::default();
        let created = start(&games, s, vec![None; 4], None, put.clone(), idle)
            .await
            .unwrap();
        let id = created.game.clone();
        let h = games.get(&id).unwrap();
        let (s0, t0) = h.claim(&id, &created.seats[0].claim, &put).unwrap();
        let (s1, t1) = h.claim(&id, &created.seats[1].claim, &put).unwrap();

        let mut spec_rx = h.spectator_tx.subscribe();
        let (tx, rx_spec) = oneshot::channel();
        h.jobs
            .send(Job::SpectatorJoin {
                after: None,
                reply: tx,
            })
            .unwrap();
        let spec_join = rx_spec.await.unwrap();
        assert!(matches!(
            &spec_join[0].message,
            Message::Joined(j) if j.seats[s0 as usize].connected == Some(false)
                && j.seats[s1 as usize].connected == Some(false)
        ));

        let conn0 = h.join_seat(&crate::store::hash(&t0)).unwrap();
        let conn1 = h.join_seat(&crate::store::hash(&t1)).unwrap();
        let mut push0 = conn0.push_rx;
        let mut push1 = conn1.push_rx;
        h.jobs
            .send(Job::Join {
                seat: s0,
                mine: conn0.mine,
                push: conn0.push_tx,
                input: In {
                    id: None,
                    command: Command::Join {
                        token: Some(t0.clone()),
                        after: None,
                    },
                },
            })
            .unwrap();
        let (sync_tx, sync_rx) = oneshot::channel();
        h.jobs.send(Job::Record(sync_tx)).unwrap();
        let _ = sync_rx.await.unwrap();
        let mut seq0 = 0;
        while let Ok(chunk) = push0.try_recv() {
            for o in &chunk {
                assert_eq!(o.seq, seq0 + 1);
                seq0 = o.seq;
            }
        }
        assert!(seq0 >= 1);
        let (_, spec_s0) = spec_rx.recv().await.unwrap();
        assert_eq!(
            spec_s0[0].message,
            Message::Presence {
                seat: s0,
                connected: true
            }
        );
        while spec_rx.try_recv().is_ok() {}

        h.jobs
            .send(Job::Join {
                seat: s1,
                mine: conn1.mine,
                push: conn1.push_tx,
                input: In {
                    id: None,
                    command: Command::Join {
                        token: Some(t1.clone()),
                        after: None,
                    },
                },
            })
            .unwrap();
        let o1 = push1.recv().await.unwrap();
        let seq1 = o1.last().unwrap().seq;
        let p0_join = push0.recv().await.unwrap();
        assert_eq!(p0_join.len(), 1);
        assert_eq!(p0_join[0].seq, seq0 + 1);
        assert_eq!(
            p0_join[0].message,
            Message::Presence {
                seat: s1,
                connected: true
            }
        );
        seq0 = p0_join[0].seq;
        let (_, spec_s1) = spec_rx.recv().await.unwrap();
        assert_eq!(
            spec_s1[0].message,
            Message::Presence {
                seat: s1,
                connected: true
            }
        );

        h.detach_seat(s1, conn1.mine);
        let p0_disc = push0.recv().await.unwrap();
        assert_eq!(p0_disc.len(), 1);
        assert_eq!(p0_disc[0].seq, seq0 + 1);
        assert_eq!(
            p0_disc[0].message,
            Message::Presence {
                seat: s1,
                connected: false
            }
        );
        seq0 = p0_disc[0].seq;
        let (_, spec_disc) = spec_rx.recv().await.unwrap();
        assert_eq!(
            spec_disc[0].message,
            Message::Presence {
                seat: s1,
                connected: false
            }
        );

        let conn1_re = h.join_seat(&crate::store::hash(&t1)).unwrap();
        let mut push1_re = conn1_re.push_rx;
        h.jobs
            .send(Job::Join {
                seat: s1,
                mine: conn1_re.mine,
                push: conn1_re.push_tx,
                input: In {
                    id: None,
                    command: Command::Join {
                        token: Some(t1.clone()),
                        after: Some(seq1),
                    },
                },
            })
            .unwrap();
        let p0_re = push0.recv().await.unwrap();
        assert_eq!(p0_re.len(), 1);
        assert_eq!(p0_re[0].seq, seq0 + 1);
        assert_eq!(
            p0_re[0].message,
            Message::Presence {
                seat: s1,
                connected: true
            }
        );
        let (_, spec_re) = spec_rx.recv().await.unwrap();
        assert_eq!(
            spec_re[0].message,
            Message::Presence {
                seat: s1,
                connected: true
            }
        );
        assert!(push1_re.try_recv().is_err(), "no self-presence on after");

        // Displaced socket detaches before the replacement's Job::Join runs.
        let conn1_takeover = h.join_seat(&crate::store::hash(&t1)).unwrap();
        let mut push1_takeover = conn1_takeover.push_rx;
        h.detach_seat(s1, conn1_re.mine);
        h.jobs
            .send(Job::Join {
                seat: s1,
                mine: conn1_takeover.mine,
                push: conn1_takeover.push_tx,
                input: In {
                    id: None,
                    command: Command::Join {
                        token: Some(t1),
                        after: None,
                    },
                },
            })
            .unwrap();
        let joined_takeover = push1_takeover.recv().await.unwrap();
        assert!(matches!(joined_takeover[0].message, Message::Joined(_)));
        assert!(
            push0.try_recv().is_err(),
            "takeover must not flicker seat 0 presence"
        );
        assert!(
            spec_rx.try_recv().is_err(),
            "takeover must not flicker spectator presence"
        );
        std::fs::remove_dir_all(&dir).unwrap();
    }

    #[tokio::test]
    async fn streams_human_and_bot_events_before_bot_completion() {
        use std::sync::atomic::{AtomicUsize, Ordering};
        use std::sync::Condvar;
        use zvtes::agent::{Agent, RandomLegal};
        use zvtes_api::event::EventKind;
        use zvtes_api::ids::OptionKind;
        use zvtes_api::record::BotRecord;
        use zvtes_host::Bots;

        struct Gate {
            permits: Mutex<usize>,
            cvar: Condvar,
            waiting: AtomicUsize,
            picks: AtomicUsize,
        }

        impl Gate {
            fn new() -> Self {
                Self {
                    permits: Mutex::new(0),
                    cvar: Condvar::new(),
                    waiting: AtomicUsize::new(0),
                    picks: AtomicUsize::new(0),
                }
            }

            fn allow(&self, n: usize) {
                let mut g = self.permits.lock().unwrap();
                *g = g.saturating_add(n);
                self.cvar.notify_all();
            }

            fn acquire(&self) {
                let mut g = self.permits.lock().unwrap();
                self.waiting.fetch_add(1, Ordering::SeqCst);
                while *g == 0 {
                    g = self.cvar.wait(g).unwrap();
                }
                self.waiting.fetch_sub(1, Ordering::SeqCst);
                if *g != usize::MAX {
                    *g -= 1;
                }
                self.picks.fetch_add(1, Ordering::SeqCst);
            }
        }

        #[derive(Clone)]
        struct GatedAgent {
            inner: RandomLegal,
            gate: Arc<Gate>,
        }

        impl Agent for GatedAgent {
            fn decide(
                &mut self,
                engine: &zvtes::game::Engine,
                req: &zvtes::decision::DecisionRequest,
            ) -> usize {
                self.gate.acquire();
                self.inner.decide(engine, req)
            }

            fn fork(&self) -> Box<dyn Agent> {
                Box::new(self.clone())
            }
        }

        struct GatedBots(Arc<Gate>);

        impl Bots for GatedBots {
            fn profiles(&self) -> Vec<String> {
                vec!["gated".into()]
            }

            fn make(&self, profile: &str, seed: u64) -> Option<(Box<dyn Agent>, BotRecord)> {
                (profile == "gated").then(|| {
                    (
                        Box::new(GatedAgent {
                            inner: RandomLegal::new(seed),
                            gate: self.0.clone(),
                        }) as Box<dyn Agent>,
                        BotRecord {
                            seat: 0,
                            profile: "gated".into(),
                            kind: "gated".into(),
                            weights: None,
                            temperature: None,
                            seed,
                            nudges: Default::default(),
                        },
                    )
                })
            }
        }

        let dir = std::env::temp_dir().join(format!("zvtes-stream-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        let store = Store::open(None, dir.clone()).await;
        let (put, rx) = tokio::sync::mpsc::unbounded_channel();
        tokio::spawn(store.clone().run(rx));

        let (_, deck) = zvtes_host::catalog().remove(0);
        let spec = GameSpec {
            seed: Some(zvtes_api::format_seed(7)),
            time_limit: None,
            spectator_delay: None,
            client: None,
            bot_pool: None,
            seats: (0..4)
                .map(|i| SeatSpec {
                    name: format!("p{i}"),
                    deck: deck.clone(),
                    player: if i == 0 {
                        Player::Human {
                            settings: Settings::default(),
                        }
                    } else {
                        Player::Bot {
                            profile: "gated".into(),
                        }
                    },
                })
                .collect(),
        };

        let gate = Arc::new(Gate::new());
        let id = "stream-test".to_string();
        let (jobs_tx, jobs_rx) = mpsc::channel::<Job>();
        let seats = Arc::new(Mutex::new(HashMap::new()));
        let token = "seat0-token".to_string();
        let token_hash = crate::store::hash(&token);
        seats
            .lock()
            .unwrap()
            .insert(0, SeatSlot::resumed(Some(token_hash.clone())));
        let (spectator_tx, mut spec_rx) = broadcast::channel(SPECTATOR_BROADCAST_CAP);
        let over = Arc::new(AtomicBool::new(false));
        let h = Handle {
            seats: seats.clone(),
            spectator_hash: None,
            spectator_delay: Duration::ZERO,
            spectator_tx: spectator_tx.clone(),
            jobs: jobs_tx,
            over: over.clone(),
        };

        let thread_gate = gate.clone();
        let thread_id = id.clone();
        let thread_put = put.clone();
        let handle_thread = std::thread::spawn(move || {
            let bots = GatedBots(thread_gate);
            let mut game =
                Game::new(thread_id.clone(), spec, &bots, Box::new(SystemClock)).unwrap();
            let _ = thread_put.send(Put::Start {
                game: thread_id,
                slot: None,
                token_hash: crate::store::hash("spec"),
                record: GameRecord {
                    entries: vec![],
                    ..game.record().clone()
                },
            });
            let registry = Games::default();
            run(
                &mut game,
                &jobs_rx,
                &thread_put,
                Duration::from_secs(60),
                &registry,
                &over,
                &seats,
                &spectator_tx,
                0,
            );
        });

        let conn0 = h.join_seat(&token_hash).unwrap();
        let mut push0 = conn0.push_rx;
        h.jobs
            .send(Job::Join {
                seat: 0,
                mine: conn0.mine,
                push: conn0.push_tx,
                input: In {
                    id: None,
                    command: Command::Join {
                        token: Some(token),
                        after: None,
                    },
                },
            })
            .unwrap();

        let timeout = Duration::from_secs(2);
        let mut last_seq0 = 0u64;
        let mut last_spec_seq = 0u64;
        let check_seq = |outs: &[Out], last: &mut u64| {
            for o in outs {
                assert_eq!(o.seq, *last + 1, "out-of-order seq: {o:?}");
                *last = o.seq;
            }
        };

        // Joined arrives immediately while all bots are blocked (permits = 0).
        let joined = tokio::time::timeout(timeout, push0.recv())
            .await
            .expect("Joined timed out")
            .unwrap();
        check_seq(&joined, &mut last_seq0);
        assert!(matches!(joined[0].message, Message::Joined(_)));
        assert_eq!(gate.picks.load(Ordering::SeqCst), 0);

        // Drain until seat 0's first decision (granting permits if a bot acts).
        let mut dec = pending(&joined);
        while dec.is_none() {
            if gate.waiting.load(Ordering::SeqCst) > 0 {
                gate.allow(1);
            }
            let batch = tokio::time::timeout(timeout, push0.recv())
                .await
                .expect("waiting for first decision")
                .unwrap();
            check_seq(&batch, &mut last_seq0);
            dec = pending(&batch);
        }
        while let Ok((_, s_outs)) = spec_rx.try_recv() {
            check_seq(&s_outs, &mut last_spec_seq);
        }

        // Play seat 0's decisions with bots blocked until a bot must decide.
        let mut triggered_bot = false;
        for _ in 0..40 {
            let d = dec.take().expect("pending decision");
            let opt = d
                .options
                .iter()
                .find(|o| o.key.kind == OptionKind::Pass)
                .unwrap_or(&d.options[0]);
            let picks_before = gate.picks.load(Ordering::SeqCst);
            h.jobs
                .send(Job::Command {
                    seat: 0,
                    input: In {
                        id: None,
                        command: Command::Answer {
                            decision: d.decision,
                            option: opt.index,
                            card: None,
                        },
                    },
                    reply: None,
                })
                .unwrap();

            // Human's own Events frame streams even if a bot blocks next.
            let human_batch = tokio::time::timeout(timeout, push0.recv())
                .await
                .expect("human Events must stream before bot completion")
                .unwrap();
            check_seq(&human_batch, &mut last_seq0);
            assert!(human_batch.iter().any(|o| matches!(
                &o.message,
                Message::Events { events, .. }
                    if events.iter().any(|e| matches!(e.kind, EventKind::Decided { seat: 0, .. }))
            )));
            assert_eq!(
                gate.picks.load(Ordering::SeqCst),
                picks_before,
                "human Events must arrive before any bot pick completes"
            );

            // Spectator also gets human's Events before bots complete.
            let (_, spec_human) = tokio::time::timeout(timeout, spec_rx.recv())
                .await
                .expect("spectator must receive human Events before bot completion")
                .unwrap();
            check_seq(&spec_human, &mut last_spec_seq);

            // Either seat 0 gets another Decision, or a bot blocks on `gate`.
            let next = tokio::select! {
                Some(b) = push0.recv() => Some(b),
                _ = async {
                    while gate.waiting.load(Ordering::SeqCst) == 0 {
                        tokio::task::yield_now().await;
                    }
                } => None,
            };
            if let Some(b) = next {
                check_seq(&b, &mut last_seq0);
                dec = pending(&b);
                while let Ok((_, s_outs)) = spec_rx.try_recv() {
                    check_seq(&s_outs, &mut last_spec_seq);
                }
                continue;
            }

            // Bot is blocked mid-decision; allow 1 permit for the first step.
            assert_eq!(gate.picks.load(Ordering::SeqCst), picks_before);
            gate.allow(1);
            let bot1_batch = tokio::time::timeout(timeout, push0.recv())
                .await
                .expect("first bot Events must stream before second bot runs")
                .unwrap();
            check_seq(&bot1_batch, &mut last_seq0);
            assert!(bot1_batch
                .iter()
                .any(|o| matches!(o.message, Message::Events { .. })));
            assert_eq!(
                gate.picks.load(Ordering::SeqCst),
                picks_before + 1,
                "first bot step must stream before second bot completes"
            );
            let (_, spec_bot1) = tokio::time::timeout(timeout, spec_rx.recv())
                .await
                .expect("spectator must receive first bot step incrementally")
                .unwrap();
            check_seq(&spec_bot1, &mut last_spec_seq);

            // Unblock remaining bots and drain until Decision or Over.
            gate.allow(usize::MAX);
            loop {
                let batch = tokio::time::timeout(timeout, push0.recv())
                    .await
                    .expect("draining remaining bot burst")
                    .unwrap();
                check_seq(&batch, &mut last_seq0);
                if batch
                    .iter()
                    .any(|o| matches!(o.message, Message::Decision(_) | Message::Over(_)))
                {
                    break;
                }
            }
            while let Ok((_, s_outs)) = spec_rx.try_recv() {
                check_seq(&s_outs, &mut last_spec_seq);
            }
            triggered_bot = true;
            break;
        }
        assert!(triggered_bot, "expected seat 0's turn to hand off to bots");

        // Leave to end the game and verify record persistence.
        h.jobs
            .send(Job::Command {
                seat: 0,
                input: In {
                    id: None,
                    command: Command::Leave,
                },
                reply: None,
            })
            .unwrap();
        let mut ended = None;
        for _ in 0..200 {
            ended = store.record(&id, None).await.filter(|r| r.ended.is_some());
            if ended.is_some() {
                break;
            }
            tokio::time::sleep(Duration::from_millis(10)).await;
        }
        let rec = ended.expect("record persisted");
        assert!(
            rec.entries.iter().any(|e| matches!(
                e,
                Entry::Decision {
                    by: zvtes_api::record::By::Bot,
                    ..
                }
            )),
            "bot decisions must be persisted"
        );

        drop(h);
        let _ = handle_thread.join();
        std::fs::remove_dir_all(&dir).unwrap();
    }

    // A game evicted on idle timeout (`EndReason::IdleTimeout`) stays resumable
    // from its record and reopens cleanly on reconnect; an explicitly left
    // (`Abandoned`) game is not resumable.
    #[tokio::test]
    async fn an_idle_timed_out_game_can_be_resumed_while_abandoned_cannot() {
        let dir = std::env::temp_dir().join(format!("zvtes-idle-resume-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        let store = Store::open(None, dir.clone()).await;
        let (put, rx) = tokio::sync::mpsc::unbounded_channel();
        tokio::spawn(store.clone().run(rx));
        let games = Games::default();
        let created = start(
            &games,
            spec(),
            vec![None; 4],
            None,
            put.clone(),
            Duration::from_millis(80),
        )
        .await
        .unwrap();
        let id = created.game.clone();
        let claim = created.seats[0].claim.clone();
        let h = games.get(&id).unwrap();
        let (seat, token) = h.claim(&id, &claim, &put).unwrap();
        let seat_hash = crate::store::hash(&token);
        let conn = h.join_seat(&seat_hash).unwrap();
        h.jobs
            .send(Job::Join {
                seat,
                mine: conn.mine,
                push: conn.push_tx,
                input: In {
                    id: None,
                    command: Command::Join {
                        token: None,
                        after: None,
                    },
                },
            })
            .unwrap();
        let mut push = conn.push_rx;
        let mut first_outs = Vec::new();
        while let Some(batch) = push.recv().await {
            let has_decision = batch
                .iter()
                .any(|o| matches!(o.message, Message::Decision(_)));
            first_outs.extend(batch);
            if has_decision {
                break;
            }
        }
        let before = pending(&first_outs).expect("initial decision").clone();
        drop(h);
        drop(push);

        // Wait for idle timeout eviction.
        let mut ended = None;
        for _ in 0..300 {
            if games.get(&id).is_none() {
                ended = store.record(&id, None).await.filter(|r| r.ended.is_some());
                if ended.is_some() {
                    break;
                }
            }
            tokio::time::sleep(Duration::from_millis(10)).await;
        }
        let rec = ended.expect("idle-timed-out record");
        assert_eq!(
            rec.result.as_ref().map(|r| r.reason),
            Some(EndReason::IdleTimeout)
        );
        assert!(store.is_resumable(&id).await);
        let tokens = store.tokens(&id).await.expect("stored tokens");
        assert!(tokens.has_seat(&seat_hash));
        assert!(!tokens.has_seat("not-a-seat-token"));

        // Lazily resume: `resume()` itself reopens the store before joins.
        resume(
            &games,
            id.clone(),
            rec,
            tokens,
            None,
            put.clone(),
            Duration::from_secs(60),
        )
        .await
        .expect("lazy resume");
        let mut reopened = false;
        for _ in 0..200 {
            if store
                .record(&id, None)
                .await
                .is_some_and(|r| r.ended.is_none())
            {
                reopened = true;
                break;
            }
            tokio::time::sleep(Duration::from_millis(10)).await;
        }
        assert!(reopened, "Put::Reopen clears ended/result");

        let h2 = games.get(&id).expect("resumed handle");
        let conn2 = h2.join_seat(&seat_hash).expect("seat token still valid");
        h2.jobs
            .send(Job::Join {
                seat,
                mine: conn2.mine,
                push: conn2.push_tx,
                input: In {
                    id: None,
                    command: Command::Join {
                        token: None,
                        after: Some(99),
                    },
                },
            })
            .unwrap();
        let mut push2 = conn2.push_rx;
        let mut resumed_outs = Vec::new();
        while let Some(batch) = push2.recv().await {
            let has_decision = batch
                .iter()
                .any(|o| matches!(o.message, Message::Decision(_)));
            resumed_outs.extend(batch);
            if has_decision {
                break;
            }
        }
        let after = pending(&resumed_outs).expect("resumed decision").clone();
        assert_eq!(after.decision, before.decision);
        assert_eq!(after.options, before.options);

        // Explicit Leave records Abandoned and is NOT resumable.
        let (tx, rx) = oneshot::channel();
        h2.jobs
            .send(Job::Command {
                seat,
                input: In {
                    id: None,
                    command: Command::Leave,
                },
                reply: Some(tx),
            })
            .unwrap();
        let _ = rx.await;
        let mut left = false;
        for _ in 0..200 {
            if store
                .record(&id, None)
                .await
                .and_then(|r| r.result)
                .is_some_and(|r| matches!(r.reason, EndReason::Abandoned { .. }))
            {
                left = true;
                break;
            }
            tokio::time::sleep(Duration::from_millis(10)).await;
        }
        assert!(left, "Leave recorded Abandoned");
        assert!(!store.is_resumable(&id).await);

        let _ = std::fs::remove_dir_all(&dir);
    }

    /// Blue-green slot isolation: `Games::new(Some("a-"))` prefixes generated
    /// game IDs, and `restore()` only resumes or ends games matching its own
    /// slot prefix, leaving sibling slot and unprefixed games untouched.
    #[tokio::test]
    async fn slot_prefix_scopes_game_ids_and_startup_restore() {
        let dir = std::env::temp_dir().join(format!("zvtes-slot-{}", random_hex::<6>()));
        let store = Store::open(None, dir.clone()).await;
        let (put, rx) = tokio::sync::mpsc::unbounded_channel();
        tokio::spawn(store.clone().run(rx));
        let idle = Duration::from_secs(60);

        let slot_a = Games::new(Some("a-".into()));
        let slot_b = Games::new(Some("b-".into()));
        let legacy = Games::default();

        let ga = start(&slot_a, spec(), vec![None; 4], None, put.clone(), idle)
            .await
            .unwrap();
        let gb = start(&slot_b, spec(), vec![None; 4], None, put.clone(), idle)
            .await
            .unwrap();
        let gl = start(&legacy, spec(), vec![None; 4], None, put.clone(), idle)
            .await
            .unwrap();
        assert!(ga.game.starts_with("a-"), "slot a prefix: {}", ga.game);
        assert!(gb.game.starts_with("b-"), "slot b prefix: {}", gb.game);
        assert!(
            !gl.game.starts_with("a-") && !gl.game.starts_with("b-"),
            "legacy unprefixed: {}",
            gl.game
        );

        let (ftx, frx) = oneshot::channel();
        put.send(Put::Flush(ftx)).unwrap();
        frx.await.unwrap();

        // Restart slot `a-` against the shared store: only `ga` is restored;
        // `gb` and `gl` remain untouched in the store.
        let restarted_a = Games::new(Some("a-".into()));
        let (resumed, ended, failed) = restore(&restarted_a, &store, None, put.clone(), idle).await;
        assert_eq!((resumed, ended, failed.len()), (1, 0, 0));
        assert!(restarted_a.get(&ga.game).is_some());
        assert!(restarted_a.get(&gb.game).is_none());
        assert!(restarted_a.get(&gl.game).is_none());
        assert!(store.record(&gb.game, None).await.unwrap().ended.is_none());
        assert!(store.record(&gl.game, None).await.unwrap().ended.is_none());

        let _ = std::fs::remove_dir_all(&dir);
    }

    /// `Games::drain()` refuses new starts immediately and wakes
    /// `wait_drained()` as soon as the last live game ends.
    #[tokio::test]
    async fn drain_refuses_new_starts_and_wakes_on_last_game_end() {
        let dir = std::env::temp_dir().join(format!("zvtes-drain-{}", random_hex::<6>()));
        let store = Store::open(None, dir.clone()).await;
        let (put, rx) = tokio::sync::mpsc::unbounded_channel();
        tokio::spawn(store.clone().run(rx));
        let idle = Duration::from_secs(60);

        let games = Games::new(Some("b-".into()));
        let guard = games.begin_start().expect("accepts before drain");
        let created = start(&games, spec(), vec![None; 4], None, put.clone(), idle)
            .await
            .unwrap();
        drop(guard);

        let h = games.get(&created.game).unwrap();
        let (seat, token) = h
            .claim(&created.game, &created.seats[0].claim, &put)
            .unwrap();
        let conn = h.join_seat(&crate::store::hash(&token)).unwrap();
        h.jobs
            .send(Job::Join {
                seat,
                mine: conn.mine,
                push: conn.push_tx,
                input: In {
                    id: None,
                    command: Command::Join {
                        token: None,
                        after: None,
                    },
                },
            })
            .unwrap();

        assert_eq!(games.drain(), 1);
        assert!(
            games.begin_start().is_none(),
            "refuses new games once draining"
        );
        assert!(!games.is_drained());

        let waiter = tokio::spawn({
            let g = games.clone();
            async move { g.wait_drained().await }
        });
        tokio::task::yield_now().await;
        assert!(!waiter.is_finished());

        let (tx, rx) = oneshot::channel();
        h.jobs
            .send(Job::Command {
                seat,
                input: In {
                    id: None,
                    command: Command::Leave,
                },
                reply: Some(tx),
            })
            .unwrap();
        let _ = rx.await;

        tokio::time::timeout(Duration::from_secs(5), waiter)
            .await
            .expect("wait_drained resolves once last game ends")
            .unwrap();
        assert!(games.is_drained());

        // Flush barrier ensures `Put::End` is durably written before exit.
        let (ftx, frx) = oneshot::channel();
        put.send(Put::Flush(ftx)).unwrap();
        frx.await.unwrap();
        assert!(store
            .record(&created.game, None)
            .await
            .unwrap()
            .ended
            .is_some());

        let _ = std::fs::remove_dir_all(&dir);
    }

    /// A paused `a-` game lazily resumed on sibling slot `b-` updates its
    /// stored owning slot to `b-`: `is_resumable` becomes false while live,
    /// `live_on_other_slot` reports true to `a-` and false to `b-`, and
    /// restarting `a-` leaves the game untouched while restarting `b-` owns it.
    #[tokio::test]
    async fn cross_slot_lazy_resume_transfers_slot_ownership() {
        let dir = std::env::temp_dir().join(format!("zvtes-xslot-{}", random_hex::<6>()));
        let store = Store::open(None, dir.clone()).await;
        let (put, rx) = tokio::sync::mpsc::unbounded_channel();
        tokio::spawn(store.clone().run(rx));

        let slot_a = Games::new(Some("a-".into()));
        let created = start(
            &slot_a,
            spec(),
            vec![None; 4],
            None,
            put.clone(),
            Duration::from_millis(60),
        )
        .await
        .unwrap();
        let id = created.game.clone();
        assert!(id.starts_with("a-"));

        // Wait for idle timeout on slot `a-`.
        let mut paused = None;
        for _ in 0..300 {
            if slot_a.get(&id).is_none() {
                paused = store.record(&id, None).await.filter(|r| r.ended.is_some());
                if paused.is_some() {
                    break;
                }
            }
            tokio::time::sleep(Duration::from_millis(10)).await;
        }
        let rec = paused.expect("idle-timed-out record");
        assert!(store.is_resumable(&id).await);
        let tokens = store.tokens(&id).await.expect("stored tokens");

        // Sibling slot `b-` lazily resumes the paused `a-` game.
        let slot_b = Games::new(Some("b-".into()));
        resume(
            &slot_b,
            id.clone(),
            rec,
            tokens,
            None,
            put.clone(),
            Duration::from_secs(60),
        )
        .await
        .expect("cross-slot resume");
        let (ftx, frx) = oneshot::channel();
        put.send(Put::Flush(ftx)).unwrap();
        frx.await.unwrap();

        assert!(
            !store.is_resumable(&id).await,
            "live game must not be resumable"
        );
        assert!(store.live_on_other_slot(&id, Some("a-")).await);
        assert!(!store.live_on_other_slot(&id, Some("b-")).await);

        // Restarting slot `a-` must not touch the game now owned by `b-`.
        let restarted_a = Games::new(Some("a-".into()));
        let (ra, ea, fa) = restore(
            &restarted_a,
            &store,
            None,
            put.clone(),
            Duration::from_secs(60),
        )
        .await;
        assert_eq!((ra, ea, fa.len()), (0, 0, 0));
        assert!(restarted_a.get(&id).is_none());

        // Restarting slot `b-` owns and restores it despite the `a-` ID prefix.
        let restarted_b = Games::new(Some("b-".into()));
        let (rb, eb, fb) = restore(
            &restarted_b,
            &store,
            None,
            put.clone(),
            Duration::from_secs(60),
        )
        .await;
        assert_eq!((rb, eb, fb.len()), (1, 0, 0));
        assert!(restarted_b.get(&id).is_some());

        let _ = std::fs::remove_dir_all(&dir);
    }

    /// Undoing a solo game after natural game-over reopens the live game and
    /// clears its persisted end state in the store so `going()`, `live()`, and
    /// restart `restore()` treat it as live again.
    #[tokio::test]
    async fn solo_undo_after_game_over_reopens_store_and_restores() {
        let dir = std::env::temp_dir().join(format!("zvtes-over-undo-{}", random_hex::<6>()));
        let store = Store::open(None, dir.clone()).await;
        let (put, rx) = tokio::sync::mpsc::unbounded_channel();
        tokio::spawn(store.clone().run(rx));
        let games = Games::default();

        let mut short_spec = spec();
        short_spec.time_limit = Some(2);
        let created = start(
            &games,
            short_spec,
            vec![None; 4],
            None,
            put.clone(),
            Duration::from_secs(60),
        )
        .await
        .unwrap();
        let id = created.game.clone();
        let claim = created.seats[0].claim.clone();
        let h = games.get(&id).unwrap();
        let (seat, token) = h.claim(&id, &claim, &put).unwrap();
        let conn = h.join_seat(&crate::store::hash(&token)).unwrap();
        h.jobs
            .send(Job::Join {
                seat,
                mine: conn.mine,
                push: conn.push_tx,
                input: In {
                    id: None,
                    command: Command::Join {
                        token: None,
                        after: None,
                    },
                },
            })
            .unwrap();
        let mut push = conn.push_rx;

        // Play to natural TimeLimit game-over.
        let mut last_human_dec = None;
        let over_msg = loop {
            let mut batch = Vec::new();
            while let Some(chunk) = push.recv().await {
                let stop = chunk
                    .iter()
                    .any(|o| matches!(o.message, Message::Decision(_) | Message::Over(_)));
                batch.extend(chunk);
                if stop {
                    break;
                }
            }
            if let Some(ov) = batch.iter().rev().find_map(|o| match &o.message {
                Message::Over(ov) => Some(ov.clone()),
                _ => None,
            }) {
                break ov;
            }
            let d = pending(&batch).expect("decision").clone();
            last_human_dec = Some(d.decision);
            h.jobs
                .send(Job::Command {
                    seat,
                    input: In {
                        id: None,
                        command: Command::Answer {
                            decision: d.decision,
                            option: d.options[0].index,
                            card: None,
                        },
                    },
                    reply: None,
                })
                .unwrap();
        };

        assert_eq!(over_msg.reason, EndReason::TimeLimit);
        assert!(over_msg.undo);
        let over_dec = over_msg.decision.expect("over decision");
        let last_human_dec = last_human_dec.expect("at least one human decision");

        let (ftx, frx) = oneshot::channel();
        put.send(Put::Flush(ftx)).unwrap();
        frx.await.unwrap();

        assert_eq!(games.live(), 0);
        let ended_rec = store.record(&id, None).await.expect("ended record");
        assert!(ended_rec.ended.is_some());
        assert_eq!(
            ended_rec.result.as_ref().map(|r| r.reason),
            Some(EndReason::TimeLimit)
        );
        assert!(store.going().await.unwrap().is_empty());

        // Undo from game-over while live in memory.
        h.jobs
            .send(Job::Command {
                seat,
                input: In {
                    id: None,
                    command: Command::Undo { decision: over_dec },
                },
                reply: None,
            })
            .unwrap();
        let mut undo_batch = Vec::new();
        while let Some(chunk) = push.recv().await {
            let has_dec = chunk
                .iter()
                .any(|o| matches!(o.message, Message::Decision(_)));
            undo_batch.extend(chunk);
            if has_dec {
                break;
            }
        }
        let restored = pending(&undo_batch).expect("restored decision");
        assert_eq!(restored.decision, last_human_dec);

        let (ftx, frx) = oneshot::channel();
        put.send(Put::Flush(ftx)).unwrap();
        frx.await.unwrap();

        // Store end state is cleared and the game is live/going again.
        assert_eq!(games.live(), 1);
        let reopened_rec = store.record(&id, None).await.expect("reopened record");
        assert!(reopened_rec.ended.is_none());
        assert!(reopened_rec.result.is_none());
        assert!(reopened_rec
            .entries
            .iter()
            .any(|e| matches!(e, Entry::Undo { to, .. } if *to == last_human_dec)));
        assert_eq!(store.going().await.unwrap().len(), 1);

        // Server restart `restore()` cleanly resumes the reopened game past the
        // temporary game-over and Entry::Undo.
        let restarted = Games::default();
        let (resumed, ended, failed) = restore(
            &restarted,
            &store,
            None,
            put.clone(),
            Duration::from_secs(60),
        )
        .await;
        assert_eq!((resumed, ended, failed.len()), (1, 0, 0));
        assert!(restarted.get(&id).is_some());

        let _ = std::fs::remove_dir_all(&dir);
    }
}
