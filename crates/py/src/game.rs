//! Per-game stepping, episode records, seat kinds, and deck pool helpers for
//! `GamePool`.

use pyo3::exceptions::PyValueError;
use pyo3::prelude::*;
use zvtes::agent::{Agent, RandomLegal};
use zvtes::decision::DecisionRequest;
use zvtes::decks::Deck;
use zvtes::game::{Engine, Step};
use zvtes_env::bots::{Scripted, Style};
use zvtes_env::habits;
use zvtes_env::obs::{encode, encode_critic, Obs, Version};

/// Who plays a seat.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Kind {
    /// A network answered from Python, by id (0: the learner); with punishing
    /// habits (`zvtes_env::habits`) when flagged (`net:k+habits`).
    Net(u16, bool),
    Random,
    Bot(Style),
}

pub(crate) fn kind(name: &str) -> PyResult<Kind> {
    Ok(match name {
        "policy" => Kind::Net(0, false),
        "random" => Kind::Random,
        "aggro" => Kind::Bot(Style::AggroBleed),
        "wall" => Kind::Bot(Style::Wall),
        _ => match name.strip_prefix("net:").and_then(|k| {
            let (k, habits) = match k.strip_suffix("+habits") {
                Some(k) => (k, true),
                None => (k, false),
            };
            k.parse().ok().map(|k| (k, habits))
        }) {
            Some((k, habits)) => Kind::Net(k, habits),
            None => return Err(PyValueError::new_err(format!("unknown seat kind {name:?}"))),
        },
    })
}

pub(crate) fn kind_name(k: Kind) -> String {
    match k {
        Kind::Net(k, false) => format!("net:{k}"),
        Kind::Net(k, true) => format!("net:{k}+habits"),
        Kind::Random => "random".into(),
        Kind::Bot(Style::AggroBleed) => "aggro".into(),
        Kind::Bot(Style::Wall) => "wall".into(),
    }
}

/// A table Python asks for: seat kinds, and decks (a seat's drawn when
/// absent).
pub(crate) struct Spec {
    pub(crate) kinds: Vec<Kind>,
    pub(crate) decks: Option<Vec<Option<usize>>>,
    /// A start (`starts`): the game replayed to one of its decisions, its
    /// decks the replay's.
    pub(crate) start: Option<usize>,
}

/// One finished game.
pub(crate) struct Episode {
    pub(crate) slot: usize,
    /// The game's number in start order (0 the first): the queued tables
    /// are the first ones, before the default table takes over.
    pub(crate) game: u64,
    pub(crate) seed: u64,
    pub(crate) time_limit: u32,
    pub(crate) decks: Vec<usize>,
    pub(crate) kinds: Vec<Kind>,
    pub(crate) half_vps: Vec<u32>,
    pub(crate) turns: u32,
    pub(crate) decisions: u64,
    pub(crate) truncated: bool,
    pub(crate) log: Option<Vec<usize>>,
    /// The game began from a start: (start index, decision).
    pub(crate) start: Option<(usize, usize)>,
    /// The engine panicked (`Game::advance_caught`): its message.
    pub(crate) panic: Option<String>,
    /// Chronological order of ousted seat indices during the episode.
    pub(crate) oust_order: Vec<u8>,
}

/// A network rush or block choice tracked until its combat resolves (`B2`).
pub(crate) struct PendingCombat {
    pub(crate) key: (u64, u64),
    pub(crate) actor: zvtes::ids::MinionId,
    pub(crate) turn: u32,
    pub(crate) saw_action: bool,
}

/// Which encoding each network reads: `obs` for all, except `net_obs`
/// overrides (frozen networks reading the version each was trained on).
pub(crate) struct Versions {
    pub(crate) obs: Version,
    pub(crate) net_obs: Vec<(u16, Version)>,
}

impl Versions {
    pub(crate) fn of(&self, k: Kind) -> Version {
        match k {
            Kind::Net(n, _) => self
                .net_obs
                .iter()
                .find(|&&(m, _)| m == n)
                .map_or(self.obs, |&(_, v)| v),
            _ => self.obs,
        }
    }
}

