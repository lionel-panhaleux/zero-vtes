//! zvtes-server: the engine served (docs/protocol.md §10). Configuration
//! from the environment (a systemd `EnvironmentFile`):
//!
//! - `ZVTES_LISTEN` (`127.0.0.1:8040`)
//! - `ZVTES_ID_PREFIX`: optional game-id prefix (`a-` / `b-` for blue-green
//!   slots); also scopes startup `games::restore()` to this slot's own IDs
//! - `ZVTES_DATABASE_URL`: Postgres; absent, records go to `ZVTES_RECORDS`
//!   (`records/`) as JSON lines
//! - `ZVTES_POLICY`: the `.zvp` weights of the `network` profile
//! - `ZVTES_DECKS`: the training line's measure of those weights by deck
//!   (`<digest>.decks.json` beside them), served at `GET /catalog/taught`
//!   when it names them
//! - `ZVTES_ORIGINS`: the page origins whose browsers may open a socket,
//!   comma-separated (a client sending no origin is let through)
//!   (absent or empty: any, as `engine.krcg.org` runs)
//! - `ZVTES_MAX_GAMES` (64), `ZVTES_GAMES_PER_HOUR` per address (30),
//!   `ZVTES_IDLE` seconds (1800), `ZVTES_TIME_LIMIT` max turns (200),
//!   `ZVTES_RETENTION` days (730), `ZVTES_RATE` commands per
//!   `ZVTES_RATE_WINDOW_MS` (20 per 1000 ms)
//! - `ZVTES_ADMIN_SHA256`: the admin token's SHA-256 (hex), never the
//!   token: `GET /admin/games`, `/admin/games/{id}/record`, `/admin/feedback`,
//!   `POST /admin/drain` with `Authorization: Bearer <token>`, and a
//!   `POST /games` keeping its spec's seed (a playtest's fixed deal);
//!   absent: no admin routes, the server's seeds always

mod deal;
mod games;
mod store;

use std::collections::{HashMap, VecDeque};
use std::net::SocketAddr;
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use axum::extract::ws::rejection::WebSocketUpgradeRejection;
use axum::extract::ws::{Message as Ws, WebSocket, WebSocketUpgrade};
use axum::extract::{ConnectInfo, Path, Query, State};
use axum::http::{header, HeaderMap, HeaderValue, Method, StatusCode};
use axum::response::{Html, IntoResponse, Redirect, Response};
use axum::routing::{any, get, post};
use axum::{Json, Router};
use serde_json::json;
use sha2::{Digest, Sha256};
use tokio::sync::{broadcast, mpsc, oneshot, watch};
use tower_http::cors::{AllowOrigin, CorsLayer};
use zvtes_api::message::{Error, SpecError};
use zvtes_api::record::GameRecord;
use zvtes_api::{Command, GameSpec, In, Message, Out, Seat};
use zvtes_host::Bots;

use crate::games::{Games, Job};
use crate::store::{Put, Store};

struct Config {
    origins: Option<Vec<String>>,
    max_games: usize,
    per_hour: usize,
    idle: Duration,
    time_limit: u32,
    /// Commands per `rate_window` per connection, at most (a command runs
    /// the bots' decisions up to the human's next one).
    rate: usize,
    rate_window: Duration,
    /// The admin token's SHA-256.
    admin: Option<String>,
}

struct App {
    config: Config,
    games: Games,
    policy: Option<Arc<zvtes_policy::profiles::Served>>,
    /// The served weights' measure by deck (`GET /catalog/taught`).
    taught: Option<zvtes_api::TaughtDecks>,
    /// The decks a bot seat sent with none is dealt from (`mix` pool).
    bot_pool: Vec<deal::Pooled>,
    /// Meta-weighted well-played recent TWDA pool (`meta` pool).
    meta_pool: Vec<deal::Pooled>,
    /// The same at two seats: VEKN's two-player lists.
    two_player_pool: Vec<deal::Pooled>,
    store: mpsc::UnboundedSender<Put>,
    /// Records of games no longer live.
    records: Store,
    /// Games created per address, the last hour.
    created: Mutex<HashMap<String, Vec<Instant>>>,
    /// Per-game singleflight lock serializing lazy idle-timeout resumes.
    resuming: Mutex<HashMap<String, Arc<tokio::sync::Mutex<()>>>>,
}

enum ResumeErr {
    Unauthorized,
    Over,
    Draining,
}

impl App {
    /// Lazily resume an `idle_timeout` or `server_restart` game from its
    /// stored record once a seat presents a valid persisted token.
    async fn resume_if_needed(
        &self,
        id: &str,
        token_hash: &str,
    ) -> Result<Arc<games::Handle>, ResumeErr> {
        if let Some(h) = self.games.get(id) {
            return Ok(h);
        }
        let lock = {
            let mut map = self.resuming.lock().unwrap();
            map.entry(id.to_string())
                .or_insert_with(|| Arc::new(tokio::sync::Mutex::new(())))
                .clone()
        };
        let result = {
            let _guard = lock.lock().await;
            if let Some(h) = self.games.get(id) {
                Ok(h)
            } else {
                self.resume_locked(id, token_hash).await
            }
        };
        let mut map = self.resuming.lock().unwrap();
        if map.get(id).is_some_and(|existing| {
            Arc::ptr_eq(existing, &lock) && Arc::strong_count(existing) == 2
        }) {
            map.remove(id);
        }
        result
    }

    async fn resume_locked(
        &self,
        id: &str,
        token_hash: &str,
    ) -> Result<Arc<games::Handle>, ResumeErr> {
        let Some(_start_guard) = self.games.begin_start() else {
            return Err(ResumeErr::Draining);
        };
        let tokens = self.records.tokens(id).await.ok_or(ResumeErr::Over)?;
        if !tokens.has_seat(token_hash) {
            return Err(ResumeErr::Unauthorized);
        }
        let record = self.records.record(id, None).await.ok_or(ResumeErr::Over)?;
        // Only paused records (`IdleTimeout` / `ServerRestart`) are lazily
        // resumable; `result: None` means a sibling slot owns the live game.
        if !record.result.as_ref().is_some_and(|r| {
            matches!(
                r.reason,
                zvtes_api::message::EndReason::IdleTimeout
                    | zvtes_api::message::EndReason::ServerRestart
            )
        }) {
            return Err(ResumeErr::Over);
        }
        if let Err(e) = games::resume(
            &self.games,
            id.to_string(),
            record,
            tokens,
            self.policy.clone(),
            self.store.clone(),
            self.config.idle,
        )
        .await
        {
            eprintln!("resume: {id}: {e}");
            return Err(ResumeErr::Over);
        }
        self.games.get(id).ok_or(ResumeErr::Over)
    }
}

type Shared = Arc<App>;

fn env(key: &str) -> Option<String> {
    std::env::var(key).ok().filter(|v| !v.is_empty())
}

fn env_or<T: std::str::FromStr>(key: &str, default: T) -> T {
    env(key).and_then(|v| v.parse().ok()).unwrap_or(default)
}

#[tokio::main]
async fn main() {
    let listen = env("ZVTES_LISTEN").unwrap_or_else(|| "127.0.0.1:8040".into());
    let policy = env("ZVTES_POLICY").map(|path| {
        let bytes = std::fs::read(&path).expect("the policy weights");
        let hash = format!("{:x}", Sha256::digest(&bytes));
        let net = zvtes_policy::Net::load(&bytes).expect("a policy");
        eprintln!("policy {path}: sha256 {hash}");
        Arc::new(zvtes_policy::profiles::Served {
            net: Arc::new(net),
            hash,
        })
    });
    let measure = env("ZVTES_DECKS").and_then(|path| {
        let weights = policy.as_ref().map(|p| p.hash.as_str());
        load_taught(std::path::Path::new(&path), weights)
            .inspect_err(|e| eprintln!("decks {path}: {e}, not served"))
            .ok()
    });
    let database = env("ZVTES_DATABASE_URL");
    let store = Store::open(
        database.clone(),
        env("ZVTES_RECORDS")
            .unwrap_or_else(|| "records".into())
            .into(),
    )
    .await;
    let lost = store.clone();
    if let Store::Postgres(pool) = &store {
        let pool = pool.clone();
        let days = env_or("ZVTES_RETENTION", 730);
        tokio::spawn(async move {
            loop {
                match Store::purge(&pool, days).await {
                    Ok(n) if n > 0 => eprintln!("purge: {n} games over {days} days old"),
                    Ok(_) => {}
                    Err(e) => eprintln!("purge: {e}"),
                }
                tokio::time::sleep(Duration::from_secs(24 * 3600)).await;
            }
        });
    }
    let (tx, rx) = mpsc::unbounded_channel();
    tokio::spawn(store.clone().run(rx));
    let app = Arc::new(App {
        config: Config {
            origins: env("ZVTES_ORIGINS")
                .map(|o| o.split(',').map(|s| s.trim().to_string()).collect()),
            max_games: env_or("ZVTES_MAX_GAMES", 64),
            per_hour: env_or("ZVTES_GAMES_PER_HOUR", 30),
            idle: Duration::from_secs(env_or("ZVTES_IDLE", 1800)),
            time_limit: env_or("ZVTES_TIME_LIMIT", 200),
            rate: env_or("ZVTES_RATE", 20),
            rate_window: Duration::from_millis(env_or("ZVTES_RATE_WINDOW_MS", 1000)),
            admin: env("ZVTES_ADMIN_SHA256").map(|h| h.to_lowercase()),
        },
        games: Games::new(env("ZVTES_ID_PREFIX")),
        policy,
        bot_pool: deal::pool(measure.as_ref()),
        meta_pool: deal::meta_pool(measure.as_ref()),
        two_player_pool: deal::two_player_pool(),
        taught: measure,
        store: tx,
        records: store,
        created: Mutex::new(HashMap::new()),
        resuming: Mutex::new(HashMap::new()),
    });
    let router = build_router(app.clone());
    let listener = tokio::net::TcpListener::bind(&listen)
        .await
        .expect("the address");
    // After the bind: a second process on the same store dies on the
    // address before it resumes or ends the live server's games.
    let (resumed, ended, failed) = games::restore(
        &app.games,
        &lost,
        app.policy.clone(),
        app.store.clone(),
        app.config.idle,
    )
    .await;
    if resumed + ended > 0 {
        eprintln!("restart: {resumed} games left going resumed, {ended} ended");
    }
    for e in failed {
        eprintln!("restart: {e}");
    }
    // Install Unix signal handlers synchronously before serving so a quick
    // SIGUSR1/SIGTERM right after startup never hits the default exit action.
    #[cfg(unix)]
    let (mut usr1, terminate) = (
        tokio::signal::unix::signal(tokio::signal::unix::SignalKind::user_defined1())
            .expect("SIGUSR1 handler"),
        tokio::signal::unix::signal(tokio::signal::unix::SignalKind::terminate())
            .expect("SIGTERM handler"),
    );
    #[cfg(unix)]
    {
        let games = app.games.clone();
        tokio::spawn(async move {
            while usr1.recv().await.is_some() {
                let live = games.drain();
                eprintln!("drain: SIGUSR1 ({live} live games remaining)");
            }
        });
    }
    eprintln!(
        "zvtes-server {} (protocol {}, prefix {:?}) on {listen}",
        zvtes_host::ENGINE,
        zvtes_api::PROTOCOL_VERSION,
        app.games.id_prefix()
    );
    axum::serve(
        listener,
        router.into_make_service_with_connect_info::<SocketAddr>(),
    )
    .with_graceful_shutdown(shutdown_signal(
        app.games.clone(),
        Duration::from_millis(200),
        #[cfg(unix)]
        Some(terminate),
    ))
    .await
    .expect("the server");
    let (flush_tx, flush_rx) = oneshot::channel();
    if app.store.send(Put::Flush(flush_tx)).is_ok() {
        let _ = tokio::time::timeout(Duration::from_secs(5), flush_rx).await;
    }
}

