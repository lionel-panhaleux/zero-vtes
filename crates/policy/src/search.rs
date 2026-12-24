//! Determinized combat micro-search (`B5`, docs/bot-v2.md §2): on Rush or
//! `DeclareBlock` decisions with at least two allowed options, samples hidden
//! zones strictly from `Engine::rollout_clone` (`legal_view`) and runs closed
//! combat-only rollouts under the policy to re-rank combat entry options.

use std::collections::HashMap;
use std::sync::{Arc, OnceLock};

use zvtes::agent::Agent;
use zvtes::crypt::CRYPT;
use zvtes::decision::{Choice, DecisionRequest, WindowLabel};
use zvtes::game::{Engine, Step};
use zvtes::ids::SeatId;
use zvtes::library::{ANNIVERSARY_LIBRARIES, LIBRARY, PRECON_LIBRARIES, SABBAT_LIBRARIES};
use zvtes::profile;
use zvtes::rng::Rng;
use zvtes::state::{GameState, HIDDEN};
use zvtes::twda::TWDA;
use zvtes_env::context::{DISCIPLINES, LATE_DISCIPLINES};

use crate::{Net, NetAgent, Nudges};

/// Maximum combat-entry candidates searched per decision.
const MAX_CANDIDATES: usize = 6;
/// Safety bound on rollout decisions per combat (guards infinite press loops).
const MAX_ROLLOUT_STEPS: usize = 48;

struct WeightedTable {
    cum: Vec<(u16, u32)>,
    total: u32,
}

impl WeightedTable {
    fn from_counts(counts: HashMap<u16, u32>) -> Self {
        let mut pairs: Vec<(u16, u32)> = counts.into_iter().collect();
        pairs.sort_by_key(|&(id, _)| id);
        let mut cum = Vec::with_capacity(pairs.len());
        let mut total = 0u32;
        for (id, w) in pairs {
            total = total.saturating_add(w);
            cum.push((id, total));
        }
        Self { cum, total }
    }

    fn sample(&self, rng: &mut Rng) -> u16 {
        if self.total == 0 {
            return 0;
        }
        let draw = rng.below(self.total as usize) as u32;
        let idx = self.cum.partition_point(|&(_, c)| c <= draw);
        self.cum[idx.min(self.cum.len() - 1)].0
    }
}

struct Prior {
    by_disc: HashMap<&'static str, WeightedTable>,
    generic: WeightedTable,
    typical_copies: Vec<u32>,
}

fn prior() -> &'static Prior {
    static PRIOR: OnceLock<Prior> = OnceLock::new();
    PRIOR.get_or_init(|| {
        let mut by_disc: HashMap<&'static str, HashMap<u16, u32>> = HashMap::new();
        let mut generic: HashMap<u16, u32> = HashMap::new();
        let mut sum_copies = vec![0u32; LIBRARY.len()];
        let mut deck_count = vec![0u32; LIBRARY.len()];
        let mut add = |lib: &[(u16, u8)]| {
            for &(id, n) in lib {
                let Some(card) = LIBRARY.get(id as usize) else {
                    continue;
                };
                let w = u32::from(n);
                sum_copies[id as usize] = sum_copies[id as usize].saturating_add(w);
                deck_count[id as usize] = deck_count[id as usize].saturating_add(1);
                if card.disciplines.is_empty() {
                    if card.clans.is_empty() {
                        *generic.entry(id).or_default() += w;
                    }
                } else {
                    for &d in card.disciplines {
                        *by_disc.entry(d).or_default().entry(id).or_default() += w;
                    }
                }
            }
        };
        for (_, lib) in PRECON_LIBRARIES {
            add(lib);
        }
        for (_, lib) in ANNIVERSARY_LIBRARIES {
            add(lib);
        }
        for (_, lib) in SABBAT_LIBRARIES {
            add(lib);
        }
        for d in &TWDA {
            add(d.library);
        }
        let typical_copies: Vec<u32> = (0..LIBRARY.len())
            .map(|i| {
                if LIBRARY[i].labels.contains(&zvtes::library::Label::Unique) {
                    1
                } else if deck_count[i] > 0 {
                    sum_copies[i].div_ceil(deck_count[i]).clamp(1, 12)
                } else {
                    2
                }
            })
            .collect();
        Prior {
            by_disc: by_disc
                .into_iter()
                .map(|(k, m)| (k, WeightedTable::from_counts(m)))
                .collect(),
            generic: WeightedTable::from_counts(generic),
            typical_copies,
        }
    })
}

