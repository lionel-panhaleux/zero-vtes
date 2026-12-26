//! The trained policy's inference (docs/online-plan.md "The bots"): the forward
//! pass of `train/model.py`'s `Policy`, written by hand for one decision —
//! no padding, no batch — and an [`Agent`] sampling from it. The network is
//! small and fixed in form (embeddings, pre-norm transformer layers with a
//! ReLU feed-forward, GELU heads, pointer-scored options), so this costs no
//! dependency and runs wherever the engine does; the price is keeping it in
//! step with `train/model.py` (`train/tests/test_export.py` compares the
//! two on real observations).
//!
//! Weights come as a `.zvp` file (`python -m train.export`): a text header
//! — `zvp 1`, `d`, `layers`, `heads`, `obs <7|8>`, optionally
//! `coalition_politics 1` (`B4`), one `vocab <key>` line per vocabulary row,
//! one `tensor <name> <dims…>` line per tensor — a blank line, then the
//! tensors' f32 values, little-endian, in header order. The vocabulary is
//! re-keyed on load (as `remap_vocab` does): a checkpoint trained on an older
//! pool still plays, its unknown cards as zero rows.

pub mod chores;
mod gemm;
mod net;
pub mod profiles;
pub mod search;
mod zvp;

pub use net::{Net, Workspace};

use zvtes::agent::Agent;
use zvtes::cards::Stat;
use zvtes::decision::{ActionKind, Choice, DecisionRequest, WindowLabel};
use zvtes::game::Engine;
use zvtes::ids::SeatId;
use zvtes::rng::Rng;
use zvtes_env::obs;
use zvtes_env::politics;

/// `o` is a rulebook bleed by a minion that bleeds for 0 before any
/// action modifier: its base bleed (an ally's printed one: Aggressive
/// Corpse) and the cards it bears. An action card's bleed is not one.
pub fn empty_bleed(e: &Engine, o: &Choice) -> bool {
    let st = &e.state;
    matches!(*o, Choice::TakeAction { minion, action: ActionKind::Bleed, .. }
        if st.base_bleed(minion) as i32 + st.bearer_mod(minion, Stat::Bleed, ActionKind::Bleed) <= 0)
}

/// `o` is a transfer onto a copy of a unique vampire `seat` already has
/// in play: it is not offered out while that copy stays (no voluntary
/// self-contest, `zvtes::influence`), the pool on it stuck.
pub fn stuck_transfer(e: &Engine, seat: SeatId, o: &Choice) -> bool {
    let Choice::Transfer { slot } = *o else {
        return false;
    };
    let card = e.state.seats[seat.index()].uncontrolled[slot as usize].card;
    card != zvtes::state::CREATED
        && zvtes::crypt::CRYPT[card as usize].name != "Anarch Convert"
        && e.state.controls_copy(seat, card)
}

/// `o` moves a nightmare counter (Week of Nightmares): onto a minion of
/// `seat`'s? `None` when it moves none.
pub fn own_nightmare(e: &Engine, seat: SeatId, o: &Choice) -> Option<bool> {
    let Choice::UseAbility {
        source: zvtes::cards::AbilitySource::Card(c),
        ability,
        target: zvtes::cards::Target::Minion(t),
        ..
    } = *o
    else {
        return None;
    };
    let def = zvtes::cards::lookup(e.state.cards[c.index()].card)?;
    def.abilities
        .get(ability as usize)?
        .effects
        .iter()
        .any(|f| matches!(f, zvtes::cards::Effect::CounterToTarget(_)))
        .then(|| e.state.minions[t.index()].owner == seat)
}

/// `req` is a seat's influence phase with a crypt draw still offered (4
/// transfers left) and 5 pool or more: passing it leaves them unused.
pub fn idle_influence(e: &Engine, req: &DecisionRequest) -> bool {
    req.window == WindowLabel::InfluenceTransfers
        && e.state.seats[req.seat.index()].pool >= 5
        && req.options.contains(&Choice::DrawCrypt)
}

/// A choice's kind: its `Choice` variant's name, as the missed-opportunity
/// map prints it (`humanset --map`, DESIGN §11.2).
pub fn choice_kind(c: &Choice) -> String {
    let debug = format!("{c:?}");
    debug
        .split(['(', ' ', '{'])
        .next()
        .unwrap_or_default()
        .to_string()
}

/// Choices masked for a network (withdrawals). `None` when none is offered.
pub fn untrained(req: &DecisionRequest) -> Option<Vec<bool>> {
    let mask: Vec<bool> = req
        .options
        .iter()
        .map(|o| !matches!(o, Choice::WithdrawFromGame))
        .collect();
    mask.contains(&false).then_some(mask)
}

