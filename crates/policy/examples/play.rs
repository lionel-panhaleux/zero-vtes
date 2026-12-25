//! Interactive playtest and post-game X-ray CLI against served bots.
//!
//! Stateless replay-backed turns: `session.json` records our choices and prior
//! bot choices so each command replays past turns in milliseconds and runs the
//! neural net only for new bot decisions, writing a standard `record.json`.
//!
//! Usage:
//!   play decks [--filter <substr>] [--weights <path>]
//!   play new <dir> [--weights <path>] [--profile <name>] [--seats 4|5]
//!                  [--seat 0] [--seed <hex|u128>] [--decks <spec,...>]
//!                  [--prompt smart|all] [--time-limit <n>]
//!   play show <dir>
//!   play choose <dir> <idx>... [--card <name|krcg_id>]
//!   play alloc <dir> <n0> <n1>...
//!   play vote-all <dir> for|against
//!   play note <dir> <text...>
//!   play settings <dir> --prompt smart|all
//!   play undo <dir> [n]
//!   play xray <dir|record.json> [--weights <path>] [--turn <t|a..b>]
//!                               [--seat <s|all>] [--decision <d>]
//!                               [--top <k>] [--low-prob] [--all]

use std::collections::{BTreeMap, HashMap, HashSet};
use std::fmt::Write as _;
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, OnceLock};

use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use zvtes::agent::Agent;
use zvtes::cards::{self, Effect, Target as CardTarget};
use zvtes::crypt::{ANNIVERSARY_PRECONS, CRYPT, PRECONS, SABBAT_PRECONS};
use zvtes::decision::{ActionKind, Choice, DecisionRequest, WindowLabel};
use zvtes::decks::Deck;
use zvtes::game::Engine;
use zvtes::library::{Cost, LIBRARY};
use zvtes::rng::Rng;
use zvtes::twda::TWDA;
use zvtes_api::ids::OptionKind;
use zvtes_api::message::{Decision, Message, Out, Over};
use zvtes_api::record::{BotRecord, Entry, GameRecord};
use zvtes_api::spec::{PromptMode, Settings, SettingsPatch, Views};
use zvtes_api::view::{MinionView, TableView, Target};
use zvtes_api::{Command, DeckList, GameSpec, In, Player, Seat, SeatSpec};
use zvtes_env::{mech, obs, politics};
use zvtes_host::deck::{self, Crypt};
use zvtes_host::replay::{Read, Replayer, Step as ReplayStep};
use zvtes_host::{Bots, Clock, Game};
use zvtes_policy::profiles::{Profiles, Served, NETWORK};
use zvtes_policy::{mask, Net, Nudges};

struct FixedClock;

impl Clock for FixedClock {
    fn now(&self) -> u64 {
        0
    }
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(tag = "op", rename_all = "snake_case")]
enum StepOp {
    Choose {
        option: u32,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        card: Option<u32>,
    },
    Allocate {
        amounts: Vec<u8>,
    },
    VoteAll {
        favor: bool,
    },
    Prompt {
        mode: PromptMode,
    },
    Note {
        text: String,
    },
}

#[derive(Clone, Debug, Serialize, Deserialize)]
struct HumanStep {
    op: StepOp,
    bot_len_before: usize,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
struct SessionFile {
    spec: GameSpec,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    weights: Option<String>,
    seat: Seat,
    #[serde(default)]
    steps: Vec<HumanStep>,
    #[serde(default)]
    bot_choices: Vec<usize>,
}

struct BotLog {
    choices: Vec<usize>,
    cursor: usize,
}

struct ReplayAgent {
    inner: Box<dyn Agent>,
    has_gru: bool,
    log: Arc<Mutex<BotLog>>,
}

impl Agent for ReplayAgent {
    fn decide(&mut self, engine: &Engine, req: &DecisionRequest) -> usize {
        {
            let mut log = self.log.lock().expect("bot log");
            if log.cursor < log.choices.len() {
                let picked = log.choices[log.cursor];
                log.cursor += 1;
                if !self.has_gru && picked < req.options.len() {
                    return picked;
                }
                // GRU weights must still step hidden state; keep recorded choice.
                if picked < req.options.len() {
                    drop(log);
                    let _ = self.inner.decide(engine, req);
                    return picked;
                }
            }
        }
        let picked = self.inner.decide(engine, req);
        let mut log = self.log.lock().expect("bot log");
        log.choices.push(picked);
        log.cursor += 1;
        picked
    }

    fn fork(&self) -> Box<dyn Agent> {
        Box::new(ReplayAgent {
            inner: self.inner.fork(),
            has_gru: self.has_gru,
            log: Arc::clone(&self.log),
        })
    }
}

struct ReplayBots {
    inner: Profiles,
    has_gru: bool,
    log: Arc<Mutex<BotLog>>,
}

impl Bots for ReplayBots {
    fn profiles(&self) -> Vec<String> {
        self.inner.profiles()
    }

