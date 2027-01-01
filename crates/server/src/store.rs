//! Where records go: entries appended as the game goes, so a crash keeps
//! the game. Postgres in production (`games`, `game_entries`), a
//! directory of JSON lines in development.

use std::collections::BTreeMap;
use std::io::Write;
use std::path::PathBuf;

use sqlx::PgPool;
use tokio::sync::mpsc::UnboundedReceiver;
use tokio::sync::oneshot;
use zvtes_api::message::EndReason;
use zvtes_api::record::{Entry, GameRecord, GameResult};
use zvtes_api::Seat;

/// What a game sends its store.
pub enum Put {
    /// The game begins: its record without entries, and its primary token's
    /// hash (the spectator token on 3.0+, or the sole seat token on legacy
    /// rows).
    Start {
        game: String,
        slot: Option<String>,
        token_hash: String,
        record: GameRecord,
    },
    /// A claimed interactive seat's token hash (`Some(seat)`) or the public
    /// spectator token hash (`None`).
    Token {
        game: String,
        seat: Option<Seat>,
        token_hash: String,
    },
    /// Entries from position `from` (positions count from 0).
    Entries {
        game: String,
        from: usize,
        entries: Vec<Entry>,
    },
    /// Hashed per-report receipt token for feedback entry `(game, n)`, stored
    /// outside `game_entries` so game records never expose receipts.
    FeedbackReceipt {
        game: String,
        n: usize,
        receipt_hash: String,
    },
    /// The game ended: its record whole (result, end time).
    End { game: String, record: GameRecord },
    /// A paused (`idle_timeout` / `server_restart`) game was lazily resumed, or
    /// a live solo game was undone from game-over: clear its `ended` and
    /// `result` and record the owning slot.
    Reopen { game: String, slot: Option<String> },
    /// Replies once every preceding write has been persisted.
    Flush(oneshot::Sender<()>),
}

/// Token hashes persisted for a game, used to restore active seats and
/// spectators after a server restart or idle-timeout resume.
#[derive(Clone, Debug, Default)]
pub struct StoredTokens {
    pub legacy: String,
    pub spectator: Option<String>,
    pub seats: BTreeMap<Seat, String>,
}

impl StoredTokens {
    /// Whether `hash` belongs to a claimed interactive seat of this game.
    pub fn has_seat(&self, hash: &str) -> bool {
        self.seats.values().any(|h| h == hash)
            || (self.seats.is_empty() && self.spectator.is_none() && self.legacy == hash)
    }
}

/// A game's row in the admin's list: id, engine, client, started and
/// ended (Unix ms), result, entries.
type SummaryRow = (
    String,
    String,
    Option<String>,
    f64,
    Option<f64>,
    Option<serde_json::Value>,
    i64,
);

/// A game as the admin's list shows it.
#[derive(Clone, Debug, serde::Serialize)]
pub struct Summary {
    pub id: String,
    pub engine: String,
    pub client: Option<String>,
    /// Unix ms.
    pub started: u64,
    pub ended: Option<u64>,
    pub result: Option<serde_json::Value>,
    /// Its record's entries so far.
    pub entries: u64,
}

/// A player's feedback as the admin's list shows it: its stable id
/// (`{game}:{n}`), game, engine, when (Unix ms), decision, text, receipt
/// availability, and any operator reply.
#[derive(Clone, Debug, PartialEq, serde::Serialize)]
pub struct Feedback {
    pub id: String,
    pub game: String,
    pub engine: String,
    pub at: u64,
    pub decision: u64,
    pub text: String,
    pub has_receipt: bool,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub reply: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub replied_at: Option<u64>,
}

/// Confirmation returned by `POST /admin/feedback/{id}/reply`.
#[derive(Clone, Debug, PartialEq, serde::Serialize)]
pub struct FeedbackReplyPosted {
    pub id: String,
    pub game: String,
    pub decision: u64,
    pub reply: String,
    pub replied_at: u64,
    pub has_receipt: bool,
}

#[derive(Debug)]
pub enum ReplyError {
    NotFound,
    Store(String),
}

pub fn parse_feedback_id(id: &str) -> Option<(&str, usize)> {
    let (game, n) = id.rsplit_once(':')?;
    if game.is_empty() {
        return None;
    }
    let n = n.parse::<usize>().ok()?;
    if i32::try_from(n).is_err() {
        return None;
    }
    Some((game, n))
}

#[derive(Clone)]
pub enum Store {
    Postgres(PgPool),
    Files(PathBuf),
}

const SCHEMA: &str = "
create table if not exists games (
    id text primary key,
    token_hash text not null,
    protocol text not null,
    engine text not null,
    client text,
    spec jsonb not null,
    bots jsonb not null,
    started timestamptz not null,
    ended timestamptz,
    result jsonb,
    slot text
);
alter table games add column if not exists slot text;
create table if not exists game_entries (
    game text not null references games(id) on delete cascade,
    n integer not null,
    entry jsonb not null,
    primary key (game, n)
);
create table if not exists game_tokens (
    game text not null references games(id) on delete cascade,
    seat smallint,
    token_hash text not null,
    primary key (game, token_hash)
);
create table if not exists feedback_replies (
    game text not null references games(id) on delete cascade,
    n integer not null,
    receipt_hash text unique,
    reply text,
    replied_at timestamptz,
    primary key (game, n)
);
create index if not exists feedback_replies_receipt_hash
    on feedback_replies (receipt_hash) where receipt_hash is not null;
create index if not exists games_started on games (started);
";