fn api_routes(docs_target: String) -> Router<Shared> {
    Router::new()
        .route("/", get(move || async move { Redirect::to(&docs_target) }))
        .route("/docs", get(|| async { Html(DOCS) }))
        .route(
            "/openapi.json",
            get(|| async { served("application/json", OPENAPI) }),
        )
        .route(
            "/schema.json",
            get(|| async { served("application/json", SCHEMA) }),
        )
        .route(
            "/protocol.ts",
            get(|| async { served("text/plain; charset=utf-8", PROTOCOL_TS) }),
        )
        .route("/health", get(|| async { "ok" }))
        .route("/version", get(version))
        .route("/catalog", get(catalog))
        .route("/catalog/decks", get(catalog_decks))
        .route(
            "/catalog/taught",
            get(|State(app): State<Shared>| async move { taught(app.taught.as_ref()) }),
        )
        .route("/cards", get(cards))
        .route("/decks/check", post(check_deck))
        .route("/feedback/replies", post(feedback_replies))
        .route("/games", post(create))
        .route("/games/{id}/claim", post(claim))
        .route("/games/{id}/ws", any(socket))
        .route("/games/{id}/record", get(record))
        .route("/admin/games", get(admin_games))
        .route("/admin/games/{id}/record", get(admin_record))
        .route("/admin/feedback", get(admin_feedback))
        .route("/admin/feedback/{id}/reply", post(admin_feedback_reply))
        .route("/admin/drain", post(admin_drain))
}

fn build_router(app: Shared) -> Router {
    let origins = app.config.origins.clone();
    let prefix = zvtes_api::protocol_prefix();
    let v_docs = format!("{prefix}/docs");
    api_routes("/docs".into())
        .route(
            &format!("{prefix}/"),
            get({
                let v_docs = v_docs.clone();
                move || async move { Redirect::to(&v_docs) }
            }),
        )
        .nest(&prefix, api_routes(v_docs))
        .layer(cors(&origins))
        .with_state(app)
}

async fn shutdown_signal(
    games: Games,
    drain_grace: Duration,
    #[cfg(unix)] mut terminate_sig: Option<tokio::signal::unix::Signal>,
) {
    let ctrl_c = async {
        let _ = tokio::signal::ctrl_c().await;
    };
    #[cfg(unix)]
    let terminate = async {
        if let Some(sig) = terminate_sig.as_mut() {
            sig.recv().await;
        } else {
            std::future::pending::<()>().await;
        }
    };
    #[cfg(not(unix))]
    let terminate = std::future::pending::<()>();

    let drained = async {
        games.wait_drained().await;
        // Let WebSocket tasks flush the final `Over` frame before closing.
        tokio::time::sleep(drain_grace).await;
    };

    tokio::select! {
        _ = ctrl_c => eprintln!("shutdown: SIGINT"),
        _ = terminate => eprintln!("shutdown: SIGTERM"),
        _ = drained => eprintln!("shutdown: drained (0 live games)"),
    }
}

/// The API reference (Scalar, reading relative `openapi.json`) and the
/// contract it shows, as generated in `crates/api`.
const DOCS: &str = include_str!("docs.html");
const OPENAPI: &str = include_str!("../../api/openapi.json");
const SCHEMA: &str = include_str!("../../api/schema.json");
const PROTOCOL_TS: &str = include_str!("../../api/protocol.ts");

fn served(kind: &'static str, body: &'static str) -> Response {
    ([(header::CONTENT_TYPE, kind)], body).into_response()
}

/// The HTTP endpoints, for the platforms served (any origin in
/// development).
fn cors(origins: &Option<Vec<String>>) -> CorsLayer {
    let layer = CorsLayer::new()
        .allow_methods([Method::GET, Method::POST])
        .allow_headers([header::CONTENT_TYPE, header::AUTHORIZATION]);
    match origins {
        Some(list) => layer.allow_origin(AllowOrigin::list(
            list.iter().filter_map(|o| HeaderValue::from_str(o).ok()),
        )),
        None => layer.allow_origin(AllowOrigin::any()),
    }
}

#[derive(serde::Deserialize)]
struct SeatsQuery {
    seats: Option<u8>,
}

/// The decks a game of `seats` plays: VEKN's suggested two-player
/// decklists for 2, else the decks the engine ships.
async fn catalog(Query(q): Query<SeatsQuery>) -> Json<Vec<(String, zvtes_api::DeckList)>> {
    Json(match q.seats {
        Some(2) => zvtes_host::two_player_catalog(),
        _ => zvtes_host::catalog(),
    })
}

/// The catalog's decks, each with what it is (protocol §10).
async fn catalog_decks() -> Json<Vec<zvtes_api::CatalogDeck>> {
    Json(zvtes_host::catalog_decks())
}

/// The measure at `path`, if it is of the served `weights`: each deck
/// with its catalog list and title (one the catalog no longer ships
/// dropped), the lowest VP share first; a deck whose event or date is not
/// the catalog's refuses the file.
fn load_taught(
    path: &std::path::Path,
    weights: Option<&str>,
) -> Result<zvtes_api::TaughtDecks, String> {
    let file: zvtes_api::DecksMeasure = std::fs::read(path)
        .map_err(|e| e.to_string())
        .and_then(|b| serde_json::from_slice(&b).map_err(|e| e.to_string()))?;
    if weights != Some(file.weights.as_str()) {
        return Err(format!("measures weights {}, not the served", file.weights));
    }
    let catalog: HashMap<String, zvtes_api::CatalogDeck> = zvtes_host::catalog_decks()
        .into_iter()
        .map(|d| (d.name.clone(), d))
        .collect();
    let mut decks = Vec::new();
    for strength in file.decks {
        let Some(deck) = catalog.get(&strength.name).cloned() else {
            continue;
        };
        if deck.event.as_ref() != Some(&strength.event)
            || deck.date.as_ref() != Some(&strength.date)
        {
            return Err(format!(
                "{}: not of {} {}",
                strength.name, strength.event, strength.date
            ));
        }
        decks.push(zvtes_api::TaughtDeck {
            title: deck.title,
            strength,
            list: deck.list,
        });
    }
    decks.sort_by(|a, b| a.strength.vp_share.total_cmp(&b.strength.vp_share));
    Ok(zvtes_api::TaughtDecks {
        weights: file.weights,
        engine: file.engine,
        measured: file.measured,
        measure: file.measure,
        decks,
    })
}

/// `GET /catalog/taught`: the served weights' measure, or 404.
fn taught(measure: Option<&zvtes_api::TaughtDecks>) -> Response {
    match measure {
        Some(m) => Json(m).into_response(),
        None => StatusCode::NOT_FOUND.into_response(),
    }
}

/// The cards the engine plays: KRCG id, and the name a decklist may give.
async fn cards() -> Json<Vec<(u32, String)>> {
    Json(zvtes_host::cards())
}

/// A deck checked for a game of `seats` (4 when absent): playable, or the
/// refusal `POST /games` would make.
async fn check_deck(
    Query(q): Query<SeatsQuery>,
    Json(list): Json<zvtes_api::DeckList>,
) -> Response {
    let seats = q.seats.unwrap_or(4);
    if !(2..=5).contains(&seats) {
        return refuse(StatusCode::BAD_REQUEST, SpecError::Seats { n: seats });
    }
    match zvtes_host::check_deck(&list, seats as usize) {
        Ok(()) => Json(json!({"playable": true})).into_response(),
        Err(e) => refuse(StatusCode::BAD_REQUEST, e),
    }
}