    fn make(&self, profile: &str, seed: u64) -> Option<(Box<dyn Agent>, BotRecord)> {
        let (agent, rec) = self.inner.make(profile, seed)?;
        Some((
            Box::new(ReplayAgent {
                inner: agent,
                has_gru: self.has_gru,
                log: Arc::clone(&self.log),
            }),
            rec,
        ))
    }
}

fn load_served(path: &Path) -> Result<Arc<Served>, String> {
    let bytes = fs::read(path).map_err(|e| format!("{}: {e}", path.display()))?;
    let hash = format!("{:x}", Sha256::digest(&bytes));
    let net = Arc::new(Net::load(&bytes)?);
    Ok(Arc::new(Served { net, hash }))
}

fn default_weights() -> Result<PathBuf, String> {
    let mut best: Vec<PathBuf> = fs::read_dir("runs")
        .map_err(|e| format!("read runs/: {e} (pass --weights <path>)"))?
        .filter_map(Result::ok)
        .map(|e| e.path())
        .filter(|p| {
            p.file_name().and_then(|n| n.to_str()).is_some_and(|n| {
                n.starts_with("served-") && !n.starts_with("served-prev-") && n.ends_with(".zvp")
            })
        })
        .collect();
    best.sort();
    best.pop()
        .ok_or_else(|| "no runs/served-*.zvp found (pass --weights <path>)".to_string())
}

fn slices_to_list(crypt: &[(u16, u8)], library: &[(u16, u8)]) -> DeckList {
    let mut map = BTreeMap::new();
    for &(idx, count) in crypt {
        *map.entry(CRYPT[idx as usize].id.to_string()).or_insert(0) += count as u32;
    }
    for &(idx, count) in library {
        *map.entry(LIBRARY[idx as usize].id.to_string()).or_insert(0) += count as u32;
    }
    map
}

type DeckSlices = (&'static [(u16, u8)], &'static [(u16, u8)]);

fn all_precons() -> Vec<(String, String, DeckSlices)> {
    let mut out = Vec::new();
    for (i, p) in PRECONS.iter().enumerate() {
        let d = Deck::precon(i);
        out.push((format!("precon:{i}"), p.0.to_string(), (d.crypt, d.library)));
    }
    for (i, p) in ANNIVERSARY_PRECONS.iter().enumerate() {
        let d = Deck::anniversary(i);
        out.push((format!("anniv:{i}"), p.0.to_string(), (d.crypt, d.library)));
    }
    for (i, p) in SABBAT_PRECONS.iter().enumerate() {
        let d = Deck::sabbat(i);
        out.push((format!("sabbat:{i}"), p.0.to_string(), (d.crypt, d.library)));
    }
    out
}

fn resolve_deck(spec: &str) -> Result<(String, DeckList, Option<Crypt>), String> {
    if let Some(rest) = spec.strip_prefix("precon:") {
        let i: usize = rest
            .parse()
            .map_err(|_| format!("bad precon index: {spec}"))?;
        let p = PRECONS
            .get(i)
            .ok_or_else(|| format!("precon:{i} out of range"))?;
        let d = Deck::precon(i);
        return Ok((
            p.0.to_string(),
            slices_to_list(d.crypt, d.library),
            Some(deck::crypt(d.crypt)),
        ));
    }
    if let Some(rest) = spec.strip_prefix("anniv:") {
        let i: usize = rest
            .parse()
            .map_err(|_| format!("bad anniv index: {spec}"))?;
        let p = ANNIVERSARY_PRECONS
            .get(i)
            .ok_or_else(|| format!("anniv:{i} out of range"))?;
        let d = Deck::anniversary(i);
        return Ok((
            p.0.to_string(),
            slices_to_list(d.crypt, d.library),
            Some(deck::crypt(d.crypt)),
        ));
    }
    if let Some(rest) = spec.strip_prefix("sabbat:") {
        let i: usize = rest
            .parse()
            .map_err(|_| format!("bad sabbat index: {spec}"))?;
        let p = SABBAT_PRECONS
            .get(i)
            .ok_or_else(|| format!("sabbat:{i} out of range"))?;
        let d = Deck::sabbat(i);
        return Ok((
            p.0.to_string(),
            slices_to_list(d.crypt, d.library),
            Some(deck::crypt(d.crypt)),
        ));
    }
    if let Some(d) = TWDA.iter().find(|d| d.id == spec) {
        return Ok((
            d.name.to_string(),
            slices_to_list(d.crypt, d.library),
            Some(deck::crypt(d.crypt)),
        ));
    }
    let path = Path::new(spec);
    if path.exists() {
        let text = fs::read_to_string(path).map_err(|e| format!("{spec}: {e}"))?;
        let list: DeckList = serde_json::from_str(&text).map_err(|e| format!("{spec}: {e}"))?;
        let name = path
            .file_stem()
            .map_or_else(|| spec.to_string(), |s| s.to_string_lossy().into_owned());
        return Ok((name, list, None));
    }
    let q = spec.to_lowercase();
    let mut matches: Vec<(String, DeckSlices)> = Vec::new();
    for (_, name, slices) in all_precons() {
        if name.to_lowercase().contains(&q) {
            matches.push((name, slices));
        }
    }
    for d in TWDA.iter() {
        if d.name.to_lowercase().contains(&q) || d.id.to_lowercase().contains(&q) {
            matches.push((format!("{} [{}]", d.name, d.id), (d.crypt, d.library)));
        }
    }
    match matches.len() {
        0 => Err(format!("deck not found: {spec}")),
        1 => {
            let (name, (c, l)) = matches.pop().expect("one");
            Ok((name, slices_to_list(c, l), Some(deck::crypt(c))))
        }
        n => {
            let preview: Vec<&str> = matches.iter().take(6).map(|(m, _)| m.as_str()).collect();
            Err(format!(
                "ambiguous deck '{spec}' ({n} matches): {}",
                preview.join(", ")
            ))
        }
    }
}

fn resolve_seats(
    specs: &[String],
    n_seats: usize,
    seed: u128,
) -> Result<Vec<(String, DeckList)>, String> {
    let mut resolved: Vec<Option<(String, DeckList)>> = vec![None; n_seats];
    let mut sent_crypts: Vec<Crypt> = Vec::new();
    let mut auto_slots: Vec<usize> = Vec::new();
    for (i, s) in specs.iter().enumerate() {
        if s == "auto" {
            auto_slots.push(i);
        } else {
            let (name, list, crypt) = resolve_deck(s)?;
            if let Some(c) = crypt {
                sent_crypts.push(c);
            }
            resolved[i] = Some((name, list));
        }
    }
    if !auto_slots.is_empty() {
        let mut pool: Vec<(String, DeckSlices)> = TWDA
            .iter()
            .map(|d| (d.name.to_string(), (d.crypt, d.library)))
            .collect();
        if pool.len() < auto_slots.len() {
            for (_, name, slices) in all_precons() {
                pool.push((name, slices));
            }
        }
        let crypts: Vec<Crypt> = pool.iter().map(|(_, (c, _))| deck::crypt(c)).collect();
        let refs: Vec<&Crypt> = crypts.iter().collect();
        let mut rng = Rng::new((seed as u64) ^ ((seed >> 64) as u64) ^ 0x51a7_beef);
        let picked = deck::deal(&sent_crypts, &refs, auto_slots.len(), &mut rng);
        for (slot, idx) in auto_slots.into_iter().zip(picked) {
            let (name, (c, l)) = &pool[idx];
            resolved[slot] = Some((name.clone(), slices_to_list(c, l)));
        }
    }
    resolved
        .into_iter()
        .map(|o| o.ok_or_else(|| "missing seat deck".to_string()))
        .collect()
}

fn resolve_krcg_card(spec: &str) -> Result<u32, String> {
    if let Ok(id) = spec.parse::<u32>() {
        return Ok(id);
    }
    let q = spec.to_lowercase();
    let exact: Vec<u32> = LIBRARY
        .iter()
        .filter(|c| c.name.to_lowercase() == q)
        .map(|c| c.id)
        .collect();
    if exact.len() == 1 {
        return Ok(exact[0]);
    }
    let hits: Vec<(u32, &str)> = LIBRARY
        .iter()
        .filter(|c| c.name.to_lowercase().contains(&q))
        .map(|c| (c.id, c.name))
        .collect();
    match hits.len() {
        1 => Ok(hits[0].0),
        0 => Err(format!("library card not found: {spec}")),
        n => {
            let preview: Vec<&str> = hits.iter().take(6).map(|(_, name)| *name).collect();
            Err(format!(
                "ambiguous library card '{spec}' ({n} matches): {}",
                preview.join(", ")
            ))
        }
    }
}

fn card_name(id: Option<u32>) -> String {
    static NAMES: OnceLock<HashMap<u32, String>> = OnceLock::new();
    let table = NAMES.get_or_init(|| {
        CRYPT
            .iter()
            .map(|c| (c.id, zvtes_host::cards::printed(c.name)))
            .chain(
                LIBRARY
                    .iter()
                    .map(|c| (c.id, zvtes_host::cards::printed(c.name))),
            )
            .collect()
    });
    match id.and_then(|i| table.get(&i)) {
        Some(n) => n.clone(),
        None => "?".to_string(),
    }
}

fn fmt_minion(m: &MinionView) -> String {
    let mut s = String::new();
    let lock = if m.locked { "L" } else { "U" };
    let cap = m.capacity.map(|c| format!("/{c}")).unwrap_or_default();
    let _ = write!(s, "{}({}{cap},{lock}", m.name, m.blood);
    if let Some(t) = &m.title {
        let _ = write!(s, ",{t:?}");
    }
    if m.contested {
        s.push_str(",CONTESTED");
    }
    if !m.disciplines.is_empty() {
        s.push(',');
        for d in &m.disciplines {
            let code = if d.superior {
                d.discipline.to_uppercase()
            } else {
                d.discipline.to_lowercase()
            };
            let _ = write!(s, "{code} ");
        }
        s.pop();
    }
    if !m.traits.is_empty() {
        let _ = write!(s, ",traits:{:?}", m.traits);
    }
    if !m.cards.is_empty() {
        let names: Vec<String> = m
            .cards
            .iter()
            .map(|c| {
                let mut n = card_name(c.card.id);
                if c.locked {
                    n.push_str("[L]");
                }
                if c.counters > 0 {
                    let _ = write!(n, "({})", c.counters);
                }
                n
            })
            .collect();
        let _ = write!(s, ",on:[{}]", names.join(", "));
    }
    if !m.markers.is_empty() {
        let ms: Vec<String> = m
            .markers
            .iter()
            .map(|mk| mk.text.clone().unwrap_or_else(|| format!("{:?}", mk.kind)))
            .collect();
        let _ = write!(s, ",mk:[{}]", ms.join(", "));
    }
    s.push(')');
    s
}

fn fmt_view(v: &TableView) -> String {
    let mut out = String::new();
    let _ = writeln!(
        out,
        "=== TURN {} | Active: Seat {} ({}) | Phase: {:?}{} ===",
        v.turn,
        v.active,
        v.seats[v.active as usize].name,
        v.phase,
        v.transfers
            .map(|t| format!(" | Transfers: {t}"))
            .unwrap_or_default()
    );
    let me = v.viewer.unwrap_or(0);
    let my_prey = v.seats[me as usize].prey;
    let my_pred = v.seats[me as usize].predator;
    for s in &v.seats {
        let rel = if s.seat == me {
            "ME"
        } else if s.seat == my_prey {
            "PREY"
        } else if s.seat == my_pred {
            "PRED"
        } else {
            "CROSS"
        };
        let status = if s.ousted { " [OUSTED]" } else { "" };
        let edge = if s.edge { " *EDGE*" } else { "" };
        let _ = writeln!(
            out,
            "S{} {} ({rel}): pool={} vp={:.1} hand={} lib={} crypt={} ash={}{edge}{status}",
            s.seat,
            s.name,
            s.pool,
            s.vp_halves as f32 / 2.0,
            s.hand.len(),
            s.library.len(),
            s.crypt.len(),
            s.ash_heap.len(),
        );
        if s.ousted {
            continue;
        }
        if !s.ready.is_empty() {
            let ms: Vec<String> = s.ready.iter().map(fmt_minion).collect();
            let _ = writeln!(out, "  Ready: {}", ms.join(" | "));
        }
        if !s.torpor.is_empty() {
            let ms: Vec<String> = s.torpor.iter().map(fmt_minion).collect();
            let _ = writeln!(out, "  Torpor: {}", ms.join(" | "));
        }
        if !s.uncontrolled.is_empty() {
            let us: Vec<String> = s
                .uncontrolled
                .iter()
                .enumerate()
                .map(|(i, u)| {
                    let name = if u.card.id.is_some() {
                        card_name(u.card.id)
                    } else {
                        "?".to_string()
                    };
                    let ban = if u.banished { "[BAN]" } else { "" };
                    format!("[{i}]{name}{ban}({}b)", u.counters)
                })
                .collect();
            let _ = writeln!(out, "  Unc: {}", us.join(", "));
        }
        if !s.in_play.is_empty() {
            let ps: Vec<String> = s
                .in_play
                .iter()
                .map(|c| {
                    let mut n = card_name(c.card.id);
                    if c.locked {
                        n.push_str("[L]");
                    }
                    if c.counters > 0 {
                        let _ = write!(n, "({})", c.counters);
                    }
                    n
                })
                .collect();
            let _ = writeln!(out, "  InPlay: {}", ps.join(", "));
        }
        if s.seat == me {
            let hs: Vec<String> = s.hand.iter().map(|c| card_name(c.id)).collect();
            let _ = writeln!(out, "  Hand({}): {}", hs.len(), hs.join(", "));
        }
        if !s.ash_heap.is_empty() && s.seat == me {
            let mut counts: BTreeMap<String, usize> = BTreeMap::new();
            for c in &s.ash_heap {
                *counts.entry(card_name(c.id)).or_insert(0) += 1;
            }
            let summary: Vec<String> = counts
                .into_iter()
                .map(|(n, c)| if c > 1 { format!("{n}×{c}") } else { n })
                .collect();
            let _ = writeln!(out, "  Ash: {}", summary.join(", "));
        }
    }
    if let Some(a) = &v.action {
        let _ = writeln!(
            out,
            "ACTION: {:?} by S{} step={:?} stealth={} intercept={:?} bleed={:?} card={}",
            a.kind,
            a.seat,
            a.step,
            a.stealth,
            a.intercept,
            a.bleed,
            card_name(a.card.and_then(|c| c.id))
        );
    }
    if let Some(r) = &v.referendum {
        let _ = writeln!(
            out,
            "REFERENDUM: {} step={:?} for={} against={} caller=S{}",
            card_name(r.card),
            r.step,
            r.votes_for,
            r.votes_against,
            r.caller
        );
    }
    if let Some(c) = &v.combat {
        let _ = writeln!(
            out,
            "COMBAT: round={} range={:?} minions={:?}",
            c.round, c.range, c.minions
        );
    }
    out
}

fn fmt_target(t: &Target, view: Option<&TableView>) -> String {
    match t {
        Target::Seat { seat } => {
            let name = view
                .and_then(|v| v.seats.get(*seat as usize))
                .map(|s| s.name.as_str())
                .unwrap_or("?");
            format!("S{seat} ({name})")
        }
        Target::Card { copy } => format!("card#{copy}"),
    }
}

fn fmt_decision(d: &Decision, view: Option<&TableView>) -> String {
    let mut out = String::new();
    let _ = writeln!(
        out,
        "--- DECISION #{} | {:?}{} ---",
        d.decision,
        d.window,
        d.prompt
            .as_deref()
            .map(|p| format!(" | {p}"))
            .unwrap_or_default()
    );
    if let Some(alloc) = &d.allocation {
        let _ = writeln!(
            out,
            "ALLOCATION: {} points (min_nonzero={}) — use `play alloc <dir> <a0> <a1> ...`:",
            alloc.points, alloc.min_nonzero
        );
        for (i, r) in alloc.recipients.iter().enumerate() {
            let cap = r.cap.map(|c| format!(" cap={c}")).unwrap_or_default();
            let _ = writeln!(out, "  [{i}] {}{cap}", fmt_target(&r.to, view));
        }
    }
    if let Some(vt) = &d.votes {
        let _ = writeln!(
            out,
            "VOTE-ALL available: for={} against={} (ballots {}/{}) — use `play vote-all <dir> for|against`",
            vt.favor, vt.against, vt.ballots_favor, vt.ballots_against
        );
    }
    for o in &d.options {
        let label = o.text.as_deref().unwrap_or("(no text)");
        let name_hint = if o.key.kind == OptionKind::NameCard {
            " [--card <name|id>]"
        } else {
            ""
        };
        let low = if o.low_impact { " [low]" } else { "" };
        let _ = writeln!(out, "  [{}] {label}{name_hint}{low}", o.index);
    }
    out
}

fn fmt_over(over: &Over, view: Option<&TableView>) -> String {
    let mut out = format!("=== GAME OVER ({:?}) ===\n", over.reason);
    for (i, &vp) in over.vp_halves.iter().enumerate() {
        let name = view
            .and_then(|v| v.seats.get(i))
            .map(|s| s.name.as_str())
            .unwrap_or("?");
        let win = if over.winner == Some(i as u8) {
            " *WINNER*"
        } else {
            ""
        };
        let _ = writeln!(out, "  S{i} {name}: {:.1} VP{win}", vp as f32 / 2.0);
    }
    out
}

struct LiveState {
    game: Game,
    log: Arc<Mutex<BotLog>>,
    view: Option<TableView>,
    pending: Option<Decision>,
    over: Option<Over>,
    recent_events: Vec<String>,
}

fn consume_outs(
    outs: Vec<Out>,
    view: &mut Option<TableView>,
    pending: &mut Option<Decision>,
    over: &mut Option<Over>,
    events: &mut Vec<String>,
) -> Result<(), String> {
    for o in outs {
        match o.message {
            Message::Joined(j) => *view = Some(j.view),
            Message::Events {
                events: evs,
                view: v,
            } => {
                if let Some(v) = v {
                    *view = Some(v);
                }
                for e in evs {
                    if let Some(t) = e.text {
                        if !t.is_empty() {
                            events.push(t);
                        }
                    }
                }
            }
            Message::Decision(d) => {
                *view = Some(d.view.clone());
                *pending = Some(d);
            }
            Message::Over(ov) => {
                *pending = None;
                *over = Some(ov);
            }
            Message::Error(err) => {
                return Err(format!("command error: {err:?}"));
            }
            Message::Noted { .. } | Message::Presence { .. } | Message::Replay { .. } => {}
        }
    }
    Ok(())
}

fn replay_session(session: &SessionFile) -> Result<LiveState, String> {
    let served = match &session.weights {
        Some(p) => Some(load_served(Path::new(p))?),
        None => None,
    };
    let has_gru = served.as_ref().is_some_and(|s| s.net.gru_dim() > 0);
    let log = Arc::new(Mutex::new(BotLog {
        choices: session.bot_choices.clone(),
        cursor: 0,
    }));
    let bots = ReplayBots {
        inner: Profiles(served),
        has_gru,
        log: Arc::clone(&log),
    };
    let mut game = Game::new(
        "playtest".into(),
        session.spec.clone(),
        &bots,
        Box::new(FixedClock),
    )
    .map_err(|e| format!("Game::new: {e:?}"))?;

    let mut view = None;
    let mut pending = None;
    let mut over = None;
    let mut recent_events = Vec::new();
    let mut cmd_id = 1u64;

    let outs = game.handle(
        session.seat,
        In {
            id: Some(cmd_id),
            command: Command::Join {
                token: None,
                after: None,
            },
        },
    );
    cmd_id += 1;
    consume_outs(outs, &mut view, &mut pending, &mut over, &mut recent_events)?;

    let total = session.steps.len();
    for (idx, step) in session.steps.iter().enumerate() {
        if idx + 1 == total {
            recent_events.clear();
        }
        let cmd = match &step.op {
            StepOp::Choose { option, card } => {
                let d = pending
                    .as_ref()
                    .ok_or_else(|| format!("step {idx}: no pending decision"))?;
                Command::Answer {
                    decision: d.decision,
                    option: *option,
                    card: *card,
                }
            }
            StepOp::Allocate { amounts } => {
                let d = pending
                    .as_ref()
                    .ok_or_else(|| format!("step {idx}: no pending decision"))?;
                Command::Allocate {
                    decision: d.decision,
                    amounts: amounts.clone(),
                }
            }
            StepOp::VoteAll { favor } => {
                let d = pending
                    .as_ref()
                    .ok_or_else(|| format!("step {idx}: no pending decision"))?;
                Command::VoteAll {
                    decision: d.decision,
                    favor: *favor,
                }
            }
            StepOp::Prompt { mode } => Command::Settings(SettingsPatch {
                prompt_mode: Some(*mode),
                ..Default::default()
            }),
            StepOp::Note { text } => Command::Feedback { text: text.clone() },
        };
        let outs = game.handle(
            session.seat,
            In {
                id: Some(cmd_id),
                command: cmd,
            },
        );
        cmd_id += 1;
        consume_outs(outs, &mut view, &mut pending, &mut over, &mut recent_events)?;
    }

    Ok(LiveState {
        game,
        log,
        view,
        pending,
        over,
        recent_events,
    })
}

fn save_session(dir: &Path, session: &mut SessionFile, state: &LiveState) -> Result<(), String> {
    fs::create_dir_all(dir).map_err(|e| format!("{}: {e}", dir.display()))?;
    session.bot_choices = state.log.lock().expect("bot log").choices.clone();
    let sjson = serde_json::to_string_pretty(session).map_err(|e| e.to_string())?;
    fs::write(dir.join("session.json"), sjson).map_err(|e| e.to_string())?;
    let rjson = serde_json::to_string(state.game.record()).map_err(|e| e.to_string())?;
    fs::write(dir.join("record.json"), rjson).map_err(|e| e.to_string())?;
    Ok(())
}

fn load_session(dir: &Path) -> Result<SessionFile, String> {
    let p = dir.join("session.json");
    let text = fs::read_to_string(&p).map_err(|e| format!("{}: {e}", p.display()))?;
    serde_json::from_str(&text).map_err(|e| format!("{}: {e}", p.display()))
}

fn print_live(state: &LiveState, show_events: bool) {
    if show_events && !state.recent_events.is_empty() {
        for e in &state.recent_events {
            println!("  · {e}");
        }
    }
    if let Some(v) = &state.view {
        print!("{}", fmt_view(v));
    }
    if let Some(d) = &state.pending {
        print!("{}", fmt_decision(d, state.view.as_ref()));
    } else if let Some(ov) = &state.over {
        print!("{}", fmt_over(ov, state.view.as_ref()));
    }
}

fn cmd_decks(args: &[String]) -> Result<(), String> {
    let mut filter = String::new();
    let mut weights: Option<PathBuf> = None;
    let mut i = 0;
    while i < args.len() {
        match args[i].as_str() {
            "--filter" => {
                i += 1;
                filter = args.get(i).ok_or("--filter needs value")?.to_lowercase();
            }
            "--weights" => {
                i += 1;
                weights = Some(PathBuf::from(args.get(i).ok_or("--weights needs path")?));
            }
            other => return Err(format!("unknown flag: {other}")),
        }
        i += 1;
    }
    let vp_shares: BTreeMap<String, f64> = weights
        .or_else(|| default_weights().ok())
        .and_then(|p| {
            let decks_path = p.with_extension("decks.json");
            let text = fs::read_to_string(decks_path).ok()?;
            let m: zvtes_api::DecksMeasure = serde_json::from_str(&text).ok()?;
            Some(m.decks.into_iter().map(|d| (d.twda, d.vp_share)).collect())
        })
        .unwrap_or_default();

    println!("PRECONS:");
    for (spec, name, (crypt, lib)) in all_precons() {
        if !filter.is_empty()
            && !name.to_lowercase().contains(&filter)
            && !spec.to_lowercase().contains(&filter)
        {
            continue;
        }
        let crypt_n: u8 = crypt.iter().map(|&(_, c)| c).sum();
        let lib_n: u8 = lib.iter().map(|&(_, c)| c).sum();
        println!("  {spec:<12} {name} (crypt {crypt_n}, lib {lib_n})");
    }
    println!("TWDA ({} total):", TWDA.len());
    let mut shown = 0;
    for d in TWDA.iter() {
        if !filter.is_empty()
            && !d.name.to_lowercase().contains(&filter)
            && !d.id.to_lowercase().contains(&filter)
        {
            continue;
        }
        let share = vp_shares
            .get(d.id)
            .map(|s| format!(" vp_share={s:.2}"))
            .unwrap_or_default();
        println!("  {:<22} {}{share}", d.id, d.name);
        shown += 1;
        if filter.is_empty() && shown >= 40 {
            println!(
                "  ... ({} more; pass --filter <substr>)",
                TWDA.len() - shown
            );
            break;
        }
    }
    Ok(())
}

fn cmd_new(args: &[String]) -> Result<(), String> {
    let dir = PathBuf::from(args.first().ok_or("usage: play new <dir> [flags]")?);
    let mut weights: Option<String> = None;
    let mut profile = "network".to_string();
    let mut n_seats = 4usize;
    let mut my_seat = 0u8;
    let mut seed: Option<u128> = None;
    let mut decks_arg: Option<String> = None;
    let mut prompt_mode = PromptMode::Smart;
    let mut time_limit: Option<u32> = None;

    let mut i = 1;
    while i < args.len() {
        match args[i].as_str() {
            "--weights" => {
                i += 1;
                weights = Some(args.get(i).ok_or("--weights needs path")?.clone());
            }
            "--profile" => {
                i += 1;
                profile = args.get(i).ok_or("--profile needs value")?.clone();
            }
            "--seats" => {
                i += 1;
                n_seats = args
                    .get(i)
                    .ok_or("--seats needs 2..=5")?
                    .parse()
                    .map_err(|_| "bad --seats")?;
            }
            "--seat" => {
                i += 1;
                my_seat = args
                    .get(i)
                    .ok_or("--seat needs 0..N")?
                    .parse()
                    .map_err(|_| "bad --seat")?;
            }
            "--seed" => {
                i += 1;
                let s = args.get(i).ok_or("--seed needs value")?;
                seed = Some(
                    s.parse::<u128>()
                        .ok()
                        .or_else(|| zvtes_api::parse_seed(s))
                        .ok_or_else(|| format!("bad --seed: {s}"))?,
                );
            }
            "--decks" => {
                i += 1;
                decks_arg = Some(args.get(i).ok_or("--decks needs comma list")?.clone());
            }
            "--prompt" => {
                i += 1;
                prompt_mode = match args.get(i).ok_or("--prompt needs smart|all")?.as_str() {
                    "smart" => PromptMode::Smart,
                    "all" => PromptMode::All,
                    other => return Err(format!("bad --prompt: {other}")),
                };
            }
            "--time-limit" => {
                i += 1;
                time_limit = Some(
                    args.get(i)
                        .ok_or("--time-limit needs number")?
                        .parse()
                        .map_err(|_| "bad --time-limit")?,
                );
            }
            other => return Err(format!("unknown flag: {other}")),
        }
        i += 1;
    }
    if !(2..=5).contains(&n_seats) || (my_seat as usize) >= n_seats {
        return Err(format!("invalid seats={n_seats} seat={my_seat}"));
    }
    let resolved_weights = if profile == "network" {
        Some(match weights {
            Some(w) => w,
            None => default_weights()?.to_string_lossy().into_owned(),
        })
    } else {
        weights
    };
    let seed = seed.unwrap_or_else(|| {
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map_or(1, |d| d.as_nanos())
    });
    let mut deck_specs: Vec<String> = match decks_arg {
        Some(s) => s.split(',').map(|x| x.trim().to_string()).collect(),
        None => vec!["auto".to_string(); n_seats],
    };
    if deck_specs.len() < n_seats {
        deck_specs.resize(n_seats, "auto".to_string());
    }
    if deck_specs.len() != n_seats {
        return Err(format!(
            "expected {n_seats} decks, got {}",
            deck_specs.len()
        ));
    }
    let seats_decks = resolve_seats(&deck_specs, n_seats, seed)?;
    let seats: Vec<SeatSpec> = seats_decks
        .into_iter()
        .enumerate()
        .map(|(idx, (name, deck))| SeatSpec {
            name: if idx == my_seat as usize {
                format!("Agent ({name})")
            } else {
                name
            },
            deck,
            player: if idx == my_seat as usize {
                Player::ExternalAgent {
                    settings: Settings {
                        prompt_mode,
                        views: Views::Decisions,
                        text: true,
                        stops: BTreeMap::new(),
                    },
                }
            } else {
                Player::Bot {
                    profile: profile.clone(),
                }
            },
        })
        .collect();

    let spec = GameSpec {
        seed: Some(zvtes_api::format_seed(seed)),
        time_limit,
        seats,
        spectator_delay: None,
        client: Some("zvtes-play".into()),
        bot_pool: None,
    };
    let mut session = SessionFile {
        spec,
        weights: resolved_weights,
        seat: my_seat,
        steps: Vec::new(),
        bot_choices: Vec::new(),
    };
    let state = replay_session(&session)?;
    save_session(&dir, &mut session, &state)?;
    print_live(&state, true);
    Ok(())
}

fn cmd_show(args: &[String]) -> Result<(), String> {
    let dir = PathBuf::from(args.first().ok_or("usage: play show <dir>")?);
    let session = load_session(&dir)?;
    let state = replay_session(&session)?;
    print_live(&state, false);
    Ok(())
}

fn cmd_choose(args: &[String]) -> Result<(), String> {
    let dir = PathBuf::from(
        args.first()
            .ok_or("usage: play choose <dir> <idx>... [--card <c>]")?,
    );
    let mut indices: Vec<u32> = Vec::new();
    let mut card: Option<u32> = None;
    let mut i = 1;
    while i < args.len() {
        if args[i] == "--card" {
            i += 1;
            let spec = args.get(i).ok_or("--card needs name or KRCG id")?;
            card = Some(resolve_krcg_card(spec)?);
        } else {
            let opt: u32 = args[i]
                .parse()
                .map_err(|_| format!("bad option index: {}", args[i]))?;
            indices.push(opt);
        }
        i += 1;
    }
    if indices.is_empty() {
        return Err("usage: play choose <dir> <idx>... [--card <name|id>]".into());
    }
    if card.is_some() && indices.len() > 1 {
        return Err("--card only applies to a single choice".into());
    }
    let mut session = load_session(&dir)?;
    let mut state = replay_session(&session)?;
    let mut batch_events: Vec<String> = Vec::new();

    for (pos, opt) in indices.into_iter().enumerate() {
        let Some(d) = state.pending.clone() else {
            println!("(stopped batch at step {pos}: game already over)");
            break;
        };
        if d.allocation.is_some() {
            if pos == 0 {
                return Err("allocation required; use `play alloc <dir> <n0> <n1>...`".to_string());
            }
            println!("(stopped batch at step {pos}: allocation required)");
            break;
        }
        if !d.options.iter().any(|o| o.index == opt) {
            return Err(format!(
                "option [{opt}] not offered at decision #{} (batch step {pos})",
                d.decision
            ));
        }
        let bot_len_before = state.log.lock().expect("bot log").choices.len();
        let mut evs = Vec::new();
        let outs = state.game.handle(
            session.seat,
            In {
                id: Some(10_000 + pos as u64),
                command: Command::Answer {
                    decision: d.decision,
                    option: opt,
                    card,
                },
            },
        );
        consume_outs(
            outs,
            &mut state.view,
            &mut state.pending,
            &mut state.over,
            &mut evs,
        )?;
        batch_events.extend(evs);
        session.steps.push(HumanStep {
            op: StepOp::Choose { option: opt, card },
            bot_len_before,
        });
    }
    state.recent_events = batch_events;
    save_session(&dir, &mut session, &state)?;
    print_live(&state, true);
    Ok(())
}

fn cmd_alloc(args: &[String]) -> Result<(), String> {
    let dir = PathBuf::from(args.first().ok_or("usage: play alloc <dir> <n0> <n1>...")?);
    let amounts: Vec<u8> = args
        .iter()
        .skip(1)
        .map(|s| s.parse::<u8>().map_err(|_| format!("bad amount: {s}")))
        .collect::<Result<_, _>>()?;
    if amounts.is_empty() {
        return Err("usage: play alloc <dir> <n0> <n1>...".into());
    }
    let mut session = load_session(&dir)?;
    let mut state = replay_session(&session)?;
    let d = state
        .pending
        .clone()
        .ok_or_else(|| "no pending decision".to_string())?;
    let bot_len_before = state.log.lock().expect("bot log").choices.len();
    let mut evs = Vec::new();
    let outs = state.game.handle(
        session.seat,
        In {
            id: Some(10_000),
            command: Command::Allocate {
                decision: d.decision,
                amounts: amounts.clone(),
            },
        },
    );
    consume_outs(
        outs,
        &mut state.view,
        &mut state.pending,
        &mut state.over,
        &mut evs,
    )?;
    state.recent_events = evs;
    session.steps.push(HumanStep {
        op: StepOp::Allocate { amounts },
        bot_len_before,
    });
    save_session(&dir, &mut session, &state)?;
    print_live(&state, true);
    Ok(())
}

fn cmd_vote_all(args: &[String]) -> Result<(), String> {
    let dir = PathBuf::from(
        args.first()
            .ok_or("usage: play vote-all <dir> for|against")?,
    );
    let favor = match args.get(1).map(String::as_str) {
        Some("for") => true,
        Some("against") => false,
        _ => return Err("usage: play vote-all <dir> for|against".into()),
    };
    let mut session = load_session(&dir)?;
    let mut state = replay_session(&session)?;
    let d = state
        .pending
        .clone()
        .ok_or_else(|| "no pending decision".to_string())?;
    let bot_len_before = state.log.lock().expect("bot log").choices.len();
    let mut evs = Vec::new();
    let outs = state.game.handle(
        session.seat,
        In {
            id: Some(10_000),
            command: Command::VoteAll {
                decision: d.decision,
                favor,
            },
        },
    );
    consume_outs(
        outs,
        &mut state.view,
        &mut state.pending,
        &mut state.over,
        &mut evs,
    )?;
    state.recent_events = evs;
    session.steps.push(HumanStep {
        op: StepOp::VoteAll { favor },
        bot_len_before,
    });
    save_session(&dir, &mut session, &state)?;
    print_live(&state, true);
    Ok(())
}

fn cmd_note(args: &[String]) -> Result<(), String> {
    let dir = PathBuf::from(args.first().ok_or("usage: play note <dir> <text...>")?);
    if args.len() < 2 {
        return Err("usage: play note <dir> <text...>".into());
    }
    let text = args[1..].join(" ");
    let mut session = load_session(&dir)?;
    let mut state = replay_session(&session)?;
    let bot_len_before = state.log.lock().expect("bot log").choices.len();
    let outs = state.game.handle(
        session.seat,
        In {
            id: Some(10_000),
            command: Command::Feedback { text: text.clone() },
        },
    );
    let mut evs = Vec::new();
    consume_outs(
        outs,
        &mut state.view,
        &mut state.pending,
        &mut state.over,
        &mut evs,
    )?;
    session.steps.push(HumanStep {
        op: StepOp::Note { text },
        bot_len_before,
    });
    save_session(&dir, &mut session, &state)?;
    let at = state
        .pending
        .as_ref()
        .map_or_else(|| "end".to_string(), |d| format!("#{}", d.decision));
    println!("noted at decision {at}");
    Ok(())
}

fn cmd_settings(args: &[String]) -> Result<(), String> {
    let dir = PathBuf::from(
        args.first()
            .ok_or("usage: play settings <dir> --prompt smart|all")?,
    );
    let mut mode = None;
    let mut i = 1;
    while i < args.len() {
        match args[i].as_str() {
            "--prompt" => {
                i += 1;
                mode = Some(match args.get(i).map(String::as_str) {
                    Some("smart") => PromptMode::Smart,
                    Some("all") => PromptMode::All,
                    _ => return Err("--prompt expects smart|all".into()),
                });
            }
            other => return Err(format!("unknown flag: {other}")),
        }
        i += 1;
    }
    let mode = mode.ok_or("usage: play settings <dir> --prompt smart|all")?;
    let mut session = load_session(&dir)?;
    let mut state = replay_session(&session)?;
    let bot_len_before = state.log.lock().expect("bot log").choices.len();
    let mut evs = Vec::new();
    let outs = state.game.handle(
        session.seat,
        In {
            id: Some(10_000),
            command: Command::Settings(SettingsPatch {
                prompt_mode: Some(mode),
                ..Default::default()
            }),
        },
    );
    consume_outs(
        outs,
        &mut state.view,
        &mut state.pending,
        &mut state.over,
        &mut evs,
    )?;
    session.steps.push(HumanStep {
        op: StepOp::Prompt { mode },
        bot_len_before,
    });
    save_session(&dir, &mut session, &state)?;
    print_live(&state, false);
    Ok(())
}

fn cmd_undo(args: &[String]) -> Result<(), String> {
    let dir = PathBuf::from(args.first().ok_or("usage: play undo <dir> [n]")?);
    let n: usize = args
        .get(1)
        .map(|s| s.parse().map_err(|_| format!("bad count: {s}")))
        .transpose()?
        .unwrap_or(1);
    let mut session = load_session(&dir)?;
    if n == 0 || session.steps.is_empty() {
        return Err("nothing to undo".into());
    }
    let drop_n = n.min(session.steps.len());
    let cut = session.steps.len() - drop_n;
    let bot_len = session.steps[cut].bot_len_before;
    session.steps.truncate(cut);
    session.bot_choices.truncate(bot_len);
    let state = replay_session(&session)?;
    save_session(&dir, &mut session, &state)?;
    println!("undid {drop_n} step(s)");
    print_live(&state, false);
    Ok(())
}

fn softmax(logits: &[f32], allowed: Option<&[bool]>, temp: f32) -> Vec<f32> {
    let ok = |i: usize| allowed.is_none_or(|m| m[i]);
    let max = logits
        .iter()
        .enumerate()
        .filter(|&(i, _)| ok(i))
        .map(|(_, &l)| l / temp)
        .fold(f32::MIN, f32::max);
    let mut exps: Vec<f32> = logits
        .iter()
        .enumerate()
        .map(|(i, &l)| if ok(i) { (l / temp - max).exp() } else { 0.0 })
        .collect();
    let sum: f32 = exps.iter().sum();
    if sum > 0.0 {
        for p in &mut exps {
            *p /= sum;
        }
    }
    exps
}

/// Mode-level extra blood/pool cost and whether it adds extra lock/X costs.
fn mode_extra_cost(m: &cards::ModeDef) -> (u16, bool) {
    let mut fixed = 0u16;
    let mut special = false;
    for eff in m.effects {
        match *eff {
            Effect::PayBlood(n)
            | Effect::ActorBurnsBlood(n)
            | Effect::PayPool(n)
            | Effect::BurnPool(n) => fixed = fixed.saturating_add(u16::from(n)),
            Effect::LockActor
            | Effect::LockActorHeld(_, _)
            | Effect::LockActorHeldX(_)
            | Effect::PayPoolX
            | Effect::ActorBurnsBloodX
            | Effect::ActorBurnsBloodXPlus(_)
            | Effect::PayBloodPerCounter => special = true,
            _ => {}
        }
    }
    (fixed, special)
}

/// Safe option label when `Replayer` collapses `NameCard` (`d.options.len() == 1`).
fn opt_label(d: &Read, req: &DecisionRequest, idx: usize) -> String {
    if d.options.len() == req.options.len() {
        return d.options[idx].clone();
    }
    match req.options.get(idx) {
        Some(Choice::FindCard(card_id)) => {
            format!("Name {}", LIBRARY[*card_id as usize].name)
        }
        Some(other) => format!("{other:?}"),
        None => format!("#{idx}"),
    }
}

/// Target-polarity anomaly aligned with `obs=9` AST polarity.
fn target_polarity_anomaly(
    e: &Engine,
    req: &DecisionRequest,
    chosen: usize,
) -> Option<&'static str> {
    let st = &e.state;
    let seat_of = |t: CardTarget| match t {
        CardTarget::Minion(m) => Some(st.minions[m.index()].owner),
        CardTarget::Card(c) => Some(st.card_controller(c)),
        CardTarget::Seat(s) => Some(s),
        CardTarget::Uncontrolled(_) | CardTarget::None => None,
    };
    let (target_seat, ben, hos) = match req.options[chosen] {
        Choice::Play {
            card, mode, target, ..
        } => {
            let mid = mech::library_play_mode_id(e.playable_card(req.seat, card), mode);
            let (ben, hos) = mech::mode_id_target_polarity(mid);
            (seat_of(target), ben, hos)
        }
        Choice::UseAbility {
            source,
            ability,
            target,
            ..
        } => {
            let mid = mech::ability_mode_id(st, source, ability);
            let (ben, hos) = mech::mode_id_target_polarity(mid);
            (seat_of(target), ben, hos)
        }
        Choice::TakeAction {
            action: ActionKind::Rescue,
            target: Some(m),
            ..
        } => (Some(st.minions[m.index()].owner), true, false),
        Choice::TakeAction {
            action: ActionKind::Diablerie | ActionKind::BurnImbued | ActionKind::RedListHunt,
            target: Some(m),
            ..
        } => (Some(st.minions[m.index()].owner), false, true),
        _ => return None,
    };
    let ts = target_seat?;
    if !(ben ^ hos) {
        return None;
    }
    if ts == req.seat && hos {
        Some("self_harm_target")
    } else if ts != req.seat && !st.seats[ts.index()].ousted && ben {
        Some("help_opp_target")
    } else {
        None
    }
}