impl Store {
    pub async fn open(database: Option<String>, dir: PathBuf) -> Store {
        match database {
            Some(url) => {
                let pool = PgPool::connect(&url).await.expect("the database");
                sqlx::raw_sql(SCHEMA)
                    .execute(&pool)
                    .await
                    .expect("the schema");
                Store::Postgres(pool)
            }
            None => {
                std::fs::create_dir_all(&dir).expect("the records directory");
                Store::Files(dir)
            }
        }
    }

    /// Writes until every game's sender is gone.
    pub async fn run(self, mut rx: UnboundedReceiver<Put>) {
        while let Some(w) = rx.recv().await {
            if let Put::Flush(reply) = w {
                let _ = reply.send(());
                continue;
            }
            if let Err(e) = self.write(w).await {
                eprintln!("store: {e}");
            }
        }
    }

    async fn write(&self, w: Put) -> Result<(), String> {
        match self {
            Store::Files(dir) => {
                if let Put::FeedbackReceipt {
                    game,
                    n,
                    receipt_hash,
                } = &w
                {
                    return append_file_reply_line(
                        dir,
                        &json(&("receipt", game, n, receipt_hash)),
                    );
                }
                let (game, line) = match &w {
                    Put::Start {
                        game,
                        slot,
                        token_hash,
                        record,
                    } => (game, json(&("start", token_hash, record, slot))),
                    Put::Token {
                        game,
                        seat,
                        token_hash,
                    } => (game, json(&("token", seat, token_hash))),
                    Put::Entries {
                        game,
                        from,
                        entries,
                    } => (game, json(&("entries", from, entries))),
                    Put::End { game, record } => (game, json(&("end", record))),
                    Put::Reopen { game, slot } => (game, json(&("reopen", slot))),
                    Put::FeedbackReceipt { .. } | Put::Flush(_) => {
                        unreachable!("handled above")
                    }
                };
                let mut f = std::fs::OpenOptions::new()
                    .create(true)
                    .append(true)
                    .open(dir.join(format!("{game}.jsonl")))
                    .map_err(|e| e.to_string())?;
                writeln!(f, "{line}").map_err(|e| e.to_string())
            }
            Store::Postgres(pool) => match w {
                Put::Start {
                    game,
                    slot,
                    token_hash,
                    record,
                } => sqlx::query(
                    "insert into games (id, token_hash, protocol, engine, client, spec, bots, started, slot)
                     values ($1, $8, $2, $3, $4, $5, $6, to_timestamp($7::double precision / 1000), $9)",
                )
                .bind(&game)
                .bind(&record.protocol)
                .bind(&record.engine)
                .bind(&record.spec.client)
                .bind(value(&record.spec))
                .bind(value(&record.bots))
                .bind(record.started as f64)
                .bind(&token_hash)
                .bind(&slot)
                .execute(pool)
                .await
                .map(|_| ())
                .map_err(|e| e.to_string()),
                Put::Token {
                    game,
                    seat,
                    token_hash,
                } => sqlx::query(
                    "insert into game_tokens (game, seat, token_hash) values ($1, $2, $3)
                     on conflict do nothing",
                )
                .bind(&game)
                .bind(seat.map(i16::from))
                .bind(&token_hash)
                .execute(pool)
                .await
                .map(|_| ())
                .map_err(|e| e.to_string()),
                Put::Entries {
                    game,
                    from,
                    entries,
                } => {
                    let mut tx = pool.begin().await.map_err(|e| e.to_string())?;
                    for (i, e) in entries.iter().enumerate() {
                        sqlx::query(
                            "insert into game_entries (game, n, entry) values ($1, $2, $3)
                             on conflict do nothing",
                        )
                        .bind(&game)
                        .bind((from + i) as i32)
                        .bind(value(e))
                        .execute(&mut *tx)
                        .await
                        .map_err(|e| e.to_string())?;
                    }
                    tx.commit().await.map_err(|e| e.to_string())
                }
                Put::FeedbackReceipt {
                    game,
                    n,
                    receipt_hash,
                } => sqlx::query(
                    "insert into feedback_replies (game, n, receipt_hash)
                     values ($1, $2, $3)
                     on conflict (game, n) do update
                     set receipt_hash = coalesce(feedback_replies.receipt_hash, excluded.receipt_hash)",
                )
                .bind(&game)
                .bind(n as i32)
                .bind(&receipt_hash)
                .execute(pool)
                .await
                .map(|_| ())
                .map_err(|e| e.to_string()),
                Put::End { game, record } => {
                    let ended = record.ended.unwrap_or(record.started);
                    end_row(pool, &game, ended, value(&record.result)).await
                }
                Put::Reopen { game, slot } => sqlx::query(
                    "update games set ended = null, result = null, slot = $2 where id = $1",
                )
                .bind(&game)
                .bind(&slot)
                .execute(pool)
                .await
                .map(|_| ())
                .map_err(|e| e.to_string()),
                Put::Flush(_) => unreachable!("handled in Store::run"),
            },
        }
    }

