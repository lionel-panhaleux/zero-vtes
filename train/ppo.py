"""PPO (DESIGN §5, P3–P4) on 4- and 5-seat tables of a `zvtes_py.GamePool`:
self-play (the learner, `net:0`, at every seat), or with `--league` the
tables a `train.league.League` sets — one learner seat, an exploiter seat
(a second trained network), the rest bots and frozen snapshots, or only
frozen previous bests (`--opponents`). Each
trained seat's decisions form a chain, rewarded at the game's end by
(VPs + `gw_weight` × the game win) / 5. Rollouts are truncated: a chain's
last decision in a rollout bootstraps the ones before it and is carried
into the next rollout. Evaluation plays the learner (sampling) against
random seats and the scripted bots, or the `--opponents`.

    uv run python -m train.ppo --iterations 200 --out runs/first
"""

import argparse
import dataclasses
import hashlib
import json
import math
import sys
import time
from functools import partial
from pathlib import Path

import mlx.core as mx
import mlx.nn as nn
import mlx.optimizers as optim
import numpy as np
import zvtes_py
from mlx.utils import tree_map

from train.batch import (
    C_TOK,
    OPT,
    OPT_BUCKETS,
    TOK,
    TOK_BUCKETS,
    act,
    act_lazy,
    bucket_of,
    collate,
    collate_bias,
    collate_critic,
    collate_ref_logp,
    collate_tokens,
    critic_chunks_lazy,
    critic_sidecar_row,
    device_of,
    eval_args,
    eval_critic_chunks,
    eval_policy_chunks,
    forward,
    rows,
    sidecar_bucket,
    unpack_act,
)
from train.data import (
    _record_bot_hashes,
    deck_index,
    eval_tables,
    expand_held_games,
    games_weight,
    human_winner,
    imitation,
    load_human_critic,
    load_replays,
    players_game,
    rewards,
    sampling,
    scores,
    selection,
    start_won,
    timed_out,
)
from train.league import EXP, EXPLOITER, HABITS, TABLES, League, deck_list, label, net_id
from train.model import (
    Critic,
    build_policy,
    distributional_loss,
    flatten_opt_state,
    load_checkpoint,
    load_opt_state,
    load_policy,
    load_state_dict,
    load_value,
    remap_vocab,
    save_checkpoint,
    state_dict,
)


def make_opt(lr, weight_decay=0.0):
    if weight_decay > 0.0:
        return optim.AdamW(learning_rate=lr, weight_decay=weight_decay, bias_correction=True)
    return optim.Adam(learning_rate=lr, bias_correction=True)


@dataclasses.dataclass
class Config:
    games: int = 1024
    steps: int = 64
    iterations: int = 100
    epochs: int = 3
    minibatch: int = 1024
    # A minibatch is run in chunks of at most this many rows × tokens²
    # (gradients accumulated: the same step).
    attention_budget: int = 16_000_000
    lr: float = 3e-4
    # The learning rate tapers linearly over the run (from its start
    # iteration, a resumed one too) to `lr_final` × `lr`.
    lr_final: float = 0.1
    adamw_wd: float = 0.0
    gamma: float = 1.0
    lam: float = 0.95
    # Turn-clocked GAE (`obs=6` Stage 2): when both > 0, decay by `lam_intra`
    # within the same turn (`dt == 0`) and `lam_turn ** dt` across turns.
    lam_intra: float = 0.0
    lam_turn: float = 0.0
    clip: float = 0.2
    value_coef: float = 0.5
    entropy_coef: float = 0.02
    # Adaptive entropy bonus: after each update the coefficient is scaled by
    # `entropy_step` toward keeping the policy's entropy at `entropy_target`
    # (0: fixed coefficient).
    entropy_target: float = 0.65
    entropy_step: float = 1.1
    # Normalize PPO entropy bonus and target by `log(max(unmasked_n, 2))`.
    norm_entropy: bool = False
    # Soft logit cap `C * tanh(z / C)` on Policy output (0 = uncapped) and
    # `logsumexp^2` z-loss regularization on PPO/distill/BC (0 = off).
    logit_cap: float = 0.0
    z_loss_coef: float = 0.0
    # Soft-cap teacher logits before softmax during cross-obs distill (`d23`).
    teacher_logit_cap: float = 0.0
    # HL-Gauss smoothing sigma on 11-bin VP distributional loss (`0` = hard CE).
    hl_gauss_sigma: float = 0.375
    # Weight aligning main Critic PPO updates with HL-Gauss distributional head
    # on completed-episode outcomes (`0` = scalar MSE only).
    critic_dist_align: float = 0.0
    # The omniscient critic (DESIGN §5): the learner's values come from a
    # separate network reading every hand (`encode_critic`), trained on the
    # same returns; it starts as a copy of the policy's encoder and value
    # head. Training only: the policy plays from the legal view.
    critic: bool = True
    # Optional observation version override for the critic (0: same as `obs`).
    critic_obs: int = 0
    # A new critic's values are poor (a new input): its first
    # `critic_warmup` iterations train it alone, the policy frozen.
    critic_warmup: int = 10
    # The game win's weight in the reward, in VPs (tournament ranking puts
    # game wins first).
    gw_weight: float = 5.0
    # Potential-based shaping (DESIGN §11.2 "The critic against the
    # position", "The turn-level value"): a `train.position --phi` JSON file
    # or a `train.value fit` checkpoint (`.safetensors`).
    shaping: str = ""
    shaping_coef: float = 1.0
    # Distillation: with `teacher` (a checkpoint), the policy term is
    # `distill_coef` × KL(teacher ‖ learner) on the learner's own decisions,
    # in place of the clipped surrogate and the entropy bonus.
    teacher: str = ""
    distill_coef: float = 1.0
    # `NashPG` slow EMA anchor reverse-KL (`KL(pi || pi_ema)`, 0 = off).
    # When `ema_sync_every > 0`, snaps anchor every K iters (periodic magnet).
    ema_kl_coef: float = 0.0
    ema_decay: float = 0.995
    ema_sync_every: int = 0
    # Subsampled full-game episode sidecar (`obs >= 6`): quarter-stratified
    # reservoir per game, sliding window, distributional Critic & `T_SEAT` aux.
    sidecar_per_game: int = 24
    sidecar_iters: int = 3
    sidecar_batch: int = 256
    sidecar_every: int = 4
    sidecar_human_rate: float = 0.0
    dist_critic_coef: float = 0.5
    aux_deck_coef: float = 0.1
    aux_oust_coef: float = 0.1
    aux_return_coef: float = 0.1
    aux_hand_coef: float = 0.1
    d: int = 96
    layers: int = 2
    # `B1` compositional card & vampire mechanical encoder + structured deck
    # summary (`docs/bot-v2.md` §2).
    mech: bool = False
    id_dropout: float = 0.0
    # `B2` option-to-tokens cross-attention + combat outcome auxiliary head.
    cross_attn: bool = False
    combat_gate: bool = False
    combat_aux_coef: float = 0.25
    # The observation the learner reads (`zvtes_env::obs::Version`: 7 or 8).
    obs: int = 8
    # Network seats play the default politics (`zvtes_env::politics`).
    politics: bool = True
    # `B4` coalition-aware Pareto terms packages (`zvtes_env::politics`).
    coalition_politics: bool = False
    # Network seats never decline a chore (`zvtes_policy::chores`).
    chores: bool = True
    seed: int = 0
    eval_every: int = 20
    bots_every: int = 50
    eval_games: int = 256
    held_games: int = 0
    served_temperature: float = 1.0
    keep_evals: bool = False
    budget: int = 20_000
    device: str = "auto"
    # Mixed precision on GPU: bfloat16 matmuls/attention with float32 master
    # weights, float32 output heads, and float32 Adam moments.
    bf16: bool = True
    out: str = "runs/ppo"
    resume: str = ""
    # The league (`train/league.py`).
    decks: str = "precons,anniversary"
    league: bool = False
    hybrid_snapshots: bool = False
    snapshot_every: int = 10
    opponents_kept: int = 4
    max_opponents_per_rollout: int = 4
    learner_seats: int = 1
    partner_rate: float = 0.0
    bot_seats: float = 0.6
    bots: str = "aggro,wall,random"
    table_bots: int = 5
    best_seeds: int = 3
    best_margin: float = 0.05
    best_2v2_weight: float = 0.0
    pfsp_rate: float = 0.1
    retire_random: float = 0.85
    exploiter: bool = False
    exploiter_beaten: float = 0.3
    exploiter_reset: int = 50
    exploiter_lr: float = 0.0
    exploiter_decks: str = ""
    opponents: str = ""
    habit_seats: float = 0.0
    opponent_decks: str = ""
    opponent_deck_rate: float = 0.0
    habits: str = "rescue,burn,diablerie,home"
    # Starts from recorded human games.
    starts: str = ""
    start_tables: float = 0.0
    start_winner: bool = False
    start_defender: bool = False
    start_opponent: str = ""
    # Imitation (BC).
    bc: str = ""
    bc_coef: float = 0.0
    bc_coef_final: float = 1.0
    bc_label_smooth: float = 0.0
    bc_opponent_weights: str = ""
    bc_deck_cap: int = 0
    bc_batch: int = 256
    bc_every: int = 1
    bc_holdout: int = 8
    bc_held_games: str = ""
    weak_decks: str = ""
    weak_rate: float = 0.0
    weak_matchup_decks: str = ""
    weak_matchup_rate: float = 0.0
    deck: int = -1
    bc_weak_weight: float = 1.0
    bc_combat_weight: float = 1.0
    bc_rare_weight: float = 1.0
    bc_games_weight: str = ""


def step(chain, t, cfg):
    """Append transition `t` ([obs, action, logp, value, reward, done, Φ, ...])
    to a seat's chain, the previous one's reward gaining the shaping
    γΦ(t) − Φ(previous) (`Config.shaping`; Φ is 0 without)."""
    if chain:
        chain[-1][4] += cfg.shaping_coef * (cfg.gamma * t[6] - chain[-1][6])
    chain.append(t)


def end(chain, r, cfg):
    """The game's end: the last transition's reward is the result `r`,
    less its Φ (the end's potential is 0)."""
    chain[-1][4] = r - cfg.shaping_coef * chain[-1][6]
    chain[-1][5] = True


class Learner:
    """A trained network: its model, optimizer and open chains."""

    def __init__(self, agent, model, lr, weight_decay=0.0):
        self.agent = agent
        self.model = model
        self.lr = lr
        self.weight_decay = float(weight_decay)
        self.opt = make_opt(lr, self.weight_decay)
        self.chains = {}
        self._compiled = {}
        self._step_fn = None
        self._clip_fn = None

    def clip_grads(self, grads):
        if self._clip_fn is None:
            @mx.compile
            def _clip(g):
                return optim.clip_grad_norm(g, 1.0)[0]

            self._clip_fn = _clip
        return self._clip_fn(grads)

    def apply_grads(self, grads, sync=True):
        if self._step_fn is None:
            state = [self.model.state, self.opt.state]

            @partial(mx.compile, inputs=state, outputs=state)
            def _step(g):
                self.opt.update(self.model, g)

            self._step_fn = _step
        self._step_fn(grads)
        if sync:
            mx.eval(self.model.state, self.opt.state)

    def restart(self, weights, lr):
        """New weights and a fresh optimizer; the open chains (sampled by
        the old policy) are dropped."""
        load_state_dict(self.model, weights)
        self.opt = make_opt(lr, self.weight_decay)
        self.chains = {}
        self._step_fn = None
        self._clip_fn = None