fn inferior_disc_anomaly(e: &Engine, req: &DecisionRequest, chosen: usize) -> bool {
    let Choice::Play {
        card,
        mode,
        actor,
        target,
        ..
    } = req.options[chosen]
    else {
        return false;
    };
    let card_id = e.playable_card(req.seat, card);
    let Some(def) = cards::lookup(card_id) else {
        return false;
    };
    let Some(cm) = def.modes.get(mode as usize) else {
        return false;
    };
    let c_line = def.lines.get(mode as usize).copied().unwrap_or(mode);
    let lc = &LIBRARY[card_id as usize];
    let is_inf = lc.modes.get(c_line as usize).is_some_and(|m| {
        !m.tags.is_empty()
            && m.tags
                .iter()
                .all(|t| t.chars().all(|ch| !ch.is_uppercase()))
    });
    if !is_inf {
        return false;
    }
    let (inf_cost, inf_special) = mode_extra_cost(cm);
    req.options.iter().enumerate().any(|(j, o)| {
        if j == chosen {
            return false;
        }
        let Choice::Play {
            card: c2,
            mode: m2,
            actor: a2,
            target: t2,
            ..
        } = *o
        else {
            return false;
        };
        let c2_id = e.playable_card(req.seat, c2);
        if c2_id != card_id || a2 != actor || t2 != target {
            return false;
        }
        let Some(m2_def) = def.modes.get(m2 as usize) else {
            return false;
        };
        let (sup_cost, sup_special) = mode_extra_cost(m2_def);
        if sup_cost > inf_cost || (sup_special && !inf_special) {
            return false;
        }
        let line2 = def.lines.get(m2 as usize).copied().unwrap_or(m2);
        m2_def.windows == cm.windows
            && m2_def.terms == cm.terms
            && lc
                .modes
                .get(line2 as usize)
                .is_some_and(|m| m.tags.iter().any(|t| t.chars().any(char::is_uppercase)))
    })
}

