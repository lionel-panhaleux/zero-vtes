//! `zvtes_py`: the engine for training (DESIGN §5 "Batched stepping").
//!
//! A `GamePool` holds N games, each waiting on one network's decision
//! (seats `net:k`: the learner, frozen snapshots — Python routes each row to
//! its network by the `agent` column). `observe` returns that batch as padded
//! arrays (`zvtes_env::obs`); `act` answers it, then advances every game in
//! parallel until its next network decision — seats played by a scripted bot
//! or `RandomLegal` are answered inside, and a finished game is reported and
//! replaced by a new one: the next spec `queue`d by Python (matchmaking), or
//! the pool's default table (seed and unspecified decks drawn from the pool's
//! own sequence, so a pool is replayable). A game past its
//! decision budget is cut (`truncated`): the rulebook allows unbounded
//! repeats (DESIGN §11.3) and an untrained policy finds them.

use numpy::{PyArray1, PyArrayMethods};
use pyo3::exceptions::PyValueError;
use pyo3::prelude::*;
use pyo3::types::PyDict;
use rayon::prelude::*;
use zvtes::decision::{Choice, DecisionRequest, WindowLabel};
use zvtes::decks::Deck;
use zvtes::game::{Engine, Step};
use zvtes::library::{CardType, LIBRARY};
use zvtes::rng::Rng;
use zvtes_env::context::SLOTS;
use zvtes_env::habits;
use zvtes_env::mech::{MECH_DIM, OPP_DECK_DIM, OPP_HAND_DIM};
use zvtes_env::obs::{encode, encode_critic_as, Obs, Version};
use zvtes_env::position;
use zvtes_host::start::Start;

mod game;
mod human;
mod pack;

use game::{
    all_decks, by_clan, kind, kind_name, panic_message, version, Episode, Game, Kind,
    PendingCombat, Spec, Versions,
};
use pack::{pack_obs_batch, pack_seats, padded};

/// N games stepped together. `seats`: one kind per seat ("policy",
/// "random", "aggro", "wall"); with `rotate`, game k seats them shifted by
/// k (the policy meets every position). `decks`: indices into the decklist
/// table (0–13 the precons, 14–27 the New Blood minis), drawn per seat
/// and game. `tables`: specs the first games take (as `queue`). Tables are
/// 4 or 5 seats (tournament tables) or 2 (the two-player variant). `critic`:
/// `observe` adds the omniscient critic's tokens (`critic_tok_*`).
/// `time_limits`: each game's time limit is drawn in this range of player
/// turns (a time-out scores 0.5 VP per survivor, which counts toward the game
/// win); episodes report it and `replay` takes it. `obs`: the encoding the
/// networks read (`zvtes_env::obs::Version`, 7 or 8), with `net_obs`
/// overrides for frozen networks; the critic reads `critic_obs` or the newest
/// version a seat reads. `politics`: network seats play the default politics
/// (`zvtes_env::politics`; DESIGN §11.2): referendum terms by rule, never
/// offered to Python; options the rule masks left out of the request Python
/// sees (its option indices are among those offered). `replays`: the games a
/// queued table may `start` from (`zvtes_host::start`). `habits`: the habits
/// of the `net:k+habits` seats (`zvtes_env::habits::Set::parse`), all by
/// default. `chores`: network seats never decline a chore
/// (`zvtes_policy::chores`). Without `refill`, a game finished once the queue
/// is empty leaves the pool instead of the default table taking its slot.
#[pyclass(module = "zvtes_py")]
struct GamePool {
    games: Vec<Game>,
    rng: Rng,
    kinds: Vec<Kind>,
    rotate: bool,
    refill: bool,
    /// The pool's decks (`decks`) grouped by clan (`Deck::clan`): a seat draws
    /// a clan, then a deck of it (owner, 2026-09-28: TWDA is mostly Gangrel).
    by_clan: Vec<Vec<usize>>,
    budget: u64,
    keep_logs: bool,
    /// Also encode each pending decision for the omniscient critic.
    critic: bool,
    /// Optional subset of network agent ids whose pending decisions are
    /// critic-encoded (`None`: encode every pending decision).
    critic_agents: Option<Vec<u16>>,
    /// Network seats play the default politics (`Game::politics`).
    politics: bool,
    /// Coalition-aware Pareto politics (`B4`).
    coalition_politics: bool,
    started: u64,
    /// Each game's time limit is drawn in this range, player turns
    /// inclusive (owner, 2026-09-28: 60–90).
    time_limits: (u32, u32),
    finished: Vec<Episode>,
    queued: std::collections::VecDeque<Spec>,
    versions: Versions,
    /// The games a queued table may start from (`replays`).
    starts: Vec<Start>,
    /// The habits of the `net:k+habits` seats (`habits`).
    habits: habits::Set,
    /// Network seats never decline a chore (`chores`).
    chores: bool,
    /// Optional explicit observation version for `encode_critic`.
    critic_obs: Option<Version>,
    /// Optional cross-obs distillation teacher version.
    teacher_obs: Option<Version>,
    /// The learner's minion-phase decisions offering each habit
    /// (`zvtes_env::habits::Habit`: rescue, burn, diablerie) and those taking
    /// it, since the last `habits()`.
    habit_counts: [(u64, u64); 3],
    /// The learner's discard phases with a card to cycle: (those, those
    /// passed), (those holding a reaction to cycle, those cycling one),
    /// since the last `habits()`.
    discard_counts: [(u64, u64); 2],
    /// Record exact combat outcomes on `Engine` for `B2` auxiliary loss.
    track_combat: bool,
    /// Completed combat outcomes drained from games for `B2` auxiliary loss.
    combat_outcomes: Vec<((u64, u64), [f32; 4])>,
}