pub(crate) fn version(v: u8) -> PyResult<Version> {
    match v {
        7 => Ok(Version::V7),
        8 => Ok(Version::V8),
        _ => Err(PyValueError::new_err("obs: 7 or 8")),
    }
}

/// Deck indices grouped by clan — by path for the Sabbat V5 precons
/// (`Deck::category`) —, in first-seen order.
pub(crate) fn by_clan(pool: &[usize]) -> Vec<Vec<usize>> {
    let mut groups: Vec<(&str, Vec<usize>)> = Vec::new();
    for &d in pool {
        let clan = all_decks()[d].category();
        match groups.iter_mut().find(|(k, _)| *k == clan) {
            Some((_, g)) => g.push(d),
            None => groups.push((clan, vec![d])),
        }
    }
    groups.into_iter().map(|(_, g)| g).collect()
}

pub(crate) fn all_decks() -> &'static [Deck] {
    static DECKS: std::sync::OnceLock<Vec<Deck>> = std::sync::OnceLock::new();
    DECKS.get_or_init(|| Deck::all().collect())
}

/// A caught panic's message.
pub(crate) fn panic_message(e: &(dyn std::any::Any + Send)) -> String {
    e.downcast_ref::<&str>()
        .map(|s| s.to_string())
        .or_else(|| e.downcast_ref::<String>().cloned())
        .unwrap_or_else(|| "unknown panic".into())
}

pub(crate) struct Game {
    pub(crate) engine: Engine,
    /// Begun from a start (`Episode::start`).
    pub(crate) start: Option<(usize, usize)>,
    pub(crate) number: u64,
    pub(crate) seed: u64,
    pub(crate) decks: Vec<usize>,
    pub(crate) kinds: Vec<Kind>,
    agents: Vec<Option<Box<dyn Agent + Send + Sync>>>,
    /// The encoding each seat's network reads (`Versions::of`).
    versions: Vec<Version>,
    /// The policy decision the game waits on, and its encoding.
    pub(crate) pending: Option<(DecisionRequest, Obs)>,
    /// The pending decision's offered options among the engine's, when
    /// the default politics masked some (`politics`): Python answers
    /// among the offered ones.
    pub(crate) offered: Option<Vec<usize>>,
    /// Network seats play the default politics (`zvtes_env::politics`):
    /// terms by rule (not sampled), masked options never offered.
    pub(crate) politics: bool,
    /// Coalition-aware Pareto politics (`B4`).
    pub(crate) coalition_politics: bool,
    /// The habits of the `net:k+habits` seats.
    pub(crate) habits: habits::Set,
    /// Network seats never decline a chore (`zvtes_policy::chores`).
    pub(crate) chores: bool,
    /// The pending decision's omniscient encoding (`critic` pools).
    pub(crate) critic: Option<Obs>,
    /// The engine panicked on the policy's answer (`GamePool::act`): the
    /// game ends at the next `advance`, as a `panic` episode.
    pub(crate) crashed: Option<String>,
    /// Pending combat-entry decisions waiting for their combat to conclude.
    pub(crate) pending_combats: Vec<PendingCombat>,
    /// Resolved combat outcomes: `(game, decision) -> [target_torpor,
    /// actor_torpor, d_blood_actor/10, d_blood_target/10]`.
    pub(crate) completed_combats: Vec<((u64, u64), [f32; 4])>,
    /// Chronological ousted seat indices recorded as seats leave the game.
    pub(crate) oust_order: Vec<u8>,
    /// Optional explicit observation version for `encode_critic`.
    pub(crate) critic_obs: Option<Version>,
}

impl Game {
    pub(crate) fn new(
        number: u64,
        seed: u64,
        time_limit: u32,
        decks: Vec<usize>,
        kinds: Vec<Kind>,
        versions: &Versions,
        politics: bool,
    ) -> Game {
        let list: Vec<Deck> = decks.iter().map(|&d| all_decks()[d]).collect();
        let mut engine = Engine::with_decks(seed, &list);
        engine.time_limit = time_limit;
        Game::with_engine(number, seed, engine, decks, kinds, versions, politics)
    }

