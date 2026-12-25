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
import itertools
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

from train.league import EXP, EXPLOITER, HABITS, TABLES, League, deck_list, label, net_id
from train.model import (
    Critic,
    Policy,
    distributional_loss,
    flatten_opt_state,
    load_checkpoint,
    load_opt_state,
    load_state_dict,
    load_value,
    remap_vocab,
    save_checkpoint,
    state_dict,
)

# Capture hardware default before any test sets CPU mode.
_AUTO_DEVICE = mx.default_device()

# Matches `crates/policy/src/profiles.rs::NETWORK.nudges` for legacy `obs <= 5`
# checkpoints when their config predates explicit `*_bonus` keys.
SERVED_NUDGES = {
    "rescue": 6.0,
    "pass": 0.0,
    "reaction": 0.0,
    "bleed": 4.0,
    "idle": 3.0,
    "draw": 7.0,
    "stuck": 6.0,
    "nightmare": 6.0,
}


def checkpoint_nudges(ocfg):
    """Nudges dict for a frozen opponent or teacher checkpoint config."""
    if any(f"{k}_bonus" in ocfg for k in SERVED_NUDGES):
        return {k: float(ocfg.get(f"{k}_bonus", 0.0)) for k in SERVED_NUDGES}
    if ocfg.get("obs", 1) < 6:
        return dict(SERVED_NUDGES)
    return {k: 0.0 for k in SERVED_NUDGES}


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
    # `B3` per-seat GRU episodic memory (truncated BPTT) + 2-round
    # board-advantage auxiliary head (never alters true VP/GW reward).
    gru: bool = False
    bptt: int = 16
    board_aux_coef: float = 0.1
    # The observation the learner reads (`zvtes_env::obs::Version`).
    obs: int = 3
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
    # The nudges (`zvtes_policy::Nudges`).
    rescue_bonus: float = 0.0
    pass_bonus: float = 0.0
    reaction_bonus: float = 0.0
    bleed_bonus: float = 0.0
    idle_bonus: float = 0.0
    draw_bonus: float = 0.0
    stuck_bonus: float = 0.0
    nightmare_bonus: float = 0.0
    nudge_from: int = 0
    nudge_until: int = 0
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


def device_of(name):
    """Map device name (`auto`, `gpu`, `metal`, `mps`, `cuda`, `cpu`) to an
    MLX device."""
    if name == "auto":
        return _AUTO_DEVICE
    if name in ("gpu", "metal", "mps", "cuda"):
        return mx.gpu
    if name == "cpu":
        return mx.cpu
    raise ValueError(f"unknown device {name!r}")


FIELDS = ("tok_ids", "tok_f", "opt_ids", "opt_f", "deck_ids", "deck_f")
(
    TOK,
    TOK_F,
    OPT,
    OPT_F,
    DECK,
    DECK_F,
    C_TOK,
    C_TOK_F,
    C_DECK,
    C_DECK_F,
    BIAS,
    CTX,
    ASH,
    SEAT_CTX,
    OBS_MECH,
    C_ASH,
    C_SEAT_CTX,
    C_OBS_MECH,
) = range(18)

ROW_KEYS = [
    f"{c}{k}"
    for c, ks in (("", FIELDS), ("critic_", ("tok_ids", "tok_f", "deck_ids", "deck_f")))
    for k in ks
]

# Fixed bucket ladders for `(B, T, O, K, A)` so `mx.compile` caches a tiny set
# of shapes instead of recompiling on ragged batch dimensions.
ROW_BUCKETS = (4, 8, 16, 32, 64, 128, 256, 384, 512, 768, 1024, 1536, 2048)
TOK_BUCKETS = (64, 96, 128, 192, 256, 384, 512)
OPT_BUCKETS = (16, 32, 64, 128, 256)
DECK_BUCKETS = (0, 32, 64, 96, 128)
ASH_BUCKETS = (0, 64, 128, 256)