impl GamePool {
    fn fresh(&mut self) -> Game {
        let seed = self.rng.next_u64();
        let (lo, hi) = self.time_limits;
        let time_limit = lo + self.rng.below((hi - lo + 1) as usize) as u32;
        let (kinds, decks, start) = match self.queued.pop_front() {
            Some(spec) => (spec.kinds, spec.decks, spec.start),
            None => {
                let n = self.kinds.len();
                let shift = if self.rotate {
                    (self.started % n as u64) as usize
                } else {
                    0
                };
                (
                    (0..n).map(|s| self.kinds[(s + shift) % n]).collect(),
                    None,
                    None,
                )
            }
        };
        if let Some(i) = start {
            // A decision in the game's last four fifths: past the opening.
            let start = &self.starts[i];
            let lo = start.readable / 5;
            let at = lo + self.rng.below(start.readable - lo);
            let engine = start.position(at, seed, time_limit);
            self.started += 1;
            let mut g = Game::with_engine(
                self.started - 1,
                seed,
                engine,
                Vec::new(),
                kinds,
                &self.versions,
                self.politics,
            );
            g.start = Some((i, at));
            g.habits = self.habits;
            g.chores = self.chores;
            g.coalition_politics = self.coalition_politics;
            g.critic_obs = self.critic_obs;
            if self.track_combat {
                g.engine.combat_outcomes = Some(Vec::new());
            }
            return g;
        }
        let decks = self.draw_decks(decks.unwrap_or_else(|| vec![None; kinds.len()]));
        self.started += 1;
        let mut g = Game::new(
            self.started - 1,
            seed,
            time_limit,
            decks,
            kinds,
            &self.versions,
            self.politics,
        );
        g.habits = self.habits;
        g.chores = self.chores;
        g.coalition_politics = self.coalition_politics;
        g.critic_obs = self.critic_obs;
        if self.track_combat {
            g.engine.combat_outcomes = Some(Vec::new());
        }
        g
    }

    /// A deck: a clan uniformly, then one of its decks.
    fn draw_deck(&mut self) -> usize {
        let clan = &self.by_clan[self.rng.below(self.by_clan.len())];
        clan[self.rng.below(clan.len())]
    }

    /// A table's decks, drawn from the pool seat by seat (`draw_deck`),
    /// contested crypts dealt as they come (owner, 2026-11-28: "good to
    /// still train on it if needed"). Seats given a deck (`pinned`, one
    /// entry a seat) keep it.
    fn draw_decks(&mut self, pinned: Vec<Option<usize>>) -> Vec<usize> {
        pinned
            .into_iter()
            .map(|d| d.unwrap_or_else(|| self.draw_deck()))
            .collect()
    }

    fn spec(
        &self,
        seats: Vec<String>,
        decks: Option<Vec<Option<usize>>>,
        start: Option<usize>,
    ) -> PyResult<Spec> {
        if !matches!(seats.len(), 2 | 4 | 5) {
            return Err(PyValueError::new_err(
                "2, 4 or 5 seats (tournament tables, the two-player variant)",
            ));
        }
        let kinds = seats
            .iter()
            .map(|s| kind(s))
            .collect::<PyResult<Vec<_>>>()?;
        if let Some(d) = &decks {
            let n = all_decks().len();
            if d.len() != kinds.len() || d.iter().flatten().any(|&d| d >= n) {
                return Err(PyValueError::new_err(format!(
                    "one deck index in 0..{n} (or None: drawn) per seat"
                )));
            }
        }
        if let Some(i) = start {
            let Some(st) = self.starts.get(i) else {
                return Err(PyValueError::new_err(format!("no start {i}")));
            };
            if decks.is_some() || st.seats() != kinds.len() {
                return Err(PyValueError::new_err(format!(
                    "start {i}: {} seats, its decks",
                    st.seats()
                )));
            }
        }
        Ok(Spec {
            kinds,
            decks,
            start,
        })
    }