/// The options a network seat may take in a block window (owner,
/// 2026-10-15: "mask in the bot layer, train and serve"): the engine
/// offers every legal attempt (rules-qa 73.8); a network never makes an
/// unreachable one (`Engine::block_can_reach_known`), and a window of futile
/// attempts only leaves its pass. `None` when no futile attempt is
/// offered. The outermost mask, in training (`crates/py`) and on the server.
pub fn reachable_blocks(e: &Engine, req: &DecisionRequest) -> Option<Vec<bool>> {
    if req.window != WindowLabel::ActionBlock {
        return None;
    }
    let mask: Vec<bool> = req
        .options
        .iter()
        .map(|o| match *o {
            Choice::DeclareBlock { minion } => e.block_can_reach_known(req.seat, minion),
            _ => true,
        })
        .collect();
    mask.contains(&false).then_some(mask)
}

/// Two masks (`None`: no opinion) as one: the options both leave, or the
/// first's alone when they would leave none.
pub fn combine(a: Option<Vec<bool>>, b: Option<Vec<bool>>) -> Option<Vec<bool>> {
    match (a, b) {
        (Some(a), Some(b)) if a.iter().zip(&b).any(|(x, y)| *x && *y) => {
            Some(a.iter().zip(&b).map(|(x, y)| *x && *y).collect())
        }
        (Some(a), _) => Some(a),
        (None, b) => b,
    }
}

/// `req` is a seat's own discard phase with a card to cycle.
pub fn cycling(e: &Engine, req: &DecisionRequest) -> bool {
    req.window == WindowLabel::DiscardPhase
        && e.state.active == req.seat
        && req.options.iter().any(|o| matches!(o, Choice::Discard(_)))
}

/// Policy-layer filtering parameters shared across serving, training,
/// replay, and evaluation.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct FilterConfig {
    pub politics: bool,
    pub coalition_politics: bool,
    pub chores: bool,
    pub habits: Option<zvtes_env::habits::Set>,
}

/// Outcome of `filter_decision` before running the network.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum DecisionFilter {
    /// Deterministic rule override (habit or politics terms) or single
    /// remaining unmasked option; callers skip `forward` and take this index.
    Forced(usize),
    /// Multiple options remain (`None`: all legal; `Some(m)`: >= 2 allowed).
    Mask(Option<Vec<bool>>),
}

impl DecisionFilter {
    /// Boolean allow mask of length `n_options` (`None` when all options stay
    /// legal, one-hot when `Forced`).
    pub fn into_mask(self, n_options: usize) -> Option<Vec<bool>> {
        match self {
            DecisionFilter::Forced(i) => {
                let mut m = vec![false; n_options];
                if let Some(slot) = m.get_mut(i) {
                    *slot = true;
                }
                Some(m)
            }
            DecisionFilter::Mask(m) => m,
        }
    }
}

fn raw_mask(e: &Engine, req: &DecisionRequest, cfg: FilterConfig) -> Option<Vec<bool>> {
    let pol = cfg
        .politics
        .then(|| {
            if cfg.coalition_politics {
                politics::coalition_mask(e, req)
            } else {
                politics::mask(e, req)
            }
        })
        .flatten();
    let hab = cfg
        .habits
        .and_then(|set| zvtes_env::habits::mask(e, req, set));
    let ch = cfg.chores.then(|| chores::mask(e, req)).flatten();
    combine(
        combine(reachable_blocks(e, req), untrained(req)),
        combine(combine(pol, hab), ch),
    )
}

/// Single policy-layer decision filter shared by `NetAgent`, `Game::advance`,
/// `replay_decisions`, `play`, and `strength`.
pub fn filter_decision(e: &Engine, req: &DecisionRequest, cfg: FilterConfig) -> DecisionFilter {
    if let Some(i) = cfg
        .habits
        .and_then(|set| zvtes_env::habits::choice(e, req, set))
    {
        return DecisionFilter::Forced(i);
    }
    if cfg.politics {
        let terms = if cfg.coalition_politics {
            politics::coalition_terms_choice(e, req)
        } else {
            politics::terms_choice(e, req)
        };
        if let Some(i) = terms {
            return DecisionFilter::Forced(i);
        }
    }
    let mask = raw_mask(e, req, cfg);
    if let Some(m) = &mask {
        let mut allowed = m.iter().enumerate().filter_map(|(i, &ok)| ok.then_some(i));
        if let (Some(only), None) = (allowed.next(), allowed.next()) {
            return DecisionFilter::Forced(only);
        }
    }
    DecisionFilter::Mask(mask)
}

/// The policy as a player: samples an option from the network's
/// distribution, as training does (`train/ppo.py` `act`), sharpened by a
/// temperature under 1 (`temperature`: the human-play bot).
#[derive(Clone)]
pub struct NetAgent {
    net: std::sync::Arc<Net>,
    rng: Rng,
    temperature: f32,
    chores: bool,
    combat_search: usize,
    search_parallel: bool,
    search_dv: f32,
}

impl NetAgent {
    pub fn new(net: std::sync::Arc<Net>, seed: u64) -> NetAgent {
        NetAgent {
            net,
            rng: Rng::new(seed),
            temperature: 1.0,
            chores: true,
            combat_search: 0,
            search_parallel: true,
            search_dv: 0.0,
        }
    }