    /// A game's record (as far as it went), for the holder of its seat
    /// token (`None`: the admin).
    pub async fn record(&self, game: &str, token_hash: Option<&str>) -> Option<GameRecord> {
        match self {
            Store::Postgres(pool) => {
                let row: (
                    serde_json::Value,
                    serde_json::Value,
                    String,
                    String,
                    f64,
                    Option<f64>,
                    Option<serde_json::Value>,
                ) = sqlx::query_as(
                    "select spec, bots, protocol, engine,
                                extract(epoch from started)::double precision * 1000,
                                extract(epoch from ended)::double precision * 1000, result
                         from games where id = $1
                           and ($2::text is null
                                or token_hash = $2
                                or exists (select 1 from game_tokens t
                                           where t.game = games.id and t.token_hash = $2))",
                )
                .bind(game)
                .bind(token_hash)
                .fetch_optional(pool)
                .await
                .ok()??;
                let entries: Vec<(serde_json::Value,)> =
                    sqlx::query_as("select entry from game_entries where game = $1 order by n")
                        .bind(game)
                        .fetch_all(pool)
                        .await
                        .ok()?;
                Some(GameRecord {
                    protocol: row.2,
                    engine: row.3,
                    spec: serde_json::from_value(row.0).ok()?,
                    bots: serde_json::from_value(row.1).ok()?,
                    started: row.4 as u64,
                    ended: row.5.map(|t| t as u64),
                    // Whole or not at all, as the file store reads: a
                    // dropped entry would replay another game, and leave
                    // the record short of the listing's count.
                    entries: entries
                        .into_iter()
                        .map(|(e,)| serde_json::from_value(e))
                        .collect::<Result<_, _>>()
                        .ok()?,
                    result: row.6.and_then(|r| serde_json::from_value(r).ok()),
                })
            }
            Store::Files(dir) => {
                let text = std::fs::read_to_string(dir.join(format!("{game}.jsonl"))).ok()?;
                let mut record: Option<GameRecord> = None;
                let mut allowed: Vec<String> = Vec::new();
                for line in text.lines() {
                    let v: serde_json::Value = serde_json::from_str(line).ok()?;
                    match v[0].as_str()? {
                        "start" => {
                            if let Some(h) = v[1].as_str() {
                                allowed.push(h.to_string());
                            }
                            record = serde_json::from_value(v[2].clone()).ok();
                        }
                        "token" => {
                            if let Some(h) = v[2].as_str() {
                                allowed.push(h.to_string());
                            }
                        }
                        "entries" => {
                            let more: Vec<Entry> = serde_json::from_value(v[2].clone()).ok()?;
                            record.as_mut()?.entries.extend(more);
                        }
                        "end" => {
                            let end: GameRecord = serde_json::from_value(v[1].clone()).ok()?;
                            let r = record.as_mut()?;
                            r.ended = end.ended;
                            r.result = end.result;
                        }
                        "reopen" => {
                            let r = record.as_mut()?;
                            r.ended = None;
                            r.result = None;
                        }
                        _ => {}
                    }
                }
                if token_hash.is_some_and(|h| !allowed.iter().any(|a| a == h)) {
                    return None;
                }
                record
            }
        }
    }

    /// The games started since `since` (Unix ms), of engine `engine`, at
    /// most `limit`, oldest first: what the admin pulls.
    pub async fn list(
        &self,
        since: Option<u64>,
        engine: Option<&str>,
        limit: i64,
    ) -> Result<Vec<Summary>, String> {
        match self {
            Store::Postgres(pool) => {
                let rows: Vec<SummaryRow> = sqlx::query_as(
                    "select g.id, g.engine, g.client,
                            extract(epoch from g.started)::double precision * 1000,
                            extract(epoch from g.ended)::double precision * 1000, g.result,
                            (select count(*) from game_entries e where e.game = g.id)
                     from games g
                     where ($1::double precision is null
                            or g.started >= to_timestamp($1::double precision / 1000))
                       and ($2::text is null or g.engine = $2)
                     order by g.started limit $3",
                )
                .bind(since.map(|s| s as f64))
                .bind(engine)
                .bind(limit)
                .fetch_all(pool)
                .await
                .map_err(|e| e.to_string())?;
                Ok(rows
                    .into_iter()
                    .map(|r| Summary {
                        id: r.0,
                        engine: r.1,
                        client: r.2,
                        started: r.3 as u64,
                        ended: r.4.map(|t| t as u64),
                        result: r.5,
                        entries: r.6 as u64,
                    })
                    .collect())
            }
            Store::Files(dir) => {
                let mut out = Vec::new();
                let files = std::fs::read_dir(dir).map_err(|e| e.to_string())?;
                for f in files.flatten() {
                    let path = f.path();
                    let Some(id) = path
                        .file_name()
                        .and_then(|n| n.to_str())
                        .and_then(|n| n.strip_suffix(".jsonl"))
                    else {
                        continue;
                    };
                    let Some(r) = self.record(id, None).await else {
                        continue;
                    };
                    if since.is_some_and(|s| r.started < s) || engine.is_some_and(|e| e != r.engine)
                    {
                        continue;
                    }
                    out.push(Summary {
                        id: id.into(),
                        engine: r.engine,
                        client: r.spec.client,
                        started: r.started,
                        ended: r.ended,
                        result: r.result.map(|x| value(&x)),
                        entries: r.entries.len() as u64,
                    });
                }
                out.sort_by_key(|s| s.started);
                out.truncate(limit.max(0) as usize);
                Ok(out)
            }
        }
    }