    /// Every game to its next policy decision, in parallel; finished games
    /// replaced until each waits on one.
    fn settle(&mut self, py: Python<'_>) {
        loop {
            let (budget, keep, critic) = (self.budget, self.keep_logs, self.critic);
            let critic_agents = self.critic_agents.as_deref();
            let games = &mut self.games;
            let done: Vec<Episode> = py.detach(|| {
                games
                    .par_iter_mut()
                    .enumerate()
                    .filter(|(_, g)| g.pending.is_none())
                    .filter_map(|(i, g)| g.advance_caught(budget, i, keep, critic, critic_agents))
                    .collect()
            });
            if self.track_combat {
                for g in &mut self.games {
                    self.combat_outcomes.append(&mut g.completed_combats);
                }
            }
            if done.is_empty() {
                return;
            }
            // Highest slot first: a slot left empty is removed without
            // moving the slots still to settle.
            let mut done = done;
            done.sort_by_key(|ep| std::cmp::Reverse(ep.slot));
            for ep in done {
                let slot = ep.slot;
                self.finished.push(ep);
                if self.refill || !self.queued.is_empty() {
                    self.games[slot] = self.fresh();
                } else {
                    self.games.remove(slot);
                }
            }
        }
    }
}

#[pymethods]
impl GamePool {
    // A Python constructor with keyword arguments.
    #[allow(clippy::too_many_arguments)]
    #[new]
    #[pyo3(signature = (n_games, seats, seed=0, rotate=false, decks=None, budget=20_000, keep_logs=false, tables=None, time_limits=(60, 90), critic=false, obs=8, net_obs=Vec::new(), politics=false, replays=Vec::new(), habits="rescue,burn,diablerie,home", refill=true, chores=false, track_combat=false, coalition_politics=false, critic_obs=None, teacher_obs=None, critic_agents=None))]
    fn new(
        py: Python<'_>,
        n_games: usize,
        seats: Vec<String>,
        seed: u64,
        rotate: bool,
        decks: Option<Vec<usize>>,
        budget: u64,
        keep_logs: bool,
        tables: Option<Vec<Bound<'_, PyDict>>>,
        time_limits: (u32, u32),
        critic: bool,
        obs: u8,
        net_obs: Vec<(u16, u8)>,
        politics: bool,
        replays: Vec<String>,
        habits: &str,
        refill: bool,
        chores: bool,
        track_combat: bool,
        coalition_politics: bool,
        critic_obs: Option<u8>,
        teacher_obs: Option<u8>,
        critic_agents: Option<Vec<u16>>,
    ) -> PyResult<Self> {
        if time_limits.0 == 0 || time_limits.0 > time_limits.1 {
            return Err(PyValueError::new_err(
                "time_limits: (low, high), 0 < low <= high",
            ));
        }
        if !matches!(seats.len(), 2 | 4 | 5) {
            return Err(PyValueError::new_err(
                "2, 4 or 5 seats (tournament tables, the two-player variant)",
            ));
        }
        let kinds = seats
            .iter()
            .map(|s| kind(s))
            .collect::<PyResult<Vec<_>>>()?;
        if !kinds.iter().any(|k| matches!(k, Kind::Net(..))) {
            return Err(PyValueError::new_err("no network seat"));
        }
        let deck_pool = decks.unwrap_or_else(|| (0..14).collect());
        if deck_pool.is_empty() || deck_pool.iter().any(|&d| d >= all_decks().len()) {
            return Err(PyValueError::new_err(format!(
                "deck indices in 0..{}",
                all_decks().len()
            )));
        }
        let mut pool = GamePool {
            games: Vec::with_capacity(n_games),
            rng: Rng::new(seed),
            kinds,
            rotate,
            refill,
            by_clan: by_clan(&deck_pool),
            budget,
            keep_logs,
            critic,
            critic_agents,
            politics,
            coalition_politics,
            started: 0,
            time_limits,
            finished: Vec::new(),
            queued: Default::default(),
            versions: Versions {
                obs: version(obs)?,
                net_obs: net_obs
                    .into_iter()
                    .map(|(n, v)| Ok((n, version(v)?)))
                    .collect::<PyResult<_>>()?,
            },
            starts: replays
                .iter()
                .enumerate()
                .map(|(i, r)| {
                    let st = Start::new(r)
                        .map_err(|e| PyValueError::new_err(format!("replay {i}: {e}")))?;
                    if st.readable < 10 {
                        return Err(PyValueError::new_err(format!(
                            "replay {i}: reads only {} decisions",
                            st.readable
                        )));
                    }
                    Ok(st)
                })
                .collect::<PyResult<_>>()?,
            habit_counts: [(0, 0); 3],
            habits: habits::Set::parse(habits).map_err(PyValueError::new_err)?,
            chores,
            critic_obs: critic_obs.map(version).transpose()?,
            teacher_obs: teacher_obs.map(version).transpose()?,
            discard_counts: [(0, 0); 2],
            track_combat,
            combat_outcomes: Vec::new(),
        };
        if let Some(tables) = tables {
            pool.queue(tables)?;
        }
        for _ in 0..n_games {
            let g = pool.fresh();
            pool.games.push(g);
        }
        pool.settle(py);
        Ok(pool)
    }