    /// Determinized combat micro-search rollouts per candidate (`B5`; 0 = off).
    pub fn combat_search(mut self, rollouts: usize) -> NetAgent {
        self.combat_search = rollouts;
        self
    }

    /// Opt-in `B5` leaf scoring scale for exported public value `ΔV`
    /// (`0.0` = flat heuristic; `> 0.0` = `ΔV * scale` when the `.zvp` carries
    /// `seat_return_head` + `seat_draw_head`).
    pub fn search_dv(mut self, scale: f32) -> NetAgent {
        self.search_dv = scale;
        self
    }

    /// Run `combat_search` rollouts across worker threads (default `true`;
    /// disable inside outer multi-threaded evaluation loops).
    pub fn search_parallel(mut self, on: bool) -> NetAgent {
        self.search_parallel = on;
        self
    }

    /// The logits divided by `t` before sampling: 1 samples as training
    /// does, under 1 picks the network's favourites more often.
    pub fn temperature(mut self, t: f32) -> NetAgent {
        assert!(t > 0.0, "a positive temperature");
        self.temperature = t;
        self
    }

    /// Whether the chores are never declined (`chores`; on by default, as
    /// in training).
    pub fn chores(mut self, on: bool) -> NetAgent {
        self.chores = on;
        self
    }
}

impl Agent for NetAgent {
    fn decide(&mut self, engine: &Engine, req: &DecisionRequest) -> usize {
        let mask = match filter_decision(
            engine,
            req,
            FilterConfig {
                politics: true,
                coalition_politics: self.net.coalition_politics,
                chores: self.chores,
                habits: None,
            },
        ) {
            DecisionFilter::Forced(i) => return i,
            DecisionFilter::Mask(m) => m,
        };
        let sample = |logits: &[f32], rng: &mut Rng| -> usize {
            let allowed = |i: usize| mask.as_ref().is_none_or(|m| m[i]);
            let max = (0..logits.len())
                .filter(|&i| allowed(i))
                .map(|i| logits[i] / self.temperature)
                .fold(f32::MIN, f32::max);
            let total: f64 = (0..logits.len())
                .filter(|&i| allowed(i))
                .map(|i| ((logits[i] / self.temperature - max) as f64).exp())
                .sum();
            // A uniform draw in [0, total), from 53 random bits.
            let mut u = ((rng.next_u64() >> 11) as f64 / (1u64 << 53) as f64) * total;
            for (i, &l) in logits.iter().enumerate() {
                if !allowed(i) {
                    continue;
                }
                let w = ((l / self.temperature - max) as f64).exp();
                if u < w {
                    return i;
                }
                u -= w;
            }
            (0..logits.len()).rev().find(|&i| allowed(i)).unwrap_or(0)
        };
        let encoded = obs::encode(engine, req, self.net.version);
        if self.combat_search > 0 {
            let (mut logits, _) = self.net.forward(&encoded);
            let cfg = search::SearchCfg {
                net: &self.net,
                temperature: self.temperature,
                chores: self.chores,
                rollouts: self.combat_search,
                parallel: self.search_parallel,
                dv_scale: self.search_dv,
            };
            search::adjust_logits(
                engine,
                req,
                mask.as_deref(),
                &mut logits,
                &cfg,
                &mut self.rng,
            );
            sample(&logits, &mut self.rng)
        } else {
            self.net
                .with_forward(&encoded, |logits, _| sample(logits, &mut self.rng))
        }
    }

    fn fork(&self) -> Box<dyn Agent> {
        Box::new(self.clone())
    }
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;
    use zvtes::decks::Deck;
    use zvtes::game::Step;
    use zvtes::ids::MinionId;