fn self_empty_tap_anomaly(e: &Engine, req: &DecisionRequest, chosen: usize) -> bool {
    let Choice::Play {
        card,
        mode,
        target: CardTarget::Minion(t),
        ..
    } = req.options[chosen]
    else {
        return false;
    };
    let card_id = e.playable_card(req.seat, card);
    let Some(def) = cards::lookup(card_id) else {
        return false;
    };
    let Some(m) = def.modes.get(mode as usize) else {
        return false;
    };
    let is_tap = m
        .effects
        .iter()
        .any(|eff| matches!(eff, Effect::MoveBloodTargetToPoolX));
    if !is_tap {
        return false;
    }
    let blood = e.state.minions[t.index()].blood;
    let pool_cost = match LIBRARY[card_id as usize].pool_cost {
        Cost::Fixed(n) => n,
        _ => 0,
    };
    blood <= pool_cost.saturating_add(1)
}

fn futile_block_anomaly(e: &Engine, req: &DecisionRequest, chosen: usize) -> bool {
    let Choice::DeclareBlock { minion } = req.options[chosen] else {
        return false;
    };
    !e.block_can_reach(req.seat, minion)
}

fn hand_names(e: &Engine, seat: usize) -> String {
    let hand = &e.state.seats[seat].hand;
    if hand.is_empty() {
        return "(empty)".into();
    }
    hand.iter()
        .map(|&c| LIBRARY[c as usize].name)
        .collect::<Vec<_>>()
        .join(", ")
}