    /// The pending decisions, one per game, padded to the batch's largest
    /// token and option counts: a dict of arrays `tok_ids` [B, T, 4] i32,
    /// `tok_f` [B, T, F] f32, `tok_n` [B], `opt_ids` [B, O, 6] i32, `opt_f`
    /// [B, O, G] f32, `opt_n` [B], `seat` [B] (the deciding seat), `agent`
    /// [B] (its network id), `window` [B], plus `ash_ids`, `ash_n`,
    /// `seat_ctx`, `obs_mech`, and `turn`.
    fn observe<'py>(&self, py: Python<'py>) -> PyResult<Bound<'py, PyDict>> {
        let obs: Vec<(&DecisionRequest, &Obs)> = self
            .games
            .iter()
            .map(|g| {
                let (r, o) = g.pending.as_ref().expect("a pending decision");
                (r, o)
            })
            .collect();
        let b = obs.len();
        let obs_refs: Vec<&Obs> = obs.iter().map(|(_, o)| *o).collect();
        let d = PyDict::new(py);
        pack_obs_batch(py, &d, &obs_refs)?;

        let seat: Vec<i32> = obs.iter().map(|(r, _)| r.seat.0 as i32).collect();
        let window: Vec<i32> = obs.iter().map(|(r, _)| r.window as i32).collect();
        let agent: Vec<i32> = self
            .games
            .iter()
            .map(|g| {
                let (r, _) = g.pending.as_ref().expect("a pending decision");
                match g.kinds[r.seat.index()] {
                    Kind::Net(k, _) => k as i32,
                    _ => unreachable!("only networks' decisions are pending"),
                }
            })
            .collect();
        let turn: Vec<i32> = self
            .games
            .iter()
            .map(|g| g.engine.state.turn as i32)
            .collect();
        let n_seats: Vec<i32> = self
            .games
            .iter()
            .map(|g| g.engine.state.seats.len() as i32)
            .collect();
        let oust_epoch: Vec<i32> = self
            .games
            .iter()
            .map(|g| g.oust_order.len() as i32)
            .collect();
        let mut dec_key = Vec::with_capacity(b * 2);
        for g in &self.games {
            dec_key.push(g.number as i64);
            dec_key.push(g.engine.decisions as i64);
        }
        d.set_item("seat", PyArray1::from_vec(py, seat))?;
        d.set_item("agent", PyArray1::from_vec(py, agent))?;
        d.set_item("window", PyArray1::from_vec(py, window))?;
        d.set_item("turn", PyArray1::from_vec(py, turn))?;
        d.set_item("n_seats", PyArray1::from_vec(py, n_seats))?;
        d.set_item("oust_epoch", PyArray1::from_vec(py, oust_epoch))?;
        d.set_item(
            "decision_key",
            PyArray1::from_vec(py, dec_key).reshape([b, 2])?,
        )?;
        if self.critic {
            let empty = Obs {
                tok_ids: Vec::new(),
                tok_f: Vec::new(),
                opt_ids: Vec::new(),
                opt_f: Vec::new(),
                deck_ids: Vec::new(),
                deck_f: Vec::new(),
                ash_ids: Vec::new(),
                seat_ctx: Vec::new(),
                obs_mech: Vec::new(),
            };
            let cobs: Vec<&Obs> = self
                .games
                .iter()
                .map(|g| g.critic.as_ref().unwrap_or(&empty))
                .collect();
            padded(py, &d, "critic_tok", &cobs, |o| (&o.tok_ids, &o.tok_f))?;
            padded(py, &d, "critic_deck", &cobs, |o| (&o.deck_ids, &o.deck_f))?;
            pack_seats(py, &d, "critic_", &cobs)?;
        }
        Ok(d)
    }

    /// Cross-obs distillation teacher observations: encodes pending decisions
    /// belonging to `agent` under `teacher_obs`, returning `{idx, tok_*,
    /// opt_*, deck_*, ash_*, seat_ctx, obs_mech}`.
    #[pyo3(signature = (agent=0))]
    fn observe_teacher<'py>(&self, py: Python<'py>, agent: u16) -> PyResult<Bound<'py, PyDict>> {
        let tv = self
            .teacher_obs
            .ok_or_else(|| PyValueError::new_err("pool has no teacher_obs"))?;
        let mut idx: Vec<i32> = Vec::new();
        let mut encoded: Vec<Obs> = Vec::new();
        for (i, g) in self.games.iter().enumerate() {
            let (r, _) = g.pending.as_ref().expect("a pending decision");
            if matches!(g.kinds[r.seat.index()], Kind::Net(k, _) if k == agent) {
                idx.push(i as i32);
                encoded.push(encode(&g.engine, r, tv));
            }
        }
        let d = PyDict::new(py);
        d.set_item("idx", PyArray1::from_vec(py, idx))?;
        let obs_refs: Vec<&Obs> = encoded.iter().collect();
        pack_obs_batch(py, &d, &obs_refs)?;
        Ok(d)
    }

    /// Ground-truth opponent-deck (`[M, 5, 40]`), opponent-hand (`[M, 5, 8]`),
    /// and live-seat (`[M, 5]`) sidecar targets in relative seat order for
    /// selected pending game `slots` (`docs/bot-v2.md` §7.4). When
    /// `randomize_critic` is true and the pool tracks a critic, also returns
    /// `critic_seat` (`[M]`) and `critic_*` tensors encoded from a uniformly
    /// sampled live seat's perspective via `encode_critic_as`.
    #[pyo3(signature = (slots, randomize_critic=false))]
    fn sidecar_targets<'py>(
        &mut self,
        py: Python<'py>,
        slots: Vec<usize>,
        randomize_critic: bool,
    ) -> PyResult<Bound<'py, PyDict>> {
        let m = slots.len();
        let do_critic = randomize_critic && self.critic;
        let cv = self.critic_obs.unwrap_or(self.versions.obs);
        let mut jobs: Vec<(usize, Option<zvtes::ids::SeatId>)> = Vec::with_capacity(m);
        for &slot in &slots {
            let g = self
                .games
                .get(slot)
                .ok_or_else(|| PyValueError::new_err(format!("slot {slot} out of range")))?;
            let (req, _) = g.pending.as_ref().expect("a pending decision");
            let c_viewer = if do_critic {
                let st = &g.engine.state;
                let n = st.seats.len();
                let viewer = req.seat.index();
                let live: Vec<usize> = (0..n.min(SLOTS))
                    .map(|k| (viewer + k) % n)
                    .filter(|&s| !st.seats[s].ousted)
                    .collect();
                Some(if live.is_empty() {
                    req.seat
                } else {
                    zvtes::ids::SeatId(live[self.rng.below(live.len())] as u8)
                })
            } else {
                None
            };
            jobs.push((slot, c_viewer));
        }
        let games = &self.games;
        let rows: Vec<_> = py.detach(|| {
            jobs.par_iter()
                .map(|&(slot, c_viewer)| {
                    let g = &games[slot];
                    let (req, _) = g.pending.as_ref().expect("a pending decision");
                    let st = &g.engine.state;
                    let n = st.seats.len();
                    let viewer = req.seat.index();
                    let mut dp_row = [0f32; SLOTS * OPP_DECK_DIM];
                    let mut hb_row = [0f32; SLOTS * OPP_HAND_DIM];
                    let mut alive_row = [0i32; SLOTS];
                    for k in 0..n.min(SLOTS) {
                        let s = (viewer + k) % n;
                        let seat = &st.seats[s];
                        alive_row[k] = i32::from(!seat.ousted);
                        if seat.ousted {
                            continue;
                        }
                        let mut unseen: Vec<u16> =
                            Vec::with_capacity(seat.library.len() + seat.hand.len());
                        unseen.extend(seat.library.iter().copied());
                        unseen.extend(seat.hand.iter().copied());
                        let dp = zvtes_env::mech::opp_deck_profile(&unseen);
                        dp_row[k * OPP_DECK_DIM..(k + 1) * OPP_DECK_DIM].copy_from_slice(&dp);
                        let hand_vec: Vec<u16> = seat.hand.iter().copied().collect();
                        let hb = zvtes_env::mech::opp_hand_bits(&hand_vec);
                        hb_row[k * OPP_HAND_DIM..(k + 1) * OPP_HAND_DIM].copy_from_slice(&hb);
                    }
                    let c_out = c_viewer
                        .map(|v| (v.index() as i32, encode_critic_as(&g.engine, req, v, cv)));
                    (dp_row, hb_row, alive_row, c_out)
                })
                .collect()
        });
        let mut opp_deck = vec![0f32; m * SLOTS * OPP_DECK_DIM];
        let mut opp_hand = vec![0f32; m * SLOTS * OPP_HAND_DIM];
        let mut seat_alive = vec![0i32; m * SLOTS];
        let mut critic_seats: Vec<i32> = Vec::with_capacity(if do_critic { m } else { 0 });
        let mut critic_obs_list: Vec<Obs> = Vec::with_capacity(if do_critic { m } else { 0 });
        for (row_i, (dp_row, hb_row, alive_row, c_out)) in rows.into_iter().enumerate() {
            let at_d = row_i * SLOTS * OPP_DECK_DIM;
            opp_deck[at_d..at_d + SLOTS * OPP_DECK_DIM].copy_from_slice(&dp_row);
            let at_h = row_i * SLOTS * OPP_HAND_DIM;
            opp_hand[at_h..at_h + SLOTS * OPP_HAND_DIM].copy_from_slice(&hb_row);
            let at_a = row_i * SLOTS;
            seat_alive[at_a..at_a + SLOTS].copy_from_slice(&alive_row);
            if let Some((cs, cobs)) = c_out {
                critic_seats.push(cs);
                critic_obs_list.push(cobs);
            }
        }
        let d = PyDict::new(py);
        d.set_item(
            "opp_deck",
            PyArray1::from_vec(py, opp_deck).reshape([m, SLOTS, OPP_DECK_DIM])?,
        )?;
        d.set_item(
            "opp_hand",
            PyArray1::from_vec(py, opp_hand).reshape([m, SLOTS, OPP_HAND_DIM])?,
        )?;
        d.set_item(
            "seat_alive",
            PyArray1::from_vec(py, seat_alive).reshape([m, SLOTS])?,
        )?;
        if do_critic {
            let refs: Vec<&Obs> = critic_obs_list.iter().collect();
            d.set_item("critic_seat", PyArray1::from_vec(py, critic_seats))?;
            padded(py, &d, "critic_tok", &refs, |o| (&o.tok_ids, &o.tok_f))?;
            padded(py, &d, "critic_deck", &refs, |o| (&o.deck_ids, &o.deck_f))?;
            pack_seats(py, &d, "critic_", &refs)?;
        }
        Ok(d)
    }

    /// Drain resolved tracked neural seats' combat outcomes `((game, decision),
    /// [target_down, actor_down, d_blood_actor/10, d_blood_target/10])`.
    fn take_combat_outcomes(&mut self) -> Vec<((u64, u64), [f32; 4])> {
        std::mem::take(&mut self.combat_outcomes)
    }

    /// Answer every pending decision (one option index per game), advance,
    /// and return the games finished since the last call: dicts with
    /// `slot`, `seed`, `decks`, `seats`, `half_vps`, `turns`, `decisions`,
    /// `truncated` (and `log` with `keep_logs`; `panic`, the message, for a
    /// game the engine panicked in: `Game::advance_caught`). A finished slot
    /// already holds its next game (but past the queue without `refill`: the
    /// slot is gone).
    fn act<'py>(
        &mut self,
        py: Python<'py>,
        actions: Vec<usize>,
    ) -> PyResult<Vec<Bound<'py, PyDict>>> {
        if actions.len() != self.games.len() {
            return Err(PyValueError::new_err("one action per game"));
        }
        for (g, &a) in self.games.iter_mut().zip(&actions) {
            let (req, _) = g.pending.take().expect("a pending decision");
            if a >= req.options.len() {
                return Err(PyValueError::new_err(format!(
                    "action {a} of {} options",
                    req.options.len()
                )));
            }
            if g.kinds[req.seat.index()] == Kind::Net(0, false) {
                let of = |o| habits::habit(&g.engine, req.seat, o).map(|h| h as usize);
                let mut offered = [false; 3];
                for o in &req.options {
                    if let Some(h) = of(o) {
                        offered[h] = true;
                    }
                }
                for (h, &yes) in offered.iter().enumerate() {
                    self.habit_counts[h].0 += yes as u64;
                }
                if let Some(h) = of(&req.options[a]) {
                    self.habit_counts[h].1 += 1;
                }
                if zvtes_policy::cycling(&g.engine, &req) {
                    let hand = &g.engine.state.seats[req.seat.index()].hand;
                    let reaction = |o: &Choice| {
                        matches!(*o, Choice::Discard(i)
                            if LIBRARY[hand[i as usize] as usize].types.contains(&CardType::Reaction))
                    };
                    self.discard_counts[0].0 += 1;
                    self.discard_counts[0].1 += (req.options[a] == Choice::Pass) as u64;
                    if req.options.iter().any(reaction) {
                        self.discard_counts[1].0 += 1;
                        self.discard_counts[1].1 += reaction(&req.options[a]) as u64;
                    }
                }
            }
            if self.track_combat && matches!(g.kinds[req.seat.index()], Kind::Net(_, false)) {
                let chosen = &req.options[a];
                let actor = if zvtes::profile::rush(&g.engine, req.seat, chosen).is_some() {
                    match *chosen {
                        Choice::Play { actor, .. } | Choice::UseAbility { actor, .. } => actor,
                        Choice::TakeAction { minion, .. } => Some(minion),
                        _ => None,
                    }
                } else if let Choice::DeclareBlock { minion } = *chosen {
                    Some(minion)
                } else {
                    None
                };
                if let Some(actor) = actor {
                    g.pending_combats.push(PendingCombat {
                        key: (g.number, g.engine.decisions),
                        actor,
                        turn: g.engine.state.turn,
                        saw_action: g.engine.action().is_some(),
                    });
                }
            }
            let a = g.offered.take().map_or(a, |o| o[a]);
            let engine = &mut g.engine;
            if let Err(e) =
                std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| engine.choose(a)))
            {
                g.crashed = Some(panic_message(&*e));
            }
        }
        self.settle(py);
        std::mem::take(&mut self.finished)
            .into_iter()
            .map(|ep| {
                let d = PyDict::new(py);
                d.set_item("slot", ep.slot)?;
                d.set_item("game", ep.game)?;
                d.set_item("seed", ep.seed)?;
                d.set_item("time_limit", ep.time_limit)?;
                d.set_item("decks", ep.decks)?;
                d.set_item(
                    "seats",
                    ep.kinds.iter().map(|&k| kind_name(k)).collect::<Vec<_>>(),
                )?;
                d.set_item("half_vps", ep.half_vps)?;
                d.set_item("turns", ep.turns)?;
                d.set_item("decisions", ep.decisions)?;
                d.set_item("truncated", ep.truncated)?;
                d.set_item(
                    "oust_order",
                    ep.oust_order
                        .into_iter()
                        .map(usize::from)
                        .collect::<Vec<_>>(),
                )?;
                if let Some(log) = ep.log {
                    d.set_item("log", log)?;
                }
                if let Some(start) = ep.start {
                    d.set_item("start", start)?;
                }
                if let Some(panic) = ep.panic {
                    d.set_item("panic", panic)?;
                }
                Ok(d)
            })
            .collect()
    }

    /// Replace the queue of tables the next new games take, in order:
    /// dicts with `seats` (kinds: "net:k", "random", "aggro", "wall"; 4 or
    /// 5), optionally `decks` (one index per seat, None for one drawn) or
    /// `start` (an index into `replays`: the game from one of its decisions,
    /// its decks the replay's, as many seats as it has). When it runs out,
    /// new games take the pool's default table.
    fn queue(&mut self, specs: Vec<Bound<'_, PyDict>>) -> PyResult<()> {
        let mut queued = std::collections::VecDeque::new();
        for d in specs {
            let seats: Vec<String> = d
                .get_item("seats")?
                .ok_or_else(|| PyValueError::new_err("a spec needs seats"))?
                .extract()?;
            let decks: Option<Vec<Option<usize>>> = match d.get_item("decks")? {
                Some(v) => Some(v.extract()?),
                None => None,
            };
            let start: Option<usize> = match d.get_item("start")? {
                Some(v) => Some(v.extract()?),
                None => None,
            };
            queued.push_back(self.spec(seats, decks, start)?);
        }
        self.queued = queued;
        Ok(())
    }

    #[getter]
    fn n_games(&self) -> usize {
        self.games.len()
    }

    /// The learner's habits since the last call: per habit ("rescue",
    /// "burn", "diablerie"), (decisions offering it, decisions taking it);
    /// "keep": (discard phases with a card to cycle, those passed);
    /// "reaction": (those holding a reaction to cycle, those cycling one).
    fn habits<'py>(&mut self, py: Python<'py>) -> PyResult<Bound<'py, PyDict>> {
        let d = PyDict::new(py);
        for (name, n) in ["rescue", "burn", "diablerie"]
            .iter()
            .zip(std::mem::take(&mut self.habit_counts))
        {
            d.set_item(name, n)?;
        }
        for (name, n) in ["keep", "reaction"]
            .iter()
            .zip(std::mem::take(&mut self.discard_counts))
        {
            d.set_item(name, n)?;
        }
        Ok(d)
    }

    /// The decisions this engine reads from each start (`replays`), by
    /// index.
    #[getter]
    fn starts(&self) -> Vec<usize> {
        self.starts.iter().map(|s| s.readable).collect()
    }

    /// Each pending decision's position for its deciding seat
    /// (`position::features`, `position_names`' order), [games, features]:
    /// `observe`'s rows.
    fn positions<'py>(&self, py: Python<'py>) -> PyResult<Bound<'py, numpy::PyArray2<f32>>> {
        let f: Vec<f32> = self
            .games
            .iter()
            .flat_map(|g| {
                let (r, _) = g.pending.as_ref().expect("a pending decision");
                position::features(&g.engine.state, r.seat)
            })
            .collect();
        PyArray1::from_vec(py, f).reshape([self.games.len(), position::NAMES.len()])
    }
}