    /// The feedback sent since `since` (Unix ms), at most `limit`, oldest
    /// first: what the `intake` skill triages.
    pub async fn feedback(&self, since: Option<u64>, limit: i64) -> Result<Vec<Feedback>, String> {
        let out = match self {
            Store::Postgres(pool) => {
                type FeedbackRow = (
                    String,
                    i32,
                    String,
                    f64,
                    i64,
                    String,
                    bool,
                    Option<String>,
                    Option<f64>,
                );
                let rows: Vec<FeedbackRow> = sqlx::query_as(
                    "select g.id, e.n, g.engine,
                            extract(epoch from g.started)::double precision * 1000
                                + (e.entry->>'at')::double precision as at,
                            (e.entry->>'decision')::bigint, e.entry->>'text',
                            r.receipt_hash is not null,
                            r.reply,
                            extract(epoch from r.replied_at)::double precision * 1000
                     from game_entries e
                     join games g on g.id = e.game
                     left join feedback_replies r on r.game = e.game and r.n = e.n
                     where e.entry->>'type' = 'feedback'
                       and ($1::double precision is null
                            or extract(epoch from g.started)::double precision * 1000
                                + (e.entry->>'at')::double precision >= $1)
                     order by at limit $2",
                )
                .bind(since.map(|s| s as f64))
                .bind(limit)
                .fetch_all(pool)
                .await
                .map_err(|e| e.to_string())?;
                rows.into_iter()
                    .map(|r| Feedback {
                        id: format!("{}:{}", r.0, r.1),
                        game: r.0,
                        engine: r.2,
                        at: r.3 as u64,
                        decision: r.4 as u64,
                        text: r.5,
                        has_receipt: r.6,
                        reply: r.7,
                        replied_at: r.8.map(|ms| ms as u64),
                    })
                    .collect()
            }
            Store::Files(dir) => {
                let replies = read_file_replies(dir);
                let mut out = Vec::new();
                for g in self.list(None, None, i64::MAX).await? {
                    let Some(r) = self.record(&g.id, None).await else {
                        continue;
                    };
                    for (n, e) in r.entries.iter().enumerate() {
                        if let Entry::Feedback {
                            at, decision, text, ..
                        } = e
                        {
                            let meta = replies.get(&(g.id.clone(), n));
                            out.push(Feedback {
                                id: format!("{}:{n}", g.id),
                                game: g.id.clone(),
                                engine: r.engine.clone(),
                                at: r.started + at,
                                decision: *decision,
                                text: text.clone(),
                                has_receipt: meta.is_some_and(|m| m.receipt_hash.is_some()),
                                reply: meta.and_then(|m| m.reply.clone()),
                                replied_at: meta.and_then(|m| m.replied_at),
                            });
                        }
                    }
                }
                out.sort_by_key(|f| f.at);
                out.retain(|f| since.is_none_or(|s| f.at >= s));
                out.truncate(limit.max(0) as usize);
                out
            }
        };
        Ok(out)
    }

    /// Persists an operator reply for feedback entry `(game, n)` outside
    /// `game_entries`.
    pub async fn reply_feedback(
        &self,
        game: &str,
        n: usize,
        reply: &str,
        replied_at: u64,
    ) -> Result<FeedbackReplyPosted, ReplyError> {
        match self {
            Store::Postgres(pool) => {
                let row: Option<(i64,)> = sqlx::query_as(
                    "select (entry->>'decision')::bigint
                     from game_entries
                     where game = $1 and n = $2 and entry->>'type' = 'feedback'",
                )
                .bind(game)
                .bind(n as i32)
                .fetch_optional(pool)
                .await
                .map_err(|e| ReplyError::Store(e.to_string()))?;
                let Some((decision,)) = row else {
                    return Err(ReplyError::NotFound);
                };
                let (has_receipt,): (bool,) = sqlx::query_as(
                    "insert into feedback_replies (game, n, reply, replied_at)
                     values ($1, $2, $3, to_timestamp($4::double precision / 1000))
                     on conflict (game, n) do update
                     set reply = excluded.reply, replied_at = excluded.replied_at
                     returning receipt_hash is not null",
                )
                .bind(game)
                .bind(n as i32)
                .bind(reply)
                .bind(replied_at as f64)
                .fetch_one(pool)
                .await
                .map_err(|e| ReplyError::Store(e.to_string()))?;
                Ok(FeedbackReplyPosted {
                    id: format!("{game}:{n}"),
                    game: game.into(),
                    decision: decision as u64,
                    reply: reply.into(),
                    replied_at,
                    has_receipt,
                })
            }
            Store::Files(dir) => {
                let Some(record) = self.record(game, None).await else {
                    return Err(ReplyError::NotFound);
                };
                let Some(Entry::Feedback { decision, .. }) = record.entries.get(n) else {
                    return Err(ReplyError::NotFound);
                };
                append_file_reply_line(dir, &json(&("reply", game, n, reply, replied_at)))
                    .map_err(ReplyError::Store)?;
                let replies = read_file_replies(dir);
                let has_receipt = replies
                    .get(&(game.to_string(), n))
                    .is_some_and(|m| m.receipt_hash.is_some());
                Ok(FeedbackReplyPosted {
                    id: format!("{game}:{n}"),
                    game: game.into(),
                    decision: *decision,
                    reply: reply.into(),
                    replied_at,
                    has_receipt,
                })
            }
        }
    }

    /// Batch lookup of operator replies for the caller's per-report `receipts`.
    /// Unknown or unreplied receipts are omitted; raw receipts are never
    /// persisted.
    pub async fn feedback_replies(
        &self,
        receipts: &[String],
    ) -> Result<Vec<zvtes_api::FeedbackReply>, String> {
        let mut by_hash = BTreeMap::<String, String>::new();
        for tok in receipts {
            let trimmed = tok.trim();
            if trimmed.is_empty() || trimmed.len() > 128 {
                continue;
            }
            by_hash
                .entry(hash(trimmed))
                .or_insert_with(|| trimmed.to_string());
        }
        if by_hash.is_empty() {
            return Ok(Vec::new());
        }
        match self {
            Store::Postgres(pool) => {
                let hashes: Vec<String> = by_hash.keys().cloned().collect();
                let rows: Vec<(String, String, f64, i64)> = sqlx::query_as(
                    "select r.receipt_hash, r.reply,
                            extract(epoch from r.replied_at)::double precision * 1000 as replied_at,
                            (e.entry->>'decision')::bigint
                     from feedback_replies r
                     join game_entries e on e.game = r.game and e.n = r.n
                     where r.receipt_hash = any($1)
                       and r.reply is not null
                       and r.replied_at is not null
                     order by r.replied_at asc",
                )
                .bind(&hashes)
                .fetch_all(pool)
                .await
                .map_err(|e| e.to_string())?;
                Ok(rows
                    .into_iter()
                    .filter_map(|(rh, reply, replied_at, decision)| {
                        let receipt = by_hash.get(&rh)?.clone();
                        Some(zvtes_api::FeedbackReply {
                            receipt,
                            reply,
                            replied_at: replied_at as u64,
                            decision: decision as u64,
                        })
                    })
                    .collect())
            }
            Store::Files(dir) => {
                let replies = read_file_replies(dir);
                let mut out = Vec::new();
                for ((game, n), meta) in replies {
                    let (Some(rh), Some(reply), Some(replied_at)) =
                        (meta.receipt_hash, meta.reply, meta.replied_at)
                    else {
                        continue;
                    };
                    let Some(receipt) = by_hash.get(&rh) else {
                        continue;
                    };
                    let Some(record) = self.record(&game, None).await else {
                        continue;
                    };
                    let Some(Entry::Feedback { decision, .. }) = record.entries.get(n) else {
                        continue;
                    };
                    out.push(zvtes_api::FeedbackReply {
                        receipt: receipt.clone(),
                        reply,
                        replied_at,
                        decision: *decision,
                    });
                }
                out.sort_by_key(|r| r.replied_at);
                Ok(out)
            }
        }
    }