async fn version(State(app): State<Shared>) -> Json<serde_json::Value> {
    let mut profiles: Vec<String> = zvtes_host::BUILT_IN.iter().map(|s| s.to_string()).collect();
    profiles.extend(zvtes_policy::profiles::Profiles(app.policy.clone()).profiles());
    Json(json!({
        "protocol": zvtes_api::PROTOCOL_VERSION,
        "engine": zvtes_host::ENGINE,
        "profiles": profiles,
        "weights": app.policy.as_ref().map(|p| p.hash.clone()),
        "limits": {
            "seats": [2, 5],
            "humans": [1, 5],
            "time_limit": app.config.time_limit,
            "idle_timeout": app.config.idle.as_secs(),
            "games_per_hour": app.config.per_hour,
        },
    }))
}

/// The client's address: nginx's `X-Real-IP` (or `X-Forwarded-For`)
/// before the socket's.
fn address(headers: &HeaderMap, peer: SocketAddr) -> String {
    headers
        .get("x-real-ip")
        .or_else(|| headers.get("x-forwarded-for"))
        .and_then(|v| v.to_str().ok())
        .and_then(|v| v.split(',').next())
        .map(|v| v.trim().to_string())
        .unwrap_or_else(|| peer.ip().to_string())
}

fn refuse(status: StatusCode, e: SpecError) -> Response {
    (status, Json(e)).into_response()
}

async fn create(
    State(app): State<Shared>,
    ConnectInfo(peer): ConnectInfo<SocketAddr>,
    headers: HeaderMap,
    Json(mut spec): Json<GameSpec>,
) -> Response {
    // The deal's seed is the server's: a client's (or one guessed from the
    // clock) would let its player replay the deal and read the hidden
    // cards. A fixed one for the operator's playtests only.
    if !admin(&app, &headers) {
        spec.seed = Some(games::random_seed_128());
    }
    let seed_str = spec.seed.get_or_insert_with(games::random_seed_128);
    let Some(seed) = zvtes_api::parse_seed(seed_str) else {
        return refuse(StatusCode::BAD_REQUEST, SpecError::Seed);
    };
    if spec.time_limit.is_some_and(|t| t > app.config.time_limit) {
        return refuse(
            StatusCode::BAD_REQUEST,
            SpecError::TimeLimit {
                max: app.config.time_limit,
            },
        );
    }
    if !(2..=5).contains(&spec.seats.len()) {
        return refuse(
            StatusCode::BAD_REQUEST,
            SpecError::Seats {
                n: spec.seats.len().min(u8::MAX as usize) as u8,
            },
        );
    }
    let interactive = spec
        .seats
        .iter()
        .filter(|s| s.player.is_interactive())
        .count();
    if interactive == 0 {
        return refuse(StatusCode::BAD_REQUEST, SpecError::Humans { n: 0 });
    }
    let Some(_start_guard) = app.games.begin_start() else {
        return (StatusCode::SERVICE_UNAVAILABLE, "the server is draining").into_response();
    };
    if app.games.live() > app.config.max_games {
        return (
            StatusCode::SERVICE_UNAVAILABLE,
            "the server is full: try again later",
        )
            .into_response();
    }
    {
        let who = address(&headers, peer);
        let mut created = app.created.lock().unwrap();
        let mine = created.entry(who).or_default();
        mine.retain(|t| t.elapsed() < Duration::from_secs(3600));
        if mine.len() >= app.config.per_hour {
            return (StatusCode::TOO_MANY_REQUESTS, "too many games this hour").into_response();
        }
        mine.push(Instant::now());
    }
    let pool = match (spec.seats.len(), spec.bot_pool.unwrap_or_default()) {
        (2, _) => &app.two_player_pool,
        (_, zvtes_api::BotPool::Meta) => &app.meta_pool,
        (_, zvtes_api::BotPool::Mix) => &app.bot_pool,
    };
    let dealt = deal::deal(&mut spec, pool, seed);
    match games::start(
        &app.games,
        spec,
        dealt,
        app.policy.clone(),
        app.store.clone(),
        app.config.idle,
    )
    .await
    {
        Ok(created) => Json(created).into_response(),
        Err(e) => refuse(StatusCode::BAD_REQUEST, e),
    }
}

/// Redeems a seat's one-time claim code for its private WebSocket token.
async fn claim(
    State(app): State<Shared>,
    Path(id): Path<String>,
    Json(req): Json<zvtes_api::ClaimRequest>,
) -> Response {
    let Some(h) = app.games.get(&id) else {
        return StatusCode::NOT_FOUND.into_response();
    };
    match h.claim(&id, &req.claim, &app.store) {
        Ok((seat, token)) => Json(zvtes_api::ClaimResponse {
            game: id,
            seat,
            token,
        })
        .into_response(),
        Err(games::ClaimError::Invalid) => StatusCode::UNAUTHORIZED.into_response(),
        Err(games::ClaimError::AlreadyClaimed) => StatusCode::CONFLICT.into_response(),
    }
}

async fn record(State(app): State<Shared>, Path(id): Path<String>, headers: HeaderMap) -> Response {
    let Some(bearer) = headers
        .get("authorization")
        .and_then(|v| v.to_str().ok())
        .and_then(|v| v.strip_prefix("Bearer "))
    else {
        return StatusCode::UNAUTHORIZED.into_response();
    };
    // A game held answers from its thread; one gone from the store. Only
    // once permanently over: a resumable (`idle_timeout`/`server_restart`)
    // record still holds hidden cards for a future reconnect.
    let over = |r: GameRecord| match &r.result {
        Some(res)
            if !matches!(
                res.reason,
                zvtes_api::message::EndReason::IdleTimeout
                    | zvtes_api::message::EndReason::ServerRestart
            ) =>
        {
            Json(r).into_response()
        }
        _ => StatusCode::CONFLICT.into_response(),
    };
    if let Some(h) = app.games.get(&id) {
        if !h.authorize_record(&store::hash(bearer)) {
            return StatusCode::UNAUTHORIZED.into_response();
        }
        let (tx, rx) = oneshot::channel();
        if h.jobs.send(Job::Record(tx)).is_ok() {
            if let Ok(r) = rx.await {
                return over(r);
            }
        }
    }
    match app.records.record(&id, Some(&store::hash(bearer))).await {
        Some(r) => over(r),
        None => StatusCode::NOT_FOUND.into_response(),
    }
}

/// Whether the request carries the admin token.
fn admin(app: &App, headers: &HeaderMap) -> bool {
    let Some(want) = app.config.admin.as_deref() else {
        return false;
    };
    headers
        .get("authorization")
        .and_then(|v| v.to_str().ok())
        .and_then(|v| v.strip_prefix("Bearer "))
        .is_some_and(|t| store::hash(t) == want)
}

#[derive(serde::Deserialize)]
struct Since {
    /// Unix ms.
    since: Option<u64>,
    engine: Option<String>,
    limit: Option<i64>,
}

/// The games recorded, oldest first (the admin's: training pulls them).
async fn admin_games(
    State(app): State<Shared>,
    headers: HeaderMap,
    axum::extract::Query(q): axum::extract::Query<Since>,
) -> Response {
    if !admin(&app, &headers) {
        return StatusCode::UNAUTHORIZED.into_response();
    }
    let limit = q.limit.unwrap_or(1000).clamp(1, 10_000);
    match app.records.list(q.since, q.engine.as_deref(), limit).await {
        Ok(games) => Json(games).into_response(),
        Err(e) => (StatusCode::INTERNAL_SERVER_ERROR, e).into_response(),
    }
}

const MAX_FEEDBACK_RECEIPTS: usize = 64;
const MAX_FEEDBACK_REPLY_CHARS: usize = 4_000;

/// Public batch lookup of operator replies for per-report receipt tokens.
/// Tokens ride in the JSON request body so they stay out of URLs/access logs.
async fn feedback_replies(
    State(app): State<Shared>,
    Json(req): Json<zvtes_api::FeedbackRepliesRequest>,
) -> Response {
    if req.receipts.len() > MAX_FEEDBACK_RECEIPTS {
        return (
            StatusCode::BAD_REQUEST,
            format!("at most {MAX_FEEDBACK_RECEIPTS} receipts per request"),
        )
            .into_response();
    }
    match app.records.feedback_replies(&req.receipts).await {
        Ok(replies) => Json(zvtes_api::FeedbackRepliesResponse { replies }).into_response(),
        Err(e) => (StatusCode::INTERNAL_SERVER_ERROR, e).into_response(),
    }
}

#[derive(serde::Deserialize)]
struct FeedbackSince {
    /// Unix ms.
    since: Option<u64>,
    limit: Option<i64>,
}

/// The players' feedback, oldest first (the admin's: `intake` triages it).
async fn admin_feedback(
    State(app): State<Shared>,
    headers: HeaderMap,
    axum::extract::Query(q): axum::extract::Query<FeedbackSince>,
) -> Response {
    if !admin(&app, &headers) {
        return StatusCode::UNAUTHORIZED.into_response();
    }
    let limit = q.limit.unwrap_or(1000).clamp(1, 10_000);
    match app.records.feedback(q.since, limit).await {
        Ok(f) => Json(f).into_response(),
        Err(e) => (StatusCode::INTERNAL_SERVER_ERROR, e).into_response(),
    }
}

#[derive(serde::Deserialize)]
struct ReplyRequest {
    reply: String,
}