/// The names of `GamePool.positions`' and `replay_decisions`' `position`
/// features.
#[pyfunction]
fn position_names() -> Vec<&'static str> {
    position::NAMES.to_vec()
}

/// Replay a game from its seed, decks and decision log: the final
/// half-VPs per seat (the boundary's determinism check).
#[pyfunction]
#[pyo3(signature = (seed, decks, log, time_limit=zvtes::game::TURN_LIMIT))]
fn replay(seed: u64, decks: Vec<usize>, log: Vec<usize>, time_limit: u32) -> PyResult<Vec<u32>> {
    let list: Vec<Deck> = decks.iter().map(|&d| all_decks()[d]).collect();
    let mut e = Engine::with_decks(seed, &list);
    e.time_limit = time_limit;
    let mut moves = log.into_iter();
    loop {
        match e.run() {
            Step::Over(vps) => return Ok(vps),
            Step::Decision(_) => match moves.next() {
                Some(i) => e.choose(i),
                None => return Ok(e.state.seats.iter().map(|s| s.half_vps).collect()),
            },
        }
    }
}

/// Block windows in a game replayed from its log (`replay`'s arguments):
/// (those offering a futile attempt, `Engine::block_can_reach`; the
/// futile attempts taken; those offering only futile ones; those of them
/// attempted) — the rollouts' mask leaves the second and fourth at 0.
#[pyfunction]
#[pyo3(signature = (seed, decks, log, time_limit=zvtes::game::TURN_LIMIT))]
fn futile_blocks(
    seed: u64,
    decks: Vec<usize>,
    log: Vec<usize>,
    time_limit: u32,
) -> (u32, u32, u32, u32) {
    let list: Vec<Deck> = decks.iter().map(|&d| all_decks()[d]).collect();
    let mut e = Engine::with_decks(seed, &list);
    e.time_limit = time_limit;
    let mut counts = (0, 0, 0, 0);
    for i in log {
        let Step::Decision(req) = e.run() else { break };
        let is_futile = |idx: usize| {
            req.window == WindowLabel::ActionBlock
                && matches!(
                    req.options[idx],
                    Choice::DeclareBlock { minion } if !e.block_can_reach(req.seat, minion)
                )
        };
        if (0..req.options.len()).any(is_futile) {
            counts.0 += 1;
            counts.1 += is_futile(i) as u32;
        }
        if e.futile_blocks(&req) {
            counts.2 += 1;
            counts.3 += (req.options[i] != Choice::Pass) as u32;
        }
        e.choose(i);
    }
    counts
}