class Trainer:
    def __init__(self, cfg):
        self.cfg = cfg
        self.device = device_of(cfg.device)
        mx.set_default_device(self.device)
        if self.device == mx.gpu:
            # Cap GPU allocator free cache so multi-shape bucket pools reclaim
            # without flushing the Metal heap on every iteration.
            mx.set_cache_limit(min(4 * 1024**3, mx.get_memory_limit() // 4))
        self.compute_dtype = mx.bfloat16 if (cfg.bf16 and self.device == mx.gpu) else mx.float32
        self.schema = json.loads(zvtes_py.schema())
        mx.random.seed(cfg.seed)
        self.rng = np.random.default_rng(cfg.seed)
        self.vocab_mech = zvtes_py.vocab_mech()
        self.mode_mech = zvtes_py.mode_mech()
        self.critic_obs = cfg.critic_obs or cfg.obs
        model = build_policy(
            self.schema,
            dataclasses.asdict(cfg),
            vocab_mech=self.vocab_mech,
            mode_mech=self.mode_mech,
            id_dropout=cfg.id_dropout,
        ).eval()
        mx.eval(model.parameters())
        self.combat_targets = {}
        self.learner = Learner(0, model, cfg.lr, weight_decay=cfg.adamw_wd)
        self.model = model
        self.start = 1
        saved, same_shapes = {}, False
        self.vocab = zvtes_py.vocab_keys()
        if cfg.resume:
            saved = load_checkpoint(cfg.resume)
            old = saved.get("vocab", self.vocab)
            fresh = state_dict(model)
            load_state_dict(model, remap_vocab(saved["model"], old, self.vocab, fresh))
            same_shapes = old == self.vocab and all(
                k in saved["model"] and v.shape == saved["model"][k].shape for k, v in fresh.items()
            )
            if "optimizer" in saved and same_shapes:
                load_opt_state(self.learner.opt, saved["optimizer"])
            self.start = saved.get("iteration", 0) + 1
        self.teacher = None
        self.teacher_obs = None
        if cfg.teacher:
            self.teacher, taught = load_policy(
                cfg.teacher, self.schema, self.vocab, self.vocab_mech, self.mode_mech
            )
            self.teacher_obs = taught.get("config", {}).get("obs", 7)
        self.ema_model = None
        if cfg.ema_kl_coef > 0.0 and self.teacher is None:
            self.ema_model = model.clone().eval()
            if "ema" in saved:
                old = saved.get("vocab", self.vocab)
                load_state_dict(self.ema_model, remap_vocab(saved["ema"], old, self.vocab, state_dict(self.ema_model)))
        self.phi = self.phi_net = None
        if cfg.shaping.endswith(".safetensors"):
            if not cfg.critic:
                raise ValueError("--shaping with a value network needs --critic (its tokens)")
            peek = load_checkpoint(cfg.shaping)
            p_vm = self.vocab_mech if "mech_proj.weight" in peek["value"] else None
            net, fitted = load_value(cfg.shaping, self.schema, self.vocab, vocab_mech=p_vm)
            if fitted.get("gw_weight") != cfg.gw_weight:
                raise ValueError(f"{cfg.shaping}: fitted at --gw-weight {fitted.get('gw_weight')}")
            self.phi_net = net
            self.phi_sha = hashlib.sha256(Path(cfg.shaping).read_bytes()).hexdigest()
        elif cfg.shaping:
            phi = json.load(open(cfg.shaping))
            if phi["names"] != zvtes_py.position_names():
                raise ValueError(f"{cfg.shaping}: features other than zvtes_py.position_names()")
            if phi["gw_weight"] != cfg.gw_weight:
                raise ValueError(f"{cfg.shaping}: fitted at --gw-weight {phi['gw_weight']}")
            self.phi = (np.array(phi["weights"], np.float32), float(phi["intercept"]))
        self.critic = None
        self.critic_opt = None
        self._critic_chunk_fn = None
        self._critic_clip_fn = None
        self._critic_step_fn = None
        self._sidecar_critic_fn = None
        self._sidecar_aux_fn = None
        self.warmup = 0
        if cfg.critic:
            # Bootstrapped GAE targets come from `critic.eval()`; stochastic
            # `id_dropout` in `critic.train()` diverges `eval` vs `train` TD.
            cvm = self.vocab_mech if cfg.mech else None
            self.critic = Critic(
                self.schema,
                d=cfg.d,
                layers=cfg.layers,
                vocab_mech=cvm,
                id_dropout=0.0,
                obs=self.critic_obs,
                gw_weight=cfg.gw_weight,
            ).eval()
            if "critic" in saved:
                old = saved.get("vocab", self.vocab)
                load_state_dict(
                    self.critic,
                    remap_vocab(saved["critic"], old, self.vocab, state_dict(self.critic)),
                )
            else:
                if self.critic_obs == cfg.obs:
                    load_state_dict(self.critic, state_dict(model), strict=False)
                self.warmup = cfg.critic_warmup
            self.critic_opt = make_opt(cfg.lr, cfg.adamw_wd)
            if "critic_optimizer" in saved and same_shapes:
                load_opt_state(self.critic_opt, saved["critic_optimizer"])
            self.warmup = saved.get("critic_warmup", self.warmup)
            old_cfg = saved.get("config", {})
            old_cobs = old_cfg.get("critic_obs") or old_cfg.get("obs", 7)
            changed = (
                old_cobs != self.critic_obs
                or old_cfg.get("gw_weight", 2.0) != cfg.gw_weight
                or saved.get("shaping") != self.shaping_state()
            )
            if saved and changed:
                self.warmup = cfg.critic_warmup
            if self.teacher is not None:
                self.warmup = 0
        same = cfg.resume and Path(cfg.resume).parent.resolve() == Path(cfg.out).resolve()
        self.best = saved.get("best", float("-inf")) if same else float("-inf")
        self.entropy_coef = saved.get("entropy_coef", cfg.entropy_coef) if same else cfg.entropy_coef
        self.out = Path(cfg.out)
        self.out.mkdir(parents=True, exist_ok=True)
        self.league = None
        self.exploiter = None
        self.net_obs = []
        if cfg.opponents and not cfg.league:
            raise ValueError("--opponents needs --league true")
        if cfg.bc_every < 1:
            raise ValueError("--bc-every is a positive count of minibatches")
        if cfg.partner_rate > 0 and not cfg.league:
            raise ValueError("--partner-rate needs --league true")
        if cfg.habit_seats > 0 and not cfg.opponents:
            raise ValueError("--habit-seats needs --opponents (frozen seats)")
        self.opponent_decks = deck_list(cfg.opponent_decks)
        if (self.opponent_decks or cfg.opponent_deck_rate > 0) and not (
            cfg.opponents and self.opponent_decks and cfg.opponent_deck_rate > 0
        ):
            raise ValueError("--opponent-decks and --opponent-deck-rate go together, with --opponents (frozen seats)")
        if cfg.league:
            self.league = League(cfg, self.rng, self.out)
            if cfg.opponents:
                self.league.load_opponents(
                    self.schema, self.vocab, vocab_mech=self.vocab_mech, mode_mech=self.mode_mech
                )
                self.net_obs = list(self.league.frozen_versions.items())
            self.league.load(model, self.vocab)
            if not self.league.learner_snapshots() and self.start > 1 and (not cfg.opponents or cfg.hybrid_snapshots):
                self.league.add(self.start - 1, model)
            if "pfsp" in saved:
                self.league.restore(saved["pfsp"])
            if cfg.opponents:
                opps = self.league.opponents()
                names = set(opps) | {f"{n}{HABITS}" for n in opps if net_id(n) in self.league.frozen} | {EXP}
                self.league.p = {k: v for k, v in self.league.p.items() if k in names}
            if cfg.exploiter:
                self.exploiter = Learner(EXPLOITER, model.clone(), cfg.exploiter_lr or cfg.lr, weight_decay=cfg.adamw_wd)
                if "exploiter" in saved:
                    old = saved.get("vocab", self.vocab)
                    fresh = state_dict(self.exploiter.model)
                    load_state_dict(self.exploiter.model, remap_vocab(saved["exploiter"], old, self.vocab, fresh))
                    if same_shapes and "exploiter_optimizer" in saved:
                        load_opt_state(self.exploiter.opt, saved["exploiter_optimizer"])
                else:
                    self.league.exploiter_since = 0
                    self.league.generation = 0
                    self.league.p.pop(EXP, None)
        self.decks = deck_list(cfg.decks)
        held_parts = expand_held_games(cfg.bc_held_games)
        self.weak = deck_list(cfg.weak_decks)
        self.weak_matchup = deck_list(cfg.weak_matchup_decks)
        self.bc, self.bc_held, self.bc_p = [], [], None
        bc_replays = load_replays(cfg.bc) if (cfg.bc and (cfg.bc_coef > 0 or (cfg.sidecar_human_rate > 0.0 and self.critic is not None))) else []
        checked_stopped = set()
        if cfg.bc_coef > 0:
            self.bc, self.bc_held, held, stopped, decks, sources, combat, deck_keys, bot_hashes, rare = imitation(
                bc_replays,
                cfg.obs,
                cfg.bc_holdout,
                held_parts,
                return_meta=True,
                coalition_politics=cfg.coalition_politics,
                chores=cfg.chores,
            )
            checked_stopped = set(stopped)
            if not self.bc:
                raise ValueError("--bc-coef needs --bc replays with human choices")
            weights = games_weight(cfg.bc_games_weight)
            for part in weights:
                if not any(part in s for s in sources):
                    raise ValueError(f"--bc-games-weight: no trained game named like {part!r}")
            opp_w = games_weight(cfg.bc_opponent_weights) if cfg.bc_opponent_weights else None
            self.bc_p = sampling(
                decks,
                self.weak,
                cfg.bc_weak_weight,
                sources,
                weights,
                combat,
                cfg.bc_combat_weight,
                deck_keys=deck_keys,
                deck_cap=cfg.bc_deck_cap,
                opp_hashes=bot_hashes,
                opp_weights=opp_w,
                rare=rare,
                rare_weight=cfg.bc_rare_weight,
            )
            print(
                json.dumps(
                    {
                        "bc": len(self.bc),
                        "bc_weak": sum(d in self.weak for d in decks),
                        "bc_combat": sum(combat),
                        "bc_rare": sum(rare),
                        "bc_games": {p: sum(p in s for s in sources) for p in weights},
                        "bc_held": len(self.bc_held),
                        "held_out": held,
                        "bc_stopped": stopped,
                    }
                ),
                flush=True,
            )
        self.starts, self.start_winners, left_out = [], [], []
        self.held_starts = []
        start_opp = [x.strip() for x in cfg.start_opponent.split(",") if x.strip()]
        for r in load_replays(cfg.starts):
            record = json.loads(r[1])
            winner = human_winner(record)
            opp_ok = not start_opp or any(
                h.startswith(p) for h in _record_bot_hashes(record) for p in start_opp
            )
            if (
                not players_game(record)
                or ((cfg.start_winner or cfg.start_defender) and winner is None)
                or not opp_ok
                or r[0].name in checked_stopped
            ):
                left_out.append(r)
            else:
                try:
                    zvtes_py.GamePool(1, ["policy"] * len(record["spec"]["seats"]), seed=0, replays=[r[1]])
                except ValueError:
                    left_out.append(r)
                    continue
                if any(part in r[0].name for part in held_parts):
                    left_out.append(r)
                    if winner is not None:
                        self.held_starts.append((r, winner))
                else:
                    self.starts.append(r)
                    self.start_winners.append(winner)
        if left_out:
            print(json.dumps({"starts_left_out": [p.name for p, _, _ in left_out]}), flush=True)
        if cfg.held_games and not (cfg.opponents and self.held_starts):
            raise ValueError("--held-games needs --opponents and held-out human wins among --starts")
        if self.held_starts:
            print(json.dumps({"held_starts": [r[0].name for r, _ in self.held_starts]}), flush=True)
        self.start_decks = [
            [deck_index(s) for s in json.loads(text)["spec"]["seats"]] for _, text, _ in self.starts
        ]
        if cfg.start_tables > 0 and not self.starts:
            raise ValueError("--start-tables needs --starts")
        self.sidecar_enabled = cfg.sidecar_per_game > 0
        self.sidecar_open = {}
        self.sidecar_queue = []
        self.human_critic_items = (
            load_human_critic(
                bc_replays,
                self.critic_obs,
                cfg.bc_holdout,
                held_parts,
                per_game=cfg.sidecar_per_game,
                seed=cfg.seed,
            )
            if (cfg.sidecar_human_rate > 0.0 and bc_replays and self.critic is not None)
            else []
        )
        self._rollout_count = 0
        if self.league is not None:
            self.league.begin_rollout(cfg.max_opponents_per_rollout)
        critic_agents = (
            [lr.agent for lr in self.learners()]
            if (cfg.critic or self.phi_net is not None)
            else None
        )
        self.pool = zvtes_py.GamePool(
            cfg.games,
            ["net:0"] * 4,
            seed=cfg.seed,
            decks=self.decks,
            budget=cfg.budget,
            tables=[self.spec() for _ in range(cfg.games)],
            critic=cfg.critic or self.phi_net is not None,
            obs=cfg.obs,
            critic_obs=self.critic_obs if self.critic_obs != cfg.obs else None,
            teacher_obs=self.teacher_obs,
            critic_agents=critic_agents,
            net_obs=self.net_obs,
            politics=cfg.politics,
            coalition_politics=cfg.coalition_politics,
            chores=cfg.chores,
            replays=[text for _, text, _ in self.starts],
            habits=cfg.habits,
            track_combat=cfg.cross_attn,
        )
        if self.starts:
            readable = dict(zip((p.name for p, _, _ in self.starts), self.pool.starts))
            print(json.dumps({"starts": readable}), flush=True)

    def learners(self):
        return [self.learner] + ([self.exploiter] if self.exploiter else [])

    def nets(self):
        if not self.league:
            return {0: self.model}
        return self.league.nets(self.model, self.exploiter.model if self.exploiter else None)

    def pinned(self, spec):
        """`spec` with the learner's deck pinned (`Config.deck`)."""
        if self.cfg.deck < 0:
            return spec
        decks = spec.get("decks") or [None] * len(spec["seats"])
        return spec | {"decks": [self.cfg.deck if s == "net:0" else d for s, d in zip(spec["seats"], decks)]}

    def temperatures(self, evaluating):
        """`act`'s temperatures (`Config.served_temperature`): the frozen
        seats', and in evaluation every network's."""
        t = self.cfg.served_temperature
        if t == 1:
            return None
        trained = {learner.agent for learner in self.learners()}
        return {a: t for a in self.nets() if evaluating or a not in trained}

    def spec(self):
        start, n, at = None, None, None
        if self.starts and self.rng.random() < self.cfg.start_tables:
            start = int(self.rng.integers(len(self.starts)))
            n = self.starts[start][2]
            weak = [s for s, d in enumerate(self.start_decks[start]) if d in self.weak]
            winner = self.start_winners[start]
            if self.cfg.start_winner and self.cfg.start_defender and winner is not None:
                if self.rng.random() < 0.5:
                    at = winner
                else:
                    at = int(self.rng.choice([s for s in range(n) if s != winner]))
            elif self.cfg.start_winner:
                at = winner
            elif self.cfg.start_defender and winner is not None:
                at = int(self.rng.choice([s for s in range(n) if s != winner]))
            elif weak:
                at = int(self.rng.choice(weak))
        if self.league:
            spec = self.league.spec(n, at)
        else:
            spec = {"seats": ["net:0"] * (n or int(self.rng.choice(TABLES)))}
        if start is not None:
            return spec | {"start": start}
        if self.league and self.weak and self.rng.random() < self.cfg.weak_rate:
            n_seats = len(spec["seats"])
            decks = [None] * n_seats
            me = spec["seats"].index("net:0")
            decks[me] = int(self.rng.choice(self.weak))
            if self.weak_matchup and self.rng.random() < self.cfg.weak_matchup_rate:
                pred = (me - 1) % n_seats
                if spec["seats"][pred] != "net:0":
                    decks[pred] = int(self.rng.choice(self.weak_matchup))
            spec["decks"] = decks
        spec = self.pinned(spec)
        if self.opponent_decks:
            decks = spec.get("decks") or [None] * len(spec["seats"])
            spec["decks"] = [
                int(self.rng.choice(self.opponent_decks))
                if net_id(s) in self.league.frozen and self.rng.random() < self.cfg.opponent_deck_rate
                else d
                for s, d in zip(spec["seats"], decks)
            ]
        if self.league and self.league.exploiter_decks:
            decks = spec.get("decks") or [None] * len(spec["seats"])
            spec["decks"] = [
                d if (e := self.league.deck_of(s)) is None else e for s, d in zip(spec["seats"], decks)
            ]
        return spec

    def _precompute_ref_logp_lazy(self, obs):
        """Build lazy `(ref_obs, slots, [(sub, lp), ...])` for `teacher` or
        `ema_model` without calling `mx.eval`."""
        if self.teacher is not None:
            ref_obs = self.pool.observe_teacher(0)
            slots = ref_obs["idx"]
            idx = np.arange(len(slots))
            net = self.teacher
            cap = float(self.cfg.teacher_logit_cap)
        elif self.ema_model is not None:
            ref_obs = obs
            idx = np.nonzero(obs["agent"] == 0)[0]
            slots = None
            net = self.ema_model
            cap = 0.0
        else:
            return None, None, []
        if len(idx) == 0:
            return ref_obs, slots, []
        entries = []
        for sub, raw, _ in eval_policy_chunks(net, ref_obs, idx, budget=self.cfg.attention_budget, dtype=self.compute_dtype):
            if cap > 0.0:
                valid = mx.arange(raw.shape[1])[None, :] < mx.array(ref_obs["opt_n"][sub], dtype=mx.int32)[:, None]
                raw = mx.where(valid, cap * mx.tanh(raw / cap), mx.array(-1e9, dtype=mx.float32))
            entries.append((sub, nn.log_softmax(raw, axis=-1)))
        return ref_obs, slots, entries

    def _unpack_ref_logp(self, ref_obs, slots, entries):
        out = {}
        for sub, lp in entries:
            lp_f32 = np.asarray(lp, dtype=np.float32)
            for k_row, j in enumerate(sub):
                n_o = int(ref_obs["opt_n"][j])
                slot = int(slots[j]) if slots is not None else int(j)
                out[slot] = np.clip(lp_f32[k_row, :n_o], -60000.0, 0.0).astype(np.float16)
        return out

    def rollout(self):
        """Play `steps` pool steps; each learner's transitions with their
        advantages and returns, and episode statistics."""
        stats = {
            "episodes": 0,
            "truncated": 0,
            "timeouts": 0,
            "turns": 0,
            "starts": 0,
            "start_won": 0,
            "panics": 0,
        }
        by_agent = {lr.agent: lr for lr in self.learners()}
        closed = {a: [] for a in by_agent}
        learner_agents = tuple(by_agent)
        iter_sidecar = []
        if self.league is not None:
            if (self._rollout_count > 0 and self._rollout_count % 4 == 0) or (
                self.league._rollout_nets is None and self.cfg.max_opponents_per_rollout > 0
            ):
                self.league.begin_rollout(self.cfg.max_opponents_per_rollout)
            self._rollout_count += 1
        self.pool.queue([self.spec() for _ in range(self.cfg.games)])
        for _ in range(self.cfg.steps):
            obs = self.pool.observe()
            nets = self.nets()
            if self.league is not None:
                missing = [int(a) for a in np.unique(obs["agent"]) if int(a) not in nets]
                if missing:
                    for a in missing:
                        self.league.ensure(a, self.model)
                    nets = self.nets()
            ref_obs, ref_slots, ref_entries = self._precompute_ref_logp_lazy(obs)
            act_entries = act_lazy(
                nets, obs, self.rng, self.temperatures(False), dtype=self.compute_dtype,
                budget=self.cfg.attention_budget,
            )
            critic_entries = []
            if self.critic is not None:
                c_idx = np.nonzero(obs["agent"] == 0)[0]
                critic_entries = critic_chunks_lazy(
                    self.critic, obs, c_idx, budget=self.cfg.attention_budget, dtype=self.compute_dtype
                )
            phi_entries = []
            if self.phi_net is not None:
                p_idx = np.nonzero(np.isin(obs["agent"], learner_agents))[0]
                phi_entries = critic_chunks_lazy(
                    self.phi_net, obs, p_idx, budget=self.cfg.attention_budget, dtype=self.compute_dtype
                )
            to_eval = [lp for _, lp in ref_entries]
            for _, a_mx, lp_mx, v in act_entries:
                to_eval.extend((a_mx, lp_mx, v))
            to_eval.extend(v for _, v in critic_entries)
            to_eval.extend(v for _, v in phi_entries)
            if to_eval:
                mx.eval(*to_eval)
            ref_logps = self._unpack_ref_logp(ref_obs, ref_slots, ref_entries)
            actions, logp, values = unpack_act(len(obs["tok_n"]), act_entries)
            if critic_entries:
                for sub, v in critic_entries:
                    values[sub] = np.asarray(v, dtype=np.float32)
            if self.phi_net is not None:
                phi = np.zeros(len(obs["tok_n"]), np.float32)
                for sub, v in phi_entries:
                    phi[sub] = np.asarray(v, dtype=np.float32)
            else:
                phi = self.potentials(obs)
            learner_idx = (
                np.nonzero(obs["agent"] == learner_agents[0])[0]
                if len(learner_agents) == 1
                else np.nonzero(np.isin(obs["agent"], learner_agents))[0]
            )
            row_list = rows(obs, learner_idx)
            accepted_sidecar = []
            q_cap = max(1, self.cfg.sidecar_per_game // 4)
            for i, row in zip(learner_idx.tolist(), row_list):
                agent_i = int(obs["agent"][i])
                learner = by_agent[agent_i]
                if self.sidecar_enabled and agent_i == 0:
                    res = self.sidecar_open.setdefault(i, {"seen": [0, 0, 0, 0], "buckets": [[], [], [], []]})
                    q = sidecar_bucket(int(obs["turn"][i]))
                    res["seen"][q] += 1
                    bkt = res["buckets"][q]
                    if len(bkt) < q_cap:
                        pos = len(bkt)
                        bkt.append(None)
                        accepted_sidecar.append((i, q, pos, row))
                    else:
                        j_pick = int(self.rng.integers(res["seen"][q]))
                        if j_pick < q_cap:
                            accepted_sidecar.append((i, q, j_pick, row))
                chain = learner.chains.setdefault((i, int(obs["seat"][i])), [])
                dkey = (int(obs["decision_key"][i, 0]), int(obs["seat"][i]), int(obs["decision_key"][i, 1]))
                step(
                    chain,
                    [
                        row,
                        int(actions[i]),
                        float(logp[i]),
                        float(values[i]),
                        0.0,
                        False,
                        float(phi[i]),
                        dkey,
                        int(obs["turn"][i]),
                        ref_logps.get(i),
                    ],
                    self.cfg,
                )
            if accepted_sidecar:
                rand_critic = self.critic is not None
                tgts = self.pool.sidecar_targets(
                    [slot for slot, _, _, _ in accepted_sidecar],
                    randomize_critic=rand_critic,
                )
                for j, (slot, q, pos, row) in enumerate(accepted_sidecar):
                    item = {
                        "row": row,
                        "seat": int(obs["seat"][slot]),
                        "n_seats": int(obs["n_seats"][slot]),
                        "oust_epoch": int(obs["oust_epoch"][slot]),
                        "opp_deck": tgts["opp_deck"][j].astype(np.float16, copy=True),
                        "opp_hand": tgts["opp_hand"][j].astype(np.uint8, copy=True),
                        "seat_alive": tgts["seat_alive"][j].astype(np.uint8, copy=True),
                    }
                    if rand_critic:
                        item["critic_row"] = critic_sidecar_row(tgts, j)
                        item["critic_seat"] = int(tgts["critic_seat"][j])
                    self.sidecar_open[slot]["buckets"][q][pos] = item
            for ep in self.pool.act(actions.tolist()):
                sidecar_res = self.sidecar_open.pop(ep["slot"], None)
                if "panic" in ep:
                    stats["panics"] += 1
                    for s in range(len(ep["seats"])):
                        for learner in self.learners():
                            learner.chains.pop((ep["slot"], s), None)
                    continue
                stats["episodes"] += 1
                stats["truncated"] += ep["truncated"]
                stats["timeouts"] += int(timed_out(ep))
                stats["turns"] += ep["turns"]
                stats["starts"] += "start" in ep
                stats["start_won"] += start_won(ep)
                vps, wins = scores(ep)
                if self.league:
                    self.league.record(ep, vps)
                if self.sidecar_enabled and not ep["truncated"] and sidecar_res:
                    winner_abs = int(np.nonzero(wins)[0][0]) if wins.any() else -1
                    oust_order = ep.get("oust_order") or []
                    for bkt in sidecar_res["buckets"]:
                        for item in bkt:
                            if item is None:
                                continue
                            s_me, n_s, epoch = item["seat"], item["n_seats"], item["oust_epoch"]
                            vps_rel = np.zeros(5, np.float32)
                            for k_abs in range(min(n_s, len(vps))):
                                vps_rel[(k_abs - s_me) % n_s] = float(vps[k_abs])
                            winner_rel = (winner_abs - s_me) % n_s if winner_abs >= 0 else 5
                            next_oust_rel = (int(oust_order[epoch]) - s_me) % n_s if epoch < len(oust_order) else -1
                            item["vps_rel"] = vps_rel
                            item["winner_rel"] = int(winner_rel)
                            item["next_oust_rel"] = int(next_oust_rel)
                            if "critic_seat" in item:
                                cs = item["critic_seat"]
                                c_vps_rel = np.zeros(5, np.float32)
                                for k_abs in range(min(n_s, len(vps))):
                                    c_vps_rel[(k_abs - cs) % n_s] = float(vps[k_abs])
                                item["critic_vps_rel"] = c_vps_rel
                                item["critic_winner_rel"] = int((winner_abs - cs) % n_s if winner_abs >= 0 else 5)
                            iter_sidecar.append(item)
                r = rewards(ep, self.cfg.gw_weight)
                winner_abs = int(np.nonzero(wins)[0][0]) if wins.any() else -1
                n_ep_seats = len(ep["seats"])
                for s, name in enumerate(ep["seats"]):
                    learner = by_agent.get(net_id(name))
                    chain = learner and learner.chains.pop((ep["slot"], s), None)
                    if chain:
                        end(chain, float(r[s]), self.cfg)
                        outcome = None
                        if not ep["truncated"]:
                            vps_rel = np.zeros(5, np.float32)
                            for k_abs in range(min(n_ep_seats, len(vps))):
                                vps_rel[(k_abs - s) % n_ep_seats] = float(vps[k_abs])
                            winner_rel = (winner_abs - s) % n_ep_seats if winner_abs >= 0 else 5
                            outcome = (vps_rel, int(winner_rel))
                        closed[learner.agent].append((chain, outcome))
        if self.sidecar_enabled:
            self.sidecar_queue.append(iter_sidecar)
            keep_n = max(1, self.cfg.sidecar_iters)
            if len(self.sidecar_queue) > keep_n:
                self.sidecar_queue = self.sidecar_queue[-keep_n:]
        for key, out_vec in self.pool.take_combat_outcomes():
            self.combat_targets[key] = np.asarray(out_vec, np.float32)
        samples = {}
        for learner in self.learners():
            out = []
            for chain, outcome in closed[learner.agent]:
                out += self.advantages(chain, bootstrap=None, outcome=outcome)
            for key, chain in list(learner.chains.items()):
                if len(chain) > 1:
                    out += self.advantages(
                        chain[:-1], bootstrap=chain[-1][3], bootstrap_turn=chain[-1][8]
                    )
                    learner.chains[key] = [chain[-1]]
            samples[learner.agent] = out
        live_keys = {(t[7][0], t[7][2]) for lr in self.learners() for ch in lr.chains.values() for t in ch}
        self.combat_targets = {k: v for k, v in self.combat_targets.items() if k in live_keys}
        return samples, stats

    def shaping_state(self):
        """The potential in use and its coefficient (None without
        shaping), as checkpoints keep it: a network by its file's hash."""
        if self.phi_net is not None:
            return {"value": self.phi_sha, "coef": self.cfg.shaping_coef}
        if self.phi is None:
            return None
        return {"weights": self.phi[0].tolist(), "intercept": self.phi[1], "coef": self.cfg.shaping_coef}

    def potentials(self, obs):
        """Φ of each pending decision's position (`obs`' rows,
        `Config.shaping`), 0 without shaping; a network's on the learners'
        rows only, the only ones shaped."""
        if self.phi_net is not None:
            zeros = np.zeros(len(obs["tok_n"]), np.float32)
            return self.critic_values(obs, zeros, self.phi_net, [lr.agent for lr in self.learners()])
        if self.phi is None:
            return np.zeros(len(obs["tok_n"]), np.float32)
        w, b = self.phi
        return self.pool.positions() @ w + b

    def critic_values(self, obs, values, net=None, agents=(0,)):
        """The learner's rows (`agents`') valued by the omniscient critic
        (or `net`, a network reading the same tokens)."""
        idx = np.nonzero(np.isin(obs["agent"], agents))[0]
        if len(idx):
            values = values.copy()
            values[idx] = eval_critic_chunks(
                net or self.critic, obs, idx, budget=self.cfg.attention_budget, dtype=self.compute_dtype
            )
        return values

    def advantages(self, chain, bootstrap, bootstrap_turn=None, outcome=None):
        cfg, out, gae = self.cfg, [], 0.0
        next_value = bootstrap if bootstrap is not None else 0.0
        next_turn = bootstrap_turn
        turn_clocked = cfg.lam_intra > 0.0 and cfg.lam_turn > 0.0
        n = len(chain)
        for idx in range(n - 1, -1, -1):
            row, a, logp, v, r, done, _, dkey, turn, ref_logp = chain[idx]
            if done:
                next_value, gae, next_turn = 0.0, 0.0, None
            delta = r + cfg.gamma * next_value - v
            if turn_clocked:
                dt = max(0, next_turn - turn) if next_turn is not None else 0
                lam_t = cfg.lam_intra if dt == 0 else cfg.lam_turn ** dt
            else:
                lam_t = cfg.lam
            gae = delta + cfg.gamma * lam_t * gae
            out.append(
                (
                    row,
                    a,
                    logp,
                    gae,
                    gae + v,
                    self.combat_targets.pop((dkey[0], dkey[2]), None),
                    ref_logp,
                    outcome,
                )
            )
            next_value = v
            next_turn = turn
        out.reverse()
        return out

    def minibatches(self, samples):
        """An epoch's minibatches, bucketed by `(tok_bucket, opt_bucket)` so
        rare wide-option windows isolate instead of padding every minibatch."""
        mb = self.cfg.minibatch
        width = C_TOK if samples[0][0][C_TOK] is not None else TOK
        tok_b = np.array([bucket_of(s[0][width].shape[0], TOK_BUCKETS) for s in samples], dtype=np.int32)
        opt_b = np.array([bucket_of(s[0][OPT].shape[0], OPT_BUCKETS) for s in samples], dtype=np.int32)
        order = self.rng.permutation(len(samples))
        batches = []
        for k in range(0, len(order), 8 * mb):
            chunk = order[k : k + 8 * mb]
            chunk = chunk[np.lexsort((opt_b[chunk], tok_b[chunk]))]
            batches += [chunk[j : j + mb] for j in range(0, len(chunk), mb)]
        if len(batches) > 1:
            batches = [b for b in batches if len(b) == mb]
        return [batches[i] for i in self.rng.permutation(len(batches))]

    def chunks(self, samples, idx):
        """`idx` cut so that each chunk's attention maps (rows × tokens²,
        options × tokens) stay within `attention_budget`, halving to
        power-of-two chunk sizes."""
        width = C_TOK if samples[0][0][C_TOK] is not None else TOK
        t = bucket_of(max(samples[i][0][width].shape[0] for i in idx), TOK_BUCKETS)
        o = bucket_of(max(samples[i][0][OPT].shape[0] for i in idx), OPT_BUCKETS)
        size = len(idx)
        while size > 1 and size * max(t * t, o * t, o * 128) > self.cfg.attention_budget:
            size = -(-size // 2)
        return [idx[k : k + size] for k in range(0, len(idx), size)]

    def _policy_chunk_fn(self, learner, use_combat, separate_critic):
        use_teacher = self.teacher is not None
        use_ema = self.ema_model is not None and learner.agent == 0
        z_coef = float(self.cfg.z_loss_coef)
        key = (
            use_combat, separate_critic, use_teacher, use_ema,
            self.cfg.norm_entropy, z_coef, self.compute_dtype,
        )
        fn = learner._compiled.get(key)
        if fn is not None:
            return fn
        model = learner.model
        dt = self.compute_dtype
        clip = float(self.cfg.clip)
        value_coef = float(self.cfg.value_coef)
        distill_coef = float(self.cfg.distill_coef)
        ema_kl_coef = float(self.cfg.ema_kl_coef)
        combat_aux_coef = float(self.cfg.combat_aux_coef)
        norm_ent = bool(self.cfg.norm_entropy)

        def loss_fn(
            tok_ids, tok_f, tok_n, opt_ids, opt_f, opt_n, deck_ids, deck_f, deck_n,
            ash_ids, seat_ctx, obs_mech,
            ref_logp, a, old, ad, ret, combat_tgt, combat_mask, entropy_coef,
        ):
            # Keep `drop_ids=False` on PPO/distill (`pi_train == pi_eval`).
            kw = dict(ash_ids=ash_ids, seat_ctx=seat_ctx, obs_mech=obs_mech)
            if use_combat:
                logits, values, combat_pred = model(
                    tok_ids, tok_f, tok_n, opt_ids, opt_f, opt_n, deck_ids, deck_f, deck_n,
                    return_combat=True, drop_ids=False, dtype=dt, **kw,
                )
            else:
                logits, values = model(
                    tok_ids, tok_f, tok_n, opt_ids, opt_f, opt_n, deck_ids, deck_f, deck_n,
                    drop_ids=False, dtype=dt, **kw,
                )
                combat_pred = None
            logp_all = nn.log_softmax(logits, axis=-1)
            logp = mx.take_along_axis(logp_all, a[:, None], axis=1).squeeze(1)
            ratio = mx.exp(logp - old)
            vf = ((values - ret) ** 2).mean()
            valid_o = mx.arange(logits.shape[1])[None, :] < opt_n[:, None]
            unmasked_n = valid_o.astype(mx.float32).sum(axis=-1)
            ent_row = -mx.where(valid_o, mx.exp(logp_all) * logp_all, 0.0).sum(axis=-1)
            if norm_ent:
                ent = (ent_row / mx.log(mx.maximum(unmasked_n, 2.0))).mean()
            else:
                ent = ent_row.mean()
            ema_kl = mx.array(0.0, dtype=mx.float32)
            if use_teacher:
                pg = distill_coef * mx.where(valid_o, mx.exp(ref_logp) * (ref_logp - logp_all), 0.0).sum(axis=-1).mean()
                loss = pg if separate_critic else pg + value_coef * vf
            else:
                pg = -mx.minimum(ratio * ad, mx.clip(ratio, 1.0 - clip, 1.0 + clip) * ad).mean()
                loss = pg - entropy_coef * ent
                if use_ema:
                    ema_kl = mx.where(valid_o, mx.exp(logp_all) * (logp_all - ref_logp), 0.0).sum(axis=-1).mean()
                    loss = loss + ema_kl_coef * ema_kl
                if not separate_critic:
                    loss = loss + value_coef * vf
            if z_coef > 0.0:
                lse = mx.logsumexp(logits, axis=-1)
                loss = loss + z_coef * (lse * lse).mean()
            closs = mx.array(0.0, dtype=mx.float32)
            if combat_pred is not None:
                pred = mx.take_along_axis(combat_pred, a[:, None, None], axis=1).squeeze(1)
                bce = nn.losses.binary_cross_entropy(
                    pred[:, :2], combat_tgt[:, :2], with_logits=True, reduction="none"
                ).mean(axis=-1)
                huber = nn.losses.smooth_l1_loss(
                    pred[:, 2:], combat_tgt[:, 2:], reduction="none"
                ).mean(axis=-1)
                c_count = combat_mask.sum()
                closs = ((bce + huber) * combat_mask).sum() / mx.maximum(c_count, 1.0)
                loss = loss + combat_aux_coef * closs
            kl = mx.stop_gradient(((ratio - 1.0) - (logp - old)).mean())
            clipped = mx.stop_gradient((mx.abs(ratio - 1.0) > clip).astype(mx.float32).mean())
            stats_vec = mx.stack([
                mx.stop_gradient(pg),
                mx.stop_gradient(vf),
                mx.stop_gradient(ent),
                kl,
                clipped,
                mx.stop_gradient(closs),
                mx.stop_gradient(ema_kl),
            ])
            return loss, stats_vec

        vg = nn.value_and_grad(model, loss_fn)

        # `nn.value_and_grad` calls `update()`; `mx.compile` needs outputs.
        @partial(mx.compile, inputs=[model.state], outputs=[model.state])
        def compiled(*args):
            (_, stats_vec), grads = vg(*args)
            return stats_vec, grads

        learner._compiled[key] = compiled
        return compiled

    def _critic_chunk(self):
        if self._critic_chunk_fn is None:
            critic = self.critic
            dt = self.compute_dtype
            value_coef = float(self.cfg.value_coef)
            dist_align = float(self.cfg.critic_dist_align)
            hl_sigma = float(self.cfg.hl_gauss_sigma)
            if dist_align > 0.0:
                def loss_fn(
                    tok_ids, tok_f, tok_n, deck_ids, deck_f, deck_n, ash_ids, seat_ctx, obs_mech,
                    ret, vps_rel, winner_rel, has_outcome,
                ):
                    v, gw_logits, vp_logits, seat_mask = critic(
                        tok_ids, tok_f, tok_n, deck_ids, deck_f, deck_n,
                        ash_ids=ash_ids, seat_ctx=seat_ctx, obs_mech=obs_mech, return_dist=True, dtype=dt,
                    )
                    vf = ((v - ret) ** 2).mean()
                    has_any = has_outcome.sum() > 0.0
                    dloss = mx.where(
                        has_any,
                        distributional_loss(
                            gw_logits, vp_logits, seat_mask, vps_rel, winner_rel,
                            hl_sigma=hl_sigma, sample_mask=has_outcome,
                        ),
                        mx.array(0.0, dtype=mx.float32),
                    )
                    return value_coef * (vf + dist_align * dloss), mx.stop_gradient(vf)
            else:
                def loss_fn(tok_ids, tok_f, tok_n, deck_ids, deck_f, deck_n, ash_ids, seat_ctx, obs_mech, ret):
                    v = critic(
                        tok_ids, tok_f, tok_n, deck_ids, deck_f, deck_n,
                        ash_ids=ash_ids, seat_ctx=seat_ctx, obs_mech=obs_mech, dtype=dt,
                    )
                    vf = ((v - ret) ** 2).mean()
                    return value_coef * vf, mx.stop_gradient(vf)

            vg = nn.value_and_grad(critic, loss_fn)

            @partial(mx.compile, inputs=[critic.state], outputs=[critic.state])
            def compiled(*args):
                (_, vf), grads = vg(*args)
                return vf, grads

            self._critic_chunk_fn = compiled
        return self._critic_chunk_fn

    def _clip_critic_grads(self, grads):
        if self._critic_clip_fn is None:
            @mx.compile
            def _clip(g):
                return optim.clip_grad_norm(g, 1.0)[0]

            self._critic_clip_fn = _clip
        return self._critic_clip_fn(grads)

    def _apply_critic_grads(self, grads, sync=True):
        if self._critic_step_fn is None:
            state = [self.critic.state, self.critic_opt.state]

            @partial(mx.compile, inputs=state, outputs=state)
            def _step(g):
                self.critic_opt.update(self.critic, g)

            self._critic_step_fn = _step
        self._critic_step_fn(grads)
        if sync:
            mx.eval(self.critic.state, self.critic_opt.state)

    def _sidecar_critic_grad_fn(self):
        if self._sidecar_critic_fn is None:
            critic = self.critic
            dt = self.compute_dtype
            coef = float(self.cfg.dist_critic_coef)
            hl_sigma = float(self.cfg.hl_gauss_sigma)

            def loss_fn(tok_ids, tok_f, tok_n, deck_ids, deck_f, deck_n, ash_ids, seat_ctx, obs_mech, vps_rel, winner_rel):
                _, gw_logits, vp_logits, seat_mask = critic(
                    tok_ids, tok_f, tok_n, deck_ids, deck_f, deck_n,
                    ash_ids=ash_ids, seat_ctx=seat_ctx, obs_mech=obs_mech, return_dist=True, dtype=dt,
                )
                dloss = distributional_loss(gw_logits, vp_logits, seat_mask, vps_rel, winner_rel, hl_sigma=hl_sigma)
                return coef * dloss, mx.stop_gradient(dloss)

            vg = nn.value_and_grad(critic, loss_fn)

            @partial(mx.compile, inputs=[critic.state], outputs=[critic.state])
            def compiled(*args):
                (_, dloss), grads = vg(*args)
                grads, _ = optim.clip_grad_norm(grads, 1.0)
                return dloss, grads

            self._sidecar_critic_fn = compiled
        return self._sidecar_critic_fn

    def _sidecar_critic_step_grads(self, part):
        """Compute distributional Critic gradients for a minibatch of
        perspective-randomized completed sidecar items (folded into `acc_c`)."""
        rows_c = [x.get("critic_row", x.get("row")) for x in part]
        vps_mx = mx.array(np.stack([x.get("critic_vps_rel", x.get("vps_rel")) for x in part]), dtype=mx.float32)
        win_mx = mx.array([x.get("critic_winner_rel", x.get("winner_rel")) for x in part], dtype=mx.int32)
        c_args = collate_critic(rows_c)
        return self._sidecar_critic_grad_fn()(*c_args, vps_mx, win_mx)

    def _sidecar_aux_grad_fn(self):
        if self._sidecar_aux_fn is None:
            model = self.model
            dt = self.compute_dtype
            c_deck = float(self.cfg.aux_deck_coef)
            c_oust = float(self.cfg.aux_oust_coef)
            c_ret = float(self.cfg.aux_return_coef)
            c_hand = float(self.cfg.aux_hand_coef)
            hl_sigma = float(self.cfg.hl_gauss_sigma)

            def loss_fn(
                tok_ids, tok_f, tok_n, deck_ids, deck_f, deck_n,
                ash_ids, seat_ctx, obs_mech,
                tgt_opp_deck, tgt_opp_hand, tgt_alive, tgt_vps, tgt_winner, tgt_next_oust,
            ):
                # `drop_ids=True`: card-only ID dropout on sidecar + BC only.
                aux = model.forward_aux(
                    tok_ids, tok_f, tok_n, deck_ids, deck_f, deck_n,
                    drop_ids=True, dtype=dt, ash_ids=ash_ids, seat_ctx=seat_ctx, obs_mech=obs_mech,
                )
                opp_deck_pred, next_oust_logits, seat_gw_logits, seat_vp_logits, opp_hand_logits, seat_mask = aux
                opp_mask = seat_mask[:, 1:].astype(mx.float32)
                deck_l = (
                    nn.losses.smooth_l1_loss(opp_deck_pred[:, 1:], tgt_opp_deck[:, 1:], reduction="none").mean(axis=-1)
                    * opp_mask
                ).sum() / mx.maximum(opp_mask.sum(), 1.0)
                live_mask = (tgt_alive > 0) & seat_mask
                oust_logits = mx.where(live_mask, next_oust_logits, mx.array(-1e9, dtype=mx.float32))
                has_oust = (tgt_next_oust >= 0).astype(mx.float32)
                oust_ce = nn.losses.cross_entropy(oust_logits, mx.maximum(tgt_next_oust, 0), reduction="none")
                oust_l = (oust_ce * has_oust).sum() / mx.maximum(has_oust.sum(), 1.0)
                ret_l = distributional_loss(
                    seat_gw_logits, seat_vp_logits, seat_mask, tgt_vps, tgt_winner, hl_sigma=hl_sigma
                )
                live_opp = ((tgt_alive[:, 1:] > 0) & seat_mask[:, 1:]).astype(mx.float32)
                hand_bce = nn.losses.binary_cross_entropy(
                    opp_hand_logits[:, 1:], tgt_opp_hand[:, 1:], with_logits=True, reduction="none"
                ).mean(axis=-1)
                hand_l = (hand_bce * live_opp).sum() / mx.maximum(live_opp.sum(), 1.0)
                total = c_deck * deck_l + c_oust * oust_l + c_ret * ret_l + c_hand * hand_l
                stats_v = mx.stack([
                    mx.stop_gradient(deck_l),
                    mx.stop_gradient(oust_l),
                    mx.stop_gradient(ret_l),
                    mx.stop_gradient(hand_l),
                ])
                return total, stats_v

            vg = nn.value_and_grad(model, loss_fn)
            state = [model.state, mx.random.state]

            @partial(mx.compile, inputs=state, outputs=state)
            def compiled(*args):
                (_, stats_v), grads = vg(*args)
                grads, _ = optim.clip_grad_norm(grads, 1.0)
                return stats_v, grads

            self._sidecar_aux_fn = compiled
        return self._sidecar_aux_fn

    def _sidecar_aux_step_grads(self, part):
        """Compute Policy `T_SEAT` aux gradients for a minibatch of completed
        sidecar items (folded into `acc_p` alongside PPO/distill gradients)."""
        rows_p = [x["row"] for x in part]
        t_args = collate_tokens(rows_p)
        vps_mx = mx.array(np.stack([x["vps_rel"] for x in part]), dtype=mx.float32)
        win_mx = mx.array([x["winner_rel"] for x in part], dtype=mx.int32)
        opp_deck = mx.array(np.stack([x["opp_deck"] for x in part]).astype(np.float32))
        opp_hand = mx.array(np.stack([x["opp_hand"] for x in part]).astype(np.float32))
        alive = mx.array(np.stack([x["seat_alive"] for x in part]), dtype=mx.int32)
        next_oust = mx.array([x["next_oust_rel"] for x in part], dtype=mx.int32)
        return self._sidecar_aux_grad_fn()(
            *t_args,
            opp_deck, opp_hand, alive, vps_mx, win_mx, next_oust,
        )

    def _sample_critic_sidecar(self, sidecar_all):
        mb = max(1, self.cfg.sidecar_batch)
        h_items = self.human_critic_items
        h_rate = float(self.cfg.sidecar_human_rate) if h_items else 0.0
        n_h = min(len(h_items), int(round(mb * h_rate))) if h_rate > 0.0 else 0
        n_s = min(len(sidecar_all), mb - n_h)
        part = []
        if n_s > 0:
            pick = self.rng.choice(len(sidecar_all), n_s, replace=False)
            part.extend(sidecar_all[int(i)] for i in pick)
        if n_h > 0:
            hpick = self.rng.choice(len(h_items), n_h, replace=False)
            part.extend(h_items[int(i)] for i in hpick)
        return part

    def _bc_grad_fn(self, learner):
        eps = float(self.cfg.bc_label_smooth)
        z_coef = float(self.cfg.z_loss_coef)
        key = ("bc", eps, z_coef, self.compute_dtype, learner.model.training)
        fn = learner._compiled.get(key)
        if fn is not None:
            return fn
        model = learner.model
        dt = self.compute_dtype

        def loss_fn(
            tok_ids, tok_f, tok_n, opt_ids, opt_f, opt_n, deck_ids, deck_f, deck_n,
            ash_ids, seat_ctx, obs_mech, bias, chosen, scale,
        ):
            logits, _ = model(
                tok_ids, tok_f, tok_n, opt_ids, opt_f, opt_n, deck_ids, deck_f, deck_n,
                drop_ids=True, dtype=dt, ash_ids=ash_ids, seat_ctx=seat_ctx, obs_mech=obs_mech,
            )
            logits = logits + bias
            logp = nn.log_softmax(logits, axis=-1)
            ce = -mx.take_along_axis(logp, chosen[:, None], axis=1).squeeze(1)
            if eps > 0.0:
                valid = (bias > -1e8) & (mx.arange(logits.shape[1])[None, :] < opt_n[:, None])
                n_valid = mx.maximum(valid.astype(mx.float32).sum(axis=-1), 1.0)
                smooth = -mx.where(valid, logp, 0.0).sum(axis=-1) / n_valid
                nll = ((1.0 - eps) * ce + eps * smooth).mean()
            else:
                nll = ce.mean()
            total = scale * nll
            if z_coef > 0.0:
                lse = mx.logsumexp(logits, axis=-1)
                total = total + scale * z_coef * (lse * lse).mean()
            return total, mx.stop_gradient(nll)

        vg = nn.value_and_grad(model, loss_fn)
        state = [model.state, mx.random.state]

        @partial(mx.compile, inputs=state, outputs=state)
        def compiled(*args):
            (_, nll), grads = vg(*args)
            grads, _ = optim.clip_grad_norm(grads, 1.0)
            return nll, grads

        learner._compiled[key] = compiled
        return compiled

    def _bc_step_grads(self, learner, pairs, scale):
        rows_p = [r for r, _ in pairs]
        b = collate(rows_p)
        bias = collate_bias(rows_p, b["opt_ids"].shape[1])
        chosen = mx.array([c for _, c in pairs], dtype=mx.int32)
        return self._bc_grad_fn(learner)(
            b["tok_ids"], b["tok_f"], b["tok_n"],
            b["opt_ids"], b["opt_f"], b["opt_n"],
            b["deck_ids"], b["deck_f"], b["deck_n"],
            b["ash_ids"], b["seat_ctx"], b["obs_mech"],
            bias, chosen, mx.array(scale, dtype=mx.float32),
        )

    def _bc_coef(self, it=None):
        cfg = self.cfg
        if it is None or cfg.bc_coef_final == 1.0:
            return cfg.bc_coef
        done = (it - self.start) / max(1, cfg.iterations - self.start)
        mult = cfg.bc_coef_final + 0.5 * (1.0 - cfg.bc_coef_final) * (1.0 + math.cos(math.pi * done))
        return cfg.bc_coef * mult

    def update(self, learner, samples, bc_coef=None):
        cfg = self.cfg
        if not samples:
            return {}
        if bc_coef is None:
            bc_coef = cfg.bc_coef
        adv = np.array([s[3] for s in samples], np.float32)
        adv = (adv - adv.mean()) / (adv.std() + 1e-8)
        losses, bc, combat_losses, ema_kls, aux_vals, dist_crit = [], [], [], [], [], []
        combat_n = 0
        critic = self.critic is not None and learner.agent == 0
        critic_align = critic and cfg.critic_dist_align > 0.0
        warming = critic and self.warmup > 0
        use_combat = learner.model.opt_q is not None and not warming and cfg.combat_aux_coef > 0
        use_ref = (self.teacher is not None) or (self.ema_model is not None and learner.agent == 0)
        sidecar_all = [x for b in self.sidecar_queue for x in b] if (self.sidecar_enabled and learner.agent == 0) else []
        sidecar_items = (
            sidecar_all
            if (
                sidecar_all
                and not warming
                and (cfg.aux_deck_coef > 0 or cfg.aux_oust_coef > 0 or cfg.aux_return_coef > 0 or cfg.aux_hand_coef > 0)
            )
            else []
        )
        do_sidecar_critic = critic and cfg.dist_critic_coef > 0.0 and (bool(sidecar_all) or bool(self.human_critic_items))
        sidecar_every = max(1, cfg.sidecar_every)
        ent_coef_mx = mx.array(self.entropy_coef, dtype=mx.float32)
        for _ in range(cfg.epochs):
            for idx in self.minibatches(samples):
                totals = np.zeros(5)
                acc_p = None
                acc_c = None
                parts = self.chunks(samples, idx)
                chunk_stats = []
                for part in parts:
                    w = len(part) / len(idx)
                    rows_p = [samples[i][0] for i in part]
                    batch = collate(rows_p)
                    o_w = batch["opt_ids"].shape[1]
                    a = mx.array([samples[i][1] for i in part], dtype=mx.int32)
                    old = mx.array([samples[i][2] for i in part], dtype=mx.float32)
                    ad = mx.array(adv[part], dtype=mx.float32)
                    ret = mx.array([samples[i][4] for i in part], dtype=mx.float32)

                    if warming:
                        logits, _ = learner.model.compiled_eval(dtype=self.compute_dtype)(
                            *eval_args(batch)
                        )
                        logp_all = nn.log_softmax(logits, axis=-1)
                        logp = mx.take_along_axis(logp_all, a[:, None], axis=1).squeeze(1)
                        ratio = mx.exp(logp - old)
                        valid_o = mx.arange(o_w)[None, :] < batch["opt_n"][:, None]
                        unmasked_n = valid_o.astype(mx.float32).sum(axis=-1)
                        ent_row = -mx.where(valid_o, mx.exp(logp_all) * logp_all, 0.0).sum(axis=-1)
                        ent = (
                            (ent_row / mx.log(mx.maximum(unmasked_n, 2.0))).mean()
                            if cfg.norm_entropy
                            else ent_row.mean()
                        )
                        pg = -mx.minimum(ratio * ad, mx.clip(ratio, 1.0 - cfg.clip, 1.0 + cfg.clip) * ad).mean()
                        kl = ((ratio - 1.0) - (logp - old)).mean()
                        clipped = (mx.abs(ratio - 1.0) > cfg.clip).astype(mx.float32).mean()
                        stats_vec = mx.stack([
                            pg, mx.array(0.0, dtype=mx.float32), ent, kl, clipped,
                            mx.array(0.0, dtype=mx.float32), mx.array(0.0, dtype=mx.float32),
                        ])
                        ci_count = 0
                    else:
                        if use_combat:
                            c_tgt_np = np.zeros((len(part), 4), np.float32)
                            c_mask_np = np.zeros(len(part), np.float32)
                            ci_count = 0
                            for k, i in enumerate(part):
                                if samples[i][5] is not None:
                                    c_tgt_np[k] = samples[i][5]
                                    c_mask_np[k] = 1.0
                                    ci_count += 1
                            combat_tgt = mx.array(c_tgt_np)
                            combat_mask = mx.array(c_mask_np)
                        else:
                            ci_count = 0
                            combat_tgt = mx.zeros((len(part), 4), dtype=mx.float32)
                            combat_mask = mx.zeros((len(part),), dtype=mx.float32)
                        ref_lp = (
                            collate_ref_logp([samples[i][6] for i in part], o_w)
                            if use_ref
                            else mx.zeros((len(part), o_w), dtype=mx.float32)
                        )
                        stats_vec, g_p = self._policy_chunk_fn(learner, use_combat, critic)(
                            batch["tok_ids"], batch["tok_f"], batch["tok_n"],
                            batch["opt_ids"], batch["opt_f"], batch["opt_n"],
                            batch["deck_ids"], batch["deck_f"], batch["deck_n"],
                            batch["ash_ids"], batch["seat_ctx"], batch["obs_mech"],
                            ref_lp, a, old, ad, ret, combat_tgt, combat_mask, ent_coef_mx,
                        )
                        if w == 1.0:
                            acc_p = g_p if acc_p is None else tree_map(lambda x, y: x + y, acc_p, g_p)
                        else:
                            w_mx = mx.array(w, dtype=mx.float32)
                            acc_p = (
                                tree_map(lambda y: w_mx * y, g_p)
                                if acc_p is None
                                else tree_map(lambda x, y: x + w_mx * y, acc_p, g_p)
                            )

                    if critic:
                        c_args = collate_critic(rows_p)
                        if critic_align:
                            vps_np = np.zeros((len(part), 5), np.float32)
                            win_np = np.full((len(part),), 5, np.int32)
                            has_np = np.zeros((len(part),), np.float32)
                            for k, i in enumerate(part):
                                oc = samples[i][7]
                                if oc is not None:
                                    vps_np[k] = oc[0]
                                    win_np[k] = oc[1]
                                    has_np[k] = 1.0
                            vf_c, g_c = self._critic_chunk()(
                                *c_args, ret, mx.array(vps_np), mx.array(win_np), mx.array(has_np)
                            )
                        else:
                            vf_c, g_c = self._critic_chunk()(*c_args, ret)
                        if w == 1.0:
                            acc_c = g_c if acc_c is None else tree_map(lambda x, y: x + y, acc_c, g_c)
                        else:
                            w_mx = mx.array(w, dtype=mx.float32)
                            acc_c = (
                                tree_map(lambda y: w_mx * y, g_c)
                                if acc_c is None
                                else tree_map(lambda x, y: x + w_mx * y, acc_c, g_c)
                            )
                    else:
                        vf_c = None

                    if len(parts) > 1:
                        # Bound peak memory between chunks.
                        eval_list = [stats_vec]
                        if acc_p is not None:
                            eval_list.append(acc_p)
                        if acc_c is not None:
                            eval_list.append(acc_c)
                        if vf_c is not None:
                            eval_list.append(vf_c)
                        mx.eval(*eval_list)
                    chunk_stats.append((w, ci_count, stats_vec, vf_c))

                if acc_p is not None:
                    acc_p = learner.clip_grads(acc_p)
                if acc_c is not None:
                    acc_c = self._clip_critic_grads(acc_c)

                nll_mx = None
                sv_aux_mx = None
                dloss_mx = None
                used_rand = False
                if self.bc and learner.agent == 0 and not warming and bc_coef > 0 and len(losses) % cfg.bc_every == 0:
                    pick = self.rng.choice(
                        len(self.bc), min(cfg.bc_batch, len(self.bc)), replace=False, p=self.bc_p
                    )
                    nll_mx, g_bc = self._bc_step_grads(learner, [self.bc[i] for i in pick], cfg.bc_every * bc_coef)
                    acc_p = g_bc if acc_p is None else tree_map(lambda x, y: x + y, acc_p, g_bc)
                    used_rand = True

                if sidecar_items and len(losses) % sidecar_every == 0:
                    spick = self.rng.choice(
                        len(sidecar_items), min(cfg.sidecar_batch, len(sidecar_items)), replace=False
                    )
                    sv_aux_mx, g_aux = self._sidecar_aux_step_grads([sidecar_items[i] for i in spick])
                    acc_p = g_aux if acc_p is None else tree_map(lambda x, y: x + y, acc_p, g_aux)
                    used_rand = True

                if do_sidecar_critic and len(losses) % sidecar_every == 0:
                    cpart = self._sample_critic_sidecar(sidecar_all)
                    if cpart:
                        dloss_mx, g_c_side = self._sidecar_critic_step_grads(cpart)
                        acc_c = g_c_side if acc_c is None else tree_map(lambda x, y: x + y, acc_c, g_c_side)

                mb_eval = []
                if len(parts) == 1:
                    _, _, sv0, vf0 = chunk_stats[0]
                    mb_eval.append(sv0)
                    if vf0 is not None:
                        mb_eval.append(vf0)
                if not warming and acc_p is not None:
                    learner.apply_grads(acc_p, sync=False)
                    mb_eval.extend((learner.model.state, learner.opt.state))
                if critic and acc_c is not None:
                    self._apply_critic_grads(acc_c, sync=False)
                    mb_eval.extend((self.critic.state, self.critic_opt.state))
                if nll_mx is not None:
                    mb_eval.append(nll_mx)
                if sv_aux_mx is not None:
                    mb_eval.append(sv_aux_mx)
                if dloss_mx is not None:
                    mb_eval.append(dloss_mx)
                if used_rand:
                    mb_eval.append(mx.random.state)
                if mb_eval:
                    mx.eval(*mb_eval)

                for w, ci_count, stats_vec, vf_c in chunk_stats:
                    sv = np.asarray(stats_vec, dtype=np.float64)
                    if vf_c is not None:
                        sv[1] = float(vf_c.item())
                    totals += w * sv[:5]
                    if use_combat and ci_count > 0:
                        combat_losses.append(float(sv[5]))
                        combat_n += ci_count
                    if self.ema_model is not None and learner.agent == 0 and not warming:
                        ema_kls.append(float(sv[6]))
                if nll_mx is not None:
                    bc.append(float(nll_mx.item()))
                if sv_aux_mx is not None:
                    aux_vals.append(np.asarray(sv_aux_mx, dtype=np.float64))
                if dloss_mx is not None:
                    dist_crit.append(float(dloss_mx.item()))
                losses.append(totals)
        pg, vf, ent, kl, clipfrac = np.mean(losses, 0)
        last = np.mean(losses[-max(1, len(losses) // cfg.epochs) :], 0)
        out = {"distill" if self.teacher is not None else "pg": pg, "vf": vf, "entropy": ent, "kl": last[3], "clipfrac": last[4]}
        if bc:
            out["bc_nll"] = float(np.mean(bc))
        if combat_losses:
            out["combat_loss"] = float(np.mean(combat_losses))
            out["combat_n"] = combat_n
        if ema_kls:
            out["ema_kl"] = float(np.mean(ema_kls))
        if aux_vals:
            m = np.mean(aux_vals, axis=0)
            out["aux_deck"] = float(m[0])
            out["aux_oust"] = float(m[1])
            out["aux_return"] = float(m[2])
            out["aux_hand"] = float(m[3])
        if sidecar_all:
            out["sidecar_n"] = len(sidecar_all)
        if dist_crit:
            out["dist_critic"] = float(np.mean(dist_crit))
        return out

    def imitation_loss(self, model, pairs):
        """The policy's mean -log p of the humans' choices in `pairs` (row,
        chosen), and how often it is the policy's favourite."""
        rows_p = [r for r, _ in pairs]
        b = collate(rows_p)
        bias = collate_bias(rows_p, b["opt_ids"].shape[1])
        logits, _ = forward(model, b, dtype=self.compute_dtype)
        logits = logits + bias
        chosen = mx.array([c for _, c in pairs], dtype=mx.int32)
        logp = nn.log_softmax(logits, axis=-1)
        nll = -mx.take_along_axis(logp, chosen[:, None], axis=1).squeeze(1).mean()
        acc = (mx.argmax(logits, axis=-1) == chosen).astype(mx.float32).mean()
        return nll, float(acc.item())

    def imitation_check(self):
        """The held-out human choices' loss and agreement (and the trained
        ones', on as many), the policy in eval mode."""
        out = {}
        for name, pairs in (("bc_val", self.bc_held), ("bc_fit", self.bc[: min(len(self.bc_held), 1024) or 512])):
            if not pairs:
                continue
            n, nll, acc = 0, 0.0, 0.0
            for k in range(0, len(pairs), 256):
                part = pairs[k : k + 256]
                a, b = self.imitation_loss(self.model, part)
                nll, acc, n = nll + float(a.item()) * len(part), acc + b * len(part), n + len(part)
            out[f"{name}_nll"], out[f"{name}_acc"] = round(nll / n, 4), round(acc / n, 4)
        return out

    def evaluate(self, opponents, games, seed=0):
        tables = self.evaluation_tables(opponents, games)
        return self.played(self.eval_pool(tables, 10_000 + 1_000 * seed), games, seed)

    def evaluate_2v2(self, opponent, games, seed=0):
        """4-seat mirror-pair evaluation (`["net:0", opp, "net:0", opp]` across
        rotations) to detect 1v3 fish-farming early."""
        tables = [
            self.pinned({"seats": ["net:0", opponent, "net:0", opponent] if g % 2 == 0 else [opponent, "net:0", opponent, "net:0"]})
            for g in range(games)
        ]
        return self.played(self.eval_pool(tables, 30_000 + 1_000 * seed), games, seed)

    def evaluation_tables(self, opponents, games):
        return [self.pinned({"seats": seats}) for seats in eval_tables(opponents, games)]

    def held_tables(self, games):
        tables = []
        for g in range(games):
            i = g % len(self.held_starts)
            (_, _, n), winner = self.held_starts[i]
            tables.append({**self.league.spec(n, winner, evaluation=True), "start": i})
        return tables

    def evaluate_held(self, games, seed=0):
        replays = [r[1] for r, _ in self.held_starts]
        return self.played(self.eval_pool(self.held_tables(games), 20_000 + 1_000 * seed, replays), games, seed)

    def eval_pool(self, tables, seed, replays=()):
        return zvtes_py.GamePool(
            len(tables),
            tables[0]["seats"],
            seed=seed + self.cfg.seed,
            decks=self.decks,
            budget=self.cfg.budget,
            tables=tables,
            obs=self.cfg.obs,
            net_obs=self.net_obs,
            politics=self.cfg.politics,
            coalition_politics=self.cfg.coalition_politics,
            chores=self.cfg.chores,
            replays=list(replays),
            habits=self.cfg.habits,
            refill=False,
        )

    def played(self, pool, games, seed):
        rng = np.random.default_rng(seed)
        vps, wins, turns, done, truncated, timeouts = [], 0, [], 0, 0, 0
        by_start = {}
        while done < games:
            actions, _, _ = act(
                self.nets(), pool.observe(), rng, self.temperatures(True), dtype=self.compute_dtype,
                budget=self.cfg.attention_budget,
            )
            for ep in pool.act(actions.tolist()):
                if ep["game"] >= games:
                    continue
                done += 1
                truncated += ep["truncated"]
                timeouts += int(timed_out(ep))
                turns.append(ep["turns"])
                v, w = scores(ep)
                for s, kind in enumerate(ep["seats"]):
                    if kind == "net:0":
                        vps.append(float(v[s]))
                        wins += bool(w[s])
                        if "start" in ep:
                            tally = by_start.setdefault(ep["start"][0], [0, 0])
                            tally[0] += bool(w[s])
                            tally[1] += 1
        gw = wins / games
        out = {
            "vps": round(float(np.mean(vps)), 3),
            "gw": round(gw, 3),
            "vps_2se": round(2 * float(np.std(vps)) / np.sqrt(len(vps)), 3),
            "gw_2se": round(2 * np.sqrt(gw * (1 - gw) / games), 3),
            "turns": round(float(np.mean(turns)), 1),
            "timeouts": timeouts,
            "truncated": truncated,
        }
        return out | ({"by_start": {str(k): by_start[k] for k in sorted(by_start)}} if by_start else {})

    def _update_ema(self, it=0):
        if self.ema_model is None:
            return
        sync_every = int(self.cfg.ema_sync_every)
        cur = state_dict(self.model)
        if sync_every > 0:
            if it > 0 and it % sync_every == 0:
                load_state_dict(self.ema_model, {k: mx.array(v) for k, v in cur.items()})
                mx.eval(self.ema_model.parameters())
            return
        d = float(self.cfg.ema_decay)
        old = state_dict(self.ema_model)
        load_state_dict(self.ema_model, {k: d * old[k] + (1.0 - d) * cur[k] for k in old})
        mx.eval(self.ema_model.parameters())

    def _checkpoint_payload(self, it):
        sections = {
            "model": state_dict(self.model),
            "optimizer": flatten_opt_state(self.learner.opt),
        }
        meta = {
            "iteration": it,
            "config": dataclasses.asdict(self.cfg),
            "pfsp": self.league.state() if self.league else {},
            "best": self.best,
            "entropy_coef": self.entropy_coef,
            "vocab": self.vocab,
            "shaping": self.shaping_state(),
        }
        if self.critic is not None:
            sections["critic"] = state_dict(self.critic)
            sections["critic_optimizer"] = flatten_opt_state(self.critic_opt)
            meta["critic_warmup"] = self.warmup
        if self.ema_model is not None:
            sections["ema"] = state_dict(self.ema_model)
        if self.exploiter:
            sections["exploiter"] = state_dict(self.exploiter.model)
            sections["exploiter_optimizer"] = flatten_opt_state(self.exploiter.opt)
        return sections, meta

    def checkpoint(self, it):
        sections, meta = self._checkpoint_payload(it)
        save_checkpoint(self.out / "model.safetensors", sections, meta)
        return sections, meta

    def release(self):
        if not (self.device == mx.gpu and sys.platform == "darwin"):
            mx.clear_cache()

    def run(self):
        cfg = self.cfg
        log = open(self.out / "metrics.jsonl", "a")
        for it in range(self.start, cfg.iterations + 1):
            t0 = time.perf_counter()
            done = (it - self.start) / max(1, cfg.iterations - self.start)
            taper = 1 - (1 - cfg.lr_final) * done
            lr = cfg.lr * taper
            bc_coef = self._bc_coef(it)
            opts = [(learner.opt, learner.lr * taper) for learner in self.learners()]
            if self.critic is not None:
                opts.append((self.critic_opt, lr))
            for opt, rate in opts:
                opt.learning_rate = rate
            for learner in self.learners():
                learner.model.eval()
            if self.critic is not None:
                self.critic.eval()
            samples, stats = self.rollout()
            self.release()
            t1 = time.perf_counter()
            metrics = {}
            warming = self.warmup > 0
            for learner in self.learners():
                learner.model.train()
                if learner.agent == 0 and self.critic is not None:
                    self.critic.train()
                m = self.update(learner, samples[learner.agent], bc_coef=bc_coef)
                prefix = "" if learner.agent == 0 else "exploiter_"
                metrics.update({prefix + k: v for k, v in m.items()})
                learner.model.eval()
                if learner.agent == 0 and self.critic is not None:
                    self.critic.eval()
            if not warming:
                self._update_ema(it)
            self.release()
            if self.bc and (it % cfg.eval_every == 0 or it == cfg.iterations):
                metrics.update(self.imitation_check())
            t2 = time.perf_counter()
            self.warmup = max(0, self.warmup - 1)
            if cfg.entropy_target > 0 and "entropy" in metrics and not warming and self.teacher is None:
                up = metrics["entropy"] < cfg.entropy_target
                self.entropy_coef *= cfg.entropy_step if up else 1 / cfg.entropy_step
                self.entropy_coef = min(max(self.entropy_coef, 1e-3), 0.2)
            stats["turns"] = round(stats["turns"] / max(stats["episodes"], 1), 1)
            row = {
                "iteration": it,
                "samples": len(samples[0]),
                "rollout_s": round(t1 - t0, 2),
                "update_s": round(t2 - t1, 2),
                "lr": float(f"{lr:.3g}"),
                **({"critic_warmup": True} if warming else {}),
                "entropy_coef": float(f"{self.entropy_coef:.3g}"),
                **stats,
                **{k: round(float(v), 4) for k, v in metrics.items()},
                "habits": {k: list(v) for k, v in self.pool.habits().items()},
            }
            if self.league:
                if self.league.step():
                    self.league.retire_exploiter(it, self.exploiter.model)
                    self.exploiter.restart(state_dict(self.model), self.exploiter.lr)
                    row["exploiter_retired"] = True
                if it % cfg.snapshot_every == 0 and (not self.league.frozen or cfg.hybrid_snapshots):
                    self.league.add(it, self.model)
            if it % cfg.eval_every == 0 or it == cfg.iterations:
                frozen = self.league.candidates() if self.league and self.league.frozen else []
                if not frozen:
                    row["vs_random"] = self.evaluate(["random"] * 4, cfg.eval_games)
                bots = not frozen or cfg.bots_every > 0 and (
                    it % cfg.bots_every < cfg.eval_every or it == cfg.iterations
                )
                if bots:
                    row["vs_bots4"] = self.evaluate(["aggro", "wall", "aggro"], cfg.eval_games)
                    row["vs_bots5"] = self.evaluate(["aggro", "wall", "aggro", "wall"], cfg.eval_games)
                if frozen:
                    sel = [[frozen[k % len(frozen)] for k in range(n - 1)] for n in TABLES]
                    row["vs_frozen4"] = self.evaluate(sel[0], cfg.eval_games)
                    row["vs_frozen5"] = self.evaluate(sel[1], cfg.eval_games)
                    row["vs_2v2"] = self.evaluate_2v2(frozen[0], max(4, cfg.eval_games // 2))
                    if cfg.habit_seats > 0:
                        punish = [[k + HABITS for k in t] for t in sel]
                        row["vs_habits4"] = self.evaluate(punish[0], cfg.eval_games)
                        row["vs_habits5"] = self.evaluate(punish[1], cfg.eval_games)
                    if cfg.held_games:
                        row["vs_held"] = self.evaluate_held(cfg.held_games)
                    row["pfsp"] = {
                        label(k, self.league.frozen_labels): round(v, 2)
                        for k, v in sorted(self.league.p.items())
                    }
                    first = (row["vs_frozen4"], row["vs_frozen5"])
                else:
                    sel = [["aggro", "wall", "aggro"], ["aggro", "wall", "aggro", "wall"]]
                    first = (row["vs_bots4"], row["vs_bots5"])
                if self.league and not frozen and self.league.latest() is not None:
                    snap = f"net:{self.league.latest()}"
                    row["vs_snapshot"] = self.evaluate([snap] * 4, cfg.eval_games)
                    row["pfsp"] = {label(k): round(v, 2) for k, v in sorted(self.league.p.items())}
                w2 = float(cfg.best_2v2_weight) if frozen else 0.0
                e2_first = row.get("vs_2v2") if w2 > 0.0 else None
                score = selection(*first, cfg.gw_weight, e2=e2_first, w2=w2)
                better = False
                if score > self.best - cfg.best_margin:
                    scores_list = [score]
                    for k in range(1, cfg.best_seeds):
                        b4 = self.evaluate(sel[0], cfg.eval_games, seed=k)
                        b5 = self.evaluate(sel[1], cfg.eval_games, seed=k)
                        b2 = (
                            self.evaluate_2v2(frozen[0], max(4, cfg.eval_games // 2), seed=k)
                            if w2 > 0.0
                            else None
                        )
                        scores_list.append(selection(b4, b5, cfg.gw_weight, e2=b2, w2=w2))
                    mean = float(np.mean(scores_list))
                    row["frozen_mean" if frozen else "bots_mean"] = round(mean, 3)
                    better = mean > self.best
                    if better:
                        self.best = mean
                        row["best"] = True
                sections, meta = self.checkpoint(it)
                if better:
                    save_checkpoint(self.out / "best.safetensors", sections, meta)
                if cfg.keep_evals:
                    save_checkpoint(self.out / f"it-{it}.safetensors", sections, meta)
            self.release()
            print(json.dumps(row), flush=True)
            log.write(json.dumps(row) + "\n")
            log.flush()


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    for f in dataclasses.fields(Config):
        kind = type(f.default)
        if kind is bool:
            kind = lambda s: s.lower() in ("1", "true", "yes")  # noqa: E731
        parser.add_argument("--" + f.name.replace("_", "-"), type=kind, default=f.default)
    args = parser.parse_args()
    Trainer(Config(**vars(args))).run()


if __name__ == "__main__":
    main()