fn parse_turn_range(spec: &str) -> Result<(u32, u32), String> {
    if let Some((a, b)) = spec.split_once("..") {
        let lo: u32 = a.parse().map_err(|_| format!("bad turn range: {spec}"))?;
        let hi: u32 = b.parse().map_err(|_| format!("bad turn range: {spec}"))?;
        Ok((lo, hi))
    } else {
        let t: u32 = spec.parse().map_err(|_| format!("bad turn: {spec}"))?;
        Ok((t, t))
    }
}

struct XrayOpts {
    record_path: PathBuf,
    weights: Option<PathBuf>,
    turns: Option<(u32, u32)>,
    seat: Option<Seat>,
    decision: Option<u64>,
    top: usize,
    low_prob: bool,
    all: bool,
}

fn parse_xray_opts(args: &[String]) -> Result<XrayOpts, String> {
    let target = PathBuf::from(
        args.first()
            .ok_or("usage: play xray <dir|record.json> [flags]")?,
    );
    let (record_path, session_weights) = if target.is_dir() {
        let w = load_session(&target)
            .ok()
            .and_then(|s| s.weights.map(PathBuf::from));
        (target.join("record.json"), w)
    } else {
        (target, None)
    };
    let mut weights = session_weights;
    let mut turns = None;
    let mut seat = None;
    let mut decision = None;
    let mut top = 4usize;
    let mut low_prob = false;
    let mut all = false;
    let mut i = 1;
    while i < args.len() {
        match args[i].as_str() {
            "--weights" => {
                i += 1;
                weights = Some(PathBuf::from(args.get(i).ok_or("--weights needs path")?));
            }
            "--turn" => {
                i += 1;
                turns = Some(parse_turn_range(args.get(i).ok_or("--turn needs t|a..b")?)?);
            }
            "--seat" => {
                i += 1;
                let s = args.get(i).ok_or("--seat needs s|all")?;
                seat = if s == "all" {
                    None
                } else {
                    Some(s.parse().map_err(|_| format!("bad --seat: {s}"))?)
                };
            }
            "--decision" => {
                i += 1;
                decision = Some(
                    args.get(i)
                        .ok_or("--decision needs number")?
                        .parse()
                        .map_err(|_| "bad --decision")?,
                );
            }
            "--top" => {
                i += 1;
                top = args
                    .get(i)
                    .ok_or("--top needs number")?
                    .parse()
                    .map_err(|_| "bad --top")?;
            }
            "--low-prob" => low_prob = true,
            "--all" => all = true,
            other => return Err(format!("unknown flag: {other}")),
        }
        i += 1;
    }
    Ok(XrayOpts {
        record_path,
        weights,
        turns,
        seat,
        decision,
        top,
        low_prob,
        all,
    })
}