/// Unlock phases in a game replayed from its log (`replay`'s arguments)
/// offering a withdrawal, and the withdrawals announced — the rollouts'
/// mask (`zvtes_policy::untrained`) leaves the second at 0.
#[pyfunction]
#[pyo3(signature = (seed, decks, log, time_limit=zvtes::game::TURN_LIMIT))]
fn withdrawals(seed: u64, decks: Vec<usize>, log: Vec<usize>, time_limit: u32) -> (u32, u32) {
    let list: Vec<Deck> = decks.iter().map(|&d| all_decks()[d]).collect();
    let mut e = Engine::with_decks(seed, &list);
    e.time_limit = time_limit;
    let mut counts = (0, 0);
    for i in log {
        let Step::Decision(req) = e.run() else { break };
        if req.options.contains(&Choice::WithdrawFromGame) {
            counts.0 += 1;
            counts.1 += (req.options[i] == Choice::WithdrawFromGame) as u32;
        }
        e.choose(i);
    }
    counts
}

/// The encoding's widths and counts, as JSON.
#[pyfunction]
fn schema() -> String {
    zvtes_env::obs::schema_json()
}

/// The decklist names, by index.
#[pyfunction]
fn deck_names() -> Vec<&'static str> {
    all_decks().iter().map(|d| d.name).collect()
}