    /// A network of zeros (no layer): every option scores alike, so the
    /// agent draws uniformly among those its masks leave.
    pub(crate) fn uniform_net() -> Net {
        let d = 4;
        let shapes: [(&str, &[usize]); 20] = [
            ("tok_f.weight", &[d, obs::TOK_F]),
            ("tok_f.bias", &[d]),
            ("opt_f.weight", &[d, obs::OPT_F]),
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
        bytes.resize(bytes.len() + 4 * n, 0);
        Net::load(&bytes).expect("a zero network")
    }

    /// Owner, 2026-10-15 ("mask in the bot layer, train and serve"): on
    /// random games of the E25 engine, which offers futile block attempts,
    /// the network agent never makes one, and a window of futile attempts
    /// only is passed.
    #[test]
    fn the_network_agent_never_attempts_a_futile_block() {
        let net = std::sync::Arc::new(uniform_net());
        let (mut offered, mut only) = (0, 0);
        for seed in 0..12u64 {
            let decks: Vec<Deck> = (0..4)
                .map(|s| Deck::precon(((seed * 3 + s * 5) % 14) as usize))
                .collect();
            let mut e = Engine::with_decks(seed, &decks);
            e.time_limit = 40;
            let mut agents: Vec<NetAgent> = (0..4)
                .map(|s| NetAgent::new(net.clone(), seed * 10 + s))
                .collect();
            while let Step::Decision(req) = e.run() {
                let i = agents[req.seat.index()].decide(&e, &req);
                let futile = |o: &Choice| matches!(*o, Choice::DeclareBlock { minion } if !e.block_can_reach_known(req.seat, minion));
                if req.options.iter().any(futile) {
                    offered += 1;
                    assert!(
                        !futile(&req.options[i]),
                        "seed {seed}: a futile attempt taken"
                    );
                }
                if e.futile_blocks(&req) {
                    only += 1;
                    assert_eq!(
                        req.options[i],
                        Choice::Pass,
                        "seed {seed}: a futile window not passed"
                    );
                }
                e.choose(i);
                if e.decisions > 20_000 {
                    break;
                }
            }
        }
        assert!(offered > 0 && only > 0, "the games met no futile attempt");
    }

    #[test]
    fn reachable_blocks_masks_unplayable_organized_resistance() {
        use zvtes::decision::ActionKind;
        use zvtes::state::{find_card, find_library};
        for baron_present in [false, true] {
            let mut e = Engine::bare(2);
            let a = e.add_minion(
                SeatId(0),
                find_card("Aaradhya, The Callous Tyrant"),
                4,
                false,
            );
            e.add_minion(SeatId(0), find_card("De Sade"), 4, false);
            let b = e.add_minion(SeatId(1), find_card("\"Coach\" Tyrone Soros"), 4, false);
            if baron_present {
                let baron = e.add_minion(SeatId(1), find_card("Benedito, a Lanterna"), 4, false);
                e.state.minions[baron.index()].locked = true;
            }
            e.state.seats[1]
                .hand
                .push(find_library("Organized Resistance"));
            e.state.seats[1].library.push(find_library("Blood Doll"));
            let hunt = Choice::TakeAction {
                minion: a,
                action: ActionKind::Hunt,
                target: None,
            };
            let req = loop {
                let Step::Decision(req) = e.run() else {
                    panic!("ended early");
                };
                if req.window == zvtes::decision::WindowLabel::ActionBlock && req.seat == SeatId(1)
                {
                    break req;
                }
                let pick = req
                    .options
                    .iter()
                    .position(|o| *o == hunt)
                    .or_else(|| req.options.iter().position(|o| *o == Choice::Pass))
                    .unwrap_or(0);
                e.choose(pick);
            };
            let bi = req
                .options
                .iter()
                .position(|o| *o == Choice::DeclareBlock { minion: b })
                .expect("DeclareBlock offered");
            let m = filter_decision(
                &e,
                &req,
                FilterConfig {
                    politics: true,
                    coalition_politics: true,
                    chores: true,
                    habits: None,
                },
            )
            .into_mask(req.options.len());
            let allowed = m.as_ref().is_none_or(|mk| mk[bi]);
            assert_eq!(allowed, baron_present, "baron={baron_present}");
        }
    }

    #[test]
    fn reachable_blocks_masks_speculative_third_party_stealth_strip() {
        use zvtes::decision::ActionKind;
        use zvtes::state::{find_card, find_library};
        let mut e = Engine::bare(3);
        let a = e.add_minion(
            SeatId(0),
            find_card("Aaradhya, The Callous Tyrant"),
            4,
            false,
        );
        e.add_minion(SeatId(0), find_card("De Sade"), 4, false);
        let b = e.add_minion(SeatId(1), find_card("Larissa Moreira"), 4, false);
        // Third party with ready Ravnos [obf][pre] vampire and hidden card.
        e.add_minion(SeatId(2), find_card("Doc Martina"), 4, false);
        e.state.seats[2].hand.push(find_library("Blood Doll"));
        let hunt = Choice::TakeAction {
            minion: a,
            action: ActionKind::Hunt,
            target: None,
        };
        let req = loop {
            let Step::Decision(req) = e.run() else {
                panic!("ended early");
            };
            if req.window == zvtes::decision::WindowLabel::ActionBlock && req.seat == SeatId(1) {
                break req;
            }
            let pick = req
                .options
                .iter()
                .position(|o| *o == hunt)
                .or_else(|| req.options.iter().position(|o| *o == Choice::Pass))
                .unwrap_or(0);
            e.choose(pick);
        };
        let bi = req
            .options
            .iter()
            .position(|o| *o == Choice::DeclareBlock { minion: b })
            .expect("DeclareBlock offered");
        assert!(e.block_can_reach(SeatId(1), b));
        assert!(!e.block_can_reach_known(SeatId(1), b));
        let m = reachable_blocks(&e, &req).expect("speculative block masked");
        assert!(!m[bi], "speculative third-party hidden-hand block masked");
    }

    /// `rush` names the options entering combat with their target: on
    /// random games of precons with rush cards (Nosferatu, Banu Haqim,
    /// Brujah, Gangrel), each rush declared is followed, before its action
    /// ends, by a combat of the acting minion with the target or a blocker.
    #[test]
    fn a_rush_is_an_action_entering_combat_with_its_target() {
        use zvtes::combat::CombatNote;
        use zvtes::notes::Note;
        let net = std::sync::Arc::new(uniform_net());
        let next = std::sync::atomic::AtomicU64::new(0);
        let threads = std::thread::available_parallelism().map_or(4, |n| n.get());
        let parts: Vec<(u32, u32)> = std::thread::scope(|s| {
            let handles: Vec<_> = (0..threads)
                .map(|_| {
                    let net = net.clone();
                    let next = &next;
                    s.spawn(move || {
                        let (mut rushes, mut with_target) = (0u32, 0u32);
                        loop {
                            let seed = next.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
                            if seed >= 200 {
                                break;
                            }
                            let decks: Vec<Deck> = [3, 7, 8, 9].map(Deck::precon).to_vec();
                            let mut e = Engine::with_decks(seed, &decks);
                            e.time_limit = 40;
                            e.notes = Some(Vec::new());
                            let mut agents: Vec<NetAgent> = (0..4)
                                .map(|s| NetAgent::new(net.clone(), seed * 10 + s))
                                .collect();
                            // Open rush: (turn, acting), target, fought.
                            let mut open: Option<((u32, MinionId), MinionId, Option<MinionId>)> =
                                None;
                            loop {
                                let step = e.run();
                                for n in e.take_notes().unwrap_or_default() {
                                    if let (
                                        Some((k, _, seen)),
                                        Note::Combat(CombatNote::Begins { minions }),
                                    ) = (&mut open, n)
                                    {
                                        if minions.contains(&k.1) {
                                            *seen = minions.into_iter().find(|&m| m != k.1);
                                        }
                                    }
                                }
                                let Step::Decision(req) = step else { break };
                                let key = e.action().map(|a| (e.state.turn, a.acting));
                                // As-played window precedes action
                                // (rules-qa 96.4): not its end.
                                let before_action =
                                    req.window == WindowLabel::CardAsPlayed && key.is_none();
                                if !before_action && open.is_some_and(|(k, _, _)| key != Some(k)) {
                                    let (k, t, seen) = open.take().unwrap();
                                    assert!(
                                        seen.is_some(),
                                        "seed {seed}: the rush of {k:?} on {t:?} fought no one"
                                    );
                                    with_target += (seen == Some(t)) as u32;
                                }
                                let i = agents[req.seat.index()].decide(&e, &req);
                                if let Some(t) = zvtes::profile::rush(&e, req.seat, &req.options[i])
                                {
                                    let actor = match req.options[i] {
                                        Choice::Play { actor, .. }
                                        | Choice::UseAbility { actor, .. } => actor,
                                        Choice::TakeAction { minion, .. } => Some(minion),
                                        _ => None,
                                    };
                                    rushes += 1;
                                    open = Some((
                                        (e.state.turn, actor.expect("an acting minion")),
                                        t,
                                        None,
                                    ));
                                }
                                e.choose(i);
                                if e.decisions > 20_000 {
                                    break;
                                }
                            }
                        }
                        (rushes, with_target)
                    })
                })
                .collect();
            handles.into_iter().map(|h| h.join().unwrap()).collect()
        });
        let rushes: u32 = parts.iter().map(|p| p.0).sum();
        let with_target: u32 = parts.iter().map(|p| p.1).sum();
        assert!(
            rushes >= 20 && with_target > 0,
            "{rushes} rushes, {with_target} on their target"
        );
    }

    #[test]
    fn untrained_masks_withdraw_from_game() {
        let req = DecisionRequest::new(
            SeatId(0),
            WindowLabel::InfluenceTransfers,
            vec![
                Choice::Pass,
                Choice::FollowPath {
                    minion: MinionId(0),
                    path: 0,
                },
                Choice::WithdrawFromGame,
            ],
        );
        assert_eq!(untrained(&req), Some(vec![true, true, false]));
    }

    #[test]
    fn zvp_headers_round_trip_and_reject_retired_versions_or_nudges() {
        let base = uniform_net();
        assert!(!base.coalition_politics);
        let d = 4;
        let shapes: [(&str, &[usize]); 20] = [
            ("tok_f.weight", &[d, obs::TOK_F]),
            ("tok_f.bias", &[d]),
            ("opt_f.weight", &[d, obs::OPT_F]),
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
            ("opt_ptr.0.weight", &[d, d]),
            ("opt_ptr.1.weight", &[d, d]),
            ("opt_ptr.2.weight", &[d, d]),
            ("tok_ptr.weight", &[d, d]),
            ("opt_kind.weight", &[1, d]),
            ("token_type.weight", &[1, d]),
        ];
        let build = |extra: &str| {
            let mut header =
                format!("zvp 1\nd {d}\nlayers 0\nheads 1\n{extra}tensor vocab.weight 0 {d}\n");
            let mut n = 0;
            for (name, shape) in shapes {
                let dims: Vec<String> = shape.iter().map(|x| x.to_string()).collect();
                header += &format!("tensor {name} {}\n", dims.join(" "));
                n += shape.iter().product::<usize>();
            }
            let mut bytes = header.into_bytes();
            bytes.push(b'\n');
            bytes.resize(bytes.len() + 4 * n, 0);
            bytes
        };
        let loaded = Net::load(&build("obs 8\ncoalition_politics 1\nnudges 0\n"))
            .expect("v8 coalition_politics zvp with nudges 0");
        assert!(loaded.coalition_politics);
        assert_eq!(loaded.version, obs::Version::V8);
        assert!(Net::load(&build("obs 6\n")).is_err(), "V6 retired");
        assert!(
            Net::load(&build("obs 9\n")).is_err(),
            "V9 collapsed into V8"
        );
        assert!(
            Net::load(&build("obs 7\nnudges 1\n")).is_err(),
            "non-zero nudges retired"
        );
    }

    #[test]
    fn net_agent_passes_business_pressure_when_decided_or_one_pool() {
        use zvtes::state::{find_card, find_library};
        let mut e = Engine::bare(4);
        let modius = e.add_minion(SeatId(0), find_card("Modius"), 8, false);
        e.add_minion(SeatId(0), find_card("Aunt Linda"), 4, false);
        e.add_minion(SeatId(1), find_card("Alonso Petrodon"), 10, false);
        e.add_minion(SeatId(2), find_card("Ayse Dhanial"), 4, false);
        e.add_minion(SeatId(3), find_card("Madison"), 6, false);
        let ps = find_library("Political Stranglehold");
        let bp = find_library("Business Pressure");
        e.state.seats[0].hand.extend([ps, bp]);
        e.state.seats[0].library.extend([ps; 7]);
        let mut played_bp = false;
        let pools_before: Vec<i32> = e.state.seats.iter().map(|s| s.pool).collect();
        let net = std::sync::Arc::new(uniform_net());
        let mut agents: Vec<NetAgent> = (0..4)
            .map(|s| NetAgent::new(net.clone(), 42 + s).temperature(0.5))
            .collect();
        loop {
            let req = match e.run() {
                Step::Over(_) => break,
                Step::Decision(r) => r,
            };
            if req.window == WindowLabel::MinionPhase && req.seat == SeatId(0) {
                if let Some(p) = req.options.iter().position(|c| {
                    matches!(c, Choice::Play { card, actor: Some(m), .. }
                        if *m == modius && e.playable_card(SeatId(0), *card) == ps)
                }) {
                    e.choose(p);
                    continue;
                }
                break;
            }
            if req.window == WindowLabel::ReferendumPolling {
                if e.referendum().is_some_and(|r| r.pressure.is_some()) {
                    let pick = agents[req.seat.index()].decide(&e, &req);
                    assert_eq!(
                        req.options[pick],
                        Choice::Pass,
                        "NetAgent must pass on already-passing Business Pressure (seat {:?})",
                        req.seat
                    );
                    e.choose(pick);
                    continue;
                }
                if req.seat == SeatId(0) && !played_bp {
                    if let Some(v) = req
                        .options
                        .iter()
                        .position(|c| matches!(c, Choice::CastVotes { favor: true, .. }))
                    {
                        e.choose(v);
                        continue;
                    }
                    if let Some(p) = req.options.iter().position(|c| {
                        matches!(c, Choice::Play { card, mode: 1, .. }
                            if e.playable_card(SeatId(0), *card) == bp)
                    }) {
                        played_bp = true;
                        e.choose(p);
                        continue;
                    }
                }
            }
            let pass = req
                .options
                .iter()
                .position(|c| *c == Choice::Pass)
                .unwrap_or(0);
            e.choose(pass);
        }
        assert!(played_bp, "reached Business Pressure round");
        assert!(
            e.state.seats.iter().all(|s| !s.ousted),
            "no bot self-ousted"
        );
        // Political Stranglehold grants +3 pool per cap 8+ vampire (Modius,
        // Alonso Petrodon) and zero pool was burned during Business Pressure.
        assert_eq!(e.state.seats[0].pool, pools_before[0] + 3);
        assert_eq!(e.state.seats[1].pool, pools_before[1] + 3);
        assert_eq!(e.state.seats[2].pool, pools_before[2]);
        assert_eq!(e.state.seats[3].pool, pools_before[3]);

        // Also verify NetAgent passes at 1 pool when losing a lethal KRC in
        // Business Pressure (never self-ousts for 0 votes, LSJ 20081105).
        let mut e = Engine::bare(4);
        let modius = e.add_minion(SeatId(0), find_card("Modius"), 8, false);
        e.add_minion(SeatId(0), find_card("Aunt Linda"), 4, false);
        e.add_minion(SeatId(1), find_card("Aunt Linda"), 4, false);
        e.add_minion(SeatId(2), find_card("Ayse Dhanial"), 4, false);
        e.add_minion(SeatId(3), find_card("Madison"), 6, false);
        e.state.seats[1].pool = 1;
        let krc = find_library("Kine Resources Contested");
        e.state.seats[0].hand.extend([krc, bp]);
        e.state.seats[0].library.extend([krc; 7]);
        let mut saw_seat1_pressure = false;
        let mut played_bp = false;
        loop {
            let req = match e.run() {
                Step::Over(_) => break,
                Step::Decision(r) => r,
            };
            if req.window == WindowLabel::MinionPhase && req.seat == SeatId(0) {
                let p = req
                    .options
                    .iter()
                    .position(|c| {
                        matches!(c, Choice::Play { card, actor: Some(m), .. }
                            if *m == modius && e.playable_card(SeatId(0), *card) == krc)
                    })
                    .unwrap();
                e.choose(p);
                continue;
            }
            if req.window == WindowLabel::ReferendumTerms {
                let pick = politics::terms_choice(&e, &req).unwrap_or(0);
                e.choose(pick);
                continue;
            }
            if req.window == WindowLabel::ReferendumPolling {
                if e.referendum().is_some_and(|r| r.pressure.is_some()) {
                    if req.seat == SeatId(1) {
                        let pick = agents[1].decide(&e, &req);
                        assert_eq!(req.options[pick], Choice::Pass);
                        saw_seat1_pressure = true;
                        break;
                    }
                    e.choose(0);
                    continue;
                }
                if req.seat == SeatId(0) && !played_bp {
                    if let Some(v) = req
                        .options
                        .iter()
                        .position(|c| matches!(c, Choice::CastVotes { favor: true, .. }))
                    {
                        e.choose(v);
                        continue;
                    }
                    if let Some(p) = req.options.iter().position(|c| {
                        matches!(c, Choice::Play { card, mode: 1, .. }
                            if e.playable_card(SeatId(0), *card) == bp)
                    }) {
                        played_bp = true;
                        e.choose(p);
                        continue;
                    }
                }
            }
            let pass = req
                .options
                .iter()
                .position(|c| *c == Choice::Pass)
                .unwrap_or(0);
            e.choose(pass);
        }
        assert!(saw_seat1_pressure, "reached Seat 1 at 1 pool in pressure");
    }

    #[test]
    fn linear_batch_matches_scalar_linear() {
        for &(rows, cols, n) in &[(1, 3, 1), (7, 13, 5), (16, 28, 17), (33, 72, 35)] {
            let w: Vec<f32> = (0..rows * cols)
                .map(|i| ((i % 29) as f32 - 14.0) * 0.03)
                .collect();
            let b: Vec<f32> = (0..rows).map(|i| (i as f32 - 3.0) * 0.02).collect();
            let x: Vec<f32> = (0..n * cols)
                .map(|i| ((i % 19) as f32 - 9.0) * 0.05)
                .collect();
            let mut got = vec![0.0f32; n * rows];
            let mut want = vec![0.0f32; n * rows];
            let mut xt = Vec::new();
            let packed = gemm::Packed::new(&w, rows, cols);
            packed.apply_batch(Some(&b), &x, n, &mut got, &mut xt);
            for t in 0..n {
                gemm::linear(
                    &w,
                    Some(&b),
                    &x[t * cols..(t + 1) * cols],
                    &mut want[t * rows..(t + 1) * rows],
                );
            }
            for (g, w) in got.iter().zip(&want) {
                assert!(
                    (g - w).abs() < 1e-5,
                    "({rows},{cols},{n}): linear_batch={g} vs linear={w}"
                );
            }
        }
    }

    #[test]
    fn filter_decision_unifies_untrained_conflict_guard_and_forced_collapse() {
        use zvtes::decision::{Choice, DecisionRequest, WindowLabel};
        use zvtes::ids::SeatId;

        let e = Engine::bare(3);
        let req = DecisionRequest::new(
            SeatId(0),
            WindowLabel::UnlockAbilities,
            vec![Choice::Pass, Choice::WithdrawFromGame],
        );
        let cfg = FilterConfig {
            politics: false,
            coalition_politics: false,
            chores: false,
            habits: None,
        };
        assert_eq!(filter_decision(&e, &req, cfg), DecisionFilter::Forced(0));
        assert_eq!(
            filter_decision(&e, &req, cfg).into_mask(req.options.len()),
            Some(vec![true, false])
        );

        let req3 = DecisionRequest::new(
            SeatId(0),
            WindowLabel::UnlockAbilities,
            vec![Choice::Pass, Choice::BurnEdge, Choice::WithdrawFromGame],
        );
        assert_eq!(
            filter_decision(&e, &req3, cfg),
            DecisionFilter::Mask(Some(vec![true, true, false]))
        );

        // Disjoint masks fall back to the outer mask via `combine`.
        assert_eq!(
            combine(Some(vec![true, false]), Some(vec![false, true])),
            Some(vec![true, false])
        );
    }

    #[test]
    fn workspace_reuse_matches_fresh_across_varying_observation_sizes() {
        let d = 8;
        let shapes: [(&str, &[usize]); 36] = [
            ("tok_f.weight", &[d, obs::TOK_F]),
            ("tok_f.bias", &[d]),
            ("opt_f.weight", &[d, obs::OPT_F]),
            ("opt_f.bias", &[d]),
            ("norm.weight", &[d]),
            ("norm.bias", &[d]),
            ("trunk.layers.0.norm1.weight", &[d]),
            ("trunk.layers.0.norm1.bias", &[d]),
            ("trunk.layers.0.self_attn.in_proj_weight", &[3 * d, d]),
            ("trunk.layers.0.self_attn.in_proj_bias", &[3 * d]),
            ("trunk.layers.0.self_attn.out_proj.weight", &[d, d]),
            ("trunk.layers.0.self_attn.out_proj.bias", &[d]),
            ("trunk.layers.0.norm2.weight", &[d]),
            ("trunk.layers.0.norm2.bias", &[d]),
            ("trunk.layers.0.linear1.weight", &[4 * d, d]),
            ("trunk.layers.0.linear1.bias", &[4 * d]),
            ("trunk.layers.0.linear2.weight", &[d, 4 * d]),
            ("trunk.layers.0.linear2.bias", &[d]),
            ("score.0.weight", &[d, 2 * d]),
            ("score.0.bias", &[d]),
            ("score.2.weight", &[1, d]),
            ("score.2.bias", &[1]),
            ("value.0.weight", &[d, 2 * d]),
            ("value.0.bias", &[d]),
            ("value.2.weight", &[1, d]),
            ("value.2.bias", &[1]),
            ("opt_ptr.0.weight", &[d, d]),
            ("opt_ptr.1.weight", &[d, d]),
            ("opt_ptr.2.weight", &[d, d]),
            ("tok_ptr_a.weight", &[d, d]),
            ("tok_ptr_b.weight", &[d, d]),
            ("host_agg.weight", &[d, d]),
            ("opt_kind.weight", &[64, d]),
            ("token_type.weight", &[16, d]),
            ("seat_return_head.weight", &[12, d]),
            ("seat_return_head.bias", &[12]),
        ];
        let mut header =
            format!("zvp 1\nd {d}\nlayers 1\nheads 2\nobs 8\ntensor vocab.weight 0 {d}\n");
        let mut vals = Vec::new();
        let mut idx = 1usize;
        for (name, shape) in shapes {
            let dims: Vec<String> = shape.iter().map(|x| x.to_string()).collect();
            header += &format!("tensor {name} {}\n", dims.join(" "));
            for _ in 0..shape.iter().product::<usize>() {
                vals.push((((idx * 37) % 101) as f32 - 50.0) * 0.01);
                idx += 1;
            }
        }
        header += &format!(
            "tensor seat_draw_head.weight 1 {}\ntensor seat_draw_head.bias 1\n",
            2 * d
        );
        for _ in 0..2 * d + 1 {
            vals.push((((idx * 37) % 101) as f32 - 50.0) * 0.01);
            idx += 1;
        }
        let mut bytes = header.into_bytes();
        bytes.push(b'\n');
        for v in vals {
            bytes.extend_from_slice(&v.to_le_bytes());
        }
        let net = Net::load(&bytes).expect("valid v8 net");

        // Collect real observations of varying `(T, O)` sizes and run largest
        // first so smaller observations reuse dirty scratch buffers.
        let decks: Vec<Deck> = [0, 1, 2, 3].map(Deck::precon).to_vec();
        let mut e = Engine::with_decks(7, &decks);
        let mut collected = Vec::new();
        while collected.len() < 40 {
            let Step::Decision(req) = e.run() else { break };
            collected.push(obs::encode(&e, &req, obs::Version::V8));
            e.choose(0);
        }
        collected.sort_by_key(|o| std::cmp::Reverse(o.tok_ids.len() + o.opt_ids.len()));

        let mut ws = Workspace::new();
        for o in &collected {
            let (got_l, got_v) = net.forward_with(o, &mut ws);
            let mut fresh = Workspace::new();
            let (want_l, want_v) = net.forward_with(o, &mut fresh);
            assert_eq!(
                got_l, want_l,
                "reused workspace logits must be bit-identical"
            );
            assert_eq!(
                got_v, want_v,
                "reused workspace value must be bit-identical"
            );

            let got_pv = net.public_value_detail_with(o, &mut ws);
            let want_pv = net.public_value_detail_with(o, &mut Workspace::new());
            assert_eq!(got_pv, want_pv, "reused workspace public_value must match");
        }
        // Once warmed on the largest observation, subsequent passes allocate
        // zero additional workspace capacity.
        let cap_before = ws.total_capacity_bytes();
        assert!(cap_before > 0);
        for o in &collected {
            let _ = net.forward_into(o, &mut ws);
            let _ = net.public_value_detail_with(o, &mut ws);
        }
        assert_eq!(ws.total_capacity_bytes(), cap_before);
    }
}