fn run_xray(opts: XrayOpts) -> Result<String, String> {
    let text = fs::read_to_string(&opts.record_path)
        .map_err(|e| format!("{}: {e}", opts.record_path.display()))?;
    let record: GameRecord = serde_json::from_str(&text).map_err(|e| e.to_string())?;
    let net: Option<Arc<Net>> = match opts.weights.or_else(|| default_weights().ok()) {
        Some(p) => Some(load_served(&p)?.net.clone()),
        None => None,
    };
    let notes: BTreeMap<u64, Vec<String>> = {
        let mut m: BTreeMap<u64, Vec<String>> = BTreeMap::new();
        for e in &record.entries {
            if let Entry::Feedback {
                decision,
                seat,
                text,
                ..
            } = e
            {
                m.entry(*decision)
                    .or_default()
                    .push(format!("S{seat} note: {text}"));
            }
        }
        m
    };

    let mut r = Replayer::new(&record)?;
    let names = r.names().to_vec();
    let bot_seats: HashSet<Seat> = record.bots.iter().map(|b| b.seat).collect();
    let inspect_mode = opts.turns.is_some() || opts.decision.is_some() || opts.all;
    let n_seats = names.len();
    let mut gru_h: Vec<Vec<f32>> = (0..n_seats)
        .map(|_| vec![0.0; net.as_ref().map_or(0, |n| n.gru_dim())])
        .collect();

    let mut out = String::new();
    let mut anomalies: Vec<String> = Vec::new();
    let mut turn_v: BTreeMap<u32, Vec<Option<(f32, f32)>>> = BTreeMap::new();
    let mut last_v: Vec<Option<f32>> = vec![None; n_seats];
    let mut acted_this_turn: (u32, Seat, bool) = (0, 0, false);

    let write_summary = |out: &mut String,
                         vp_halves: Option<&[u32]>,
                         notes: &BTreeMap<u64, Vec<String>>,
                         turn_v: &BTreeMap<u32, Vec<Option<(f32, f32)>>>,
                         anomalies: &[String]| {
        let _ = writeln!(out, "=== XRAY SUMMARY ({}) ===", opts.record_path.display());
        if let Some(vps) = vp_halves {
            for (i, &vp) in vps.iter().enumerate() {
                let role = if bot_seats.contains(&(i as Seat)) {
                    "bot"
                } else {
                    "agent/human"
                };
                let _ = writeln!(
                    out,
                    "  S{i} {} ({role}): {:.1} VP",
                    names[i],
                    vp as f32 / 2.0
                );
            }
        } else {
            let _ = writeln!(out, "  (in-progress record)");
        }
        if !notes.is_empty() {
            let _ = writeln!(out, "\nRECORDED NOTES:");
            for (dec, ns) in notes {
                for n in ns {
                    let _ = writeln!(out, "  #{dec}: {n}");
                }
            }
        }
        if !turn_v.is_empty() {
            let _ = writeln!(out, "\nPUBLIC VALUE TRAJECTORY (V / GW%):");
            let turns_all: Vec<u32> = turn_v.keys().copied().collect();
            let step = if turns_all.len() > 20 { 4 } else { 1 };
            let last_t = *turns_all.last().unwrap_or(&0);
            for (idx, t) in turns_all.into_iter().enumerate() {
                if idx % step != 0 && t != last_t {
                    continue;
                }
                let row = &turn_v[&t];
                let cells: Vec<String> = row
                    .iter()
                    .enumerate()
                    .map(|(s, cell)| match cell {
                        Some((v, g)) => format!("S{s}:{v:.2}({:.0}%)", g * 100.0),
                        None => format!("S{s}:-"),
                    })
                    .collect();
                let _ = writeln!(out, "  t{t:<3} {}", cells.join("  "));
            }
        }
        let _ = writeln!(out, "\nFLAGGED ANOMALIES ({}):", anomalies.len());
        for a in anomalies.iter().take(60) {
            let _ = writeln!(out, "  {a}");
        }
        if anomalies.len() > 60 {
            let _ = writeln!(
                out,
                "  ... ({} more; narrow with --seat or --turn)",
                anomalies.len() - 60
            );
        }
    };

    loop {
        match r.step() {
            ReplayStep::Decision(d) => {
                let Some(chosen) = d.chosen else {
                    if inspect_mode {
                        if let Some(ns) = notes.get(&d.decision) {
                            for n in ns {
                                let _ = writeln!(out, "  NOTE #{}: {n}", d.decision);
                            }
                        }
                    } else {
                        write_summary(&mut out, None, &notes, &turn_v, &anomalies);
                    }
                    break;
                };
                let e = r.engine();
                let req = r.request().expect("request").clone();
                if acted_this_turn.0 != d.turn || acted_this_turn.1 != e.state.active.0 {
                    acted_this_turn = (d.turn, e.state.active.0, false);
                }
                if d.seat == acted_this_turn.1
                    && req.window == WindowLabel::MinionPhase
                    && !matches!(req.options[chosen], Choice::Pass)
                {
                    acted_this_turn.2 = true;
                }

                let matches_filter = inspect_mode
                    && opts.seat.is_none_or(|s| s == d.seat)
                    && opts.decision.is_none_or(|id| id == d.decision)
                    && opts
                        .turns
                        .is_none_or(|(lo, hi)| d.turn >= lo && d.turn <= hi);

                if inspect_mode
                    && !opts.all
                    && (opts.decision.is_some_and(|id| d.decision > id)
                        || opts.turns.is_some_and(|(_, hi)| d.turn > hi))
                {
                    break;
                }

                let is_bot = bot_seats.contains(&d.seat);
                let seat_ok = opts.seat.is_none_or(|s| s == d.seat);
                let has_gru = !gru_h[d.seat as usize].is_empty();
                let need_turn_v = !inspect_mode
                    && turn_v
                        .get(&d.turn)
                        .is_none_or(|row| row[d.seat as usize].is_none());

                let mut tags: Vec<&str> = Vec::new();
                if !inspect_mode && is_bot && seat_ok {
                    if let Some(tag) = target_polarity_anomaly(e, &req, chosen) {
                        tags.push(tag);
                    }
                    if self_empty_tap_anomaly(e, &req, chosen) {
                        tags.push("self_empty_tap");
                    }
                    if futile_block_anomaly(e, &req, chosen) {
                        tags.push("futile_block");
                    }
                    if inferior_disc_anomaly(e, &req, chosen) {
                        tags.push("inferior_disc");
                    }
                    if req.window == WindowLabel::MinionPhase
                        && d.seat == e.state.active.0
                        && matches!(req.options[chosen], Choice::Pass)
                        && !acted_this_turn.2
                        && e.state
                            .minions
                            .iter()
                            .any(|m| m.in_play && m.ready() && !m.locked && m.owner == req.seat)
                    {
                        tags.push("idle_pass");
                    }
                }

                let mut probs_half: Option<Vec<f32>> = None;
                let mut probs_one: Option<Vec<f32>> = None;
                let mut logits_opt: Option<Vec<f32>> = None;
                let mut mask_opt: Option<Vec<bool>> = None;
                let mut pv_detail: Option<(f32, f32, f32)> = None;
                let mut politics_rule: Option<usize> = None;

                if let Some(net) = &net {
                    // Mirror `NetAgent::decide`: politics terms shortcut and forced
                    // single-option windows skip `forward_with_state` (and GRU step).
                    politics_rule = if net.coalition_politics {
                        politics::coalition_terms_choice(e, &req)
                    } else {
                        politics::terms_choice(e, &req)
                    };
                    let m = mask(e, &req, true, net.version, net.coalition_politics);
                    let unmasked = m
                        .as_ref()
                        .map_or(req.options.len(), |v| v.iter().filter(|&&b| b).count());
                    let net_runs_for_bot = is_bot && politics_rule.is_none() && unmasked > 1;
                    let step_gru = has_gru && net_runs_for_bot;
                    let need_logits = step_gru
                        || (matches_filter && politics_rule.is_none())
                        || (!inspect_mode
                            && is_bot
                            && seat_ok
                            && politics_rule.is_none()
                            && (!tags.is_empty() || (opts.low_prob && unmasked >= 2)));
                    let need_pv = matches_filter || need_turn_v;
                    if need_logits || need_pv {
                        let o = obs::encode(e, &req, net.version);
                        // Evaluate public value on pre-step `h_{t-1}` before mutating GRU state.
                        if need_pv {
                            let h_ref = has_gru.then_some(gru_h[d.seat as usize].as_slice());
                            pv_detail = net.public_value_detail(&o, h_ref);
                            if let Some((v0, pgw0, _)) = pv_detail {
                                let row =
                                    turn_v.entry(d.turn).or_insert_with(|| vec![None; n_seats]);
                                if row[d.seat as usize].is_none() {
                                    row[d.seat as usize] = Some((v0, pgw0));
                                }
                                if !inspect_mode && is_bot && seat_ok {
                                    if let Some(prev) = last_v[d.seat as usize] {
                                        if v0 - prev <= -0.25 {
                                            anomalies.push(format!(
                                                "[v_cliff] #{} t{} S{} ({}) V {:.2}->{:.2} ({:?}): {}",
                                                d.decision,
                                                d.turn,
                                                d.seat,
                                                names[d.seat as usize],
                                                prev,
                                                v0,
                                                req.window,
                                                opt_label(&d, &req, chosen)
                                            ));
                                        }
                                    }
                                    last_v[d.seat as usize] = Some(v0);
                                }
                            }
                        }
                        if need_logits {
                            let h = step_gru.then_some(&mut gru_h[d.seat as usize]);
                            let (mut logits, _) = net.forward_with_state(&o, h);
                            if net.nudges {
                                let nudges: Nudges = NETWORK.nudges;
                                for (l, opt) in logits.iter_mut().zip(&req.options) {
                                    *l += nudges.bias(e, &req, opt);
                                }
                            }
                            probs_half = Some(softmax(&logits, m.as_deref(), NETWORK.temperature));
                            probs_one = Some(softmax(&logits, m.as_deref(), 1.0));
                            logits_opt = Some(logits);
                        }
                    }
                    mask_opt = m;
                }

                if !inspect_mode && is_bot && seat_ok {
                    if opts.low_prob && politics_rule.is_none() {
                        if let Some(ph) = &probs_half {
                            let unmasked = mask_opt
                                .as_ref()
                                .map_or(ph.len(), |m| m.iter().filter(|&&b| b).count());
                            if unmasked >= 2 && ph[chosen] < 0.05 {
                                tags.push("low_prob");
                            }
                        }
                    }
                    if !tags.is_empty() && opts.seat.is_none_or(|s| s == d.seat) {
                        let p_str = probs_half
                            .as_ref()
                            .map(|p| format!(" P(0.5)={:.3}", p[chosen]))
                            .unwrap_or_default();
                        let top_str = probs_half
                            .as_ref()
                            .and_then(|p| {
                                p.iter()
                                    .enumerate()
                                    .max_by(|a, b| a.1.total_cmp(b.1))
                                    .filter(|&(bi, _)| bi != chosen)
                                    .map(|(bi, bp)| {
                                        format!(" | top: {} ({bp:.3})", opt_label(&d, &req, bi))
                                    })
                            })
                            .unwrap_or_default();
                        anomalies.push(format!(
                            "[{}] #{} t{} S{} ({}) {:?}: {}{p_str}{top_str}",
                            tags.join(","),
                            d.decision,
                            d.turn,
                            d.seat,
                            names[d.seat as usize],
                            req.window,
                            opt_label(&d, &req, chosen)
                        ));
                    }
                }

                if matches_filter {
                    for line in &d.before {
                        let _ = writeln!(out, "  · {line}");
                    }
                    if let Some(ns) = notes.get(&d.decision) {
                        for n in ns {
                            let _ = writeln!(out, "  NOTE: {n}");
                        }
                    }
                    let v_str = pv_detail
                        .map(|(v, g, evp)| {
                            format!(" | V={v:.3} (GW={:.1}%, eVP={evp:.2})", g * 100.0)
                        })
                        .unwrap_or_default();
                    let _ = writeln!(
                        out,
                        "#{} [t{} {:?}] S{} ({}){v_str}",
                        d.decision, d.turn, req.window, d.seat, names[d.seat as usize]
                    );
                    let _ = writeln!(out, "  Hand: {}", hand_names(e, d.seat as usize));
                    let chosen_p = if politics_rule == Some(chosen) {
                        " [politics_rule]".to_string()
                    } else {
                        match (&probs_half, &probs_one, &logits_opt) {
                            (Some(ph), Some(p1), Some(ls)) => format!(
                                " [P0.5={:.3} P1={:.3} z={:+.2}]",
                                ph[chosen], p1[chosen], ls[chosen]
                            ),
                            _ => String::new(),
                        }
                    };
                    let _ = writeln!(
                        out,
                        "  CHOSE [{chosen}]: {}{chosen_p}",
                        opt_label(&d, &req, chosen)
                    );
                    if let (Some(ph), Some(p1), Some(ls)) = (&probs_half, &probs_one, &logits_opt) {
                        let mut order: Vec<usize> = (0..req.options.len()).collect();
                        order.sort_by(|&a, &b| ls[b].total_cmp(&ls[a]));
                        for &oi in order.iter().take(opts.top) {
                            let mk = if mask_opt.as_ref().is_some_and(|m| !m[oi]) {
                                " [masked]"
                            } else {
                                ""
                            };
                            let mark = if oi == chosen { "*" } else { " " };
                            let _ = writeln!(
                                out,
                                "   {mark}[{oi}] P0.5={:.3} P1={:.3} z={:+.2}{mk}  {}",
                                ph[oi],
                                p1[oi],
                                ls[oi],
                                opt_label(&d, &req, oi)
                            );
                        }
                    }
                }
                r.take();
            }
            ReplayStep::Over { vp_halves, .. } => {
                if !inspect_mode {
                    write_summary(&mut out, Some(&vp_halves), &notes, &turn_v, &anomalies);
                }
                break;
            }
            ReplayStep::Stopped { why, last } => {
                let _ = writeln!(out, "STOPPED at #{}: {why}", last.decision);
                break;
            }
        }
    }
    Ok(out)
}