/// The vocabulary's stable keys, by id (`zvtes_env::obs::vocab_keys`).
#[pyfunction]
fn vocab_keys() -> Vec<String> {
    zvtes_env::obs::vocab_keys()
}

/// Compositional mechanical feature matrix `[vocab, MECH_DIM]`.
#[pyfunction]
fn vocab_mech<'py>(py: Python<'py>) -> PyResult<Bound<'py, numpy::PyArray2<f32>>> {
    let table = zvtes_env::mech::vocab_mech();
    let flat: Vec<f32> = table.iter().flat_map(|r| r.iter().copied()).collect();
    PyArray1::from_vec(py, flat).reshape([table.len(), MECH_DIM])
}

/// Compile-time per-mode / per-ability mechanical feature matrix
/// `[mode_mech_len, MECH_DIM]` (`obs >= 6`, indexed by `opt_ids[5]`).
#[pyfunction]
fn mode_mech<'py>(py: Python<'py>) -> PyResult<Bound<'py, numpy::PyArray2<f32>>> {
    let table = zvtes_env::mech::mode_mech();
    let flat: Vec<f32> = table.iter().flat_map(|r| r.iter().copied()).collect();
    PyArray1::from_vec(py, flat).reshape([table.len(), MECH_DIM])
}

/// The decklist families: name -> deck indices ("precons", "minis",
/// "anniversary", "sabbat", "twda": `Deck::all` order).
#[pyfunction]
fn deck_families() -> Vec<(&'static str, Vec<usize>)> {
    use zvtes::crypt::{ANNIVERSARY_PRECONS, MINI_PRECONS, PRECONS, SABBAT_PRECONS};
    let (p, m, a) = (PRECONS.len(), MINI_PRECONS.len(), ANNIVERSARY_PRECONS.len());
    let b = SABBAT_PRECONS.len();
    vec![
        ("precons", (0..p).collect()),
        ("minis", (p..p + m).collect()),
        ("anniversary", (p + m..p + m + a).collect()),
        ("sabbat", (p + m + a..p + m + a + b).collect()),
        ("twda", (p + m + a + b..all_decks().len()).collect()),
    ]
}