fn sample_prior_card(discs: &[&'static str], p: &Prior, rng: &mut Rng) -> u16 {
    if !discs.is_empty() && rng.below(10) < 7 {
        let d = discs[rng.below(discs.len())];
        if let Some(tbl) = p.by_disc.get(d) {
            return tbl.sample(rng);
        }
    }
    p.generic.sample(rng)
}

/// Build a depletion-aware finite posterior multiset of `need` unseen library
/// cards for an opponent, subtracting already-seen copies (`seen_counts`) and
/// shuffling so hands and libraries sample without replacement.
fn build_opp_pool(
    need: usize,
    seen_counts: &[(u16, u32)],
    discs: &[&'static str],
    p: &Prior,
    rng: &mut Rng,
) -> Vec<u16> {
    if need == 0 {
        return Vec::new();
    }
    let mut used: HashMap<u16, u32> = seen_counts.iter().copied().collect();
    let mut pool = Vec::with_capacity(need);
    // Residual copies of already-seen non-depleted cards.
    for &(id, seen) in seen_counts {
        let cap = p.typical_copies.get(id as usize).copied().unwrap_or(2);
        let rem = cap.saturating_sub(seen);
        for _ in 0..rem {
            pool.push(id);
            *used.entry(id).or_default() += 1;
        }
    }
    if pool.len() > need {
        // Uniformly subsample `need` cards without replacement.
        for i in (1..pool.len()).rev() {
            let j = rng.below(i + 1);
            pool.swap(i, j);
        }
        pool.truncate(need);
        return pool;
    }
    // Fill remaining hidden slots from discipline-conditioned prior respecting
    // remaining copy caps (`typical_copies - seen - already_added`).
    while pool.len() < need {
        let mut chosen = None;
        for _ in 0..8 {
            let c = sample_prior_card(discs, p, rng);
            let cap = p.typical_copies.get(c as usize).copied().unwrap_or(2);
            let cur = used.get(&c).copied().unwrap_or(0);
            if cur < cap {
                chosen = Some(c);
                break;
            }
        }
        let c = chosen.unwrap_or_else(|| sample_prior_card(discs, p, rng));
        *used.entry(c).or_default() += 1;
        pool.push(c);
    }
    for i in (1..pool.len()).rev() {
        let j = rng.below(i + 1);
        pool.swap(i, j);
    }
    pool
}

type SeatPools = Vec<(Vec<(u16, u32)>, Vec<&'static str>)>;

/// Public per-opponent observed library card counts and visible minion
/// disciplines, built once per decision from `legal_view(viewer)`.
fn opponent_pools(st: &GameState, viewer: SeatId) -> SeatPools {
    let n_seats = st.seats.len();
    let mut pools = Vec::with_capacity(n_seats);
    for s in 0..n_seats {
        let sid = SeatId(s as u8);
        if sid == viewer {
            pools.push((Vec::new(), Vec::new()));
            continue;
        }
        let seat = &st.seats[s];
        let mut counts: HashMap<u16, u32> = HashMap::new();
        for &c in &seat.ash {
            if (c as usize) < LIBRARY.len() {
                *counts.entry(c).or_default() += 1;
            }
        }
        for &c in &seat.removed {
            if (c as usize) < LIBRARY.len() {
                *counts.entry(c).or_default() += 1;
            }
        }
        for &c in &seat.hand {
            if c != HIDDEN && (c as usize) < LIBRARY.len() {
                *counts.entry(c).or_default() += 1;
            }
        }
        for c in &st.cards {
            if c.owner == sid && c.in_play && (c.card as usize) < LIBRARY.len() {
                *counts.entry(c.card).or_default() += 1;
            }
        }
        let mut obs: Vec<(u16, u32)> = counts.into_iter().collect();
        obs.sort_by_key(|&(id, _)| id);
        let mut discs = Vec::new();
        for &d in DISCIPLINES.iter().chain(LATE_DISCIPLINES.iter()) {
            if st.minions_of(sid).any(|m| st.discipline_level(m, d) > 0) {
                discs.push(d);
            }
        }
        pools.push((obs, discs));
    }
    pools
}

/// Fill `HIDDEN` zones in a `legal_view(viewer)` state without replacement and
/// shuffle viewer's sorted library/crypt (preserving known top cards) so
/// rollouts never read true hidden cards or panic on `HIDDEN`.
fn determinize(st: &mut GameState, viewer: SeatId, pools: &SeatPools, rng: &mut Rng) {
    let p = prior();
    let n_seats = st.seats.len();
    let viewer_lib_top = st.library_top_seen_by(viewer, viewer);
    let viewer_crypt_top = st.crypt_top_seen_by(viewer, viewer);
    let crypt_len = CRYPT.len().max(1);

    // Count hidden library slots per opponent (hand, lib, research, stored).
    let mut need = vec![0usize; n_seats];
    for s in 0..n_seats {
        if SeatId(s as u8) == viewer {
            continue;
        }
        let seat = &st.seats[s];
        need[s] += seat.hand.iter().filter(|&&c| c == HIDDEN).count();
        need[s] += seat.library.iter().filter(|&&c| c == HIDDEN).count();
        need[s] += seat.research.iter().filter(|&&c| c == HIDDEN).count();
    }
    for c in &st.cards {
        if c.owner != viewer {
            need[c.owner.index()] += c.stored.iter().filter(|&&x| x == HIDDEN).count();
        }
    }
    for m in &st.minions {
        if m.owner != viewer {
            need[m.owner.index()] += m.stored.0.iter().filter(|&&x| x == HIDDEN).count();
        }
    }
    let mut opp_decks: Vec<Vec<u16>> = (0..n_seats)
        .map(|s| {
            if SeatId(s as u8) == viewer {
                Vec::new()
            } else {
                build_opp_pool(need[s], &pools[s].0, &pools[s].1, p, rng)
            }
        })
        .collect();

    for s in 0..n_seats {
        let sid = SeatId(s as u8);
        if sid == viewer {
            let seat = &mut st.seats[s];
            let lib_top = viewer_lib_top.then(|| seat.library.take_top()).flatten();
            seat.library.shuffle(rng);
            if let Some((c, cp)) = lib_top {
                seat.library.put(c, cp);
            }
            let cr_top = viewer_crypt_top.then(|| seat.crypt.take_top()).flatten();
            seat.crypt.shuffle(rng);
            if let Some((c, cp)) = cr_top {
                seat.crypt.put(c, cp);
            }
            continue;
        }
        let deck = &mut opp_decks[s];
        let seat = &mut st.seats[s];
        for i in 0..seat.hand.len() {
            if seat.hand[i] == HIDDEN {
                let c = deck.pop().unwrap_or_else(|| p.generic.sample(rng));
                seat.hand.set_card(i, c);
            }
        }
        for i in 0..seat.library.len() {
            if seat.library[i] == HIDDEN {
                let c = deck.pop().unwrap_or_else(|| p.generic.sample(rng));
                seat.library.set_card(i, c);
            }
        }
        for i in 0..seat.research.len() {
            if seat.research[i] == HIDDEN {
                let c = deck.pop().unwrap_or_else(|| p.generic.sample(rng));
                seat.research.set_card(i, c);
            }
        }
        for i in 0..seat.crypt.len() {
            if seat.crypt[i] == HIDDEN {
                seat.crypt.set_card(i, rng.below(crypt_len) as u16);
            }
        }
        for slot in &mut seat.uncontrolled {
            if slot.card == HIDDEN {
                slot.card = rng.below(crypt_len) as u16;
            }
        }
    }
    for c in &mut st.cards {
        let deck = &mut opp_decks[c.owner.index()];
        for i in 0..c.stored.len() {
            if c.stored[i] == HIDDEN {
                let card = deck.pop().unwrap_or_else(|| p.generic.sample(rng));
                c.stored.set_card(i, card);
            }
        }
    }
    for m in &mut st.minions {
        let deck = &mut opp_decks[m.owner.index()];
        for i in 0..m.stored.0.len() {
            if m.stored.0[i] == HIDDEN {
                let card = deck.pop().unwrap_or_else(|| p.generic.sample(rng));
                m.stored.0.set_card(i, card);
            }
        }
    }
}

/// Parameters for determinized combat micro-search (`B5`).
pub struct SearchCfg<'a> {
    pub net: &'a Arc<Net>,
    pub temperature: f32,
    pub nudges: Nudges,
    pub chores: bool,
    pub rollouts: usize,
    pub parallel: bool,
    pub viewer_h: &'a [f32],
    /// Opt-in leaf `ΔV` scale using the exported public value head (`0.0` =
    /// flat combat heuristic; `> 0.0` = `V_public(leaf) - V_public(root)`).
    pub dv_scale: f32,
}

fn terminal_return(half_vps: &[u32], viewer: SeatId) -> f32 {
    let me = half_vps[viewer.index()];
    let vps = me as f32 / 2.0;
    let max_h = half_vps.iter().copied().max().unwrap_or(0);
    let winners = half_vps.iter().filter(|&&h| h == max_h).count();
    let gw = if me == max_h && max_h >= 4 && winners == 1 {
        1.0
    } else {
        0.0
    };
    (vps + 5.0 * gw) / 5.0
}

/// Score a single closed combat rollout for `viewer`.
#[allow(clippy::too_many_arguments)]
fn run_one(
    base_sim: &Engine,
    pools: &SeatPools,
    viewer: SeatId,
    choice: Choice,
    is_rush_option: bool,
    v_before: Option<f32>,
    cfg: &SearchCfg<'_>,
    seed: u64,
) -> f32 {
    let mut sim = base_sim.clone();
    sim.reseed(seed);
    let mut rng = Rng::new(seed ^ 0x9e37_79b9_7f4a_7c15);
    determinize(&mut sim.state, viewer, pools, &mut rng);

    let Step::Decision(sim_req) = sim.run() else {
        return 0.0;
    };
    let Some(sim_idx) = sim_req.options.iter().position(|c| *c == choice) else {
        return 0.0;
    };

    let cards_before = (sim.state.seats[viewer.index()].hand.len()
        + sim.state.seats[viewer.index()].library.len()) as i32;
    let pool_before = sim.state.seats[viewer.index()].pool;
    let was_ousted = sim.state.seats[viewer.index()].ousted;

    sim.choose(sim_idx);

    let n_seats = sim.state.seats.len();
    let mut agents: Vec<NetAgent> = (0..n_seats)
        .map(|s| {
            let a = NetAgent::new(
                cfg.net.clone(),
                seed.wrapping_mul(31).wrapping_add(s as u64),
            )
            .temperature(cfg.temperature)
            .nudges(cfg.nudges)
            .chores(cfg.chores);
            if s == viewer.index() && !cfg.viewer_h.is_empty() {
                a.with_hidden(cfg.viewer_h.to_vec())
            } else {
                a
            }
        })
        .collect();

    let mut game_over: Option<Vec<u32>> = None;
    let mut leaf_window = WindowLabel::MinionPhase;
    for _ in 0..MAX_ROLLOUT_STEPS {
        match sim.run() {
            Step::Over(vps) => {
                game_over = Some(vps);
                break;
            }
            Step::Decision(r) => {
                leaf_window = r.window;
                let has_combat = sim.combat_outcomes.as_ref().is_some_and(|v| !v.is_empty());
                if has_combat && sim.combat().is_none() {
                    break;
                }
                if !has_combat
                    && sim.action().is_none()
                    && sim.combat().is_none()
                    && sim.referendum().is_none()
                    && sim.in_flight().is_empty()
                    && sim.ability_terms().is_none()
                {
                    break;
                }
                let pick = agents[r.seat.index()].decide(&sim, &r);
                sim.choose(pick);
            }
        }
    }

    if let Some(vb) = v_before {
        let v_after = if let Some(vps) = game_over {
            terminal_return(&vps, viewer)
        } else if sim.state.seats[viewer.index()].ousted
            && sim.state.seats[viewer.index()].half_vps < 4
        {
            sim.state.seats[viewer.index()].half_vps as f32 / 10.0
        } else {
            let leaf_req = DecisionRequest::new(viewer, leaf_window, vec![Choice::Pass]);
            let obs = zvtes_env::obs::encode(&sim, &leaf_req, cfg.net.version);
            let h = &agents[viewer.index()].h;
            cfg.net
                .public_value(&obs, (!h.is_empty()).then_some(h.as_slice()))
                .unwrap_or(vb)
        };
        return v_after - vb;
    }

    let cards_after = (sim.state.seats[viewer.index()].hand.len()
        + sim.state.seats[viewer.index()].library.len()) as i32;
    let cards_spent = (cards_before - cards_after).max(0) as f32;
    let pool_delta = (sim.state.seats[viewer.index()].pool - pool_before) as f32;
    let oust_pen = if !was_ousted && sim.state.seats[viewer.index()].ousted {
        -8.0
    } else {
        0.0
    };

    let Some(co) = sim.combat_outcomes.as_ref().and_then(|v| v.first()) else {
        return oust_pen - 0.15 * cards_spent + 0.25 * pool_delta;
    };

    let me_i = if sim.state.minions[co.combatants[0].index()].owner == viewer {
        0
    } else if sim.state.minions[co.combatants[1].index()].owner == viewer {
        1
    } else {
        return oust_pen;
    };
    let opp_i = 1 - me_i;
    let opp_seat = sim.state.minions[co.combatants[opp_i].index()].owner;
    let opp_down = f32::from(co.down[opp_i]);
    let my_down = f32::from(co.down[me_i]);
    let d_blood_me = co.blood_after[me_i] as f32 - co.blood_before[me_i] as f32;
    let d_blood_opp = co.blood_after[opp_i] as f32 - co.blood_before[opp_i] as f32;

    // Cross-table damage at 4+ live seats helps the bouncing prey; only count
    // full takedown upside against prey or predator (still penalize self-loss).
    let live_seats = sim.state.seats.iter().filter(|s| !s.ousted).count();
    let adjacent = opp_seat == sim.state.prey(viewer) || opp_seat == sim.state.predator(viewer);
    let cross_table = live_seats >= 4 && !adjacent;
    let upside_w = if cross_table { 0.4 } else { 1.0 };

    let mut score = oust_pen + (2.5 * upside_w) * opp_down - 3.2 * my_down
        + 0.25 * (d_blood_me - upside_w * d_blood_opp)
        - 0.15 * cards_spent
        + 0.20 * pool_delta;

    // A rush that neither downs nor damages pays for locking the rusher.
    // Do not add a flat block bonus: let the policy's prior decide whether an
    // action is strategically worth blocking, while search prices the fight.
    if is_rush_option && opp_down == 0.0 && d_blood_opp >= 0.0 {
        score -= 0.35;
    }
    score
}

/// Adjust pre-temperature `logits` in place via `cfg.rollouts` determinized
/// combat-only rollouts per candidate on Rush (`MinionPhase`) or `ActionBlock`
/// decisions. No-op when `cfg.rollouts == 0` or fewer than two allowed options.
pub fn adjust_logits(
    engine: &Engine,
    req: &DecisionRequest,
    mask: Option<&[bool]>,
    logits: &mut [f32],
    cfg: &SearchCfg<'_>,
    rng: &mut Rng,
) {
    let k = cfg.rollouts;
    if k == 0 {
        return;
    }
    let allowed = |i: usize| mask.is_none_or(|m| m[i]);
    let n_allowed = (0..req.options.len()).filter(|&i| allowed(i)).count();
    if n_allowed < 2 {
        return;
    }

    let is_block_window = req.window == WindowLabel::ActionBlock;
    let is_minion_phase = req.window == WindowLabel::MinionPhase;
    if !is_block_window && !is_minion_phase {
        return;
    }

    let mut combat_opts: Vec<(usize, bool)> = Vec::new();
    for (i, o) in req.options.iter().enumerate() {
        if !allowed(i) {
            continue;
        }
        if is_block_window && matches!(o, Choice::DeclareBlock { .. }) {
            combat_opts.push((i, false));
        } else if is_minion_phase && profile::rush(engine, req.seat, o).is_some() {
            combat_opts.push((i, true));
        }
    }
    if combat_opts.is_empty() {
        return;
    }

    combat_opts.sort_by(|&(a, _), &(b, _)| logits[b].total_cmp(&logits[a]));
    let overflow: Vec<usize> = combat_opts
        .iter()
        .skip(MAX_CANDIDATES)
        .map(|&(i, _)| i)
        .collect();
    combat_opts.truncate(MAX_CANDIDATES);

    // On ActionBlock against undirected actions or directed rushes/bleeds
    // aimed at us, also roll out `Pass` so blocking compares against letting
    // the action resolve instead of 0.
    if is_block_window {
        let roll_pass = engine.action().is_some_and(|a| {
            a.directed_seat(&engine.state).is_none()
                || a.bleed_target == Some(req.seat)
                || a.combat_target(&engine.state)
                    .is_some_and(|t| engine.state.minions[t.index()].owner == req.seat)
        });
        if roll_pass {
            if let Some(pass_i) = req
                .options
                .iter()
                .enumerate()
                .position(|(i, o)| *o == Choice::Pass && allowed(i))
            {
                combat_opts.push((pass_i, false));
            }
        }
    }

    let base_sim = engine.rollout_clone(req.seat, 0);
    let pools = opponent_pools(&base_sim.state, req.seat);
    let v_before = if cfg.dv_scale > 0.0 && cfg.net.has_public_value() {
        let obs_before = zvtes_env::obs::encode(&base_sim, req, cfg.net.version);
        cfg.net.public_value(
            &obs_before,
            (!cfg.viewer_h.is_empty()).then_some(cfg.viewer_h),
        )
    } else {
        None
    };

    let base_seed = rng.next_u64();
    // Common random numbers across candidates for each rollout index `r`
    // reduce variance when comparing two rushes or two blockers.
    let n_cands = combat_opts.len();
    let total = n_cands * k;
    let run_task = |t: usize| -> f32 {
        let (opt_i, is_rush) = combat_opts[t / k];
        let r = t % k;
        let s = base_seed.wrapping_add((r as u64).wrapping_mul(0x9e37_79b9_7f4a_7c15));
        run_one(
            &base_sim,
            &pools,
            req.seat,
            req.options[opt_i],
            is_rush,
            v_before,
            cfg,
            s,
        )
    };

    let all_scores: Vec<f32> = if cfg.parallel && total > 1 {
        let workers = std::thread::available_parallelism()
            .map_or(4, |n| n.get())
            .min(8)
            .min(total);
        let chunk = total.div_ceil(workers);
        std::thread::scope(|scope| {
            let handles: Vec<_> = (0..workers)
                .map(|w| {
                    let start = w * chunk;
                    let end = (start + chunk).min(total);
                    scope.spawn(move || (start..end).map(run_task).collect::<Vec<f32>>())
                })
                .collect();
            let mut out = Vec::with_capacity(total);
            for h in handles {
                out.extend(h.join().expect("combat rollout thread"));
            }
            out
        })
    } else {
        (0..total).map(run_task).collect()
    };

    // Blend search value conservatively so combat matchup evaluation sharpens
    // choices without overriding macro table strategy (bleeding vs. blocking).
    let mut worst_searched = f32::INFINITY;
    for (c_idx, &(opt_i, _)) in combat_opts.iter().enumerate() {
        let mean = all_scores[c_idx * k..(c_idx + 1) * k].iter().sum::<f32>() / k as f32;
        let delta = if v_before.is_some() {
            (mean * cfg.dv_scale).clamp(-2.5, 2.5)
        } else {
            (mean * 0.5).clamp(-2.5, 1.5)
        };
        logits[opt_i] += delta;
        if req.options[opt_i] != Choice::Pass {
            worst_searched = worst_searched.min(logits[opt_i]);
        }
    }
    for opt_i in overflow {
        logits[opt_i] = logits[opt_i].min(worst_searched);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use zvtes::cards::Target;
    use zvtes::state::{find_card, find_library, UncontrolledSlot};

    #[test]
    fn search_is_strictly_legal_view_invariant_and_parallel_matches_serial() {
        let net = Arc::new(crate::tests::uniform_net());
        let make = |seed: u64, opp_card: u16, opp_crypt: u16, rev_lib: bool| {
            let mut e = Engine::bare_seeded(seed, 3);
            let _a = e.add_minion(SeatId(0), find_card("Theo Bell"), 6, false);
            let _b = e.add_minion(SeatId(1), find_card("Madison"), 2, false);
            let _c = e.add_minion(SeatId(2), find_card("Stanislava"), 11, false);
            let rush = find_library("Bum's Rush");
            let strike = find_library("Torn Signpost");
            e.state.seats[0].hand.push(rush);
            let mut lib = vec![rush, strike, rush, strike, rush];
            if rev_lib {
                lib.reverse();
            }
            e.state.seats[0].library.extend(lib);
            // Hidden opponent hands, libraries, crypts, uncontrolled, and
            // viewer library order must not affect search output.
            e.state.seats[1].hand.push(opp_card);
            e.state.seats[1].library.extend([opp_card; 10]);
            e.state.seats[1].crypt.extend([opp_crypt; 4]);
            e.state.seats[1].uncontrolled.push(UncontrolledSlot {
                card: opp_crypt,
                copy: Default::default(),
                counters: 0,
                banished: None,
            });
            e.state.seats[2].hand.push(opp_card);
            e.state.seats[2].library.extend([opp_card; 10]);
            e.state.seats[2].crypt.extend([opp_crypt; 4]);
            e
        };
        let mut e1 = make(
            1,
            find_library("Immortal Grapple"),
            find_card("Anneke"),
            false,
        );
        let mut e2 = make(9999, find_library("Majesty"), find_card("Malachi"), true);
        let Step::Decision(req1) = e1.run() else {
            panic!("expected decision");
        };
        let Step::Decision(req2) = e2.run() else {
            panic!("expected decision");
        };
        assert_eq!(req1.options, req2.options);

        let mut l1 = vec![0.0f32; req1.options.len()];
        let mut l2 = vec![0.0f32; req2.options.len()];
        let mut l3 = vec![0.0f32; req1.options.len()];
        let mut r1 = Rng::new(42);
        let mut r2 = Rng::new(42);
        let mut r3 = Rng::new(42);

        let cfg_s = SearchCfg {
            net: &net,
            temperature: 1.0,
            nudges: Nudges::default(),
            chores: true,
            rollouts: 8,
            parallel: false,
            viewer_h: &[],
            dv_scale: 0.0,
        };
        let cfg_p = SearchCfg {
            parallel: true,
            ..cfg_s
        };
        adjust_logits(&e1, &req1, None, &mut l1, &cfg_s, &mut r1);
        adjust_logits(&e2, &req2, None, &mut l2, &cfg_s, &mut r2);
        adjust_logits(&e1, &req1, None, &mut l3, &cfg_p, &mut r3);
        assert_eq!(l1, l2, "search must depend only on legal_view(viewer)");
        assert_eq!(l1, l3, "parallel and serial search must match bit-for-bit");
    }

    #[test]
    fn search_prefers_winning_rush_over_suicidal_rush_and_caps_overflow() {
        let net = Arc::new(crate::tests::uniform_net());
        let mut e = Engine::bare(3);
        // Theo Bell (strength 2, 2 blood) vs 1-blood Donny (torporizes Donny)
        // and Enkidu (strength 3, 11 blood — torporizes Theo Bell).
        let a = e.add_minion(SeatId(0), find_card("Theo Bell"), 2, false);
        let weak = e.add_minion(SeatId(1), find_card("Donny Kowalczyk"), 1, false);
        let strong = e.add_minion(SeatId(2), find_card("Enkidu, The Noah"), 11, false);
        // Lock extra targets so they exceed MAX_CANDIDATES without blocking.
        for (seat, name, b) in [
            (SeatId(1), "Madison", 6),
            (SeatId(1), "Crystal Lynn", 6),
            (SeatId(2), "Anneke", 10),
            (SeatId(2), "Malachi", 4),
            (SeatId(2), "Gelasia Fotiou", 5),
        ] {
            let m = e.add_minion(seat, find_card(name), b, false);
            e.state.minions[m.index()].locked = true;
        }
        e.state.minions[weak.index()].locked = true;
        e.state.minions[strong.index()].locked = true;
        let rush = find_library("Bum's Rush");
        e.state.seats[0].hand.push(rush);
        let Step::Decision(req) = e.run() else {
            panic!("expected decision");
        };
        let i_weak = req
            .options
            .iter()
            .position(|o| {
                matches!(o, Choice::Play { actor: Some(m), target: Target::Minion(t), .. } if *m == a && *t == weak)
            })
            .expect("rush weak");
        let i_strong = req
            .options
            .iter()
            .position(|o| {
                matches!(o, Choice::Play { actor: Some(m), target: Target::Minion(t), .. } if *m == a && *t == strong)
            })
            .expect("rush strong");
        let mut logits = vec![0.0f32; req.options.len()];
        // Put weak and strong inside top MAX_CANDIDATES; give one rush lowest
        // prior so it lands in overflow and gets capped.
        logits[i_weak] = 1.0;
        logits[i_strong] = 0.9;
        let overflow_i = req
            .options
            .iter()
            .enumerate()
            .find(|&(i, o)| {
                i != i_weak && i != i_strong && profile::rush(&e, SeatId(0), o).is_some()
            })
            .map(|(i, _)| i)
            .expect("overflow rush");
        logits[overflow_i] = -0.5;
        let cfg = SearchCfg {
            net: &net,
            temperature: 1.0,
            nudges: Nudges::default(),
            chores: true,
            rollouts: 16,
            parallel: true,
            viewer_h: &[],
            dv_scale: 0.0,
        };
        let mut rng = Rng::new(7);
        adjust_logits(&e, &req, None, &mut logits, &cfg, &mut rng);
        assert!(
            logits[i_weak] > logits[i_strong] + 1.0,
            "expected winning rush ({:.2}) >> losing rush ({:.2})",
            logits[i_weak],
            logits[i_strong]
        );
        assert!(
            logits[overflow_i] <= logits[i_strong] + 1e-5,
            "overflow rush ({:.2}) must not exceed worst searched ({:.2})",
            logits[overflow_i],
            logits[i_strong]
        );
    }

    #[test]
    fn search_intercepts_rush_on_fragile_minion_with_strong_blocker() {
        let net = Arc::new(crate::tests::uniform_net());
        let mut e = Engine::bare(2);
        // Seat 0 rushes seat 1's 0-blood vampire with a 1-blood rusher;
        // seat 1's unlocked Theo Bell (strength 2, 6 blood) torporizes it.
        let rusher = e.add_minion(SeatId(0), find_card("Donny Kowalczyk"), 1, false);
        let fragile = e.add_minion(SeatId(1), find_card("Madison"), 0, false);
        let guard = e.add_minion(SeatId(1), find_card("Theo Bell"), 6, false);
        e.state.minions[fragile.index()].locked = true;
        let rush = find_library("Bum's Rush");
        e.state.seats[0].hand.push(rush);
        let Step::Decision(req0) = e.run() else {
            panic!("expected minion phase");
        };
        let play = req0
            .options
            .iter()
            .position(|o| {
                matches!(o, Choice::Play { actor: Some(m), target: Target::Minion(t), .. } if *m == rusher && *t == fragile)
            })
            .expect("play Bum's Rush on fragile");
        e.choose(play);
        let Step::Decision(req1) = e.run() else {
            panic!("expected ActionBlock");
        };
        assert_eq!(req1.window, WindowLabel::ActionBlock);
        assert_eq!(req1.seat, SeatId(1));
        let i_block = req1
            .options
            .iter()
            .position(|o| *o == Choice::DeclareBlock { minion: guard })
            .expect("guard can block");
        let i_pass = req1
            .options
            .iter()
            .position(|o| *o == Choice::Pass)
            .expect("can pass");
        let mut logits = vec![0.0f32; req1.options.len()];
        let cfg = SearchCfg {
            net: &net,
            temperature: 1.0,
            nudges: Nudges::default(),
            chores: true,
            rollouts: 16,
            parallel: true,
            viewer_h: &[],
            dv_scale: 0.0,
        };
        let mut rng = Rng::new(11);
        adjust_logits(&e, &req1, None, &mut logits, &cfg, &mut rng);
        assert!(
            logits[i_block] > logits[i_pass] + 2.0,
            "guard intercept ({:.2}) must strongly beat letting fragile take rush ({:.2})",
            logits[i_block],
            logits[i_pass]
        );
    }

    #[test]
    fn determinizer_subtracts_seen_copies_and_samples_without_replacement() {
        let p = prior();
        let unique_card = find_library("Heart of Nizchetus");
        assert_eq!(p.typical_copies[unique_card as usize], 1);
        let mut rng = Rng::new(123);
        let pool = build_opp_pool(10, &[(unique_card, 1)], &["dom"], p, &mut rng);
        assert_eq!(pool.len(), 10);
        assert!(
            !pool.contains(&unique_card),
            "already-seen unique card must not be re-sampled into hidden zones"
        );
        // Depleted staple (all typical copies in ash) is not over-sampled.
        let ig = find_library("Immortal Grapple");
        let cap = p.typical_copies[ig as usize];
        let mut rng2 = Rng::new(456);
        let pool2 = build_opp_pool(12, &[(ig, cap)], &["pot"], p, &mut rng2);
        assert_eq!(pool2.len(), 12);
        assert!(
            !pool2.contains(&ig),
            "fully depleted card ({cap} seen) must not be re-sampled"
        );
    }

    #[test]
    fn search_dv_is_legal_view_invariant_and_parallel_matches_serial() {
        let d = 4;
        let shapes: [(&str, &[usize]); 24] = [
            ("tok_f.weight", &[d, zvtes_env::obs::TOK_F]),
            ("tok_f.bias", &[d]),
            ("opt_f.weight", &[d, zvtes_env::obs::OPT_F]),
            ("opt_f.bias", &[d]),
            ("norm.weight", &[d]),
            ("norm.bias", &[d]),
            ("score.0.weight", &[d, 2 * d]),
            ("score.0.bias", &[d]),
            ("score.2.weight", &[1, d]),
            ("score.2.bias", &[1]),
            ("value.0.weight", &[d, 2 * d]),
            ("value.0.bias", &[d]),
            ("value.2.weight", &[1, d]),
            ("value.2.bias", &[1]),
            ("seat_return_head.weight", &[12, d]),
            ("seat_return_head.bias", &[12]),
            ("seat_draw_head.weight", &[1, 2 * d]),
            ("seat_draw_head.bias", &[1]),
            ("opt_ptr.0.weight", &[d, d]),
            ("opt_ptr.1.weight", &[d, d]),
            ("opt_ptr.2.weight", &[d, d]),
            ("tok_ptr.weight", &[d, d]),
            ("opt_kind.weight", &[1, d]),
            ("token_type.weight", &[1, d]),
        ];
        let mut header =
            format!("zvp 1\nd {d}\nlayers 0\nheads 1\nobs 7\ntensor vocab.weight 0 {d}\n");
        let mut n = 0;
        for (name, shape) in shapes {
            let dims: Vec<String> = shape.iter().map(|x| x.to_string()).collect();
            header += &format!("tensor {name} {}\n", dims.join(" "));
            n += shape.iter().product::<usize>();
        }
        let mut bytes = header.into_bytes();
        bytes.push(b'\n');
        // Deterministic non-zero weights so public_value varies with state.
        for i in 0..n {
            let v = ((i % 13) as f32 - 6.0) * 0.05;
            bytes.extend_from_slice(&v.to_le_bytes());
        }
        let net = Arc::new(Net::load(&bytes).expect("v7 net with public value"));
        assert!(net.has_public_value());

        let make = |seed: u64, opp_card: u16| {
            let mut e = Engine::bare_seeded(seed, 3);
            let _a = e.add_minion(SeatId(0), find_card("Theo Bell"), 6, false);
            let _b = e.add_minion(SeatId(1), find_card("Madison"), 2, false);
            let _c = e.add_minion(SeatId(2), find_card("Stanislava"), 11, false);
            let rush = find_library("Bum's Rush");
            e.state.seats[0].hand.push(rush);
            e.state.seats[1].hand.push(opp_card);
            e.state.seats[2].hand.push(opp_card);
            e
        };
        let mut e1 = make(1, find_library("Immortal Grapple"));
        let mut e2 = make(9999, find_library("Majesty"));
        let Step::Decision(req1) = e1.run() else {
            panic!("expected decision");
        };
        let Step::Decision(req2) = e2.run() else {
            panic!("expected decision");
        };
        assert_eq!(req1.options, req2.options);

        let mut l1 = vec![0.0f32; req1.options.len()];
        let mut l2 = vec![0.0f32; req2.options.len()];
        let mut l3 = vec![0.0f32; req1.options.len()];
        let mut r1 = Rng::new(42);
        let mut r2 = Rng::new(42);
        let mut r3 = Rng::new(42);
        let cfg_s = SearchCfg {
            net: &net,
            temperature: 1.0,
            nudges: Nudges::default(),
            chores: true,
            rollouts: 6,
            parallel: false,
            viewer_h: &[],
            dv_scale: 10.0,
        };
        let cfg_p = SearchCfg {
            parallel: true,
            ..cfg_s
        };
        adjust_logits(&e1, &req1, None, &mut l1, &cfg_s, &mut r1);
        adjust_logits(&e2, &req2, None, &mut l2, &cfg_s, &mut r2);
        adjust_logits(&e1, &req1, None, &mut l3, &cfg_p, &mut r3);
        assert_eq!(l1, l2, "B5 ΔV must depend only on legal_view(viewer)");
        assert_eq!(l1, l3, "B5 ΔV parallel and serial must match bit-for-bit");
        assert!(
            l1.iter().any(|&v| v != 0.0),
            "B5 ΔV produced non-zero delta"
        );
    }

    #[test]
    fn search_evaluates_pass_on_undirected_action_block() {
        let net = Arc::new(crate::tests::uniform_net());
        let mut e = Engine::bare(2);
        // Seat 0 calls Kine Resources Contested (undirected political action)
        // with Arika (Inner Circle, 4 votes) while seat 1 has 2 pool and an
        // untitled blocker: passing lets KRC pass and oust/drain seat 1.
        let arika = e.add_minion(SeatId(0), find_card("Arika"), 11, false);
        let blocker = e.add_minion(SeatId(1), find_card("Theo Bell"), 6, false);
        e.state.seats[1].pool = 2;
        let krc = find_library("Kine Resources Contested");
        e.state.seats[0].hand.push(krc);
        let Step::Decision(req0) = e.run() else {
            panic!("expected minion phase");
        };
        let play = req0
            .options
            .iter()
            .position(|o| matches!(o, Choice::Play { actor: Some(m), .. } if *m == arika))
            .expect("play KRC");
        e.choose(play);
        let Step::Decision(req1) = e.run() else {
            panic!("expected ActionBlock");
        };
        assert_eq!(req1.window, WindowLabel::ActionBlock);
        assert_eq!(req1.seat, SeatId(1));
        assert_eq!(e.action().expect("action").directed_seat(&e.state), None);
        let i_block = req1
            .options
            .iter()
            .position(|o| *o == Choice::DeclareBlock { minion: blocker })
            .expect("blocker offered");
        let i_pass = req1
            .options
            .iter()
            .position(|o| *o == Choice::Pass)
            .expect("pass offered");
        let mut logits = vec![0.0f32; req1.options.len()];
        let cfg = SearchCfg {
            net: &net,
            temperature: 1.0,
            nudges: Nudges::default(),
            chores: true,
            rollouts: 16,
            parallel: false,
            viewer_h: &[],
            dv_scale: 0.0,
        };
        let mut rng = Rng::new(19);
        adjust_logits(&e, &req1, None, &mut logits, &cfg, &mut rng);
        assert!(
            logits[i_pass] < -0.1,
            "undirected KRC Pass must be rolled out and penalized (got {:.3}, block {:.3})",
            logits[i_pass],
            logits[i_block]
        );
    }
}