/// Persists an operator reply to a player feedback report outside
/// `game_entries`.
async fn admin_feedback_reply(
    State(app): State<Shared>,
    Path(id): Path<String>,
    headers: HeaderMap,
    Json(body): Json<ReplyRequest>,
) -> Response {
    if !admin(&app, &headers) {
        return StatusCode::UNAUTHORIZED.into_response();
    }
    let Some((game, n)) = store::parse_feedback_id(&id) else {
        return (StatusCode::BAD_REQUEST, "invalid feedback id").into_response();
    };
    let reply = body.reply.trim();
    if reply.is_empty() || reply.chars().count() > MAX_FEEDBACK_REPLY_CHARS {
        return (
            StatusCode::BAD_REQUEST,
            format!("reply: 1 to {MAX_FEEDBACK_REPLY_CHARS} characters"),
        )
            .into_response();
    }
    let now = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .expect("after 1970")
        .as_millis() as u64;
    match app.records.reply_feedback(game, n, reply, now).await {
        Ok(posted) => Json(posted).into_response(),
        Err(store::ReplyError::NotFound) => StatusCode::NOT_FOUND.into_response(),
        Err(store::ReplyError::Store(e)) => (StatusCode::INTERNAL_SERVER_ERROR, e).into_response(),
    }
}

/// Stops accepting new games and triggers clean process exit once all live
/// games finish.
async fn admin_drain(State(app): State<Shared>, headers: HeaderMap) -> Response {
    if !admin(&app, &headers) {
        return StatusCode::UNAUTHORIZED.into_response();
    }
    let live = app.games.drain();
    eprintln!("drain: requested ({live} live games remaining)");
    Json(json!({ "draining": true, "live": live })).into_response()
}

/// One game's record, as far as it went (the admin's).
async fn admin_record(
    State(app): State<Shared>,
    Path(id): Path<String>,
    headers: HeaderMap,
) -> Response {
    if !admin(&app, &headers) {
        return StatusCode::UNAUTHORIZED.into_response();
    }
    match app.records.record(&id, None).await {
        Some(r) => Json(r).into_response(),
        None => StatusCode::NOT_FOUND.into_response(),
    }
}

async fn socket(
    State(app): State<Shared>,
    Path(id): Path<String>,
    headers: HeaderMap,
    // Checked after the game: a client's `fetch` (no upgrade headers) finds
    // a game gone by its 404, as a browser's socket cannot tell it.
    ws: Result<WebSocketUpgrade, WebSocketUpgradeRejection>,
) -> Response {
    // A browser says where the page is from: only the platforms' pages
    // may open a seat's socket. Other clients send no origin (and could
    // send any): the seat's token is what lets them in.
    if let (Some(origins), Some(origin)) = (&app.config.origins, headers.get("origin")) {
        let origin = origin.to_str().unwrap_or("");
        if !origins.iter().any(|o| o == origin) {
            return StatusCode::FORBIDDEN.into_response();
        }
    }
    if app.games.get(&id).is_none() {
        if app.games.is_draining() {
            return StatusCode::SERVICE_UNAVAILABLE.into_response();
        }
        if app
            .records
            .live_on_other_slot(&id, app.games.id_prefix())
            .await
        {
            return StatusCode::SERVICE_UNAVAILABLE.into_response();
        }
        if !app.records.is_resumable(&id).await {
            return StatusCode::NOT_FOUND.into_response();
        }
    }
    match ws {
        Ok(ws) => ws.on_upgrade(move |s| serve(app, id, s)),
        Err(e) => e.into_response(),
    }
}

fn frame(outs: &[Out]) -> Vec<Ws> {
    outs.iter()
        .map(|o| Ws::Text(serde_json::to_string(o).expect("messages serialize").into()))
        .collect()
}

/// A refusal outside the game's numbering (before `join`).
fn unnumbered(e: Error) -> Ws {
    let o = Out {
        seq: 0,
        reply_to: None,
        message: Message::Error(e),
    };
    Ws::Text(
        serde_json::to_string(&o)
            .expect("messages serialize")
            .into(),
    )
}

/// Authenticated WebSocket role: either an interactive seat (with eviction
/// watch and live push channel) or a public spectator (with optional delay
/// buffer).
enum Role {
    Seat {
        seat: Seat,
        mine: u64,
        joins: watch::Receiver<u64>,
        push: mpsc::UnboundedReceiver<Vec<Out>>,
    },
    Spectator {
        rx: broadcast::Receiver<(Instant, Vec<Out>)>,
        delay: Duration,
        queue: VecDeque<(Instant, Vec<Out>)>,
        last_seq: u64,
    },
}

/// Detaches a seat's push channel when its WebSocket task exits.
struct SeatDetach {
    app: Shared,
    game: String,
    seat: Option<(Seat, u64)>,
}

impl Drop for SeatDetach {
    fn drop(&mut self) {
        if let Some((seat, mine)) = self.seat {
            if let Some(h) = self.app.games.get(&self.game) {
                h.detach_seat(seat, mine);
            }
        }
    }
}

/// Tells a connection its seat was joined elsewhere, and closes it.
async fn taken(mut ws: WebSocket) {
    let _ = ws.send(unnumbered(Error::SeatTaken)).await;
    let _ = ws.send(Ws::Close(None)).await;
}

async fn send_outs(ws: &mut WebSocket, outs: &[Out]) -> bool {
    for f in frame(outs) {
        if ws.send(f).await.is_err() {
            return false;
        }
    }
    true
}

/// Whether a spectator `join` snapshot/catch-up must wait out `delay` before
/// delivery (true whenever the game is live, `delay > 0`, and the frames carry
/// post-start state `seq > 0`).
fn delay_spectator_join(delay: Duration, live: bool, outs: &[Out]) -> bool {
    !delay.is_zero() && live && outs.iter().any(|o| o.seq > 0)
}