fn cmd_xray(args: &[String]) -> Result<(), String> {
    let opts = parse_xray_opts(args)?;
    let report = run_xray(opts)?;
    print!("{report}");
    Ok(())
}

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let res = match args.first().map(String::as_str) {
        Some("decks") => cmd_decks(&args[1..]),
        Some("new") => cmd_new(&args[1..]),
        Some("show") => cmd_show(&args[1..]),
        Some("choose") => cmd_choose(&args[1..]),
        Some("alloc") => cmd_alloc(&args[1..]),
        Some("vote-all") => cmd_vote_all(&args[1..]),
        Some("note") => cmd_note(&args[1..]),
        Some("settings") => cmd_settings(&args[1..]),
        Some("undo") => cmd_undo(&args[1..]),
        Some("xray") => cmd_xray(&args[1..]),
        _ => Err(
            "usage: play <decks|new|show|choose|alloc|vote-all|note|settings|undo|xray> ..."
                .to_string(),
        ),
    };
    if let Err(e) = res {
        eprintln!("error: {e}");
        std::process::exit(1);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn temp_dir(name: &str) -> PathBuf {
        let p = std::env::temp_dir().join(format!("zvtes-play-test-{name}-{}", std::process::id()));
        let _ = fs::remove_dir_all(&p);
        fs::create_dir_all(&p).expect("mkdir");
        p
    }

    #[test]
    fn new_choose_note_settings_undo_and_xray_roundtrip() {
        let dir = temp_dir("roundtrip");
        let d = dir.to_string_lossy().into_owned();
        cmd_new(&[
            d.clone(),
            "--profile".into(),
            "aggro_bleed".into(),
            "--seats".into(),
            "4".into(),
            "--seat".into(),
            "0".into(),
            "--seed".into(),
            "42".into(),
            "--decks".into(),
            "precon:0,precon:1,precon:2,precon:3".into(),
            "--prompt".into(),
            "smart".into(),
        ])
        .expect("new");

        let s0 = load_session(&dir).expect("session");
        let st0 = replay_session(&s0).expect("replay 0");
        let dec0 = st0.pending.as_ref().expect("pending 0").decision;
        let first_opt = st0.pending.as_ref().expect("p").options[0].index;

        cmd_note(&[d.clone(), "opening".into(), "check".into()]).expect("note");
        cmd_choose(&[d.clone(), first_opt.to_string()]).expect("choose 1");

        let s1 = load_session(&dir).expect("session 1");
        assert_eq!(s1.steps.len(), 2);
        let st1 = replay_session(&s1).expect("replay 1");
        assert_ne!(st1.pending.as_ref().map(|p| p.decision), Some(dec0));

        cmd_settings(&[d.clone(), "--prompt".into(), "all".into()]).expect("settings");
        cmd_undo(&[d.clone(), "2".into()]).expect("undo 2");
        let s2 = load_session(&dir).expect("session 2");
        assert_eq!(s2.steps.len(), 1);
        let st2 = replay_session(&s2).expect("replay 2");
        assert_eq!(st2.pending.as_ref().expect("restored").decision, dec0);

        // Advance across bot turns via batch choose and verify replay + xray.
        cmd_choose(&[d.clone(), first_opt.to_string(), "0".into()]).expect("batch choose");
        let rec: GameRecord =
            serde_json::from_str(&fs::read_to_string(dir.join("record.json")).expect("record"))
                .expect("parse record");
        assert!(Replayer::new(&rec).is_ok());

        let inspect = run_xray(XrayOpts {
            record_path: dir.join("record.json"),
            weights: None,
            turns: Some((1, 2)),
            seat: None,
            decision: None,
            top: 3,
            low_prob: false,
            all: false,
        })
        .expect("xray inspect");
        assert!(inspect.contains("S0 note: opening check"));
        assert!(inspect.contains("CHOSE"));

        let summary = run_xray(XrayOpts {
            record_path: dir.join("record.json"),
            weights: None,
            turns: None,
            seat: None,
            decision: None,
            top: 3,
            low_prob: false,
            all: false,
        })
        .expect("xray summary");
        assert!(summary.contains("XRAY SUMMARY"));
        assert!(summary.contains("S0 note: opening check"));

        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn replay_agent_skips_inner_calls_on_cached_choices() {
        use std::sync::atomic::{AtomicUsize, Ordering};
        struct CountingAgent(Arc<AtomicUsize>);
        impl Agent for CountingAgent {
            fn decide(&mut self, _e: &Engine, req: &DecisionRequest) -> usize {
                self.0.fetch_add(1, Ordering::Relaxed);
                req.options.len().saturating_sub(1)
            }
            fn fork(&self) -> Box<dyn Agent> {
                Box::new(CountingAgent(Arc::clone(&self.0)))
            }
        }

        let decks: Vec<Deck> = (0..4).map(Deck::precon).collect();
        let mut e = Engine::with_decks(7, &decks);
        let calls = Arc::new(AtomicUsize::new(0));
        let log = Arc::new(Mutex::new(BotLog {
            choices: Vec::new(),
            cursor: 0,
        }));
        let mut agent = ReplayAgent {
            inner: Box::new(CountingAgent(Arc::clone(&calls))),
            has_gru: false,
            log: Arc::clone(&log),
        };
        for _ in 0..5 {
            if let zvtes::game::Step::Decision(req) = e.run() {
                let c = agent.decide(&e, &req);
                e.choose(c);
            }
        }
        assert_eq!(calls.load(Ordering::Relaxed), 5);
        assert_eq!(log.lock().expect("log").choices.len(), 5);

        // Replay from cursor 0: 0 new inner calls for the 5 cached decisions, 1 for the 6th.
        log.lock().expect("log").cursor = 0;
        let mut e2 = Engine::with_decks(7, &decks);
        for _ in 0..6 {
            if let zvtes::game::Step::Decision(req) = e2.run() {
                let c = agent.decide(&e2, &req);
                e2.choose(c);
            }
        }
        assert_eq!(calls.load(Ordering::Relaxed), 6);
        assert_eq!(log.lock().expect("log").choices.len(), 6);
    }

    #[test]
    fn opt_label_handles_collapsed_name_card_options() {
        let req = DecisionRequest {
            seat: zvtes::ids::SeatId(0),
            window: WindowLabel::ResolutionChoice,
            options: vec![Choice::FindCard(0), Choice::FindCard(1)],
        };
        let collapsed = Read {
            decision: 1,
            seat: 0,
            turn: 1,
            window: zvtes_api::ids::Window::ResolutionChoice,
            options: vec!["Name a card".into()],
            cards: vec![None],
            before: vec![],
            chosen: Some(1),
            entry: Some(0),
            imputed: false,
        };
        let label = opt_label(&collapsed, &req, 1);
        assert_eq!(label, format!("Name {}", LIBRARY[1].name));
    }

    #[test]
    fn target_polarity_flags_hostile_contract_and_aligns_with_obs9() {
        let lib_id = |name: &str| {
            LIBRARY
                .iter()
                .position(|c| c.name == name)
                .unwrap_or_else(|| panic!("missing library card {name}")) as u16
        };
        let crypt_id = |name: &str| {
            CRYPT
                .iter()
                .position(|c| c.name == name)
                .unwrap_or_else(|| panic!("missing crypt card {name}")) as u16
        };
        let mut e = Engine::bare(4);
        let s0 = zvtes::ids::SeatId(0);
        let s1 = zvtes::ids::SeatId(1);
        let own_m = e.add_minion(s0, crypt_id("Arika"), 5, false);
        let opp_m = e.add_minion(s1, crypt_id("Stanislava"), 5, false);
        let cards_in_hand = [
            lib_id("Dirty Contract"),
            lib_id("Hand Contract"),
            lib_id("Vessel"),
            lib_id("Golconda: Inner Peace"),
            lib_id("Rewilding"),
        ];
        for c in cards_in_hand {
            e.state.seats[0].hand.put(c, zvtes::copies::CopyId::NONE);
        }
        let draeven = zvtes::state::CardInPlay::new(lib_id("Draeven Softfoot"), s0, None, 0);
        let draeven_id = zvtes::state::CardId(e.state.cards.len() as u32);
        e.state.cards.push(draeven);
        let own_loc = zvtes::state::CardInPlay::new(lib_id("Academic Hunting Ground"), s0, None, 0);
        let own_loc_id = zvtes::state::CardId(e.state.cards.len() as u32);
        e.state.cards.push(own_loc);

        let play = |idx: u8, t| Choice::Play {
            card: idx,
            mode: 0,
            actor: None,
            target: CardTarget::Minion(t),
        };
        let req = DecisionRequest {
            seat: s0,
            window: WindowLabel::MasterPhase,
            options: vec![
                play(0, own_m),
                play(0, opp_m),
                play(1, own_m),
                play(2, opp_m),
                play(2, own_m),
                play(3, own_m),
                play(3, opp_m),
                Choice::UseAbility {
                    source: cards::AbilitySource::Card(draeven_id),
                    ability: 0,
                    actor: None,
                    target: CardTarget::Minion(opp_m),
                },
                Choice::TakeAction {
                    minion: own_m,
                    action: ActionKind::Rescue,
                    target: Some(opp_m),
                },
                Choice::TakeAction {
                    minion: own_m,
                    action: ActionKind::Diablerie,
                    target: Some(own_m),
                },
                Choice::Play {
                    card: 4,
                    mode: 0,
                    actor: Some(own_m),
                    target: CardTarget::Card(own_loc_id),
                },
            ],
        };
        assert_eq!(
            target_polarity_anomaly(&e, &req, 0),
            Some("self_harm_target")
        );
        assert_eq!(target_polarity_anomaly(&e, &req, 1), None);
        assert_eq!(
            target_polarity_anomaly(&e, &req, 2),
            Some("self_harm_target")
        );
        assert_eq!(
            target_polarity_anomaly(&e, &req, 3),
            Some("help_opp_target")
        );
        assert_eq!(target_polarity_anomaly(&e, &req, 4), None);
        assert_eq!(target_polarity_anomaly(&e, &req, 5), None);
        assert_eq!(target_polarity_anomaly(&e, &req, 6), None);
        assert_eq!(
            target_polarity_anomaly(&e, &req, 7),
            Some("help_opp_target")
        );
        assert_eq!(
            target_polarity_anomaly(&e, &req, 8),
            Some("help_opp_target")
        );
        assert_eq!(
            target_polarity_anomaly(&e, &req, 9),
            Some("self_harm_target")
        );
        assert_eq!(
            target_polarity_anomaly(&e, &req, 10),
            Some("self_harm_target")
        );
    }
}