    /// The games still going: run at startup, before any game is live.
    /// Returns `(id, seat_count, owning_slot)` for rows with `ended IS NULL`.
    pub async fn going(&self) -> Result<Vec<(String, i32, Option<String>)>, String> {
        match self {
            Store::Postgres(pool) => sqlx::query_as(
                "select id, case when jsonb_typeof(spec->'seats') = 'array'
                     then jsonb_array_length(spec->'seats') else 0 end,
                     slot
                 from games where ended is null",
            )
            .fetch_all(pool)
            .await
            .map_err(|e| e.to_string()),
            // A file whose record does not read is not listed either.
            Store::Files(dir) => {
                let mut out = Vec::new();
                for g in self.list(None, None, i64::MAX).await? {
                    if g.ended.is_none() {
                        let slot = read_file_slot(&dir.join(format!("{}.jsonl", g.id)));
                        out.push((g.id, 0, slot));
                    }
                }
                Ok(out)
            }
        }
    }

    /// Whether `game` is currently live (`ended IS NULL`) on a sibling slot
    /// rather than this slot (`my_slot`).
    pub async fn live_on_other_slot(&self, game: &str, my_slot: Option<&str>) -> bool {
        let Some(mine) = my_slot else {
            return false;
        };
        match self {
            Store::Postgres(pool) => {
                let row: Option<(Option<String>,)> =
                    sqlx::query_as("select slot from games where id = $1 and ended is null")
                        .bind(game)
                        .fetch_optional(pool)
                        .await
                        .ok()
                        .flatten();
                row.and_then(|(s,)| s).is_some_and(|owner| owner != mine)
            }
            Store::Files(dir) => {
                if self
                    .record(game, None)
                    .await
                    .is_some_and(|r| r.ended.is_none())
                {
                    read_file_slot(&dir.join(format!("{game}.jsonl")))
                        .is_some_and(|owner| owner != mine)
                } else {
                    false
                }
            }
        }
    }

    /// Whether `game` has a persisted record paused by an idle timeout or
    /// server restart (never a live `result IS NULL` row owned by a sibling).
    pub async fn is_resumable(&self, game: &str) -> bool {
        match self {
            Store::Postgres(pool) => {
                let row: Option<(Option<String>,)> =
                    sqlx::query_as("select result->'reason'->>'type' from games where id = $1")
                        .bind(game)
                        .fetch_optional(pool)
                        .await
                        .ok()
                        .flatten();
                matches!(
                    row.as_ref().map(|(r,)| r.as_deref()),
                    Some(Some("idle_timeout" | "server_restart"))
                )
            }
            Store::Files(_) => self.record(game, None).await.is_some_and(|r| {
                r.result.as_ref().is_some_and(|res| {
                    matches!(
                        res.reason,
                        EndReason::IdleTimeout | EndReason::ServerRestart
                    )
                })
            }),
        }
    }

    /// A game's persisted token hashes (legacy primary token, spectator token,
    /// and claimed interactive seats).
    pub async fn tokens(&self, game: &str) -> Option<StoredTokens> {
        match self {
            Store::Postgres(pool) => {
                let legacy =
                    sqlx::query_as::<_, (String,)>("select token_hash from games where id = $1")
                        .bind(game)
                        .fetch_optional(pool)
                        .await
                        .ok()?
                        .map(|(h,)| h)?;
                let rows: Vec<(Option<i16>, String)> =
                    sqlx::query_as("select seat, token_hash from game_tokens where game = $1")
                        .bind(game)
                        .fetch_all(pool)
                        .await
                        .ok()?;
                let mut out = StoredTokens {
                    legacy,
                    ..Default::default()
                };
                for (seat, hash) in rows {
                    match seat {
                        Some(s) if (0..=u8::MAX as i16).contains(&s) => {
                            out.seats.insert(s as Seat, hash);
                        }
                        None => out.spectator = Some(hash),
                        _ => {}
                    }
                }
                Some(out)
            }
            Store::Files(dir) => {
                let text = std::fs::read_to_string(dir.join(format!("{game}.jsonl"))).ok()?;
                let mut lines = text.lines();
                let start: serde_json::Value = serde_json::from_str(lines.next()?).ok()?;
                if start[0].as_str() != Some("start") {
                    return None;
                }
                let mut out = StoredTokens {
                    legacy: start[1].as_str()?.to_string(),
                    ..Default::default()
                };
                for line in lines {
                    let Ok(v) = serde_json::from_str::<serde_json::Value>(line) else {
                        continue;
                    };
                    if v[0].as_str() == Some("token") {
                        let Some(h) = v[2].as_str() else { continue };
                        match v[1].as_u64() {
                            Some(s) if s <= u8::MAX as u64 => {
                                out.seats.insert(s as Seat, h.to_string());
                            }
                            None if v[1].is_null() => out.spectator = Some(h.to_string()),
                            _ => {}
                        }
                    }
                }
                Some(out)
            }
        }
    }