    /// A game on an engine already dealt (a start's position); `decks`
    /// empty for a start.
    pub(crate) fn with_engine(
        number: u64,
        seed: u64,
        engine: Engine,
        decks: Vec<usize>,
        kinds: Vec<Kind>,
        versions: &Versions,
        politics: bool,
    ) -> Game {
        let agents = kinds
            .iter()
            .enumerate()
            .map(|(s, &k)| -> Option<Box<dyn Agent + Send + Sync>> {
                let seed = seed.wrapping_mul(31).wrapping_add(s as u64);
                match k {
                    Kind::Net(..) => None,
                    Kind::Random => Some(Box::new(RandomLegal::new(seed))),
                    Kind::Bot(style) => Some(Box::new(Scripted::new(style, seed))),
                }
            })
            .collect();
        let versions = kinds.iter().map(|&k| versions.of(k)).collect();
        Game {
            engine,
            start: None,
            number,
            seed,
            decks,
            kinds,
            agents,
            versions,
            pending: None,
            offered: None,
            politics,
            coalition_politics: false,
            habits: habits::Set::ALL,
            chores: false,
            critic: None,
            crashed: None,
            pending_combats: Vec::new(),
            completed_combats: Vec::new(),
            oust_order: Vec::new(),
            critic_obs: None,
        }
    }

    fn poll_ousts(&mut self) {
        for (i, seat) in self.engine.state.seats.iter().enumerate() {
            let s = i as u8;
            if seat.ousted && !self.oust_order.contains(&s) {
                self.oust_order.push(s);
            }
        }
    }

    fn poll_combat(&mut self, idle: bool) {
        let Some(outcomes) = self.engine.combat_outcomes.as_mut() else {
            return;
        };
        let drained: Vec<_> = std::mem::take(outcomes);
        for o in drained {
            let mut i = 0;
            while i < self.pending_combats.len() {
                let actor = self.pending_combats[i].actor;
                let side = if o.combatants[0] == actor {
                    Some(0)
                } else if o.combatants[1] == actor {
                    Some(1)
                } else {
                    None
                };
                if let Some(s) = side {
                    let opp = 1 - s;
                    let pc = self.pending_combats.swap_remove(i);
                    let d_a = (o.blood_after[s] as f32 - o.blood_before[s] as f32) / 10.0;
                    let d_t = (o.blood_after[opp] as f32 - o.blood_before[opp] as f32) / 10.0;
                    self.completed_combats.push((
                        pc.key,
                        [o.down[opp] as u8 as f32, o.down[s] as u8 as f32, d_a, d_t],
                    ));
                } else {
                    i += 1;
                }
            }
        }
        let in_action = self.engine.action().is_some();
        let turn = self.engine.state.turn;
        for pc in &mut self.pending_combats {
            if in_action {
                pc.saw_action = true;
            }
        }
        self.pending_combats
            .retain(|pc| !idle && !(pc.saw_action && !in_action) && pc.turn == turn);
    }