#[pymodule]
fn zvtes_py(m: &Bound<'_, PyModule>) -> PyResult<()> {
    m.add_class::<GamePool>()?;
    m.add_class::<pack::PyNet>()?;
    m.add_function(wrap_pyfunction!(replay, m)?)?;
    m.add_function(wrap_pyfunction!(futile_blocks, m)?)?;
    m.add_function(wrap_pyfunction!(withdrawals, m)?)?;
    m.add_function(wrap_pyfunction!(schema, m)?)?;
    m.add_function(wrap_pyfunction!(position_names, m)?)?;
    m.add_function(wrap_pyfunction!(deck_names, m)?)?;
    m.add_function(wrap_pyfunction!(vocab_keys, m)?)?;
    m.add_function(wrap_pyfunction!(vocab_mech, m)?)?;
    m.add_function(wrap_pyfunction!(mode_mech, m)?)?;
    m.add_function(wrap_pyfunction!(deck_families, m)?)?;
    m.add_function(wrap_pyfunction!(pack::policy_forward, m)?)?;
    m.add_function(wrap_pyfunction!(pack::policy_public_value, m)?)?;
    m.add_function(wrap_pyfunction!(human::replay_decisions, m)?)?;
    m.add_function(wrap_pyfunction!(human::deck_cards, m)?)?;
    Ok(())
}