def bucket_of(n, ladder, step=128):
    for b in ladder:
        if n <= b:
            return b
    return -(-n // step) * step


def shaped(obs, idx):
    """Rows `idx` of a pool observation trimmed to their live max lengths and
    padded to fixed `(B, T, O, K, A)` buckets (rows repeat the first;
    tokens/options/deck/ash zero-pad past counts)."""
    b = bucket_of(len(idx), ROW_BUCKETS, step=512)
    idx_p = np.concatenate([idx, np.full(b - len(idx), idx[0])]) if b > len(idx) else idx
    out = {}
    for k, v in obs.items():
        if v.ndim == 3:
            if "seat_ctx" in k or "obs_mech" in k:
                out[k] = v[idx_p]
                continue
            prefix = "critic_" if k.startswith("critic_") else ""
            if k.startswith("opt"):
                ladder, cnt_key, floor = OPT_BUCKETS, "opt_n", 1
            elif "deck" in k:
                ladder, cnt_key, floor = DECK_BUCKETS, f"{prefix}deck_n", 0
            elif "ash" in k:
                ladder, cnt_key, floor = ASH_BUCKETS, f"{prefix}ash_n", 0
            else:
                ladder, cnt_key, floor = TOK_BUCKETS, f"{prefix}tok_n", 1
            live = min(v.shape[1], max(floor, int(obs[cnt_key][idx].max()))) if cnt_key in obs else v.shape[1]
            target = bucket_of(live, ladder)
            if target > live:
                buf = np.zeros((b, target, v.shape[2]), v.dtype)
                if live > 0:
                    buf[:, :live] = v[idx_p, :live]
                out[k] = buf
            else:
                out[k] = v[idx_p, :live]
        else:
            out[k] = v[idx_p]
    return out


def decision_row(d, bias=None):
    """Build a trimmed row tuple (`TOK` … `C_OBS_MECH`) from a replay decision dict."""
    base = tuple(d.get(k) for k in ROW_KEYS) + (bias, d["ctx"])
    has_v6 = "seat_ctx" in d and d["seat_ctx"].shape[0] > 0
    v6 = (d["ash_ids"], d["seat_ctx"].astype(np.float16), d["obs_mech"].astype(np.float16)) if has_v6 else (None, None, None)
    has_cv6 = "critic_seat_ctx" in d and d["critic_seat_ctx"].shape[0] > 0
    cv6 = (
        (d["critic_ash_ids"], d["critic_seat_ctx"].astype(np.float16), d["critic_obs_mech"].astype(np.float16))
        if has_cv6
        else (None, None, None)
    )
    return base + v6 + cv6


def sidecar_bucket(turn):
    """Quarter-stratified turn bucket (`0..3`) for the episode sidecar reservoir."""
    if turn <= 12:
        return 0
    if turn <= 24:
        return 1
    if turn <= 40:
        return 2
    return 3


def critic_sidecar_row(tgts, j):
    """Pack row `j` of randomized-viewer `sidecar_targets` into a `collate_critic` tuple."""
    c, ck = int(tgts["critic_tok_n"][j]), int(tgts["critic_deck_n"][j])
    ca = int(tgts["critic_ash_n"][j]) if "critic_ash_n" in tgts else 0
    has_cv6 = "critic_seat_ctx" in tgts and tgts["critic_seat_ctx"].shape[1] > 0
    return (None,) * C_TOK + (
        tgts["critic_tok_ids"][j, :c].copy(),
        tgts["critic_tok_f"][j, :c].astype(np.float16),
        tgts["critic_deck_ids"][j, :ck].copy(),
        tgts["critic_deck_f"][j, :ck].astype(np.float16),
        None,
        None,
        None,
        None,
        None,
        tgts["critic_ash_ids"][j, :ca].copy() if has_cv6 else None,
        tgts["critic_seat_ctx"][j].astype(np.float16) if has_cv6 else None,
        tgts["critic_obs_mech"][j].astype(np.float16) if has_cv6 else None,
    )


def load_human_critic(replays, obs, holdout, games=(), per_game=24, seed=0):
    """Quarter-stratified, perspective-randomized Critic sidecar items from
    completed non-holdout human games."""
    q_cap = max(1, per_game // 4)
    rng = np.random.default_rng(seed)
    items = []
    for g, (path, text, _) in enumerate(replays):
        if games:
            is_held = any(part in path.name for part in games)
        else:
            is_held = bool(holdout and g % holdout == holdout - 1)
        if is_held:
            continue
        record = json.loads(text)
        if not players_game(record):
            continue
        try:
            game = zvtes_py.replay_decisions(text, obs, winner_only=False, critic_viewer_seed=seed + g + 1)
        except ValueError:
            continue
        if "over" not in game or "stopped" in game:
            continue
        vps = np.array(game["over"]["vps"], np.float32)
        ep = {"half_vps": (vps * 2).astype(int).tolist()}
        vps_f, wins = scores(ep)
        winner_abs = int(np.nonzero(wins)[0][0]) if wins.any() else -1
        n_s = len(vps_f)
        seen = [0, 0, 0, 0]
        buckets = [[], [], [], []]
        for d in game["decisions"]:
            if d["chosen"] is None or "critic_tok_ids" not in d:
                continue
            q = sidecar_bucket(int(d["turn"]))
            seen[q] += 1
            if len(buckets[q]) < q_cap:
                pos = len(buckets[q])
                buckets[q].append(None)
            else:
                j_pick = int(rng.integers(seen[q]))
                if j_pick >= q_cap:
                    continue
                pos = j_pick
            c_seat = int(d.get("critic_seat", d["seat"]))
            vps_rel = np.zeros(5, np.float32)
            for k_abs in range(min(n_s, 5)):
                vps_rel[(k_abs - c_seat) % n_s] = float(vps_f[k_abs])
            winner_rel = (winner_abs - c_seat) % n_s if winner_abs >= 0 else 5
            has_cv6 = "critic_seat_ctx" in d and d["critic_seat_ctx"].shape[0] > 0
            c_row = (None,) * C_TOK + (
                d["critic_tok_ids"].astype(np.int32),
                d["critic_tok_f"].astype(np.float16),
                d["critic_deck_ids"].astype(np.int32),
                d["critic_deck_f"].astype(np.float16),
                None,
                None,
                None,
                None,
                None,
                d["critic_ash_ids"].astype(np.int32) if has_cv6 else None,
                d["critic_seat_ctx"].astype(np.float16) if has_cv6 else None,
                d["critic_obs_mech"].astype(np.float16) if has_cv6 else None,
            )
            buckets[q][pos] = {
                "critic_row": c_row,
                "critic_vps_rel": vps_rel,
                "critic_winner_rel": int(winner_rel),
            }
        for bkt in buckets:
            items.extend(x for x in bkt if x is not None)
    return items


def rows(obs, indices=None):
    """Per-game observations for `indices` (all rows when `None`), trimmed to
    their token and option counts: tuples of the items `TOK` … `C_OBS_MECH`."""
    out = []
    critic = "critic_tok_n" in obs
    has_v6 = "seat_ctx" in obs and obs["seat_ctx"].shape[1] > 0
    has_cv6 = critic and "critic_seat_ctx" in obs and obs["critic_seat_ctx"].shape[1] > 0
    for i in range(len(obs["tok_n"])) if indices is None else indices:
        t, o, k = obs["tok_n"][i], obs["opt_n"][i], obs["deck_n"][i]
        row = (
            obs["tok_ids"][i, :t],
            obs["tok_f"][i, :t].astype(np.float16),
            obs["opt_ids"][i, :o],
            obs["opt_f"][i, :o].astype(np.float16),
            obs["deck_ids"][i, :k],
            obs["deck_f"][i, :k].astype(np.float16),
        )
        if critic:
            c, ck = obs["critic_tok_n"][i], obs["critic_deck_n"][i]
            row += (
                obs["critic_tok_ids"][i, :c],
                obs["critic_tok_f"][i, :c].astype(np.float16),
                obs["critic_deck_ids"][i, :ck],
                obs["critic_deck_f"][i, :ck].astype(np.float16),
            )
        else:
            row += (None, None, None, None)
        row += (obs["opt_bias"][i, :o], obs["ctx"][i])
        if has_v6:
            a = obs["ash_n"][i]
            row += (
                obs["ash_ids"][i, :a],
                obs["seat_ctx"][i].astype(np.float16),
                obs["obs_mech"][i].astype(np.float16),
            )
        else:
            row += (None, None, None)
        if has_cv6:
            ca = obs["critic_ash_n"][i]
            row += (
                obs["critic_ash_ids"][i, :ca],
                obs["critic_seat_ctx"][i].astype(np.float16),
                obs["critic_obs_mech"][i].astype(np.float16),
            )
        else:
            row += (None, None, None)
        out.append(row)
    return out


def pad_rows(samples, ids, f, prefix, ladder=TOK_BUCKETS):
    """Items `ids` and `f` of the rows padded into `{prefix}_ids`,
    `{prefix}_f`, `{prefix}_n` MLX arrays using fixed `ladder` buckets."""
    b = len(samples)
    t = bucket_of(max(s[ids].shape[0] for s in samples), ladder)
    out_ids = np.zeros((b, t, samples[0][ids].shape[1]), np.int32)
    out_f = np.zeros((b, t, samples[0][f].shape[1]), np.float32)
    n = np.zeros(b, np.int32)
    for i, s in enumerate(samples):
        ni = s[ids].shape[0]
        n[i] = ni
        out_ids[i, :ni] = s[ids]
        out_f[i, :ni] = s[f]
    return {
        f"{prefix}_ids": mx.array(out_ids),
        f"{prefix}_f": mx.array(out_f),
        f"{prefix}_n": mx.array(n),
    }


def pad_ash(samples, idx):
    """Pad `ash_ids` (`[A, 3]`) rows into a fixed-bucket `[B, A_bucket, 3]` MLX array."""
    b = len(samples)
    max_a = max((s[idx].shape[0] for s in samples if s[idx] is not None), default=0)
    a = bucket_of(max_a, ASH_BUCKETS)
    out = np.zeros((b, a, 3), np.int32)
    if a > 0:
        for i, s in enumerate(samples):
            arr = s[idx]
            if arr is not None and arr.shape[0] > 0:
                out[i, : arr.shape[0]] = arr
    return mx.array(out)


def collate_seat_arr(samples, idx, width, slots=5):
    """Pad per-seat `[S, width]` arrays (`seat_ctx` or `obs_mech`) to `[B, slots, width]`."""
    out = np.zeros((len(samples), slots, width), np.float32)
    for i, s in enumerate(samples):
        arr = s[idx]
        if arr is not None and arr.shape[0] > 0:
            n = min(arr.shape[0], slots)
            out[i, :n] = arr[:n]
    return mx.array(out)


def collate_bias(samples, width):
    """The rows' option biases, padded to `width`."""
    out = np.zeros((len(samples), width), np.float32)
    for i, s in enumerate(samples):
        out[i, : len(s[BIAS])] = s[BIAS]
    return mx.array(out)


def collate_ref_logp(logps, width):
    """Pad per-row reference log-probabilities (`teacher` or `ema`) to `[B, width]`."""
    out = np.full((len(logps), width), -1e9, np.float32)
    for i, lp in enumerate(logps):
        if lp is not None:
            n = min(len(lp), width)
            out[i, :n] = lp[:n]
    return mx.array(out)


def collate_ctx(samples):
    """The rows' seats' contexts [B, LEN]."""
    return mx.array(np.stack([s[CTX] for s in samples]).astype(np.float32))


def collate_critic(samples, v6=False):
    """The critic's inputs padded into fixed-bucket MLX arrays. Returns a
    7-tuple `(..., ctx)` for `obs <= 5` and a 9-tuple `(..., ash_ids, seat_ctx, obs_mech)`
    when `v6=True`."""
    tok = pad_rows(samples, C_TOK, C_TOK_F, "tok", TOK_BUCKETS)
    deck = pad_rows(samples, C_DECK, C_DECK_F, "deck", DECK_BUCKETS)
    if v6:
        sc_w = samples[0][C_SEAT_CTX].shape[1]
        om_w = samples[0][C_OBS_MECH].shape[1]
        return (
            tok["tok_ids"],
            tok["tok_f"],
            tok["tok_n"],
            deck["deck_ids"],
            deck["deck_f"],
            deck["deck_n"],
            pad_ash(samples, C_ASH),
            collate_seat_arr(samples, C_SEAT_CTX, sc_w),
            collate_seat_arr(samples, C_OBS_MECH, om_w),
        )
    ctx = collate_ctx(samples)
    return (tok["tok_ids"], tok["tok_f"], tok["tok_n"], deck["deck_ids"], deck["deck_f"], deck["deck_n"], ctx)


def collate(samples):
    """Pad trimmed observations into fixed-bucket MLX arrays."""
    b = len(samples)
    o = bucket_of(max(s[OPT].shape[0] for s in samples), OPT_BUCKETS)
    opt_ids = np.zeros((b, o, samples[0][OPT].shape[1]), np.int32)
    opt_f = np.zeros((b, o, samples[0][OPT_F].shape[1]), np.float32)
    opt_n = np.zeros(b, np.int32)
    for i, s in enumerate(samples):
        ni = s[OPT].shape[0]
        opt_n[i] = ni
        opt_ids[i, :ni] = s[OPT]
        opt_f[i, :ni] = s[OPT_F]
    batch = pad_rows(samples, TOK, TOK_F, "tok", TOK_BUCKETS)
    batch |= pad_rows(samples, DECK, DECK_F, "deck", DECK_BUCKETS)
    batch["opt_ids"] = mx.array(opt_ids)
    batch["opt_f"] = mx.array(opt_f)
    batch["opt_n"] = mx.array(opt_n)
    batch["ctx"] = collate_ctx(samples)
    if len(samples[0]) > OBS_MECH and samples[0][SEAT_CTX] is not None:
        batch["ash_ids"] = pad_ash(samples, ASH)
        batch["seat_ctx"] = collate_seat_arr(samples, SEAT_CTX, samples[0][SEAT_CTX].shape[1])
        batch["obs_mech"] = collate_seat_arr(samples, OBS_MECH, samples[0][OBS_MECH].shape[1])
    else:
        batch["ash_ids"] = None
        batch["seat_ctx"] = None
        batch["obs_mech"] = None
    return batch


def batch_of(obs):
    out = {
        "tok_ids": mx.array(obs["tok_ids"].astype(np.int32, copy=False)),
        "tok_f": mx.array(obs["tok_f"].astype(np.float32, copy=False)),
        "tok_n": mx.array(obs["tok_n"].astype(np.int32, copy=False)),
        "opt_ids": mx.array(obs["opt_ids"].astype(np.int32, copy=False)),
        "opt_f": mx.array(obs["opt_f"].astype(np.float32, copy=False)),
        "opt_n": mx.array(obs["opt_n"].astype(np.int32, copy=False)),
        "deck_ids": mx.array(obs["deck_ids"].astype(np.int32, copy=False)),
        "deck_f": mx.array(obs["deck_f"].astype(np.float32, copy=False)),
        "deck_n": mx.array(obs["deck_n"].astype(np.int32, copy=False)),
        "ctx": mx.array(obs["ctx"].astype(np.float32, copy=False)),
    }
    if "seat_ctx" in obs and obs["seat_ctx"].shape[1] > 0:
        out["ash_ids"] = mx.array(obs["ash_ids"].astype(np.int32, copy=False))
        out["seat_ctx"] = mx.array(obs["seat_ctx"].astype(np.float32, copy=False))
        out["obs_mech"] = mx.array(obs["obs_mech"].astype(np.float32, copy=False))
    return out


def forward(
    model,
    batch,
    return_combat=False,
    h=None,
    return_h=False,
    return_board=False,
    return_aux=False,
    drop_ids=True,
    step_counts=None,
    dtype=mx.float32,
):
    return model(
        batch["tok_ids"],
        batch["tok_f"],
        batch["tok_n"],
        batch["opt_ids"],
        batch["opt_f"],
        batch["opt_n"],
        batch["deck_ids"],
        batch["deck_f"],
        batch["deck_n"],
        batch["ctx"],
        return_combat=return_combat,
        h=h,
        return_h=return_h,
        return_board=return_board,
        drop_ids=drop_ids,
        step_counts=step_counts,
        dtype=dtype,
        ash_ids=batch.get("ash_ids"),
        seat_ctx=batch.get("seat_ctx"),
        obs_mech=batch.get("obs_mech"),
        return_aux=return_aux,
    )


def eval_args(net, batch):
    """Positional tuple matching `net.compiled_eval` for both `obs <= 5` and `obs >= 6`."""
    base = (
        batch["tok_ids"], batch["tok_f"], batch["tok_n"],
        batch["opt_ids"], batch["opt_f"], batch["opt_n"],
        batch["deck_ids"], batch["deck_f"], batch["deck_n"],
    )
    if net.obs >= 6:
        return base + (batch["ash_ids"], batch["seat_ctx"], batch["obs_mech"])
    return base + (batch["ctx"],)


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


def scores(ep):
    """VPs and game wins per seat (tournament rules 3.7: at least 2 VPs and
    strictly more than every other seat)."""
    vps = np.array(ep["half_vps"], np.float32) / 2
    best = vps.max()
    return vps, (vps == best) & (best >= 2) & ((vps == best).sum() == 1)


def rewards(ep, gw_weight):
    """Per seat: (VPs + `gw_weight` for the game win) / 5."""
    vps, win = scores(ep)
    return (vps + gw_weight * win) / 5


def selection(e4, e5, gw_weight, e2=None, w2=0.0):
    """An evaluation's score at 4 and 5 seats (`Trainer.evaluate`'s results):
    VPs + `gw_weight` × game wins, averaged; when `e2` (`vs_2v2`) and `w2 > 0`
    are given, mixes in the per-seat `2v2` score (`vps + gw_weight * gw / 2`)."""
    base = sum(e["vps"] + gw_weight * e["gw"] for e in (e4, e5)) / 2
    if e2 is not None and w2 > 0.0:
        s2 = e2["vps"] + gw_weight * (e2["gw"] / 2.0)
        return (1.0 - w2) * base + w2 * s2
    return base


def eval_tables(opponents, games):
    """`games` seatings: the learner (`net:0`) at every seat in turn, then
    the next distinct order of `opponents` around it."""
    orders = sorted(set(itertools.permutations(opponents)))
    n = len(opponents) + 1
    out = []
    for g in range(games):
        seats = list(orders[(g // n) % len(orders)])
        seats.insert(g % n, "net:0")
        out.append(seats)
    return out


def _eval_chunks(obs, idx, budget, tok_key="tok_n", opt_key="opt_n"):
    """Partition `idx` into chunks within `budget` (sorting by option/token
    count so rare wide windows isolate into small tail chunks)."""
    if len(idx) == 0:
        return []
    if not budget or budget <= 0:
        return [idx]
    tn = obs[tok_key][idx]
    on = obs[opt_key][idx] if opt_key and opt_key in obs else None
    order = np.lexsort((tn, on)) if on is not None else np.argsort(tn, kind="stable")
    ordered = idx[order]
    tn_s = tn[order]
    on_s = on[order] if on is not None else None
    out = []
    start = 0
    n = len(ordered)
    while start < n:
        end = start + 1
        t_max = int(tn_s[start])
        o_max = int(on_s[start]) if on_s is not None else 0
        while end < n:
            nt = max(t_max, int(tn_s[end]))
            no = max(o_max, int(on_s[end])) if on_s is not None else 0
            t_b = bucket_of(max(1, nt), TOK_BUCKETS)
            o_b = bucket_of(max(1, no), OPT_BUCKETS) if on_s is not None else 0
            b_b = bucket_of(end - start + 1, ROW_BUCKETS, step=512)
            if b_b * max(t_b * t_b, o_b * t_b, o_b * 128) > budget:
                break
            t_max, o_max = nt, no
            end += 1
        out.append(ordered[start:end])
        start = end
    return out


def act(nets, obs, rng, temperature=None, h_state=None, dtype=mx.float32, budget=None):
    """Sample every row's option from its network (`obs["agent"]` → `nets`),
    at its `temperature` ({agent: t}, 1 for one not named; after the nudges,
    as `NetAgent`): actions, their log-probabilities and the values. Updates
    `h_state[(game_id, seat)]` in place for `B3` GRU networks."""
    b = len(obs["tok_n"])
    actions, logp, values = np.zeros(b, np.int64), np.zeros(b), np.zeros(b, np.float32)
    for agent in np.unique(obs["agent"]):
        idx = np.nonzero(obs["agent"] == agent)[0]
        net = nets[int(agent)]
        keys = (*FIELDS, "tok_n", "opt_n", "deck_n", "ctx")
        if net.obs >= 6:
            keys += ("ash_ids", "seat_ctx", "obs_mech")
            if "ash_n" in obs:
                keys += ("ash_n",)
        for sub in _eval_chunks(obs, idx, budget):
            o_sub = max(1, int(obs["opt_n"][sub].max()))
            part = shaped({k: obs[k] for k in keys}, sub)
            args = eval_args(net, batch_of(part))
            if net.gru is not None and h_state is not None:
                hkeys = [(int(obs["decision_key"][i, 0]), int(obs["seat"][i])) for i in sub]
                h_in = np.zeros((len(part["tok_n"]), net.d), np.float32)
                for k, key in enumerate(hkeys):
                    if key in h_state:
                        h_in[k] = h_state[key]
                logits, v, h_new = net.compiled_eval(dtype=dtype, return_h=True)(*args, mx.array(h_in))
            else:
                logits, v = net.compiled_eval(dtype=dtype, return_h=False)(*args)
                h_new = None
            logits = logits[: len(sub), :o_sub] + mx.array(obs["opt_bias"][sub, :o_sub].astype(np.float32, copy=False))
            v = v[: len(sub)]
            if temperature:
                logits = logits / float(temperature.get(int(agent), 1.0))
            log_probs = nn.log_softmax(logits, axis=-1)
            a_mx = mx.random.categorical(
                log_probs, axis=-1, key=mx.random.key(int(rng.integers(0, 2**32)))
            ).astype(mx.int32)
            lp_mx = mx.take_along_axis(log_probs, a_mx[:, None], axis=-1).squeeze(-1)
            if h_new is not None:
                h_slice = h_new[: len(sub)]
                mx.eval(a_mx, lp_mx, v, h_slice)
                h_np = np.asarray(h_slice, dtype=np.float32)
                for k, key in enumerate(hkeys):
                    h_state[key] = h_np[k]
            else:
                mx.eval(a_mx, lp_mx, v)
            actions[sub] = np.asarray(a_mx, dtype=np.int64)
            logp[sub] = np.asarray(lp_mx, dtype=np.float64)
            values[sub] = np.asarray(v, dtype=np.float32)
    return actions, logp, values


def nudges(cfg, it):
    """The nudges at iteration `it` (`Config.rescue_bonus`, `pass_bonus`,
    `reaction_bonus`, `bleed_bonus`, `idle_bonus`, `draw_bonus`, `stuck_bonus`, `nightmare_bonus`), as `GamePool.nudges` takes them."""
    full = {
        "rescue": cfg.rescue_bonus,
        "pass": cfg.pass_bonus,
        "reaction": cfg.reaction_bonus,
        "bleed": cfg.bleed_bonus,
        "idle": cfg.idle_bonus,
        "draw": cfg.draw_bonus,
        "stuck": cfg.stuck_bonus,
        "nightmare": cfg.nightmare_bonus,
    }
    if cfg.nudge_until <= 0 or it <= cfg.nudge_from:
        return full
    span = max(1, cfg.nudge_until - cfg.nudge_from)
    fade = max(0.0, 1 - (it - cfg.nudge_from) / span)
    return {k: v * fade for k, v in full.items()}


def made(record):
    """A record's decision entries the game went on with: an undo takes
    back those from its `to` on (`zvtes_host`'s reader, `Replay::new`)."""
    out = []
    for e in record["entries"]:
        if e.get("type") == "undo":
            out = [d for d in out if d["decision"] < e["to"]]
        elif e.get("type") == "decision":
            out.append(e)
    return out


def load_replays(spec):
    """Game records (`--starts`, `--bc`: a directory of `.json` files or
    comma-separated paths; `data/records`): (path, text, seats) each. A
    game kept twice (the same spec, one's decisions the other's start) is
    kept once, its longest record."""
    if not spec:
        return []
    paths = []
    for part in spec.split(","):
        p = Path(part.strip())
        paths += sorted(p.glob("*.json")) if p.is_dir() else [p]
    games = [(p, p.read_text()) for p in paths]
    parsed = [json.loads(t) for _, t in games]
    for g in parsed:
        g["log"] = [e["option"] for e in made(g)]
    out = []
    for i, ((p, text), g) in enumerate(zip(games, parsed)):
        n = len(g["log"])
        longer = any(
            j != i
            and h["spec"] == g["spec"]
            and h["log"][:n] == g["log"]
            and (len(h["log"]) > n or j < i)
            for j, h in enumerate(parsed)
        )
        if not longer:
            out.append((p, text, len(g["spec"]["seats"])))
    return out


def deck_index(seat):
    """A replay seat's deck (KRCG id -> count) as a pool deck index, None
    when it is none of them (a human's own list)."""
    global DECK_INDEX
    if DECK_INDEX is None:
        n = len(zvtes_py.deck_names())
        DECK_INDEX = {frozenset(zvtes_py.deck_cards(d)): d for d in range(n)}
    return DECK_INDEX.get(frozenset((int(k), v) for k, v in seat["deck"].items()))


DECK_INDEX = None

PLAYED_OUT = {"last_standing", "time_limit"}
TEST_CLIENTS = ("client.mjs", "load.mjs", "succubus-club-demo")


def players_game(record):
    """Whether a record (parsed) is a players' game played out: last
    standing or the time limit (`PLAYED_OUT`), a human seat, not a test
    client's."""
    reason = ((record.get("result") or {}).get("reason") or {}).get("type")
    spec = record["spec"]
    human = any(s["player"]["type"] == "human" for s in spec["seats"])
    return reason in PLAYED_OUT and human and spec.get("client") not in TEST_CLIENTS


def start_won(ep):
    """Whether the learner won a finished game begun from a start."""
    return "start" in ep and bool(scores(ep)[1][ep["seats"].index("net:0")])


def human_winner(record):
    """The seat of the human who won a players' game, else None."""
    winner = (record.get("result") or {}).get("winner")
    if winner is None or not players_game(record):
        return None
    return winner if record["spec"]["seats"][winner]["player"]["type"] == "human" else None


HIDDEN = -1e9


def _record_bot_hashes(record):
    """Collect bot weights SHA-256 strings from a game record."""
    hashes = []
    for b in record.get("bots") or ():
        if isinstance(b, dict) and b.get("weights"):
            hashes.append(str(b["weights"]))
    for s in (record.get("spec") or {}).get("seats") or ():
        p = s.get("player") or {}
        if isinstance(p, dict) and p.get("weights"):
            hashes.append(str(p["weights"]))
    return tuple(hashes)


def expand_held_games(spec):
    """Parse `--bc-held-games` (comma-separated substrings or `@path` files)."""
    out = []
    for part in (x.strip() for x in spec.split(",")):
        if not part:
            continue
        if part.startswith("@"):
            for line in Path(part[1:]).read_text().splitlines():
                line = line.strip()
                if line and not line.startswith("#"):
                    out.append(line)
        else:
            out.append(part)
    return out


def imitation(replays, obs, holdout, games=(), return_meta=False, coalition_politics=False, chores=True):
    """The choices of the human who won, in `replays`, with an alternative
    among the options both shown (`shown`) and allowed by `zvtes_policy::mask`."""
    for part in games:
        if not any(part in path.name for path, _, _ in replays):
            raise ValueError(f"no replay named like {part!r} to hold out")
    train, held, names, stopped, decks, sources, combat, rare = [], [], [], [], [], [], [], []
    deck_keys, bot_hashes = [], []
    for g, (path, text, _) in enumerate(replays):
        game = zvtes_py.replay_decisions(
            text, obs, winner_only=True, coalition_politics=coalition_politics, chores=chores
        )
        if "stopped" in game:
            stopped.append(path.name)
            continue
        if games:
            out = held if any(part in path.name for part in games) else train
        else:
            out = held if holdout and g % holdout == holdout - 1 else train
        if out is held:
            names.append(path.name)
        record = json.loads(text)
        result = record.get("result") or {}
        winner = result.get("winner") if players_game(record) else None
        deck = deck_index(record["spec"]["seats"][winner]) if winner is not None else None
        dkey = (
            frozenset((int(k), v) for k, v in record["spec"]["seats"][winner]["deck"].items())
            if winner is not None
            else None
        )
        bhash = _record_bot_hashes(record)
        for d in game["decisions"]:
            if (
                d["chosen"] is None
                or d.get("imputed")
                or d["seat"] != winner
                or d["seat"] not in game["humans"]
            ):
                continue
            entry = record["entries"][d["entry"]]
            n_opts = int(d["opt_ids"].shape[0])
            bias = np.zeros(n_opts, np.float32)
            shown = entry.get("shown") or []
            if (
                shown
                and entry["option"] == d["chosen"]
                and d["chosen"] in shown
                and max(shown) < n_opts
            ):
                bias[:] = HIDDEN
                bias[shown] = 0
            bot_mask = d.get("bot_mask")
            if bot_mask is not None and len(bot_mask) == n_opts:
                if not bool(bot_mask[d["chosen"]]):
                    continue
                bias[~np.asarray(bot_mask, dtype=bool)] = HIDDEN
            if (bias == 0).sum() > 1:
                out.append((decision_row(d, bias), d["chosen"]))
                if out is train:
                    decks.append(deck)
                    sources.append(path.name)
                    combat.append(d["combat"])
                    rare.append(bool(d.get("rare", False)))
                    deck_keys.append(dkey)
                    bot_hashes.append(bhash)
    if return_meta:
        return train, held, names, stopped, decks, sources, combat, deck_keys, bot_hashes, rare
    return train, held, names, stopped, decks, sources, combat


def sampling(
    decks,
    weak,
    weight,
    sources,
    games,
    combat,
    combat_weight,
    deck_keys=None,
    deck_cap=0,
    opp_hashes=None,
    opp_weights=None,
    rare=None,
    rare_weight=1.0,
):
    """The imitation minibatches' draw over choices of `decks` from games
    `sources` entering a combat (`combat`) or rare high-leverage human action
    (`rare`), with optional opponent strength weights (`opp_weights` keyed on
    bot SHA-256 prefixes) and per-deck sample cap (`deck_cap`)."""
    w = np.array([weight if d in weak else 1.0 for d in decks], dtype=np.float64)
    if games:
        w = w * np.array([next((g for part, g in games.items() if part in s), 1.0) for s in sources])
    w = w * np.where(combat, combat_weight, 1.0)
    if rare is not None and rare_weight != 1.0:
        w = w * np.where(rare, rare_weight, 1.0)
    if opp_weights and opp_hashes is not None:
        ow = np.array(
            [
                max(
                    (wt for pref, wt in opp_weights.items() if any(h.startswith(pref) or pref in h for h in hs)),
                    default=1.0,
                )
                for hs in opp_hashes
            ],
            dtype=np.float64,
        )
        w = w * ow
    if deck_cap > 0 and deck_keys is not None:
        counts = {}
        for dk in deck_keys:
            counts[dk] = counts.get(dk, 0) + 1
        cap_scale = np.array([min(1.0, deck_cap / counts[dk]) for dk in deck_keys], dtype=np.float64)
        w = w * cap_scale
    if (w == 1).all():
        return None
    return w / w.sum()


def games_weight(spec):
    """`Config.bc_games_weight` read: {part of a file name: weight}."""
    out = {}
    for item in filter(None, (x.strip() for x in spec.split(","))):
        part, _, w = item.rpartition("=")
        try:
            x = float(w)
        except ValueError:
            x = float("nan")
        if not part or not math.isfinite(x) or x <= 0:
            raise ValueError(f"--bc-games-weight: {item!r} is not part=weight (a positive weight)")
        out[part] = x
    return out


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

    def apply_grads(self, grads):
        if self._step_fn is None:
            state = [self.model.state, self.opt.state]

            @partial(mx.compile, inputs=state, outputs=state)
            def _step(g):
                self.opt.update(self.model, g)

            self._step_fn = _step
        self._step_fn(grads)
        mx.eval(self.model.state, self.opt.state)

    def restart(self, weights, lr):
        """New weights and a fresh optimizer; the open chains (sampled by
        the old policy) are dropped."""
        load_state_dict(self.model, weights)
        self.opt = make_opt(lr, self.weight_decay)
        self.chains = {}
        self._step_fn = None


class Trainer:
    def __init__(self, cfg):
        self.cfg = cfg
        self.device = device_of(cfg.device)
        mx.set_default_device(self.device)
        if self.device == mx.gpu and sys.platform == "linux":
            # Cap CUDA's free cache so multi-shape bucket pools reclaim before
            # `cudaMallocAsync` hits VRAM exhaustion.
            mx.set_cache_limit(min(4 * 1024**3, mx.get_memory_limit() // 4))
        self.compute_dtype = mx.bfloat16 if (cfg.bf16 and self.device == mx.gpu) else mx.float32
        self.schema = json.loads(zvtes_py.schema())
        mx.random.seed(cfg.seed)
        self.rng = np.random.default_rng(cfg.seed)
        self.vocab_mech = zvtes_py.vocab_mech(cfg.obs)
        self.mode_mech = zvtes_py.mode_mech() if cfg.obs >= 6 else None
        self.critic_obs = cfg.critic_obs or cfg.obs
        vm = self.vocab_mech if cfg.mech else None
        model = Policy(
            self.schema,
            d=cfg.d,
            layers=cfg.layers,
            vocab_mech=vm,
            id_dropout=cfg.id_dropout,
            cross_attn=cfg.cross_attn,
            use_gru=cfg.gru,
            obs=cfg.obs,
            mode_mech=self.mode_mech if cfg.mech else None,
            logit_cap=cfg.logit_cap,
            combat_gate=cfg.combat_gate,
        ).eval()
        mx.eval(model.parameters())
        self.combat_targets = {}
        self.h_state = {}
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
        self.teacher_nudges = None
        if cfg.teacher:
            taught = load_checkpoint(cfg.teacher)
            tc = taught.get("config", {})
            self.teacher_obs = tc.get("obs", 1)
            t_use_mech = bool(tc.get("mech") or "mech_proj.weight" in taught["model"])
            tvm = zvtes_py.vocab_mech(self.teacher_obs) if t_use_mech else None
            tmm = zvtes_py.mode_mech() if (t_use_mech and self.teacher_obs >= 6) else None
            tca = bool(tc.get("cross_attn") or "opt_q.weight" in taught["model"])
            tug = bool(tc.get("gru") or "gru.weight_ih" in taught["model"])
            if tug:
                raise ValueError(f"{cfg.teacher}: GRU teacher distillation is not supported")
            self.teacher = Policy(
                self.schema,
                d=tc.get("d", 96),
                layers=tc.get("layers", 2),
                vocab_mech=tvm,
                cross_attn=tca,
                use_gru=False,
                obs=self.teacher_obs,
                mode_mech=tmm,
                logit_cap=float(tc.get("logit_cap", 0.0)),
                combat_gate=bool(tc.get("combat_gate", False)),
            )
            load_state_dict(
                self.teacher,
                remap_vocab(taught["model"], taught.get("vocab", self.vocab), self.vocab, state_dict(self.teacher)),
            )
            self.teacher.eval()
            self.teacher_nudges = checkpoint_nudges(tc)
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
            p_obs = peek.get(
                "obs",
                8 if "tok_ptr_a.weight" in peek["value"] else (6 if "seat_ctx.weight" in peek["value"] else 5),
            )
            p_vm = zvtes_py.vocab_mech(p_obs) if "mech_proj.weight" in peek["value"] else None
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
        self._critic_step_fn = None
        self._sidecar_critic_fn = None
        self._sidecar_aux_fn = None
        self.warmup = 0
        if cfg.critic:
            # Bootstrapped GAE targets come from `critic.eval()`; stochastic
            # `id_dropout` in `critic.train()` diverges `eval` vs `train` TD.
            cvm = zvtes_py.vocab_mech(self.critic_obs) if cfg.mech else None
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
            old_cobs = old_cfg.get("critic_obs") or old_cfg.get("obs", 1)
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
        self.legacy = []
        self.net_obs = []
        self.frozen_nudges = {}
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
                def _make_opp(c):
                    o_obs = c.get("obs", 1)
                    o_mech = bool(c.get("mech"))
                    return Policy(
                        self.schema,
                        d=c.get("d", 96),
                        layers=c.get("layers", 2),
                        vocab_mech=zvtes_py.vocab_mech(o_obs) if o_mech else None,
                        cross_attn=bool(c.get("cross_attn", False)),
                        use_gru=bool(c.get("gru", False)),
                        obs=o_obs,
                        mode_mech=zvtes_py.mode_mech() if (o_mech and o_obs >= 6) else None,
                        logit_cap=float(c.get("logit_cap", 0.0)),
                        combat_gate=bool(c.get("combat_gate", False)),
                    )

                self.league.load_opponents(_make_opp, self.vocab)
                self.legacy = [k for k, v in self.league.frozen_versions.items() if v == 1]
                self.net_obs = list(self.league.frozen_versions.items())
                for k, ocfg in self.league.frozen_configs.items():
                    self.frozen_nudges[k] = checkpoint_nudges(ocfg)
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
        checked_stopped = set()
        if cfg.bc_coef > 0:
            self.bc, self.bc_held, held, stopped, decks, sources, combat, deck_keys, bot_hashes, rare = imitation(
                load_replays(cfg.bc),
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
        self.sidecar_enabled = cfg.sidecar_per_game > 0 and (cfg.obs >= 6 or (cfg.critic and self.critic_obs >= 6))
        self.sidecar_open = {}
        self.sidecar_queue = []
        self.human_critic_items = (
            load_human_critic(
                load_replays(cfg.bc),
                self.critic_obs,
                cfg.bc_holdout,
                held_parts,
                per_game=cfg.sidecar_per_game,
                seed=cfg.seed,
            )
            if (cfg.sidecar_human_rate > 0.0 and cfg.bc and self.critic is not None and self.critic.obs >= 6)
            else []
        )
        self._rollout_count = 0
        if self.league is not None:
            self.league.begin_rollout(cfg.max_opponents_per_rollout)
        self.pool = zvtes_py.GamePool(
            cfg.games,
            ["net:0"] * 4,
            seed=cfg.seed,
            decks=self.decks,
            budget=cfg.budget,
            tables=[self.spec() for _ in range(cfg.games)],
            critic=cfg.critic,
            obs=cfg.obs,
            critic_obs=self.critic_obs if self.critic_obs != cfg.obs else None,
            teacher_obs=self.teacher_obs,
            legacy=self.legacy,
            net_obs=self.net_obs,
            politics=cfg.politics,
            coalition_politics=cfg.coalition_politics,
            chores=cfg.chores,
            replays=[text for _, text, _ in self.starts],
            habits=cfg.habits,
            track_combat=cfg.cross_attn,
        )
        for agent_id, nd in self.frozen_nudges.items():
            self.pool.set_net_nudges(agent_id, nd)
        if self.teacher_nudges is not None:
            self.pool.set_teacher_nudges(self.teacher_nudges)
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

    def _precompute_ref_logp(self, obs):
        """Precompute `[O]` float16 log-probabilities for `teacher` (cross-obs
        distillation) or `ema_model` (`NashPG` slow anchor), once per step."""
        out = {}
        if self.teacher is not None:
            t_obs = self.pool.observe_teacher(0)
            slots = t_obs["idx"]
            n_t = len(slots)
            if n_t > 0:
                t_keys = (*FIELDS, "tok_n", "opt_n", "deck_n", "ctx")
                if self.teacher.obs >= 6:
                    t_keys += ("ash_ids", "seat_ctx", "obs_mech")
                    if "ash_n" in t_obs:
                        t_keys += ("ash_n",)
                t_cap = float(self.cfg.teacher_logit_cap)
                for sub in _eval_chunks(t_obs, np.arange(n_t), self.cfg.attention_budget):
                    o_sub = max(1, int(t_obs["opt_n"][sub].max()))
                    part = shaped({k: t_obs[k] for k in t_keys}, sub)
                    t_logits, _ = self.teacher.compiled_eval(dtype=self.compute_dtype)(*eval_args(self.teacher, batch_of(part)))
                    t_raw = t_logits[: len(sub), :o_sub]
                    if t_cap > 0.0:
                        valid_t = mx.arange(o_sub)[None, :] < mx.array(t_obs["opt_n"][sub], dtype=mx.int32)[:, None]
                        t_raw = mx.where(valid_t, t_cap * mx.tanh(t_raw / t_cap), mx.array(-1e9, dtype=mx.float32))
                    t_lp = nn.log_softmax(
                        t_raw + mx.array(t_obs["opt_bias"][sub, :o_sub].astype(np.float32, copy=False)), axis=-1
                    )
                    mx.eval(t_lp)
                    t_f32 = np.asarray(t_lp, dtype=np.float32)
                    for k_row, j in enumerate(sub):
                        n_o = int(t_obs["opt_n"][j])
                        out[int(slots[j])] = np.clip(t_f32[k_row, :n_o], -60000.0, 0.0).astype(np.float16)
        elif self.ema_model is not None:
            idx0 = np.nonzero(obs["agent"] == 0)[0]
            if len(idx0) > 0:
                e_keys = (*FIELDS, "tok_n", "opt_n", "deck_n", "ctx")
                if self.ema_model.obs >= 6:
                    e_keys += ("ash_ids", "seat_ctx", "obs_mech")
                    if "ash_n" in obs:
                        e_keys += ("ash_n",)
                for sub in _eval_chunks(obs, idx0, self.cfg.attention_budget):
                    o_sub = max(1, int(obs["opt_n"][sub].max()))
                    bias0 = mx.array(obs["opt_bias"][sub, :o_sub].astype(np.float32, copy=False))
                    part = shaped({k: obs[k] for k in e_keys}, sub)
                    e_logits, _ = self.ema_model.compiled_eval(dtype=self.compute_dtype)(
                        *eval_args(self.ema_model, batch_of(part))
                    )
                    e_lp = nn.log_softmax(e_logits[: len(sub), :o_sub] + bias0, axis=-1)
                    mx.eval(e_lp)
                    e_f32 = np.asarray(e_lp, dtype=np.float32)
                    for k_row, slot in enumerate(sub):
                        n_o = int(obs["opt_n"][slot])
                        out[int(slot)] = np.clip(e_f32[k_row, :n_o], -60000.0, 0.0).astype(np.float16)
        return out

    def rollout(self):
        """Play `steps` pool steps; each learner's transitions with their
        advantages and returns, and episode statistics."""
        stats = {"episodes": 0, "truncated": 0, "turns": 0, "starts": 0, "start_won": 0, "panics": 0}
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
            h_before = {}
            if self.cfg.gru:
                for i in range(len(obs["tok_n"])):
                    lr = by_agent.get(int(obs["agent"][i]))
                    if lr is not None and lr.model.gru is not None:
                        hk = (int(obs["decision_key"][i, 0]), int(obs["seat"][i]))
                        h_before[i] = self.h_state.get(hk, np.zeros(lr.model.d, np.float32)).copy()
            ref_logps = self._precompute_ref_logp(obs)
            nets = self.nets()
            if self.league is not None:
                missing = [int(a) for a in np.unique(obs["agent"]) if int(a) not in nets]
                if missing:
                    for a in missing:
                        self.league.ensure(a, self.model)
                    nets = self.nets()
            actions, logp, values = act(
                nets, obs, self.rng, self.temperatures(False), self.h_state, dtype=self.compute_dtype,
                budget=self.cfg.attention_budget,
            )
            if self.critic is not None:
                values = self.critic_values(obs, values)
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
                        h_before.get(i),
                        int(obs["turn"][i]),
                        ref_logps.get(i),
                    ],
                    self.cfg,
                )
            if accepted_sidecar:
                rand_critic = self.critic is not None and self.critic.obs >= 6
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
                for s in range(len(ep["seats"])):
                    self.h_state.pop((ep["game"], s), None)
                sidecar_res = self.sidecar_open.pop(ep["slot"], None)
                if "panic" in ep:
                    stats["panics"] += 1
                    for s in range(len(ep["seats"])):
                        for learner in self.learners():
                            learner.chains.pop((ep["slot"], s), None)
                    continue
                stats["episodes"] += 1
                stats["truncated"] += ep["truncated"]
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
            use_gru = learner.model.gru is not None
            out = []
            for chain, outcome in closed[learner.agent]:
                steps_out = self.advantages(chain, bootstrap=None, complete=True, outcome=outcome)
                out += self.bptt_segments(steps_out) if use_gru else steps_out
            for key, chain in list(learner.chains.items()):
                if len(chain) > 1:
                    steps_out = self.advantages(
                        chain[:-1], bootstrap=chain[-1][3], complete=False, bootstrap_turn=chain[-1][9]
                    )
                    out += self.bptt_segments(steps_out) if use_gru else steps_out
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
            target = net or self.critic
            base_keys = [f"critic_{a}_{b}" for a in ("tok", "deck") for b in ("ids", "f", "n")]
            if target.obs >= 6:
                keys = base_keys + ["critic_ash_ids", "critic_seat_ctx", "critic_obs_mech"]
                shape_keys = keys + (["critic_ash_n"] if "critic_ash_n" in obs else [])
            else:
                keys = base_keys + ["ctx"]
                shape_keys = keys
            values = values.copy()
            for sub in _eval_chunks(obs, idx, self.cfg.attention_budget, tok_key="critic_tok_n", opt_key=None):
                part = shaped({k: obs[k] for k in shape_keys}, sub)
                args = [
                    mx.array(
                        part[k].astype(
                            np.float32 if k.endswith(("_f", "ctx", "obs_mech")) else np.int32,
                            copy=False,
                        )
                    )
                    for k in keys
                ]
                v = target.compiled_eval(dtype=self.compute_dtype)(*args)[: len(sub)]
                mx.eval(v)
                values[sub] = np.asarray(v, dtype=np.float32)
        return values

    def board_score(self, row):
        """Public board-advantage scalar from `row[CTX]` for the `B3`
        auxiliary 2-round delta target (never alters true VP/GW PPO reward)."""
        ctx = row[CTX]
        if ctx is None:
            return 0.0
        s = self.schema["ctx_slots"]
        pool_me = float(ctx[1 * s]) * 30.0
        prey_k = next((k for k in range(1, s) if ctx[k] > 0.5 and ctx[2 * s + k] < 0.5), None)
        pool_prey = float(ctx[1 * s + prey_k]) * 30.0 if prey_k is not None else 0.0
        vps_me = float(ctx[3 * s]) * 10.0
        blood_me = float(ctx[6 * s]) * 20.0
        return (2.0 * pool_me + blood_me - pool_prey + 20.0 * vps_me) / 40.0

    def advantages(self, chain, bootstrap, complete=True, bootstrap_turn=None, outcome=None):
        cfg, out, gae = self.cfg, [], 0.0
        next_value = bootstrap if bootstrap is not None else 0.0
        next_turn = bootstrap_turn
        turn_clocked = cfg.lam_intra > 0.0 and cfg.lam_turn > 0.0
        scores_b = [self.board_score(t[0]) for t in chain] if cfg.gru else None
        n = len(chain)
        for idx in range(n - 1, -1, -1):
            row, a, logp, v, r, done, _, dkey, h_before, turn, ref_logp = chain[idx]
            if done:
                next_value, gae, next_turn = 0.0, 0.0, None
            delta = r + cfg.gamma * next_value - v
            if turn_clocked:
                dt = max(0, next_turn - turn) if next_turn is not None else 0
                lam_t = cfg.lam_intra if dt == 0 else cfg.lam_turn ** dt
            else:
                lam_t = cfg.lam
            gae = delta + cfg.gamma * lam_t * gae
            board_tgt = None
            if scores_b is not None:
                horizon = idx + 20
                if horizon < n:
                    board_tgt = float(scores_b[horizon] - scores_b[idx])
                elif complete:
                    board_tgt = float(scores_b[-1] - scores_b[idx])
            out.append(
                (
                    row,
                    a,
                    logp,
                    gae,
                    gae + v,
                    self.combat_targets.pop((dkey[0], dkey[2]), None),
                    board_tgt,
                    h_before,
                    ref_logp,
                    outcome,
                )
            )
            next_value = v
            next_turn = turn
        out.reverse()
        return out

    def bptt_segments(self, steps_out):
        """Slice chronological chain steps into truncated BPTT segments
        `(seg_steps, h0)` of length at most `cfg.bptt`."""
        k = max(1, self.cfg.bptt)
        segs = []
        for i in range(0, len(steps_out), k):
            part = steps_out[i : i + k]
            h0 = part[0][7]
            if h0 is None:
                h0 = np.zeros(self.cfg.d, np.float32)
            segs.append((part, h0))
        return segs

    def minibatches(self, samples):
        """An epoch's minibatches, bucketed by length."""
        mb = self.cfg.minibatch
        width = C_TOK if samples[0][0][C_TOK] is not None else TOK
        size = np.array([s[0][width].shape[0] for s in samples])
        order = self.rng.permutation(len(samples))
        batches = []
        for k in range(0, len(order), 8 * mb):
            chunk = order[k : k + 8 * mb]
            chunk = chunk[np.argsort(size[chunk], kind="stable")]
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
        is_v6 = learner.model.obs >= 6
        z_coef = float(self.cfg.z_loss_coef)
        key = (
            use_combat, separate_critic, use_teacher, use_ema, is_v6,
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
            ctx, ash_ids, seat_ctx, obs_mech,
            bias, ref_logp, a, old, ad, ret, combat_tgt, combat_mask, entropy_coef,
        ):
            # Keep `drop_ids=False` on PPO/distill (`pi_train == pi_eval`).
            kw = (
                dict(ash_ids=ash_ids, seat_ctx=seat_ctx, obs_mech=obs_mech)
                if is_v6
                else {}
            )
            c_arg = None if is_v6 else ctx
            if use_combat:
                logits, values, combat_pred = model(
                    tok_ids, tok_f, tok_n, opt_ids, opt_f, opt_n, deck_ids, deck_f, deck_n, c_arg,
                    return_combat=True, drop_ids=False, dtype=dt, **kw,
                )
            else:
                logits, values = model(
                    tok_ids, tok_f, tok_n, opt_ids, opt_f, opt_n, deck_ids, deck_f, deck_n, c_arg,
                    drop_ids=False, dtype=dt, **kw,
                )
                combat_pred = None
            logits = logits + bias
            logp_all = nn.log_softmax(logits, axis=-1)
            logp = mx.take_along_axis(logp_all, a[:, None], axis=1).squeeze(1)
            ratio = mx.exp(logp - old)
            vf = ((values - ret) ** 2).mean()
            valid_o = (mx.arange(logits.shape[1])[None, :] < opt_n[:, None]) & (bias > -1e8)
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
            if critic.obs >= 6 and dist_align > 0.0:
                def loss_fn(
                    tok_ids, tok_f, tok_n, deck_ids, deck_f, deck_n, ash_ids, seat_ctx, obs_mech,
                    ret, vps_rel, winner_rel, has_outcome,
                ):
                    v, gw_logits, vp_logits, seat_mask = critic(
                        tok_ids, tok_f, tok_n, deck_ids, deck_f, deck_n, None,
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
            elif critic.obs >= 6:
                def loss_fn(tok_ids, tok_f, tok_n, deck_ids, deck_f, deck_n, ash_ids, seat_ctx, obs_mech, ret):
                    v = critic(
                        tok_ids, tok_f, tok_n, deck_ids, deck_f, deck_n, None,
                        ash_ids=ash_ids, seat_ctx=seat_ctx, obs_mech=obs_mech, dtype=dt,
                    )
                    vf = ((v - ret) ** 2).mean()
                    return value_coef * vf, mx.stop_gradient(vf)
            else:
                def loss_fn(tok_ids, tok_f, tok_n, deck_ids, deck_f, deck_n, ctx, ret):
                    v = critic(tok_ids, tok_f, tok_n, deck_ids, deck_f, deck_n, ctx, dtype=dt)
                    vf = ((v - ret) ** 2).mean()
                    return value_coef * vf, mx.stop_gradient(vf)

            vg = nn.value_and_grad(critic, loss_fn)

            @partial(mx.compile, inputs=[critic.state], outputs=[critic.state])
            def compiled(*args):
                (_, vf), grads = vg(*args)
                return vf, grads

            self._critic_chunk_fn = compiled
        return self._critic_chunk_fn

    def _apply_critic_grads(self, grads):
        if self._critic_step_fn is None:
            state = [self.critic.state, self.critic_opt.state]

            @partial(mx.compile, inputs=state, outputs=state)
            def _step(g):
                self.critic_opt.update(self.critic, g)

            self._critic_step_fn = _step
        self._critic_step_fn(grads)
        mx.eval(self.critic.state, self.critic_opt.state)

    def _sidecar_critic_grad_fn(self):
        if self._sidecar_critic_fn is None:
            critic = self.critic
            dt = self.compute_dtype
            coef = float(self.cfg.dist_critic_coef)
            hl_sigma = float(self.cfg.hl_gauss_sigma)

            def loss_fn(tok_ids, tok_f, tok_n, deck_ids, deck_f, deck_n, ash_ids, seat_ctx, obs_mech, vps_rel, winner_rel):
                _, gw_logits, vp_logits, seat_mask = critic(
                    tok_ids, tok_f, tok_n, deck_ids, deck_f, deck_n, None,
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
        c_args = collate_critic(rows_c, v6=True)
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
                tok_ids, tok_f, tok_n, opt_ids, opt_f, opt_n, deck_ids, deck_f, deck_n,
                ash_ids, seat_ctx, obs_mech,
                tgt_opp_deck, tgt_opp_hand, tgt_alive, tgt_vps, tgt_winner, tgt_next_oust,
            ):
                # `drop_ids=True`: card-only ID dropout on sidecar + BC only.
                _, _, aux = model(
                    tok_ids, tok_f, tok_n, opt_ids, opt_f, opt_n, deck_ids, deck_f, deck_n, None,
                    drop_ids=True, dtype=dt, ash_ids=ash_ids, seat_ctx=seat_ctx, obs_mech=obs_mech, return_aux=True,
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
        b = collate(rows_p)
        vps_mx = mx.array(np.stack([x["vps_rel"] for x in part]), dtype=mx.float32)
        win_mx = mx.array([x["winner_rel"] for x in part], dtype=mx.int32)
        opp_deck = mx.array(np.stack([x["opp_deck"] for x in part]).astype(np.float32))
        opp_hand = mx.array(np.stack([x["opp_hand"] for x in part]).astype(np.float32))
        alive = mx.array(np.stack([x["seat_alive"] for x in part]), dtype=mx.int32)
        next_oust = mx.array([x["next_oust_rel"] for x in part], dtype=mx.int32)
        return self._sidecar_aux_grad_fn()(
            b["tok_ids"], b["tok_f"], b["tok_n"],
            b["opt_ids"], b["opt_f"], b["opt_n"],
            b["deck_ids"], b["deck_f"], b["deck_n"],
            b["ash_ids"], b["seat_ctx"], b["obs_mech"],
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
        is_v6 = learner.model.obs >= 6
        eps = float(self.cfg.bc_label_smooth)
        z_coef = float(self.cfg.z_loss_coef)
        key = ("bc", is_v6, eps, z_coef, self.compute_dtype, learner.model.training)
        fn = learner._compiled.get(key)
        if fn is not None:
            return fn
        model = learner.model
        dt = self.compute_dtype

        def loss_fn(
            tok_ids, tok_f, tok_n, opt_ids, opt_f, opt_n, deck_ids, deck_f, deck_n,
            ctx, ash_ids, seat_ctx, obs_mech, bias, chosen, scale,
        ):
            kw = dict(ash_ids=ash_ids, seat_ctx=seat_ctx, obs_mech=obs_mech) if is_v6 else {}
            logits, _ = model(
                tok_ids, tok_f, tok_n, opt_ids, opt_f, opt_n, deck_ids, deck_f, deck_n,
                None if is_v6 else ctx, drop_ids=True, dtype=dt, **kw,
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
        ash = b["ash_ids"] if b["ash_ids"] is not None else mx.zeros((len(rows_p), 0, 3), dtype=mx.int32)
        sc_dim = self.schema.get("seat_ctx", 74)
        sc = b["seat_ctx"] if b["seat_ctx"] is not None else mx.zeros((len(rows_p), 0, sc_dim), dtype=mx.float32)
        mdim = self.schema.get("mech_dim", 117)
        om = b["obs_mech"] if b["obs_mech"] is not None else mx.zeros((len(rows_p), 0, mdim), dtype=mx.float32)
        return self._bc_grad_fn(learner)(
            b["tok_ids"], b["tok_f"], b["tok_n"],
            b["opt_ids"], b["opt_f"], b["opt_n"],
            b["deck_ids"], b["deck_f"], b["deck_n"],
            b["ctx"], ash, sc, om, bias, chosen, mx.array(scale, dtype=mx.float32),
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
        if learner.model.gru is not None:
            return self.update_gru(learner, samples, bc_coef=bc_coef)
        adv = np.array([s[3] for s in samples], np.float32)
        adv = (adv - adv.mean()) / (adv.std() + 1e-8)
        losses, bc, combat_losses, ema_kls, aux_vals, dist_crit = [], [], [], [], [], []
        combat_n = 0
        critic = self.critic is not None and learner.agent == 0
        critic_v6 = critic and self.critic.obs >= 6
        critic_align = critic_v6 and cfg.critic_dist_align > 0.0
        warming = critic and self.warmup > 0
        use_combat = learner.model.opt_q is not None and not warming and cfg.combat_aux_coef > 0
        use_ref = (self.teacher is not None) or (self.ema_model is not None and learner.agent == 0)
        sidecar_all = [x for b in self.sidecar_queue for x in b] if (self.sidecar_enabled and learner.agent == 0) else []
        sidecar_items = (
            sidecar_all
            if (
                sidecar_all
                and not warming
                and learner.model.obs >= 6
                and (cfg.aux_deck_coef > 0 or cfg.aux_oust_coef > 0 or cfg.aux_return_coef > 0 or cfg.aux_hand_coef > 0)
            )
            else []
        )
        do_sidecar_critic = critic_v6 and cfg.dist_critic_coef > 0.0 and (bool(sidecar_all) or bool(self.human_critic_items))
        sidecar_every = max(1, cfg.sidecar_every)
        ent_coef_mx = mx.array(self.entropy_coef, dtype=mx.float32)
        for _ in range(cfg.epochs):
            for idx in self.minibatches(samples):
                totals = np.zeros(5)
                acc_p = None
                acc_c = None
                parts = self.chunks(samples, idx)
                for part in parts:
                    w = len(part) / len(idx)
                    rows_p = [samples[i][0] for i in part]
                    batch = collate(rows_p)
                    o_w = batch["opt_ids"].shape[1]
                    bias = collate_bias(rows_p, o_w)
                    a = mx.array([samples[i][1] for i in part], dtype=mx.int32)
                    old = mx.array([samples[i][2] for i in part], dtype=mx.float32)
                    ad = mx.array(adv[part], dtype=mx.float32)
                    ret = mx.array([samples[i][4] for i in part], dtype=mx.float32)

                    if warming:
                        logits, _ = learner.model.compiled_eval(dtype=self.compute_dtype)(
                            *eval_args(learner.model, batch)
                        )
                        logits = logits + bias
                        logp_all = nn.log_softmax(logits, axis=-1)
                        logp = mx.take_along_axis(logp_all, a[:, None], axis=1).squeeze(1)
                        ratio = mx.exp(logp - old)
                        valid_o = (mx.arange(o_w)[None, :] < batch["opt_n"][:, None]) & (bias > -1e8)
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
                            collate_ref_logp([samples[i][8] for i in part], o_w)
                            if use_ref
                            else mx.zeros((len(part), o_w), dtype=mx.float32)
                        )
                        ash = batch["ash_ids"] if batch["ash_ids"] is not None else mx.zeros((len(part), 0, 3), dtype=mx.int32)
                        sc_dim = self.schema.get("seat_ctx", 74)
                        sc = batch["seat_ctx"] if batch["seat_ctx"] is not None else mx.zeros((len(part), 0, sc_dim), dtype=mx.float32)
                        mdim = self.schema.get("mech_dim", 117)
                        om = batch["obs_mech"] if batch["obs_mech"] is not None else mx.zeros((len(part), 0, mdim), dtype=mx.float32)
                        stats_vec, g_p = self._policy_chunk_fn(learner, use_combat, critic)(
                            batch["tok_ids"], batch["tok_f"], batch["tok_n"],
                            batch["opt_ids"], batch["opt_f"], batch["opt_n"],
                            batch["deck_ids"], batch["deck_f"], batch["deck_n"],
                            batch["ctx"], ash, sc, om,
                            bias, ref_lp, a, old, ad, ret, combat_tgt, combat_mask, ent_coef_mx,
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
                        c_args = collate_critic(rows_p, v6=critic_v6)
                        if critic_align:
                            vps_np = np.zeros((len(part), 5), np.float32)
                            win_np = np.full((len(part),), 5, np.int32)
                            has_np = np.zeros((len(part),), np.float32)
                            for k, i in enumerate(part):
                                oc = samples[i][9]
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

                    # Materialize grads between chunks under `attention_budget`.
                    eval_list = [stats_vec]
                    if acc_p is not None and len(parts) > 1:
                        eval_list.append(acc_p)
                    if acc_c is not None and len(parts) > 1:
                        eval_list.append(acc_c)
                    if vf_c is not None:
                        eval_list.append(vf_c)
                    mx.eval(*eval_list)

                    sv = np.asarray(stats_vec, dtype=np.float64)
                    if vf_c is not None:
                        sv[1] = float(vf_c.item())
                    totals += w * sv[:5]
                    if use_combat and ci_count > 0:
                        combat_losses.append(float(sv[5]))
                        combat_n += ci_count
                    if self.ema_model is not None and learner.agent == 0 and not warming:
                        ema_kls.append(float(sv[6]))

                if acc_p is not None:
                    acc_p, _ = optim.clip_grad_norm(acc_p, 1.0)
                if acc_c is not None:
                    acc_c, _ = optim.clip_grad_norm(acc_c, 1.0)

                if self.bc and learner.agent == 0 and not warming and bc_coef > 0 and len(losses) % cfg.bc_every == 0:
                    pick = self.rng.choice(
                        len(self.bc), min(cfg.bc_batch, len(self.bc)), replace=False, p=self.bc_p
                    )
                    nll, g_bc = self._bc_step_grads(learner, [self.bc[i] for i in pick], cfg.bc_every * bc_coef)
                    acc_p = g_bc if acc_p is None else tree_map(lambda x, y: x + y, acc_p, g_bc)
                    mx.eval(nll, acc_p, mx.random.state)
                    bc.append(float(nll.item()))

                if sidecar_items and len(losses) % sidecar_every == 0:
                    spick = self.rng.choice(
                        len(sidecar_items), min(cfg.sidecar_batch, len(sidecar_items)), replace=False
                    )
                    sv_aux, g_aux = self._sidecar_aux_step_grads([sidecar_items[i] for i in spick])
                    acc_p = g_aux if acc_p is None else tree_map(lambda x, y: x + y, acc_p, g_aux)
                    mx.eval(sv_aux, acc_p, mx.random.state)
                    aux_vals.append(np.asarray(sv_aux, dtype=np.float64))

                if do_sidecar_critic and len(losses) % sidecar_every == 0:
                    cpart = self._sample_critic_sidecar(sidecar_all)
                    if cpart:
                        dloss, g_c_side = self._sidecar_critic_step_grads(cpart)
                        acc_c = g_c_side if acc_c is None else tree_map(lambda x, y: x + y, acc_c, g_c_side)
                        mx.eval(dloss, acc_c)
                        dist_crit.append(float(dloss.item()))

                if not warming and acc_p is not None:
                    learner.apply_grads(acc_p)
                if critic and acc_c is not None:
                    self._apply_critic_grads(acc_c)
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

    def update_gru(self, learner, segments, bc_coef=None):
        """Truncated BPTT PPO update over contiguous per-seat segments
        `(seg_steps, h0)` (`B3`), sub-chunked under `attention_budget`."""
        cfg = self.cfg
        if bc_coef is None:
            bc_coef = cfg.bc_coef
        all_adv = np.array([s[3] for seg, _ in segments for s in seg], np.float32)
        mean_a, std_a = float(all_adv.mean()), float(all_adv.std()) + 1e-8
        losses, bc, combat_losses, board_losses = [], [], [], []
        combat_n = 0
        critic = self.critic is not None and learner.agent == 0
        critic_v6 = critic and self.critic.obs >= 6
        critic_align = critic_v6 and cfg.critic_dist_align > 0.0
        warming = critic and self.warmup > 0
        use_combat = learner.model.opt_q is not None and not warming and cfg.combat_aux_coef > 0
        use_board = learner.model.board_aux is not None and not warming and cfg.board_aux_coef > 0
        mb_segs = max(1, cfg.minibatch // max(1, cfg.bptt))
        dt = self.compute_dtype
        for _ in range(cfg.epochs):
            order = self.rng.permutation(len(segments))
            for k in range(0, len(order), mb_segs):
                batch_segs = [segments[i] for i in order[k : k + mb_segs]]
                total_steps = sum(len(seg) for seg, _ in batch_segs)
                totals = np.zeros(5)
                acc_p = None
                acc_c = None
                if warming:
                    flat = [s for seg, _ in batch_segs for s in seg]
                    for part_i in self.chunks(flat, list(range(len(flat)))):
                        w = len(part_i) / total_steps
                        rows_p = [flat[i][0] for i in part_i]
                        ret = mx.array([flat[i][4] for i in part_i], dtype=mx.float32)
                        c_args = collate_critic(rows_p, v6=critic_v6)
                        if critic_align:
                            vps_np = np.zeros((len(part_i), 5), np.float32)
                            win_np = np.full((len(part_i),), 5, np.int32)
                            has_np = np.zeros((len(part_i),), np.float32)
                            for kk, i in enumerate(part_i):
                                oc = flat[i][9]
                                if oc is not None:
                                    vps_np[kk] = oc[0]
                                    win_np[kk] = oc[1]
                                    has_np[kk] = 1.0
                            vf_c, g_c = self._critic_chunk()(
                                *c_args, ret, mx.array(vps_np), mx.array(win_np), mx.array(has_np)
                            )
                        else:
                            vf_c, g_c = self._critic_chunk()(*c_args, ret)
                        w_mx = mx.array(w, dtype=mx.float32)
                        acc_c = (
                            tree_map(lambda y: w_mx * y, g_c)
                            if acc_c is None
                            else tree_map(lambda x, y: x + w_mx * y, acc_c, g_c)
                        )
                        mx.eval(vf_c, acc_c)
                        totals += w * np.array([0.0, float(vf_c.item()), 0.0, 0.0, 0.0])
                    if acc_c is not None:
                        acc_c, _ = optim.clip_grad_norm(acc_c, 1.0)
                        self._apply_critic_grads(acc_c)
                    losses.append(totals)
                    continue
                width = C_TOK if batch_segs[0][0][0][0][C_TOK] is not None else TOK
                max_tok = bucket_of(max(s[0][width].shape[0] for seg, _ in batch_segs for s in seg), TOK_BUCKETS)
                max_l = max(len(seg) for seg, _ in batch_segs)
                csize = len(batch_segs)
                while csize > 1 and csize * max_l * max_tok * max_tok > cfg.attention_budget:
                    csize = -(-csize // 2)
                for cs in range(0, len(batch_segs), csize):
                    sub_segs = sorted(batch_segs[cs : cs + csize], key=lambda x: len(x[0]), reverse=True)
                    sub_len = len(sub_segs[0][0])
                    step_counts, flat_items = [], []
                    for t in range(sub_len):
                        n_t = 0
                        for seg, _ in sub_segs:
                            if t < len(seg):
                                flat_items.append(seg[t])
                                n_t += 1
                            else:
                                break
                        step_counts.append(n_t)
                    rows_c = [s[0] for s in flat_items]
                    batch_c = collate(rows_c)
                    o_w = batch_c["opt_ids"].shape[1]
                    h0 = mx.array(np.stack([h for _, h in sub_segs]).astype(np.float32))
                    bias = collate_bias(rows_c, o_w)
                    ref_lp = (
                        collate_ref_logp([s[8] for s in flat_items], o_w)
                        if (self.teacher is not None or self.ema_model is not None)
                        else None
                    )
                    a = mx.array([s[1] for s in flat_items], dtype=mx.int32)
                    old = mx.array([s[2] for s in flat_items], dtype=mx.float32)
                    ad = mx.array([(s[3] - mean_a) / std_a for s in flat_items], dtype=mx.float32)
                    ret = mx.array([s[4] for s in flat_items], dtype=mx.float32)

                    c_tgt_np = np.zeros((len(flat_items), 4), np.float32)
                    c_mask_np = np.zeros(len(flat_items), np.float32)
                    ci_count = 0
                    if use_combat:
                        for pos, s in enumerate(flat_items):
                            if s[5] is not None:
                                c_tgt_np[pos] = s[5]
                                c_mask_np[pos] = 1.0
                                ci_count += 1
                    b_tgt_np = np.zeros(len(flat_items), np.float32)
                    b_mask_np = np.zeros(len(flat_items), np.float32)
                    bi_count = 0
                    if use_board:
                        for pos, s in enumerate(flat_items):
                            if s[6] is not None:
                                b_tgt_np[pos] = s[6]
                                b_mask_np[pos] = 1.0
                                bi_count += 1
                    combat_tgt, combat_mask = mx.array(c_tgt_np), mx.array(c_mask_np)
                    board_tgt, board_mask = mx.array(b_tgt_np), mx.array(b_mask_np)

                    def _gru_loss():
                        res = forward(
                            learner.model,
                            batch_c,
                            return_combat=use_combat,
                            h=h0,
                            return_board=use_board,
                            drop_ids=False,
                            step_counts=step_counts,
                            dtype=dt,
                        )
                        idx_r = 2
                        logits, values = res[0], res[1]
                        combat_pred = res[idx_r] if use_combat else None
                        if use_combat:
                            idx_r += 1
                        board_pred = res[idx_r] if use_board else None
                        logits = logits + bias
                        logp_all = nn.log_softmax(logits, axis=-1)
                        logp = mx.take_along_axis(logp_all, a[:, None], axis=1).squeeze(1)
                        ratio = mx.exp(logp - old)
                        vf = ((values - ret) ** 2).mean()
                        valid_o = (mx.arange(o_w)[None, :] < batch_c["opt_n"][:, None]) & (bias > -1e8)
                        unmasked_n = valid_o.astype(mx.float32).sum(axis=-1)
                        ent_row = -mx.where(valid_o, mx.exp(logp_all) * logp_all, 0.0).sum(axis=-1)
                        ent = (
                            (ent_row / mx.log(mx.maximum(unmasked_n, 2.0))).mean()
                            if cfg.norm_entropy
                            else ent_row.mean()
                        )
                        if self.teacher is not None:
                            pg = cfg.distill_coef * mx.where(valid_o, mx.exp(ref_lp) * (ref_lp - logp_all), 0.0).sum(axis=-1).mean()
                            loss = pg if critic else pg + cfg.value_coef * vf
                        else:
                            pg = -mx.minimum(ratio * ad, mx.clip(ratio, 1.0 - cfg.clip, 1.0 + cfg.clip) * ad).mean()
                            loss = pg - self.entropy_coef * ent
                            if self.ema_model is not None and learner.agent == 0:
                                ema_kl = mx.where(valid_o, mx.exp(logp_all) * (logp_all - ref_lp), 0.0).sum(axis=-1).mean()
                                loss = loss + cfg.ema_kl_coef * ema_kl
                            if not critic:
                                loss = loss + cfg.value_coef * vf
                        if cfg.z_loss_coef > 0.0:
                            lse = mx.logsumexp(logits, axis=-1)
                            loss = loss + cfg.z_loss_coef * (lse * lse).mean()
                        closs = mx.array(0.0, dtype=mx.float32)
                        if combat_pred is not None and ci_count > 0:
                            pred = mx.take_along_axis(combat_pred, a[:, None, None], axis=1).squeeze(1)
                            bce = nn.losses.binary_cross_entropy(
                                pred[:, :2], combat_tgt[:, :2], with_logits=True, reduction="none"
                            ).mean(axis=-1)
                            huber = nn.losses.smooth_l1_loss(
                                pred[:, 2:], combat_tgt[:, 2:], reduction="none"
                            ).mean(axis=-1)
                            closs = ((bce + huber) * combat_mask).sum() / mx.maximum(combat_mask.sum(), 1.0)
                            loss = loss + cfg.combat_aux_coef * closs
                        bloss = mx.array(0.0, dtype=mx.float32)
                        if board_pred is not None and bi_count > 0:
                            bloss = (
                                nn.losses.smooth_l1_loss(board_pred, board_tgt, reduction="none") * board_mask
                            ).sum() / mx.maximum(board_mask.sum(), 1.0)
                            loss = loss + cfg.board_aux_coef * bloss
                        kl = mx.stop_gradient(((ratio - 1.0) - (logp - old)).mean())
                        clipped = mx.stop_gradient((mx.abs(ratio - 1.0) > cfg.clip).astype(mx.float32).mean())
                        sv = mx.stack([
                            mx.stop_gradient(pg), mx.stop_gradient(vf), mx.stop_gradient(ent),
                            kl, clipped, mx.stop_gradient(closs), mx.stop_gradient(bloss),
                        ])
                        return loss, sv

                    (_, sv_mx), g_p = nn.value_and_grad(learner.model, _gru_loss)()
                    w = len(flat_items) / total_steps
                    w_mx = mx.array(w, dtype=mx.float32)
                    acc_p = (
                        tree_map(lambda y: w_mx * y, g_p)
                        if acc_p is None
                        else tree_map(lambda x, y: x + w_mx * y, acc_p, g_p)
                    )
                    if critic:
                        c_args = collate_critic(rows_c, v6=critic_v6)
                        if critic_align:
                            vps_np = np.zeros((len(flat_items), 5), np.float32)
                            win_np = np.full((len(flat_items),), 5, np.int32)
                            has_np = np.zeros((len(flat_items),), np.float32)
                            for kk, s_item in enumerate(flat_items):
                                oc = s_item[9]
                                if oc is not None:
                                    vps_np[kk] = oc[0]
                                    win_np[kk] = oc[1]
                                    has_np[kk] = 1.0
                            vf_c, g_c = self._critic_chunk()(
                                *c_args, ret, mx.array(vps_np), mx.array(win_np), mx.array(has_np)
                            )
                        else:
                            vf_c, g_c = self._critic_chunk()(*c_args, ret)
                        acc_c = (
                            tree_map(lambda y: w_mx * y, g_c)
                            if acc_c is None
                            else tree_map(lambda x, y: x + w_mx * y, acc_c, g_c)
                        )
                        mx.eval(sv_mx, acc_p, vf_c, acc_c)
                    else:
                        vf_c = None
                        mx.eval(sv_mx, acc_p)
                    sv = np.asarray(sv_mx, dtype=np.float64)
                    if vf_c is not None:
                        sv[1] = float(vf_c.item())
                    totals += w * sv[:5]
                    if ci_count > 0:
                        combat_losses.append(float(sv[5]))
                        combat_n += ci_count
                    if bi_count > 0:
                        board_losses.append(float(sv[6]))
                if acc_p is not None:
                    acc_p, _ = optim.clip_grad_norm(acc_p, 1.0)
                if acc_c is not None:
                    acc_c, _ = optim.clip_grad_norm(acc_c, 1.0)
                if self.bc and learner.agent == 0 and bc_coef > 0 and len(losses) % cfg.bc_every == 0:
                    pick = self.rng.choice(
                        len(self.bc), min(cfg.bc_batch, len(self.bc)), replace=False, p=self.bc_p
                    )
                    nll, g_bc = self._bc_step_grads(learner, [self.bc[i] for i in pick], cfg.bc_every * bc_coef)
                    acc_p = g_bc if acc_p is None else tree_map(lambda x, y: x + y, acc_p, g_bc)
                    mx.eval(nll, acc_p, mx.random.state)
                    bc.append(float(nll.item()))
                if acc_p is not None:
                    learner.apply_grads(acc_p)
                if critic and acc_c is not None:
                    self._apply_critic_grads(acc_c)
                losses.append(totals)
        pg, vf, ent, kl, clipfrac = np.mean(losses, 0)
        last = np.mean(losses[-max(1, len(losses) // cfg.epochs) :], 0)
        out = {
            "distill" if self.teacher is not None else "pg": pg,
            "vf": vf,
            "entropy": ent,
            "kl": last[3],
            "clipfrac": last[4],
        }
        if bc:
            out["bc_nll"] = float(np.mean(bc))
        if combat_losses:
            out["combat_loss"] = float(np.mean(combat_losses))
            out["combat_n"] = combat_n
        if board_losses:
            out["board_loss"] = float(np.mean(board_losses))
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
        pool = zvtes_py.GamePool(
            len(tables),
            tables[0]["seats"],
            seed=seed + self.cfg.seed,
            decks=self.decks,
            budget=self.cfg.budget,
            tables=tables,
            obs=self.cfg.obs,
            legacy=self.legacy,
            net_obs=self.net_obs,
            politics=self.cfg.politics,
            coalition_politics=self.cfg.coalition_politics,
            chores=self.cfg.chores,
            replays=list(replays),
            habits=self.cfg.habits,
            refill=False,
        )
        for agent_id, nd in self.frozen_nudges.items():
            pool.set_net_nudges(agent_id, nd)
        return pool

    def played(self, pool, games, seed):
        pool.nudges = self.pool.nudges
        rng = np.random.default_rng(seed)
        vps, wins, done, truncated = [], 0, 0, 0
        by_start = {}
        eval_h = {}
        while done < games:
            actions, _, _ = act(
                self.nets(), pool.observe(), rng, self.temperatures(True), eval_h, dtype=self.compute_dtype,
                budget=self.cfg.attention_budget,
            )
            for ep in pool.act(actions.tolist()):
                for s in range(len(ep["seats"])):
                    eval_h.pop((ep["game"], s), None)
                if ep["game"] >= games:
                    continue
                done += 1
                truncated += ep["truncated"]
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
        mx.clear_cache()

    def run(self):
        cfg = self.cfg
        log = open(self.out / "metrics.jsonl", "a")
        for it in range(self.start, cfg.iterations + 1):
            t0 = time.perf_counter()
            self.pool.nudges = nudges(cfg, it)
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
            n_samples = (
                sum(len(seg) for seg, _ in samples[0])
                if self.model.gru is not None
                else len(samples[0])
            )
            row = {
                "iteration": it,
                "samples": n_samples,
                "rollout_s": round(t1 - t0, 2),
                "update_s": round(t2 - t1, 2),
                "lr": float(f"{lr:.3g}"),
                **({"critic_warmup": True} if warming else {}),
                "entropy_coef": float(f"{self.entropy_coef:.3g}"),
                **stats,
                **{k: round(float(v), 4) for k, v in metrics.items()},
                "habits": {k: list(v) for k, v in self.pool.habits().items()},
                **(
                    {"nudges": {k: round(v, 3) for k, v in self.pool.nudges.items()}}
                    if any(self.pool.nudges.values()) or any(nudges(cfg, 0).values())
                    else {}
                ),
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