    /// `advance`, an engine panic caught (owner's p9 run, 2026-10-10: one
    /// game's panic stopped a 40-hour run): the game ends as a truncated
    /// `panic` episode, named on stderr (seed, decks, seats, start, log)
    /// so it replays.
    pub(crate) fn advance_caught(
        &mut self,
        budget: u64,
        slot: usize,
        keep_log: bool,
        critic: bool,
        critic_agents: Option<&[u16]>,
    ) -> Option<Episode> {
        let message = match self.crashed.take() {
            Some(m) => m,
            None => match std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
                self.advance(budget, slot, keep_log, critic, critic_agents)
            })) {
                Ok(ep) => return ep,
                Err(e) => panic_message(&*e),
            },
        };
        self.pending = None;
        eprintln!(
            "engine panic: {message:?} seed {} time_limit {} decks {:?} seats {:?} start {:?} log {:?}",
            self.seed,
            self.engine.time_limit,
            self.decks,
            self.kinds.iter().map(|&k| kind_name(k)).collect::<Vec<_>>(),
            self.start,
            self.engine.log
        );
        let e = &self.engine;
        Some(Episode {
            slot,
            game: self.number,
            time_limit: e.time_limit,
            seed: self.seed,
            decks: self.decks.clone(),
            kinds: self.kinds.clone(),
            half_vps: e.state.seats.iter().map(|s| s.half_vps).collect(),
            turns: e.state.turn,
            decisions: e.decisions,
            truncated: true,
            log: keep_log.then(|| e.log.clone()),
            start: self.start,
            panic: Some(message),
            oust_order: self.oust_order.clone(),
        })
    }

    fn episode(&self, slot: usize, vps: Vec<u32>, truncated: bool, keep_log: bool) -> Episode {
        Episode {
            slot,
            game: self.number,
            time_limit: self.engine.time_limit,
            seed: self.seed,
            decks: self.decks.clone(),
            kinds: self.kinds.clone(),
            half_vps: vps,
            turns: self.engine.state.turn,
            decisions: self.engine.decisions,
            truncated,
            log: keep_log.then(|| self.engine.log.clone()),
            start: self.start,
            panic: None,
            oust_order: self.oust_order.clone(),
        }
    }

    /// Advance to the next policy decision; the finished game, if it
    /// ended (then `pending` is `None`).
    fn advance(
        &mut self,
        budget: u64,
        slot: usize,
        keep_log: bool,
        critic: bool,
        critic_agents: Option<&[u16]>,
    ) -> Option<Episode> {
        loop {
            self.poll_combat(false);
            self.poll_ousts();
            if self.engine.decisions >= budget {
                let vps = self.engine.state.seats.iter().map(|s| s.half_vps).collect();
                return Some(self.episode(slot, vps, true, keep_log));
            }
            let step = self.engine.run();
            self.poll_ousts();
            let idle = matches!(
                &step,
                Step::Decision(r) if r.window == zvtes::decision::WindowLabel::MinionPhase
            );
            self.poll_combat(idle);
            match step {
                Step::Over(vps) => return Some(self.episode(slot, vps, false, keep_log)),
                // An engine bug: name the game so it replays (the engine's
                // own check is a debug assertion, off in this build).
                Step::Decision(req) if req.options.is_empty() => panic!(
                    "empty {:?} request: seed {} decks {:?} kinds {:?} log {:?}",
                    req.window, self.seed, self.decks, self.kinds, self.engine.log
                ),
                Step::Decision(req) => match &mut self.agents[req.seat.index()] {
                    Some(agent) => {
                        let i = agent.decide(&self.engine, &req);
                        self.engine.choose(i);
                    }
                    None => {
                        let habits = matches!(self.kinds[req.seat.index()], Kind::Net(_, true));
                        let cfg = zvtes_policy::FilterConfig {
                            politics: self.politics,
                            coalition_politics: self.coalition_politics,
                            chores: self.chores,
                            habits: habits.then_some(self.habits),
                        };
                        let (req, offered) =
                            match zvtes_policy::filter_decision(&self.engine, &req, cfg) {
                                zvtes_policy::DecisionFilter::Forced(i) => {
                                    self.engine.choose(i);
                                    continue;
                                }
                                zvtes_policy::DecisionFilter::Mask(Some(mask)) => {
                                    let offered: Vec<usize> =
                                        (0..mask.len()).filter(|&i| mask[i]).collect();
                                    let options = offered.iter().map(|&i| req.options[i]).collect();
                                    (
                                        DecisionRequest::new(req.seat, req.window, options),
                                        Some(offered),
                                    )
                                }
                                zvtes_policy::DecisionFilter::Mask(None) => (req, None),
                            };
                        self.offered = offered;
                        let obs = encode(&self.engine, &req, self.versions[req.seat.index()]);
                        let want_critic = critic
                            && critic_agents.is_none_or(|a| {
                                matches!(self.kinds[req.seat.index()], Kind::Net(k, _) if a.contains(&k))
                            });
                        self.critic = want_critic.then(|| {
                            let cv = self.critic_obs.unwrap_or_else(|| {
                                self.versions
                                    .iter()
                                    .copied()
                                    .fold(Version::V7, Version::max)
                            });
                            encode_critic(&self.engine, &req, cv)
                        });
                        self.pending = Some((req, obs));
                        return None;
                    }
                },
            }
        }
    }
}