async fn serve(app: Shared, id: String, mut ws: WebSocket) {
    let mut role: Option<Role> = None;
    let mut detach = SeatDetach {
        app: app.clone(),
        game: id.clone(),
        seat: None,
    };
    let mut window = (Instant::now(), 0usize);
    let mut ping = tokio::time::interval(Duration::from_secs(30));
    loop {
        let msg = match &mut role {
            None => tokio::select! {
                m = ws.recv() => m,
                _ = ping.tick() => {
                    if ws.send(Ws::Ping(Default::default())).await.is_err() { return; }
                    continue;
                }
            },
            Some(Role::Seat {
                mine, joins, push, ..
            }) => tokio::select! {
                m = ws.recv() => m,
                // A newer join of the seat (`changed` fails once the game is
                // gone: then only the client's next command finds it over).
                Ok(()) = joins.changed() => {
                    if *joins.borrow() != *mine {
                        return taken(ws).await;
                    }
                    continue;
                }
                Some(outs) = push.recv() => {
                    if !send_outs(&mut ws, &outs).await {
                        return;
                    }
                    continue;
                }
                _ = ping.tick() => {
                    if ws.send(Ws::Ping(Default::default())).await.is_err() { return; }
                    continue;
                }
            },
            Some(Role::Spectator {
                rx,
                delay,
                queue,
                last_seq,
            }) => {
                let next_due = queue.front().map(|(at, _)| *at);
                tokio::select! {
                    m = ws.recv() => m,
                    res = rx.recv() => {
                        match res {
                            Ok((ts, outs)) => {
                                let fresh: Vec<Out> = outs
                                    .into_iter()
                                    .filter(|o| o.seq > *last_seq)
                                    .collect();
                                if fresh.is_empty() {
                                    continue;
                                }
                                if let Some(last) = fresh.last() {
                                    *last_seq = last.seq;
                                }
                                if delay.is_zero() {
                                    if !send_outs(&mut ws, &fresh).await {
                                        return;
                                    }
                                } else {
                                    queue.push_back((ts + *delay, fresh));
                                }
                            }
                            Err(broadcast::error::RecvError::Lagged(_)) => {
                                let _ = ws.send(Ws::Close(None)).await;
                                return;
                            }
                            Err(broadcast::error::RecvError::Closed) => return,
                        }
                        continue;
                    }
                    Some(()) = async {
                        let at = next_due?;
                        tokio::time::sleep_until(tokio::time::Instant::from_std(at)).await;
                        Some(())
                    } => {
                        let now = Instant::now();
                        while queue.front().is_some_and(|(at, _)| *at <= now) {
                            if let Some((_, outs)) = queue.pop_front() {
                                if !outs.is_empty() && !send_outs(&mut ws, &outs).await {
                                    return;
                                }
                            }
                        }
                        continue;
                    }
                    _ = ping.tick() => {
                        if ws.send(Ws::Ping(Default::default())).await.is_err() { return; }
                        continue;
                    }
                }
            }
        };
        let text = match msg {
            Some(Ok(Ws::Text(t))) => t.to_string(),
            Some(Ok(Ws::Close(_))) | None | Some(Err(_)) => return,
            Some(Ok(_)) => continue,
        };
        if window.0.elapsed() > app.config.rate_window {
            window = (Instant::now(), 0);
        }
        window.1 += 1;
        if window.1 > app.config.rate {
            if ws.send(unnumbered(Error::RateLimited)).await.is_err() {
                return;
            }
            continue;
        }
        let input = match serde_json::from_str::<In>(&text) {
            Ok(i) => i,
            Err(e) => {
                let _ = ws
                    .send(unnumbered(Error::Malformed {
                        reason: e.to_string(),
                    }))
                    .await;
                continue;
            }
        };
        let h = match app.games.get(&id) {
            Some(h) => h,
            None if role.is_none() => match &input.command {
                Command::Join { token: Some(t), .. } => {
                    match app.resume_if_needed(&id, &store::hash(t)).await {
                        Ok(h) => h,
                        Err(ResumeErr::Unauthorized) => {
                            let _ = ws.send(unnumbered(Error::NotJoined)).await;
                            continue;
                        }
                        Err(ResumeErr::Over) => {
                            let _ = ws.send(unnumbered(Error::Over)).await;
                            return;
                        }
                        Err(ResumeErr::Draining) => {
                            let _ = ws.send(Ws::Close(None)).await;
                            return;
                        }
                    }
                }
                _ => {
                    let _ = ws.send(unnumbered(Error::NotJoined)).await;
                    continue;
                }
            },
            None => {
                let _ = ws.send(unnumbered(Error::Over)).await;
                return;
            }
        };
        match &role {
            Some(Role::Seat { mine, joins, .. }) if *joins.borrow() != *mine => {
                return taken(ws).await;
            }
            Some(Role::Seat { .. }) => {}
            Some(Role::Spectator { .. }) => {
                match input.command {
                    Command::Join { after, .. } => {
                        let (tx, rx) = oneshot::channel();
                        if h.jobs
                            .send(Job::SpectatorJoin { after, reply: tx })
                            .is_err()
                        {
                            return;
                        }
                        let Ok(outs) = rx.await else { return };
                        let live = !h.over.load(std::sync::atomic::Ordering::Relaxed);
                        if let Some(Role::Spectator {
                            delay,
                            queue,
                            last_seq,
                            ..
                        }) = role.as_mut()
                        {
                            if let Some(last) = outs.last() {
                                *last_seq = (*last_seq).max(last.seq);
                            }
                            if delay_spectator_join(*delay, live, &outs) {
                                queue.push_back((Instant::now() + *delay, outs));
                                continue;
                            }
                        }
                        if !send_outs(&mut ws, &outs).await {
                            return;
                        }
                    }
                    _ => {
                        if ws.send(unnumbered(Error::NotYourTurn)).await.is_err() {
                            return;
                        }
                    }
                }
                continue;
            }
            None => match &input.command {
                Command::Join {
                    token: Some(t),
                    after,
                } => {
                    let hash = store::hash(t);
                    if let Some(conn) = h.join_seat(&hash) {
                        detach.seat = Some((conn.seat, conn.mine));
                        if h.jobs
                            .send(Job::Join {
                                seat: conn.seat,
                                mine: conn.mine,
                                push: conn.push_tx,
                                input,
                            })
                            .is_err()
                        {
                            return;
                        }
                        role = Some(Role::Seat {
                            seat: conn.seat,
                            mine: conn.mine,
                            joins: conn.joins,
                            push: conn.push_rx,
                        });
                        continue;
                    } else if h.is_spectator(&hash) {
                        // Subscribe before snapshotting so no live event is
                        // missed; `last_seq` deduplicates overlap.
                        let bcast = h.spectator_tx.subscribe();
                        let (tx, rx) = oneshot::channel();
                        if h.jobs
                            .send(Job::SpectatorJoin {
                                after: *after,
                                reply: tx,
                            })
                            .is_err()
                        {
                            return;
                        }
                        let Ok(outs) = rx.await else { return };
                        let last_seq = outs.last().map_or(0, |o| o.seq);
                        let live = !h.over.load(std::sync::atomic::Ordering::Relaxed);
                        let mut queue = VecDeque::new();
                        if delay_spectator_join(h.spectator_delay, live, &outs) {
                            queue.push_back((Instant::now() + h.spectator_delay, outs));
                        } else if !send_outs(&mut ws, &outs).await {
                            return;
                        }
                        role = Some(Role::Spectator {
                            rx: bcast,
                            delay: h.spectator_delay,
                            queue,
                            last_seq,
                        });
                        continue;
                    } else {
                        let _ = ws.send(unnumbered(Error::NotJoined)).await;
                        continue;
                    }
                }
                _ => {
                    let _ = ws.send(unnumbered(Error::NotJoined)).await;
                    continue;
                }
            },
        }
        let seat = match &role {
            Some(Role::Seat { seat, .. }) => *seat,
            _ => continue,
        };
        if h.jobs
            .send(Job::Command {
                seat,
                input,
                reply: None,
            })
            .is_err()
        {
            return;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// `GET /catalog/decks`: the catalog's decks in its order, each with
    /// its kind (the New Blood starters apart from the precons) and title,
    /// a tournament winner with its archive's id, event and date, the
    /// last 18 months' only (owner, 2026-11-28).
    #[tokio::test]
    async fn the_catalog_says_what_each_deck_is() {
        let Json(decks) = catalog_decks().await;
        let Json(lists) = catalog(Query(SeatsQuery { seats: None })).await;
        let names: Vec<&str> = decks.iter().map(|d| d.name.as_str()).collect();
        let listed: Vec<&str> = lists.iter().map(|(n, _)| n.as_str()).collect();
        assert_eq!(names, listed);
        assert!(decks.iter().zip(&lists).all(|(d, (_, l))| d.list == *l));
        let precon = &decks[0];
        assert_eq!(precon.kind, zvtes_api::DeckKind::Precon);
        assert_eq!(
            (precon.name.as_str(), precon.title.as_str()),
            ("Hecata (Fifth Edition)", "Hecata")
        );
        assert_eq!(
            (&precon.twda, &precon.event, &precon.date),
            (&None, &None, &None)
        );
        let months = |d: &str| {
            let n = |r: std::ops::Range<usize>| d[r].parse::<u32>().unwrap();
            (n(0..4) * 12 + n(5..7), n(8..10))
        };
        let twda: Vec<&str> = decks
            .iter()
            .filter(|d| d.kind == zvtes_api::DeckKind::Twda)
            .map(|d| d.date.as_deref().expect("a TWDA date"))
            .collect();
        let (newest, day) = months(twda.iter().max().expect("TWDA decks"));
        assert!(twda.iter().all(|d| months(d) >= (newest - 18, day.min(28))));
        let nosfe = decks
            .iter()
            .find(|d| d.name == "Protected Nosfe (French National Championship 2026, 2026-10-31)")
            .expect("a TWDA deck");
        assert_eq!(nosfe.kind, zvtes_api::DeckKind::Twda);
        assert_eq!(nosfe.title, "Protected Nosfe");
        assert_eq!(nosfe.twda.as_deref(), Some("13411"));
        assert_eq!(
            nosfe.event.as_deref(),
            Some("French National Championship 2026")
        );
        assert_eq!(nosfe.date.as_deref(), Some("2026-10-31"));
        // A title and an event with parentheses of their own.
        let named = |n: &str| decks.iter().find(|d| d.name == n).expect("a TWDA deck");
        let kemet = named("Brasília (Kemet) (Six Seven, 2026-07-26)");
        assert_eq!(kemet.title, "Brasília (Kemet)");
        assert_eq!(kemet.event.as_deref(), Some("Six Seven"));
        let apedemak = named("Unnamed (Rage of Apedemak (JOL), 2025-12-15)");
        assert_eq!(apedemak.title, "Unnamed");
        assert_eq!(apedemak.event.as_deref(), Some("Rage of Apedemak (JOL)"));
        let starter = decks
            .iter()
            .find(|d| d.name == zvtes::decks::Deck::mini(0).name)
            .expect("a New Blood starter");
        assert_eq!(starter.kind, zvtes_api::DeckKind::Starter);
        let count = |k| decks.iter().filter(|d| d.kind == k).count();
        assert_eq!(count(zvtes_api::DeckKind::Twda), zvtes::twda::TWDA.len());
        assert_eq!(
            count(zvtes_api::DeckKind::Starter),
            zvtes::crypt::MINI_PRECONS.len()
        );
    }

    /// `GET /catalog` keeps the shipped decks; `?seats=2` gives VEKN's
    /// two-player lists (protocol.md §10).
    #[tokio::test]
    async fn the_catalog_serves_the_two_player_lists_when_asked() {
        let all = catalog(Query(SeatsQuery { seats: None })).await.0;
        let four = catalog(Query(SeatsQuery { seats: Some(4) })).await.0;
        let two = catalog(Query(SeatsQuery { seats: Some(2) })).await.0;
        assert_eq!(all, zvtes_host::catalog());
        assert_eq!(four, all);
        assert_eq!(two, zvtes_host::two_player_catalog());
        assert!(two.iter().all(|(name, _)| name.starts_with("2-player: ")));
    }

    const FIXTURE: &str = concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/tests/fixtures/taught.decks.json"
    );
    const MEASURED: &str = "b9035931a5276ec68d7c8c03b516861df8502d475a670579b9615cdc6c870d65";

    /// `GET /catalog/taught` (protocol.md §10): the served weights'
    /// measure, the weakest deck first, each with its catalog list; a
    /// deck the catalog no longer ships dropped.
    #[tokio::test]
    async fn the_served_weights_measure_is_served_weakest_first() {
        let m = load_taught(std::path::Path::new(FIXTURE), Some(MEASURED)).unwrap();
        let r = taught(Some(&m));
        assert_eq!(r.status(), StatusCode::OK);
        let body = axum::body::to_bytes(r.into_body(), usize::MAX)
            .await
            .unwrap();
        let v: serde_json::Value = serde_json::from_slice(&body).unwrap();
        assert_eq!(v["weights"], MEASURED);
        let names: Vec<&str> = v["decks"]
            .as_array()
            .unwrap()
            .iter()
            .map(|d| d["name"].as_str().unwrap())
            .collect();
        assert_eq!(
            names,
            [
                "Protected Nosfe (French National Championship 2026, 2026-10-31)",
                "Brasília (Kemet) (Six Seven, 2026-07-26)",
            ]
        );
        let titles: Vec<&str> = v["decks"]
            .as_array()
            .unwrap()
            .iter()
            .map(|d| d["title"].as_str().unwrap())
            .collect();
        assert_eq!(titles, ["Protected Nosfe", "Brasília (Kemet)"]);
        let catalog: HashMap<_, _> = zvtes_host::catalog().into_iter().collect();
        assert_eq!(
            v["decks"][0]["list"],
            json!(catalog[names[0]]),
            "its catalog list"
        );
        assert_eq!(v["decks"][0]["vp_share"], 0.2);
        assert_eq!(v["decks"][0]["event"], "French National Championship 2026");
    }

    /// A measure of other weights than those served, or none: not served.
    #[test]
    fn another_weights_measure_is_not_served() {
        let path = std::path::Path::new(FIXTURE);
        assert!(load_taught(path, Some("other")).is_err());
        assert!(load_taught(path, None).is_err());
        assert_eq!(taught(None).status(), StatusCode::NOT_FOUND);
    }

    /// A deck whose event or date is not the catalog's: the file is not
    /// served (its `TaughtDeck` would carry the wrong ones).
    #[test]
    fn a_measure_misnaming_an_event_is_not_served() {
        let file = std::fs::read_to_string(FIXTURE).unwrap();
        let wrong = file.replace(
            r#""event": "French National Championship 2026""#,
            r#""event": "WoN Event 1""#,
        );
        assert_ne!(file, wrong);
        let path = std::env::temp_dir().join(format!("taught-{}.json", std::process::id()));
        std::fs::write(&path, wrong).unwrap();
        let r = load_taught(&path, Some(MEASURED));
        std::fs::remove_file(&path).unwrap();
        assert!(r.unwrap_err().starts_with("Protected Nosfe"));
    }

    async fn checked(
        seats: Option<u8>,
        list: zvtes_api::DeckList,
    ) -> (StatusCode, serde_json::Value) {
        let r = check_deck(Query(SeatsQuery { seats }), Json(list)).await;
        let status = r.status();
        let body = axum::body::to_bytes(r.into_body(), usize::MAX)
            .await
            .unwrap();
        (status, serde_json::from_slice(&body).unwrap())
    }

    /// `POST /decks/check` (protocol.md §10): a precon playable, a card
    /// outside the pool named, a list by card names resolved, a
    /// two-player table's rules under `seats=2`.
    #[tokio::test]
    async fn a_deck_is_checked_without_a_game() {
        let precon = zvtes_host::catalog()[0].1.clone();
        assert_eq!(
            checked(None, precon.clone()).await,
            (StatusCode::OK, json!({"playable": true}))
        );
        let mut outside = precon.clone();
        // Anthelios, The Red Star: banned, never in the pool, by its id.
        outside.insert("100074".into(), 1);
        outside.insert("Not A Card".into(), 1);
        assert_eq!(
            checked(None, outside).await,
            (
                StatusCode::BAD_REQUEST,
                json!({"error": "unsupported", "seat": 0, "cards": ["100074", "Not A Card"]})
            )
        );
        let names: std::collections::HashMap<u32, String> =
            zvtes_host::cards().into_iter().collect();
        let by_name: zvtes_api::DeckList = precon
            .iter()
            .map(|(id, &n)| (names[&id.parse::<u32>().unwrap()].to_uppercase(), n))
            .collect();
        assert_eq!(
            checked(None, by_name).await,
            (StatusCode::OK, json!({"playable": true}))
        );
        let (status, body) = checked(Some(2), precon.clone()).await;
        assert_eq!(
            (status, &body["error"]),
            (StatusCode::BAD_REQUEST, &json!("two_player_deck"))
        );
        let (status, body) = checked(Some(6), precon.clone()).await;
        assert_eq!(
            (status, body),
            (StatusCode::BAD_REQUEST, json!({"error": "seats", "n": 6}))
        );
        let two = zvtes_host::two_player_catalog()[0].1.clone();
        assert_eq!(
            checked(Some(2), two).await,
            (StatusCode::OK, json!({"playable": true}))
        );
    }

    /// `GET /cards`: every card the engine plays, once, by the name a
    /// decklist may give for it.
    #[tokio::test]
    async fn the_cards_are_listed_by_the_names_a_deck_takes() {
        let all = cards().await.0;
        let ids: std::collections::HashSet<u32> = all.iter().map(|&(id, _)| id).collect();
        let names: std::collections::HashSet<&str> = all.iter().map(|(_, n)| n.as_str()).collect();
        assert_eq!((ids.len(), names.len()), (all.len(), all.len()));
        for (name, deck) in zvtes_host::catalog() {
            for id in deck.keys() {
                assert!(ids.contains(&id.parse().unwrap()), "{name}: {id}");
            }
        }
    }

    #[test]
    fn spectator_delay_gates_midgame_join_snapshots() {
        let dummy = |seq| Out {
            seq,
            reply_to: None,
            message: Message::Error(Error::Over),
        };
        let d = Duration::from_secs(5);
        assert!(!delay_spectator_join(Duration::ZERO, true, &[dummy(3)]));
        assert!(!delay_spectator_join(d, true, &[dummy(0)]));
        assert!(delay_spectator_join(d, true, &[dummy(3)]));
        assert!(!delay_spectator_join(d, false, &[dummy(3)]));
    }

    /// `POST /admin/drain` requires admin auth, rejects `POST /games` with 503,
    /// and lets `shutdown_signal` complete once the last live game ends.
    #[tokio::test]
    async fn admin_drain_auth_refuses_new_games_and_exits_when_last_game_ends() {
        let dir = std::env::temp_dir().join(format!("zvtes-admin-drain-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        let store = Store::open(None, dir.clone()).await;
        let (tx, rx) = mpsc::unbounded_channel();
        tokio::spawn(store.clone().run(rx));

        let admin_secret = "test-admin-secret";
        let app = Arc::new(App {
            config: Config {
                origins: None,
                max_games: 8,
                per_hour: 30,
                idle: Duration::from_secs(60),
                time_limit: 200,
                rate: 20,
                rate_window: Duration::from_secs(1),
                admin: Some(store::hash(admin_secret)),
            },
            games: Games::new(Some("a-".into())),
            policy: None,
            taught: None,
            bot_pool: deal::pool(None),
            meta_pool: deal::meta_pool(None),
            two_player_pool: deal::two_player_pool(),
            store: tx.clone(),
            records: store.clone(),
            created: Mutex::new(HashMap::new()),
            resuming: Mutex::new(HashMap::new()),
        });

        // Unauthorized drain rejected.
        let r = admin_drain(State(app.clone()), HeaderMap::new()).await;
        assert_eq!(r.status(), StatusCode::UNAUTHORIZED);

        // Create a live game before draining: ID carries `a-` prefix.
        let deck = zvtes_host::catalog()[0].1.clone();
        let make_spec = || GameSpec {
            seats: (0..4)
                .map(|i| zvtes_api::SeatSpec {
                    name: format!("S{i}"),
                    deck: deck.clone(),
                    player: if i == 0 {
                        zvtes_api::Player::Human {
                            settings: Default::default(),
                        }
                    } else {
                        zvtes_api::Player::Bot {
                            profile: "aggro_bleed".into(),
                        }
                    },
                })
                .collect(),
            seed: None,
            time_limit: Some(40),
            spectator_delay: None,
            client: None,
            bot_pool: None,
        };
        let peer: SocketAddr = "127.0.0.1:12345".parse().unwrap();
        let created_res = create(
            State(app.clone()),
            ConnectInfo(peer),
            HeaderMap::new(),
            Json(make_spec()),
        )
        .await;
        assert_eq!(created_res.status(), StatusCode::OK);
        let body = axum::body::to_bytes(created_res.into_body(), usize::MAX)
            .await
            .unwrap();
        let created: zvtes_api::message::CreatedGame = serde_json::from_slice(&body).unwrap();
        assert!(created.game.starts_with("a-"));

        // Authenticated drain returns 200 with live count = 1.
        let mut auth = HeaderMap::new();
        auth.insert(
            header::AUTHORIZATION,
            HeaderValue::from_str(&format!("Bearer {admin_secret}")).unwrap(),
        );
        let drain_res = admin_drain(State(app.clone()), auth).await;
        assert_eq!(drain_res.status(), StatusCode::OK);
        let dbody: serde_json::Value = serde_json::from_slice(
            &axum::body::to_bytes(drain_res.into_body(), usize::MAX)
                .await
                .unwrap(),
        )
        .unwrap();
        assert_eq!(dbody, json!({ "draining": true, "live": 1 }));

        // New games refused with 503 while draining.
        let refused = create(
            State(app.clone()),
            ConnectInfo(peer),
            HeaderMap::new(),
            Json(make_spec()),
        )
        .await;
        assert_eq!(refused.status(), StatusCode::SERVICE_UNAVAILABLE);

        // End the live game and confirm `shutdown_signal` resolves cleanly.
        let shutdown = tokio::spawn(shutdown_signal(
            app.games.clone(),
            Duration::from_millis(10),
            #[cfg(unix)]
            None,
        ));
        let h = app.games.get(&created.game).unwrap();
        let (seat, token) = h
            .claim(&created.game, &created.seats[0].claim, &app.store)
            .unwrap();
        let conn = h.join_seat(&store::hash(&token)).unwrap();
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
        let (rtx, rrx) = oneshot::channel();
        h.jobs
            .send(Job::Command {
                seat,
                input: In {
                    id: None,
                    command: Command::Leave,
                },
                reply: Some(rtx),
            })
            .unwrap();
        let _ = rrx.await;

        tokio::time::timeout(Duration::from_secs(5), shutdown)
            .await
            .expect("shutdown_signal finishes after last live game ends")
            .unwrap();
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// `resume_if_needed` refuses when draining or when a sibling slot owns
    /// the live game (`result: None`), and `socket()` returns 503 so nginx
    /// fails over to the owning slot.
    #[tokio::test]
    async fn resume_and_socket_respect_drain_and_sibling_slot() {
        use axum::extract::FromRequestParts;

        let dir = std::env::temp_dir().join(format!("zvtes-socket-slot-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        let store = Store::open(None, dir.clone()).await;
        let (tx, rx) = mpsc::unbounded_channel();
        tokio::spawn(store.clone().run(rx));

        let make_app = |prefix: &str| {
            Arc::new(App {
                config: Config {
                    origins: None,
                    max_games: 8,
                    per_hour: 30,
                    idle: Duration::from_secs(60),
                    time_limit: 200,
                    rate: 20,
                    rate_window: Duration::from_secs(1),
                    admin: None,
                },
                games: Games::new(Some(prefix.into())),
                policy: None,
                taught: None,
                bot_pool: deal::pool(None),
                meta_pool: deal::meta_pool(None),
                two_player_pool: deal::two_player_pool(),
                store: tx.clone(),
                records: store.clone(),
                created: Mutex::new(HashMap::new()),
                resuming: Mutex::new(HashMap::new()),
            })
        };

        let app_a = make_app("a-");
        let app_b = make_app("b-");

        // Start a game on slot `b-` and flush so `store` records `slot = "b-"`.
        let deck = zvtes_host::catalog()[0].1.clone();
        let spec = GameSpec {
            seats: (0..4)
                .map(|i| zvtes_api::SeatSpec {
                    name: format!("S{i}"),
                    deck: deck.clone(),
                    player: if i == 0 {
                        zvtes_api::Player::Human {
                            settings: Default::default(),
                        }
                    } else {
                        zvtes_api::Player::Bot {
                            profile: "aggro_bleed".into(),
                        }
                    },
                })
                .collect(),
            seed: None,
            time_limit: Some(40),
            spectator_delay: None,
            client: None,
            bot_pool: None,
        };
        let created = games::start(
            &app_b.games,
            spec,
            vec![None; 4],
            None,
            tx.clone(),
            Duration::from_secs(60),
        )
        .await
        .unwrap();
        let h_b = app_b.games.get(&created.game).unwrap();
        let (_, token) = h_b
            .claim(&created.game, &created.seats[0].claim, &tx)
            .unwrap();
        let token_hash = store::hash(&token);
        let (ftx, frx) = oneshot::channel();
        tx.send(Put::Flush(ftx)).unwrap();
        frx.await.unwrap();

        // Slot `a-` refuses lazy resume of `b-`'s live game (`result: None`).
        assert!(matches!(
            app_a.resume_if_needed(&created.game, &token_hash).await,
            Err(ResumeErr::Over)
        ));

        let check_socket = |app: Shared, id: String| async move {
            let req = axum::http::Request::builder()
                .uri(format!("/games/{id}/ws"))
                .body(())
                .unwrap();
            let (mut parts, ()) = req.into_parts();
            let ws = WebSocketUpgrade::from_request_parts(&mut parts, &app).await;
            socket(State(app), Path(id), HeaderMap::new(), ws)
                .await
                .status()
        };

        // `socket()` returns 503 for `b-`'s live game so nginx fails over to
        // `@zvtes_other`, and 404 for a nonexistent game while not draining.
        assert_eq!(
            check_socket(app_a.clone(), created.game.clone()).await,
            StatusCode::SERVICE_UNAVAILABLE
        );
        assert_eq!(
            check_socket(app_a.clone(), "a-unknown".into()).await,
            StatusCode::NOT_FOUND
        );

        // Once draining, `resume_if_needed` returns `Draining` and unknown
        // games on `/ws` also return 503 so nginx fails over to the new slot.
        app_a.games.drain();
        assert!(matches!(
            app_a.resume_if_needed(&created.game, &token_hash).await,
            Err(ResumeErr::Draining)
        ));
        assert_eq!(
            check_socket(app_a.clone(), "a-unknown".into()).await,
            StatusCode::SERVICE_UNAVAILABLE
        );

        let _ = std::fs::remove_dir_all(&dir);
    }

    /// Both unprefixed (`/...`) and version-prefixed (`/v3/...`) routes expose
    /// the same HTTP, WebSocket, docs, schema, and TypeScript contract surface.
    #[tokio::test]
    async fn versioned_and_unprefixed_routes_serve_identical_surface() {
        use axum::body::Body;
        use axum::http::Request;
        use tower::ServiceExt;

        let dir = std::env::temp_dir().join(format!("zvtes-v3-routes-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        let store = Store::open(None, dir.clone()).await;
        let (tx, rx) = mpsc::unbounded_channel();
        tokio::spawn(store.clone().run(rx));

        let app = Arc::new(App {
            config: Config {
                origins: None,
                max_games: 8,
                per_hour: 30,
                idle: Duration::from_secs(60),
                time_limit: 200,
                rate: 20,
                rate_window: Duration::from_secs(1),
                admin: Some(store::hash("secret")),
            },
            games: Games::default(),
            policy: None,
            taught: None,
            bot_pool: deal::pool(None),
            meta_pool: deal::meta_pool(None),
            two_player_pool: deal::two_player_pool(),
            store: tx,
            records: store,
            created: Mutex::new(HashMap::new()),
            resuming: Mutex::new(HashMap::new()),
        });
        let router = build_router(app);
        let prefix = zvtes_api::protocol_prefix();
        assert_eq!(prefix, "/v3");

        let send = |req: Request<Body>| {
            let r = router.clone();
            async move {
                let res = r.oneshot(req).await.unwrap();
                let status = res.status();
                let loc = res
                    .headers()
                    .get(header::LOCATION)
                    .and_then(|v| v.to_str().ok())
                    .map(str::to_string);
                let bytes = axum::body::to_bytes(res.into_body(), usize::MAX)
                    .await
                    .unwrap();
                (status, loc, bytes)
            }
        };

        // Root redirects stay within their own mount (`/docs` vs `/v3/docs`).
        for (path, want) in [
            ("/", "/docs"),
            (prefix.as_str(), "/v3/docs"),
            ("/v3/", "/v3/docs"),
        ] {
            let (status, loc, _) = send(Request::get(path).body(Body::empty()).unwrap()).await;
            assert_eq!(status, StatusCode::SEE_OTHER, "{path}");
            assert_eq!(loc.as_deref(), Some(want), "{path}");
        }

        // Docs, OpenAPI, JSON Schema, TypeScript, health, version, and catalog
        // serve identical bodies at both `/` and `/v3`.
        for suffix in [
            "/docs",
            "/openapi.json",
            "/schema.json",
            "/protocol.ts",
            "/health",
            "/version",
            "/catalog",
            "/catalog/decks",
            "/cards",
        ] {
            let (s0, _, b0) = send(Request::get(suffix).body(Body::empty()).unwrap()).await;
            let (s1, _, b1) = send(
                Request::get(format!("{prefix}{suffix}"))
                    .body(Body::empty())
                    .unwrap(),
            )
            .await;
            assert_eq!(s0, StatusCode::OK, "{suffix}");
            assert_eq!(s1, StatusCode::OK, "{prefix}{suffix}");
            assert_eq!(b0, b1, "{suffix} body mismatch");
        }

        let (_, _, docs_body) = send(Request::get("/v3/docs").body(Body::empty()).unwrap()).await;
        assert!(
            std::str::from_utf8(&docs_body)
                .unwrap()
                .contains(r#"url: "openapi.json""#),
            "docs.html must load openapi.json relatively"
        );

        let (_, _, oa_body) = send(
            Request::get("/v3/openapi.json")
                .body(Body::empty())
                .unwrap(),
        )
        .await;
        let oa: serde_json::Value = serde_json::from_slice(&oa_body).unwrap();
        assert_eq!(oa["servers"][0]["url"], "https://engine.krcg.org/v3");
        assert_eq!(oa["servers"][1]["url"], "https://engine.krcg.org");

        // Creating a game via `/v3/games`, claiming via `/v3/games/{id}/claim`,
        // probing `/ws` and `/record` on both prefixed and unprefixed paths.
        let deck = zvtes_host::catalog()[0].1.clone();
        let spec = GameSpec {
            seats: (0..4)
                .map(|i| zvtes_api::SeatSpec {
                    name: format!("S{i}"),
                    deck: deck.clone(),
                    player: if i == 0 {
                        zvtes_api::Player::Human {
                            settings: Default::default(),
                        }
                    } else {
                        zvtes_api::Player::Bot {
                            profile: "aggro_bleed".into(),
                        }
                    },
                })
                .collect(),
            seed: None,
            time_limit: Some(40),
            spectator_delay: None,
            client: None,
            bot_pool: None,
        };
        let peer: SocketAddr = "127.0.0.1:12345".parse().unwrap();
        let mut create_req = Request::post("/v3/games")
            .header(header::CONTENT_TYPE, "application/json")
            .body(Body::from(serde_json::to_vec(&spec).unwrap()))
            .unwrap();
        create_req.extensions_mut().insert(ConnectInfo(peer));
        let (st, _, body) = send(create_req).await;
        assert_eq!(st, StatusCode::OK);
        let created: zvtes_api::message::CreatedGame = serde_json::from_slice(&body).unwrap();

        let claim_req = Request::post(format!("/v3/games/{}/claim", created.game))
            .header(header::CONTENT_TYPE, "application/json")
            .body(Body::from(
                serde_json::to_vec(&zvtes_api::ClaimRequest {
                    claim: created.seats[0].claim.clone(),
                })
                .unwrap(),
            ))
            .unwrap();
        let (st, _, body) = send(claim_req).await;
        assert_eq!(st, StatusCode::OK);
        let claimed: zvtes_api::ClaimResponse = serde_json::from_slice(&body).unwrap();

        // Both `/games/{id}/ws` and `/v3/games/{id}/ws` find the live game
        // (returning upgrade rejection instead of 404).
        for ws_path in [
            format!("/games/{}/ws", created.game),
            format!("/v3/games/{}/ws", created.game),
        ] {
            let (ws_st, _, _) = send(Request::get(&ws_path).body(Body::empty()).unwrap()).await;
            assert_ne!(ws_st, StatusCode::NOT_FOUND, "{ws_path}");
        }

        // `/record` is 409 while live; `/v3/admin/drain` checks auth.
        for rec_path in [
            format!("/games/{}/record", created.game),
            format!("/v3/games/{}/record", created.game),
        ] {
            let req = Request::get(&rec_path)
                .header(header::AUTHORIZATION, format!("Bearer {}", claimed.token))
                .body(Body::empty())
                .unwrap();
            let (rec_st, _, _) = send(req).await;
            assert_eq!(rec_st, StatusCode::CONFLICT, "{rec_path}");
        }
        let (drain_st, _, _) = send(
            Request::post("/v3/admin/drain")
                .body(Body::empty())
                .unwrap(),
        )
        .await;
        assert_eq!(drain_st, StatusCode::UNAUTHORIZED);

        let _ = std::fs::remove_dir_all(&dir);
    }

    #[tokio::test]
    async fn feedback_receipt_reply_and_batch_lookup_flow() {
        use axum::body::Body;
        use axum::http::Request;
        use tower::ServiceExt;

        let dir = std::env::temp_dir().join(format!(
            "zvtes-feedback-http-{}-{}",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        ));
        let _ = std::fs::remove_dir_all(&dir);
        let admin_secret = "reply-admin-secret";
        let records = store::Store::open(None, dir.clone()).await;
        let (store_tx, store_rx) = tokio::sync::mpsc::unbounded_channel();
        tokio::spawn(records.clone().run(store_rx));
        let app = Arc::new(App {
            config: Config {
                origins: None,
                max_games: 16,
                per_hour: 100,
                idle: Duration::from_secs(60),
                time_limit: 200,
                rate: 20,
                rate_window: Duration::from_secs(1),
                admin: Some(store::hash(admin_secret)),
            },
            games: Games::default(),
            policy: None,
            taught: None,
            bot_pool: deal::pool(None),
            meta_pool: deal::meta_pool(None),
            two_player_pool: deal::two_player_pool(),
            store: store_tx,
            records,
            created: Mutex::new(HashMap::new()),
            resuming: Mutex::new(HashMap::new()),
        });
        let router = build_router(app.clone());
        let send = |req: Request<Body>| {
            let r = router.clone();
            async move {
                let res = r.oneshot(req).await.unwrap();
                let status = res.status();
                let body = axum::body::to_bytes(res.into_body(), usize::MAX)
                    .await
                    .unwrap();
                (status, body)
            }
        };

        let (_, deck) = zvtes_host::catalog().into_iter().next().unwrap();
        let spec = GameSpec {
            seats: (0..4)
                .map(|i| zvtes_api::SeatSpec {
                    name: format!("S{i}"),
                    deck: deck.clone(),
                    player: if i == 0 {
                        zvtes_api::Player::Human {
                            settings: Default::default(),
                        }
                    } else {
                        zvtes_api::Player::Bot {
                            profile: "aggro_bleed".into(),
                        }
                    },
                })
                .collect(),
            seed: None,
            time_limit: Some(20),
            spectator_delay: None,
            client: None,
            bot_pool: None,
        };
        let peer: SocketAddr = "127.0.0.1:12345".parse().unwrap();
        let mut create_req = Request::post("/v3/games")
            .header(header::CONTENT_TYPE, "application/json")
            .body(Body::from(serde_json::to_vec(&spec).unwrap()))
            .unwrap();
        create_req.extensions_mut().insert(ConnectInfo(peer));
        let (st, body) = send(create_req).await;
        assert_eq!(st, StatusCode::OK);
        let created: zvtes_api::message::CreatedGame = serde_json::from_slice(&body).unwrap();

        let h = app.games.get(&created.game).unwrap();
        let (seat, token) = h
            .claim(&created.game, &created.seats[0].claim, &app.store)
            .unwrap();
        let conn = h.join_seat(&store::hash(&token)).unwrap();
        h.jobs
            .send(Job::Join {
                seat,
                mine: conn.mine,
                push: conn.push_tx,
                input: In {
                    id: Some(1),
                    command: Command::Join {
                        token: None,
                        after: None,
                    },
                },
            })
            .unwrap();

        let (rtx, rrx) = oneshot::channel();
        h.jobs
            .send(Job::Command {
                seat,
                input: In {
                    id: Some(2),
                    command: Command::Feedback {
                        text: "Card rim felt noisy".into(),
                    },
                },
                reply: Some(rtx),
            })
            .unwrap();
        let outs = rrx.await.unwrap();
        let (decision, receipt) = outs
            .iter()
            .find_map(|o| match &o.message {
                zvtes_api::Message::Noted { decision, receipt } => {
                    Some((*decision, receipt.clone()))
                }
                _ => None,
            })
            .expect("noted message");
        let receipt = receipt.expect("128-bit receipt token");
        assert_eq!(receipt.len(), 32);
        assert!(receipt
            .bytes()
            .all(|b| matches!(b, b'0'..=b'9' | b'a'..=b'f')));

        // Flush store writes before querying HTTP endpoints.
        let (ftx, frx) = oneshot::channel();
        app.store.send(store::Put::Flush(ftx)).unwrap();
        frx.await.unwrap();

        let auth = format!("Bearer {admin_secret}");
        let (st, body) = send(
            Request::get("/v3/admin/feedback")
                .header(header::AUTHORIZATION, &auth)
                .body(Body::empty())
                .unwrap(),
        )
        .await;
        assert_eq!(st, StatusCode::OK);
        let rows: Vec<serde_json::Value> = serde_json::from_slice(&body).unwrap();
        assert_eq!(rows.len(), 1);
        let fid = rows[0]["id"].as_str().unwrap().to_string();
        assert_eq!(rows[0]["game"].as_str(), Some(created.game.as_str()));
        assert_eq!(rows[0]["has_receipt"].as_bool(), Some(true));
        assert!(rows[0].get("reply").is_none());

        // Public batch lookup before reply returns empty list.
        let lookup_body = serde_json::to_vec(&zvtes_api::FeedbackRepliesRequest {
            receipts: vec![receipt.clone(), "deadbeef".into()],
        })
        .unwrap();
        let (st, body) = send(
            Request::post("/v3/feedback/replies")
                .header(header::CONTENT_TYPE, "application/json")
                .body(Body::from(lookup_body.clone()))
                .unwrap(),
        )
        .await;
        assert_eq!(st, StatusCode::OK);
        let empty: zvtes_api::FeedbackRepliesResponse = serde_json::from_slice(&body).unwrap();
        assert!(empty.replies.is_empty());

        // Auth / validation / 404 checks on admin reply endpoint.
        let reply_path = format!("/v3/admin/feedback/{fid}/reply");
        let (st, _) = send(
            Request::post(&reply_path)
                .header(header::CONTENT_TYPE, "application/json")
                .body(Body::from(r#"{"reply":"thanks"}"#))
                .unwrap(),
        )
        .await;
        assert_eq!(st, StatusCode::UNAUTHORIZED);

        let (st, _) = send(
            Request::post(&reply_path)
                .header(header::AUTHORIZATION, &auth)
                .header(header::CONTENT_TYPE, "application/json")
                .body(Body::from(r#"{"reply":"   "}"#))
                .unwrap(),
        )
        .await;
        assert_eq!(st, StatusCode::BAD_REQUEST);

        let (st, _) = send(
            Request::post("/v3/admin/feedback/no-such-game:0/reply")
                .header(header::AUTHORIZATION, &auth)
                .header(header::CONTENT_TYPE, "application/json")
                .body(Body::from(r#"{"reply":"hi"}"#))
                .unwrap(),
        )
        .await;
        assert_eq!(st, StatusCode::NOT_FOUND);

        // Valid admin reply returns 200 and surfaces via POST /feedback/replies
        // on both unprefixed and /v3 routes.
        let (st, body) = send(
            Request::post(&reply_path)
                .header(header::AUTHORIZATION, &auth)
                .header(header::CONTENT_TYPE, "application/json")
                .body(Body::from(r#"{"reply":"Muted pure self-burns in 3.19."}"#))
                .unwrap(),
        )
        .await;
        assert_eq!(st, StatusCode::OK);
        let posted: serde_json::Value = serde_json::from_slice(&body).unwrap();
        assert_eq!(posted["id"].as_str(), Some(fid.as_str()));
        assert_eq!(posted["has_receipt"].as_bool(), Some(true));

        for path in ["/feedback/replies", "/v3/feedback/replies"] {
            let (st, body) = send(
                Request::post(path)
                    .header(header::CONTENT_TYPE, "application/json")
                    .body(Body::from(lookup_body.clone()))
                    .unwrap(),
            )
            .await;
            assert_eq!(st, StatusCode::OK, "{path}");
            let res: zvtes_api::FeedbackRepliesResponse = serde_json::from_slice(&body).unwrap();
            assert_eq!(res.replies.len(), 1);
            assert_eq!(res.replies[0].receipt, receipt);
            assert_eq!(res.replies[0].reply, "Muted pure self-burns in 3.19.");
            assert_eq!(res.replies[0].decision, decision);
        }

        // Batch cap enforced (>64 receipts -> 400).
        let too_many = serde_json::to_vec(&zvtes_api::FeedbackRepliesRequest {
            receipts: (0..65).map(|i| format!("{i:032x}")).collect(),
        })
        .unwrap();
        let (st, _) = send(
            Request::post("/v3/feedback/replies")
                .header(header::CONTENT_TYPE, "application/json")
                .body(Body::from(too_many))
                .unwrap(),
        )
        .await;
        assert_eq!(st, StatusCode::BAD_REQUEST);

        // Admin record never leaks receipt or reply text.
        let (st, body) = send(
            Request::get(format!("/v3/admin/games/{}/record", created.game))
                .header(header::AUTHORIZATION, &auth)
                .body(Body::empty())
                .unwrap(),
        )
        .await;
        assert_eq!(st, StatusCode::OK);
        let rec_text = String::from_utf8(body.to_vec()).unwrap();
        assert!(rec_text.contains("Card rim felt noisy"));
        assert!(!rec_text.contains(&receipt));
        assert!(!rec_text.contains("Muted pure self-burns"));

        let _ = std::fs::remove_dir_all(&dir);
    }
}
