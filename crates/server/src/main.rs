//! zvtes-server: the engine served (docs/protocol.md §10). Configuration
//! from the environment (a systemd `EnvironmentFile`):
//!
//! - `ZVTES_LISTEN` (`127.0.0.1:8040`)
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
//!   token: `GET /admin/games`, `/admin/games/{id}/record` and
//!   `/admin/feedback` with `Authorization: Bearer <token>`, and a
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
        let tokens = self.records.tokens(id).await.ok_or(ResumeErr::Over)?;
        if !tokens.has_seat(token_hash) {
            return Err(ResumeErr::Unauthorized);
        }
        let record = self.records.record(id, None).await.ok_or(ResumeErr::Over)?;
        if record.result.as_ref().is_some_and(|r| {
            !matches!(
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
        games: Games::default(),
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
    let router = Router::new()
        .route("/", get(|| async { Redirect::to("/docs") }))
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
        .route("/games", post(create))
        .route("/games/{id}/claim", post(claim))
        .route("/games/{id}/ws", any(socket))
        .route("/games/{id}/record", get(record))
        .route("/admin/games", get(admin_games))
        .route("/admin/games/{id}/record", get(admin_record))
        .route("/admin/feedback", get(admin_feedback))
        .layer(cors(&app.config.origins))
        .with_state(app.clone());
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
    eprintln!(
        "zvtes-server {} (protocol {}) on {listen}",
        zvtes_host::ENGINE,
        zvtes_api::PROTOCOL_VERSION
    );
    axum::serve(
        listener,
        router.into_make_service_with_connect_info::<SocketAddr>(),
    )
    .with_graceful_shutdown(async {
        let _ = tokio::signal::ctrl_c().await;
    })
    .await
    .expect("the server");
}

/// The API reference (Scalar, reading `/openapi.json`) and the contract
/// it shows, as generated in `crates/api`.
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
    if app.games.live() >= app.config.max_games {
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

/// Any game's record, as far as it went (the admin's).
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
    if app.games.get(&id).is_none() && !app.records.is_resumable(&id).await {
        return StatusCode::NOT_FOUND.into_response();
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
}