    /// A game left going ended `server_restart` (`seats`: its spec's, for
    /// a row that no longer reads as a record).
    pub async fn end_lost_game(&self, game: &str, seats: i32) -> Result<(), String> {
        let now = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .expect("after 1970")
            .as_millis() as u64;
        match (self.record(game, None).await, self) {
            (Some(record), _) => {
                let result = zvtes_host::replay::ended(&record, EndReason::ServerRestart);
                self.write(Put::End {
                    game: game.into(),
                    record: GameRecord {
                        entries: vec![],
                        ended: Some(now),
                        result: Some(result),
                        ..record
                    },
                })
                .await
            }
            // A row that no longer reads as a record (an older api).
            (None, Store::Postgres(pool)) => {
                let result = GameResult {
                    vp_halves: vec![0; seats.max(0) as usize],
                    winner: None,
                    reason: EndReason::ServerRestart,
                    failure: Some("the record does not read".into()),
                    turns: None,
                };
                end_row(pool, game, now, value(&result)).await
            }
            (None, Store::Files(_)) => Err("the record does not read".into()),
        }
    }

    /// Games started before `days` ago, deleted (the 2-year retention).
    pub async fn purge(pool: &PgPool, days: i32) -> Result<u64, String> {
        sqlx::query("delete from games where started < now() - make_interval(days => $1)")
            .bind(days)
            .execute(pool)
            .await
            .map(|r| r.rows_affected())
            .map_err(|e| e.to_string())
    }
}

/// A game's row ended (Unix ms) with its result.
async fn end_row(
    pool: &PgPool,
    game: &str,
    ended: u64,
    result: serde_json::Value,
) -> Result<(), String> {
    sqlx::query(
        "update games set ended = to_timestamp($2::double precision / 1000),
         result = $3 where id = $1",
    )
    .bind(game)
    .bind(ended as f64)
    .bind(result)
    .execute(pool)
    .await
    .map(|_| ())
    .map_err(|e| e.to_string())
}

fn read_file_slot(path: &std::path::Path) -> Option<String> {
    let text = std::fs::read_to_string(path).ok()?;
    let mut slot = None;
    for line in text.lines() {
        let Ok(v) = serde_json::from_str::<serde_json::Value>(line) else {
            continue;
        };
        match v[0].as_str() {
            Some("start") => slot = v[3].as_str().map(str::to_string),
            Some("reopen") => slot = v[1].as_str().map(str::to_string),
            _ => {}
        }
    }
    slot
}

#[derive(Default)]
struct FileFeedbackReply {
    receipt_hash: Option<String>,
    reply: Option<String>,
    replied_at: Option<u64>,
}

const FILE_REPLIES_NAME: &str = "feedback_replies.ndjson";

fn append_file_reply_line(dir: &std::path::Path, line: &str) -> Result<(), String> {
    let mut f = std::fs::OpenOptions::new()
        .create(true)
        .append(true)
        .open(dir.join(FILE_REPLIES_NAME))
        .map_err(|e| e.to_string())?;
    writeln!(f, "{line}").map_err(|e| e.to_string())
}

fn read_file_replies(dir: &std::path::Path) -> BTreeMap<(String, usize), FileFeedbackReply> {
    let mut out = BTreeMap::<(String, usize), FileFeedbackReply>::new();
    let Ok(text) = std::fs::read_to_string(dir.join(FILE_REPLIES_NAME)) else {
        return out;
    };
    for line in text.lines() {
        let Ok(v) = serde_json::from_str::<serde_json::Value>(line) else {
            continue;
        };
        let (Some(game), Some(n)) = (v[1].as_str(), v[2].as_u64()) else {
            continue;
        };
        let entry = out.entry((game.to_string(), n as usize)).or_default();
        match v[0].as_str() {
            Some("receipt") => {
                if entry.receipt_hash.is_none() {
                    entry.receipt_hash = v[3].as_str().map(str::to_string);
                }
            }
            Some("reply") => {
                if let (Some(reply), Some(at)) = (v[3].as_str(), v[4].as_u64()) {
                    entry.reply = Some(reply.to_string());
                    entry.replied_at = Some(at);
                }
            }
            _ => {}
        }
    }
    out
}

/// A token's SHA-256: what the store keeps of it.
pub fn hash(token: &str) -> String {
    use sha2::{Digest, Sha256};
    format!("{:x}", Sha256::digest(token.as_bytes()))
}

fn json<T: serde::Serialize>(v: &T) -> String {
    serde_json::to_string(v).expect("records serialize")
}

fn value<T: serde::Serialize>(v: &T) -> serde_json::Value {
    serde_json::to_value(v).expect("records serialize")
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The Postgres tests share one scratch database, and `end_lost` ends
    /// every game going in it: one at a time.
    static SCRATCH: tokio::sync::Mutex<()> = tokio::sync::Mutex::const_new(());

    fn corpus(name: &str) -> GameRecord {
        let path = format!("{}/../../data/records/{name}", env!("CARGO_MANIFEST_DIR"));
        serde_json::from_str(&std::fs::read_to_string(path).expect("the record")).expect("a record")
    }

    async fn start(store: &Store, game: &str, mut record: GameRecord) {
        let entries = std::mem::take(&mut record.entries);
        record.ended = None;
        record.result = None;
        let game = game.to_string();
        store
            .write(Put::Start {
                game: game.clone(),
                slot: None,
                token_hash: hash("token"),
                record,
            })
            .await
            .unwrap();
        store
            .write(Put::Entries {
                game,
                from: 0,
                entries,
            })
            .await
            .unwrap();
    }

    /// Every game still going ended `server_restart`, as a restart that
    /// resumes none: how many it ended, and why it could not end the
    /// others.
    async fn end_lost(store: &Store) -> (usize, Vec<String>) {
        let going = match store.going().await {
            Ok(g) => g,
            Err(e) => return (0, vec![e]),
        };
        let (mut ended, mut failed) = (0, Vec::new());
        for (game, seats, _) in going {
            match store.end_lost_game(&game, seats).await {
                Ok(()) => ended += 1,
                Err(e) => failed.push(format!("{game}: {e}")),
            }
        }
        (ended, failed)
    }

    fn result(r: Option<GameRecord>) -> GameResult {
        r.expect("the record").result.expect("a result")
    }

    /// A store holding three games going (one whose record reads whole,
    /// one partway, one not at all) and one finished; `n`: the games
    /// `end_lost` ends.
    async fn restart(store: &Store, id: impl Fn(&str) -> String, n: usize) {
        let whole = corpus("zero-vtes-replay-2026-10-04T12-09-51-567Z.json");
        let played = whole.result.clone().expect("a finished game");
        start(store, &id("going"), whole.clone()).await;
        let mut unseeded = whole.clone();
        unseeded.spec.seed = None;
        start(store, &id("unreadable"), unseeded).await;
        // A vote cast at decision 100, where plays are offered: the record
        // reads as far as a later engine reads an older one.
        let mut changed = whole.clone();
        let Entry::Decision { choice, .. } = changed
            .entries
            .iter_mut()
            .find(|e| matches!(e, Entry::Decision { decision: 100, .. }))
            .unwrap()
        else {
            unreachable!()
        };
        choice.kind = zvtes_api::ids::OptionKind::CastVotes;
        start(store, &id("partway"), changed).await;
        start(store, &id("finished"), whole.clone()).await;
        store
            .write(Put::End {
                game: id("finished"),
                record: GameRecord {
                    entries: vec![],
                    ..whole.clone()
                },
            })
            .await
            .unwrap();

        assert_eq!(end_lost(store).await, (n, vec![]));
        let listed = store.list(None, None, 1000).await.unwrap();
        assert!(listed.iter().all(|g| g.ended.is_some()));
        let going = result(store.record(&id("going"), None).await);
        assert_eq!(going.reason, EndReason::ServerRestart);
        assert_eq!(
            (going.vp_halves, going.winner),
            (played.vp_halves, played.winner)
        );
        assert_eq!(going.failure, None);
        // The turn its record reads to, recorded.
        assert!(going.turns.is_some_and(|t| t >= 1));
        let unreadable = result(store.record(&id("unreadable"), None).await);
        assert_eq!(unreadable.reason, EndReason::ServerRestart);
        assert_eq!(unreadable.vp_halves, vec![0; 4]);
        assert!(unreadable.failure.is_some());
        assert_eq!(unreadable.turns, None);
        let partway = result(store.record(&id("partway"), None).await);
        assert_eq!(partway.reason, EndReason::ServerRestart);
        assert_eq!(partway.vp_halves.len(), 4);
        assert_eq!(
            partway.failure.as_deref(),
            Some("the record reads 100 of its 369 decisions")
        );
        let finished = result(store.record(&id("finished"), None).await);
        assert_eq!(finished.reason, played.reason);
        // Nothing is left going: a second restart ends none.
        assert_eq!(end_lost(store).await, (0, vec![]));
    }

    /// Feedback stored with its game's entries is listed with its stable id,
    /// game, engine, when, decision, receipt availability, and operator reply,
    /// oldest first, from `since`; replies stay out of `game_entries` and are
    /// fetched in batch by per-report receipt token.
    async fn feedback_listed(store: &Store, id: impl Fn(&str) -> String) {
        let mut record = corpus("zero-vtes-replay-2026-10-04T12-09-51-567Z.json");
        record.started = 1_000_000;
        let first_n = record.entries.len();
        for (at, decision, text) in [(5_000, 12, "a"), (9_000, 40, "b")] {
            record.entries.push(Entry::Feedback {
                seat: 0,
                at,
                decision,
                text: text.into(),
            });
        }
        let gid = id("fed");
        start(store, &gid, record.clone()).await;

        let tok_a = "0123456789abcdef0123456789abcdef";
        let tok_b = "fedcba9876543210fedcba9876543210";
        store
            .write(Put::FeedbackReceipt {
                game: gid.clone(),
                n: first_n,
                receipt_hash: hash(tok_a),
            })
            .await
            .unwrap();
        store
            .write(Put::FeedbackReceipt {
                game: gid.clone(),
                n: first_n + 1,
                receipt_hash: hash(tok_b),
            })
            .await
            .unwrap();

        let all = store.feedback(None, 100).await.unwrap();
        let ours: Vec<_> = all.iter().filter(|f| f.game == gid).collect();
        assert_eq!(ours.len(), 2);
        assert_eq!(ours[0].id, format!("{gid}:{first_n}"));
        assert_eq!(ours[1].id, format!("{gid}:{}", first_n + 1));
        assert!(ours[0].has_receipt && ours[1].has_receipt);
        assert_eq!(ours[0].reply, None);
        assert_eq!(
            (ours[0].at, ours[0].decision, ours[0].text.as_str()),
            (1_005_000, 12, "a")
        );
        assert_eq!(ours[0].engine, record.engine);
        let later = store.feedback(Some(1_006_000), 100).await.unwrap();
        assert!(later.iter().any(|f| f.game == gid && f.text == "b"));
        assert!(!later.iter().any(|f| f.game == gid && f.text == "a"));

        // Before any reply is posted, batch lookup returns nothing.
        assert!(store
            .feedback_replies(&[tok_a.into(), tok_b.into(), "unknown".into()])
            .await
            .unwrap()
            .is_empty());

        // Non-feedback entry returns NotFound; IDs past i32::MAX are rejected.
        assert!(matches!(
            store.reply_feedback(&gid, 0, "nope", 2_000_000).await,
            Err(ReplyError::NotFound)
        ));
        assert_eq!(
            parse_feedback_id(&format!("{gid}:{}", i32::MAX)),
            Some((gid.as_str(), i32::MAX as usize))
        );
        assert_eq!(
            parse_feedback_id(&format!("{gid}:{}", (i32::MAX as u64) + 1)),
            None
        );

        // Posting a reply surfaces in admin feedback and batch receipt lookup,
        // while leaving unreplied and unknown receipts omitted.
        let posted = store
            .reply_feedback(&gid, first_n, "Fixed in main!", 2_000_000)
            .await
            .unwrap();
        assert_eq!(posted.id, format!("{gid}:{first_n}"));
        assert_eq!(posted.decision, 12);
        assert!(posted.has_receipt);
        let updated = store.feedback(None, 100).await.unwrap();
        let row_a = updated.iter().find(|f| f.id == posted.id).unwrap();
        assert_eq!(row_a.reply.as_deref(), Some("Fixed in main!"));
        assert_eq!(row_a.replied_at, Some(2_000_000));

        let replies = store
            .feedback_replies(&[tok_a.into(), tok_b.into(), "unknown".into()])
            .await
            .unwrap();
        assert_eq!(
            replies,
            vec![zvtes_api::FeedbackReply {
                receipt: tok_a.into(),
                reply: "Fixed in main!".into(),
                replied_at: 2_000_000,
                decision: 12,
            }]
        );

        // Replies and receipts never leak into GameRecord / game_entries.
        let stored_rec = store.record(&gid, None).await.unwrap();
        let serialized = serde_json::to_string(&stored_rec).unwrap();
        assert!(!serialized.contains(tok_a));
        assert!(!serialized.contains("Fixed in main!"));
    }

    #[tokio::test]
    async fn feedback_is_listed_for_the_admin() {
        let dir = std::env::temp_dir().join(format!("zvtes-feedback-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        let store = Store::open(None, dir.clone()).await;
        feedback_listed(&store, |g| g.to_string()).await;
        std::fs::remove_dir_all(&dir).unwrap();
    }

    #[tokio::test]
    async fn feedback_is_listed_for_the_admin_on_postgres() {
        let Ok(url) = std::env::var("ZVTES_TEST_DATABASE_URL") else {
            eprintln!("skipped: no ZVTES_TEST_DATABASE_URL");
            return;
        };
        let _scratch = SCRATCH.lock().await;
        let store = Store::open(Some(url), PathBuf::new()).await;
        let Store::Postgres(pool) = &store else {
            unreachable!()
        };
        let run = format!("{}-{}", std::process::id(), random());
        feedback_listed(&store, |g| format!("{run}-{g}")).await;
        sqlx::query("delete from games where id like $1")
            .bind(format!("{run}-%"))
            .execute(pool)
            .await
            .unwrap();
    }

    #[tokio::test]
    async fn a_restart_ends_the_games_left_going() {
        let dir = std::env::temp_dir().join(format!("zvtes-restart-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        let store = Store::open(None, dir.clone()).await;
        restart(&store, |g| g.to_string(), 3).await;
        std::fs::remove_dir_all(&dir).unwrap();
    }

    /// The same on Postgres, plus a row that no longer reads as a record:
    /// with `ZVTES_TEST_DATABASE_URL`, a scratch database (the test ends
    /// every game going in it).
    #[tokio::test]
    async fn a_restart_ends_the_games_left_going_on_postgres() {
        let Ok(url) = std::env::var("ZVTES_TEST_DATABASE_URL") else {
            eprintln!("skipped: no ZVTES_TEST_DATABASE_URL");
            return;
        };
        let _scratch = SCRATCH.lock().await;
        let store = Store::open(Some(url), PathBuf::new()).await;
        let Store::Postgres(pool) = &store else {
            unreachable!()
        };
        let run = format!("{}-{}", std::process::id(), random());
        let id = |g: &str| format!("{run}-{g}");
        start(
            &store,
            &id("old-api"),
            corpus("zero-vtes-replay-2026-10-04T12-09-51-567Z.json"),
        )
        .await;
        sqlx::query("update games set bots = '\"not bots\"' where id = $1")
            .bind(id("old-api"))
            .execute(pool)
            .await
            .unwrap();
        restart(&store, id, 4).await;
        let row: (Option<serde_json::Value>,) =
            sqlx::query_as("select result from games where id = $1")
                .bind(id("old-api"))
                .fetch_one(pool)
                .await
                .unwrap();
        let old: GameResult = serde_json::from_value(row.0.expect("ended")).unwrap();
        assert_eq!(old.reason, EndReason::ServerRestart);
        assert_eq!(old.vp_halves, vec![0; 4]);
        assert_eq!(old.failure.as_deref(), Some("the record does not read"));
        sqlx::query("delete from games where id like $1")
            .bind(format!("{run}-%"))
            .execute(pool)
            .await
            .unwrap();
    }

    fn random() -> u64 {
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap()
            .as_nanos() as u64
    }
}
