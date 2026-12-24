"""The critic against the position (DESIGN §11.2): how well the omniscient
critic predicts a seat's result — (VPs + `gw_weight` × win) / 5, the reward it
learns — at a quarter, half and three quarters of the game, against a
linear fit of hand-made position features (`zvtes_py.position_names`:
the pools of the seat, its prey and predator, the minions each side has
ready, the lunge) and against both together. Fitted on self-play games
of a checkpoint (every seat its policy), scored on held-out ones and on
the human records.

`uv run python -m train.position runs/<name>/best.safetensors [--games 512]
[--records data/records,…] [--out report.json] [--phi phi.json]`
"""

import argparse
import dataclasses
import glob
import json
import os
from types import SimpleNamespace

import mlx.core as mx
import numpy as np
import zvtes_py

from train.assess import load
from train.league import deck_list
from train.model import load_checkpoint
from train.ppo import (
    C_TOK, Config, act, collate_critic, critic_sidecar_row, device_of, nudges, rewards, shaped,
)

STAGES = ((0.0, 0.25), (0.25, 0.5), (0.5, 0.75), (0.75, 1.01))
T_SEAT = 1
F_OUSTED = 7
CRITIC_KEYS = [f"critic_{a}_{b}" for a in ("tok", "deck") for b in ("ids", "f", "n")] + ["ctx"]
CRITIC_KEYS_V6 = [f"critic_{a}_{b}" for a in ("tok", "deck") for b in ("ids", "f", "n")] + [
    "critic_ash_ids",
    "critic_seat_ctx",
    "critic_obs_mech",
]


def trained_pool(cfg, games, seats, seed, budget, critic_obs=None):
    """`games` self-play games at the settings the checkpoint (`cfg`, its
    config) trained on."""
    decks = deck_list(cfg.get("decks", "precons"))
    tables = [{"seats": ["net:0"] * (seats or 4 + g % 2)} for g in range(games)]
    obs_v = cfg.get("obs", 1)
    c_obs = critic_obs if critic_obs else (cfg.get("critic_obs") or None)
    pool = zvtes_py.GamePool(
        games,
        ["net:0"] * (seats or 4),
        seed=seed,
        decks=decks,
        tables=tables,
        budget=budget,
        critic=True,
        obs=obs_v,
        critic_obs=c_obs if c_obs != obs_v else None,
        politics=cfg.get("politics", Config.politics),
        coalition_politics=cfg.get("coalition_politics", Config.coalition_politics),
        chores=cfg.get("chores", Config.chores),
    )
    settings = SimpleNamespace(**dataclasses.asdict(Config()) | cfg)
    pool.nudges = nudges(settings, cfg.get("iteration", 0))
    return pool


def critic_inputs(tok_ids, tok_f, deck_ids, deck_f, ctx, ash_ids=None, seat_ctx=None, obs_mech=None):
    """The critic's inputs laid out as `train.ppo`'s rows (`collate_critic`
    reads them), the policy's items empty."""
    return (None,) * C_TOK + (
        tok_ids, tok_f, deck_ids, deck_f, None, ctx,
        None, None, None,
        ash_ids, seat_ctx, obs_mech,
    )


def critic_row(obs, i):
    """Row `i` of a pool observation as `critic_inputs`."""
    c, k = obs["critic_tok_n"][i], obs["critic_deck_n"][i]
    has_v6 = "critic_seat_ctx" in obs and obs["critic_seat_ctx"].shape[1] > 0
    if has_v6:
        ca = obs["critic_ash_n"][i]
        ash = obs["critic_ash_ids"][i, :ca].astype(np.int32)
        sc = obs["critic_seat_ctx"][i].astype(np.float16)
        om = obs["critic_obs_mech"][i].astype(np.float16)
    else:
        ash = sc = om = None
    return critic_inputs(
        obs["critic_tok_ids"][i, :c].astype(np.int32),
        obs["critic_tok_f"][i, :c].astype(np.float16),
        obs["critic_deck_ids"][i, :k].astype(np.int32),
        obs["critic_deck_f"][i, :k].astype(np.float16),
        obs["ctx"][i].astype(np.float32),
        ash,
        sc,
        om,
    )


def play(policy, critic, cfg, games, seats, seed, device, budget=20_000, parallel=0, keep=None, critic_obs=None):
    """`games` self-play games, `parallel` at a time (0: all), each yielded
    as it ends: (game, its episode, its decisions' rows)."""
    mx.set_default_device(device)
    dt = mx.bfloat16 if device == mx.gpu else mx.float32
    parallel = min(parallel or games, games)
    pool = trained_pool(cfg, parallel, seats, seed, budget, critic_obs=critic_obs)
    eff_c_obs = critic_obs or cfg.get("critic_obs") or cfg.get("obs", 1)
    score_critic = critic is not None and ((critic.obs >= 6) == (eff_c_obs >= 6))
    c_keys = CRITIC_KEYS_V6 if (score_critic and critic.obs >= 6) else CRITIC_KEYS
    if parallel < games:
        pool.queue([{"seats": ["net:0"] * (seats or 4 + g % 2)} for g in range(parallel, games)])
    rng = np.random.default_rng(seed)
    sample = np.random.default_rng(seed + 1)
    open_rows = {}
    h_state = {}
    left = games
    while left:
        obs = pool.observe()
        feats = pool.positions()
        actions, *_ = act({0: policy}, obs, rng, h_state=h_state, dtype=dt)
        idx = np.arange(len(obs["tok_n"]))
        if keep is not None:
            idx = idx[sample.random(len(idx)) < keep]
        if len(idx):
            if score_critic:
                part = shaped({k: obs[k] for k in c_keys}, idx)
                args = [
                    mx.array(
                        part[k].astype(
                            np.float32 if k.endswith(("_f", "ctx", "obs_mech")) else np.int32,
                            copy=False,
                        )
                    )
                    for k in c_keys
                ]
                v_mx = critic.compiled_eval(dtype=dt)(*args)[: len(idx)]
                mx.eval(v_mx)
                values = np.asarray(v_mx, dtype=np.float32)
            else:
                values = np.zeros(len(idx), dtype=np.float32)
            for j, i in enumerate(idx):
                inputs = critic_row(obs, i) if keep is not None else None
                open_rows.setdefault(i, []).append((int(obs["seat"][i]), feats[i], float(values[j]), inputs))
        for ep in pool.act(actions.tolist()):
            for s in range(len(ep["seats"])):
                h_state.pop((ep["game"], s), None)
            rows = open_rows.pop(ep["slot"], [])
            if ep["game"] >= games:
                continue
            left -= 1
            yield ep["game"], ep, rows


def played_out(ep):
    """A game with a result to predict: not a panic, nor truncated."""
    return "panic" not in ep and not ep["truncated"]


def self_play(policy, critic, cfg, games, seats, seed, device, budget=20_000):
    """Every decision of `games` self-play games: (game, seat, features,
    critic value); per game its turns and per-seat targets; the games
    dropped (a panic, or truncated at `budget` decisions)."""
    out, over, dropped = [], {}, 0
    for g, ep, rows in play(policy, critic, cfg, games, seats, seed, device, budget):
        if not played_out(ep):
            dropped += 1
            continue
        over[g] = (ep["turns"], rewards(ep, cfg.get("gw_weight", Config.gw_weight)))
        out += [(g, s, f, v) for s, f, v, _ in rows]
    return out, over, dropped


def stage(turn, turns):
    """A decision's share of its game: its position's turn feature over the
    game's turns."""
    return turn * 60 / max(turns, 1)


def record_paths(spec):
    """`--records`: record files and directories of them, comma-separated."""
    return sorted(
        p for s in spec.split(",") if s for p in (glob.glob(os.path.join(s, "*.json")) if os.path.isdir(s) else [s])
    )


def from_records(critic, cfg, paths, obs_override=None, return_gw_bias=False):
    """The records' decisions read whole: (game, seat, features, critic
    value), and per game its turns and per-seat targets."""
    obs_v = obs_override or getattr(critic, "obs", cfg.get("obs", 1))
    out, over = [], {}
    rel0_gws, other_gws = [], []
    for g, path in enumerate(paths):
        try:
            game = zvtes_py.replay_decisions(open(path).read(), obs_v)
        except ValueError:
            continue
        if "over" not in game:
            continue
        vps = np.array(game["over"]["vps"], np.float32)
        ep = {"half_vps": (vps * 2).astype(int).tolist()}
        decisions = game["decisions"]
        turns = max(d["turn"] for d in decisions)
        over[g] = (turns, rewards(ep, cfg.get("gw_weight", Config.gw_weight)))
        if return_gw_bias and getattr(critic, "obs", 5) >= 6:
            values, gb = critic_values(critic, decisions, return_gw_bias=True)
            if gb["n"] > 0:
                rel0_gws.append((gb["rel0_gw"], gb["n"]))
                other_gws.append((gb["other_gw"], gb["n"]))
        else:
            values = critic_values(critic, decisions)
        out += [(g, d["seat"], np.array(d["position"], np.float32), v) for d, v in zip(decisions, values)]
    if return_gw_bias:
        tot = sum(n for _, n in rel0_gws)
        if tot > 0:
            r0 = sum(v * n for v, n in rel0_gws) / tot
            ro = sum(v * n for v, n in other_gws) / tot
            bias = {"rel0_gw": round(r0, 4), "other_gw": round(ro, 4), "rel0_bias": round(r0 - ro, 4), "n": tot}
        else:
            bias = None
        return out, over, bias
    return out, over


def _append_live_gw_pairs(rel0_gws, other_gws, p_gw, seat_mask, tok_pairs):
    for row_p, row_m, (tok_ids, tok_f) in zip(
        np.asarray(p_gw, dtype=np.float64),
        np.asarray(seat_mask, dtype=bool),
        tok_pairs,
    ):
        ousted = tok_f[tok_ids[:, 0] == T_SEAT, F_OUSTED] > 0.5
        live_others = [k for k in range(1, min(len(ousted), int(row_m.sum()))) if not ousted[k]]
        if live_others and not ousted[0]:
            rel0_gws.append(float(row_p[0]))
            other_gws.append(float(np.mean([row_p[k] for k in live_others])))


def critic_values(critic, decisions, batch=64, return_gw_bias=False):
    keys = ("critic_tok_ids", "critic_tok_f", "critic_deck_ids", "critic_deck_f", "ctx")
    v6 = getattr(critic, "obs", 5) >= 6
    rows = [
        critic_inputs(
            *(d[k] for k in keys),
            d["critic_ash_ids"] if v6 else None,
            d["critic_seat_ctx"] if v6 else None,
            d["critic_obs_mech"] if v6 else None,
        )
        for d in decisions
    ]
    values = []
    rel0_gws, other_gws = [], []
    for i in range(0, len(rows), batch):
        c_args = collate_critic(rows[i : i + batch], v6=v6)
        if v6 and return_gw_bias:
            v, gw_logits, _, seat_mask = critic(
                c_args[0], c_args[1], c_args[2], c_args[3], c_args[4], c_args[5], None,
                ash_ids=c_args[6], seat_ctx=c_args[7], obs_mech=c_args[8], return_dist=True,
            )
            p_gw = mx.softmax(gw_logits, axis=-1)
            mx.eval(v, p_gw, seat_mask)
            _append_live_gw_pairs(
                rel0_gws,
                other_gws,
                p_gw,
                seat_mask,
                [(d["critic_tok_ids"], d["critic_tok_f"]) for d in decisions[i : i + batch]],
            )
        else:
            v = critic.compiled_eval()(*c_args)
            mx.eval(v)
        values += np.asarray(v, dtype=np.float32).tolist()
    if return_gw_bias:
        r0 = float(np.mean(rel0_gws)) if rel0_gws else float("nan")
        ro = float(np.mean(other_gws)) if other_gws else float("nan")
        return values, {"rel0_gw": round(r0, 4), "other_gw": round(ro, 4), "rel0_bias": round(r0 - ro, 4), "n": len(rel0_gws)}
    return values


def exact_perspective_bias(policy, critic, cfg, games=32, steps=40, samples=12, seed=99, device=None):
    """Same-state `rel=0` vs `r>0` perspective bias for `obs >= 6` Critics:
    mean `p_gw(viewer=s)[0] - mean_{s'!=s} p_gw(viewer=s')[(s - s') % N]` on
    identical mid-game board states."""
    if critic is None or getattr(critic, "obs", 5) < 6:
        return None
    dt = mx.bfloat16 if (device or mx.default_device()) == mx.gpu else mx.float32
    pool = trained_pool(cfg, games, 0, seed, 20_000)
    rng = np.random.default_rng(seed)
    for _ in range(steps):
        o = pool.observe()
        a, *_ = act({0: policy}, o, rng, dtype=dt)
        pool.act(a.tolist())
    slots = list(range(games))
    by_slot = {}
    for _ in range(samples):
        tgts = pool.sidecar_targets(slots, randomize_critic=True)
        rows = [critic_sidecar_row(tgts, j) for j in range(games)]
        c_args = collate_critic(rows, v6=True)
        _, gw_logits, _, seat_mask = critic(
            c_args[0], c_args[1], c_args[2], c_args[3], c_args[4], c_args[5], None,
            ash_ids=c_args[6], seat_ctx=c_args[7], obs_mech=c_args[8], return_dist=True, dtype=dt,
        )
        p_gw = mx.softmax(gw_logits, axis=-1)
        mx.eval(p_gw, seat_mask)
        p_np, m_np = np.asarray(p_gw, dtype=np.float64), np.asarray(seat_mask, dtype=bool)
        for j in range(games):
            v_seat = int(tgts["critic_seat"][j])
            n_s = int(m_np[j].sum())
            by_slot.setdefault(j, {})[v_seat] = {((v_seat + k) % n_s): float(p_np[j, k]) for k in range(n_s)}
    diffs = []
    for views in by_slot.values():
        for v_seat, abs_p in views.items():
            others = [views[ov][v_seat] for ov in views if ov != v_seat]
            if others:
                diffs.append(abs_p[v_seat] - float(np.mean(others)))
    if not diffs:
        return None
    return {"exact_rel0_bias": round(float(np.mean(diffs)), 4), "n": len(diffs)}


def table(samples, over):
    """Arrays: features X, critic values v, targets y, stages, games."""
    names = zvtes_py.position_names()
    turn = names.index("turn")
    X = np.array([f for _, _, f, _ in samples], np.float64)
    v = np.array([c for _, _, _, c in samples], np.float64)
    y = np.array([over[g][1][s] for g, s, _, _ in samples], np.float64)
    stages = np.array([stage(f[turn], over[g][0]) for g, _, f, _ in samples])
    games = np.array([g for g, _, _, _ in samples])
    return X, v, y, stages, games


def unshaped(t, shaping):
    """`table`'s arrays with the critic's values as predictions of the
    result: a critic trained with shaping learns the result less coef × Φ,
    so Φ goes back on."""
    if not shaping:
        return t
    X, v, y, stg, games = t
    phi = X @ np.array(shaping["weights"]) + shaping["intercept"]
    return X, v + shaping["coef"] * phi, y, stg, games


def fit(X, y, ridge=1e-3):
    """Least squares with an intercept and a small ridge: the weights,
    intercept last."""
    A = np.hstack([X, np.ones((len(X), 1))])
    reg = ridge * len(X) * np.eye(A.shape[1])
    reg[-1, -1] = 0
    return np.linalg.solve(A.T @ A + reg, A.T @ y)


def predict(w, X):
    return np.hstack([X, np.ones((len(X), 1))]) @ w


def r2(y, p):
    """Explained variance of `p` on `y` (1 − SSE / SST)."""
    sst = ((y - y.mean()) ** 2).sum()
    return float(1 - ((y - p) ** 2).sum() / sst) if sst > 0 else float("nan")


def measure(train, tests):
    names = zvtes_py.position_names()
    report = {"weights": {}}
    fits = {}
    X, v, y, stg, _ = train
    w_all = fit(X, y)
    report["phi"] = {"names": names, "weights": w_all[:-1].tolist(), "intercept": float(w_all[-1])}
    for lo, hi in STAGES:
        m = (stg >= lo) & (stg < hi)
        key = f"{lo:.2f}-{min(hi, 1):.2f}"
        w_f = fit(X[m], y[m])
        w_b = fit(np.hstack([X[m], v[m, None]]), y[m])
        fits[key] = (lo, hi, w_f, w_b)
        sd = X[m].std(0)
        report["weights"][key] = dict(zip(names, (w_f[:-1] * sd).round(3).tolist()))
    for name, (X, v, y, stg, _) in tests.items():
        rows = []
        for key, (lo, hi, w_f, w_b) in fits.items():
            m = (stg >= lo) & (stg < hi)
            if m.sum() < 20:
                continue
            rows.append(
                {
                    "stage": key,
                    "n": int(m.sum()),
                    "critic": round(r2(y[m], v[m]), 3),
                    "features": round(r2(y[m], predict(w_f, X[m])), 3),
                    "phi": round(r2(y[m], predict(w_all, X[m])), 3),
                    "both": round(r2(y[m], predict(w_b, np.hstack([X[m], v[m, None]]))), 3),
                }
            )
        report[name] = rows
    return report


def split(t, held):
    """`t` (table's arrays) cut by game: the games in `held`, the others."""
    m = np.isin(t[4], list(held))
    return tuple(a[~m] for a in t), tuple(a[m] for a in t)


def main():
    ap = argparse.ArgumentParser()
    ap.add_argument("checkpoint")
    ap.add_argument("--games", type=int, default=512)
    ap.add_argument("--seats", type=int, default=0, help="4 or 5; 0 alternates")
    ap.add_argument("--seed", type=int, default=1)
    ap.add_argument("--records", default="")
    ap.add_argument("--device", default="auto")
    ap.add_argument("--budget", type=int, default=20_000, help="decisions before a game is truncated")
    ap.add_argument("--out", default="")
    ap.add_argument("--phi", default="", help="write the whole-game fit, `train.ppo --shaping`'s potential")
    a = ap.parse_args()
    policy, critic, cfg, _ = load(a.checkpoint)
    if critic is None:
        raise SystemExit("the checkpoint has no critic")
    shaping = load_checkpoint(a.checkpoint).get("shaping")
    if shaping and "weights" not in shaping:
        raise SystemExit("the checkpoint trained with a value network's potential: its critic does not predict the result")
    samples, over, dropped = self_play(policy, critic, cfg, a.games, a.seats, a.seed, device_of(a.device), a.budget)
    t = unshaped(table(samples, over), shaping)
    games = sorted(over)
    held = set(games[: len(games) * 3 // 10])
    train, test = split(t, held)
    tests = {"self-play (held out)": test}
    gw_bias = {}
    pb = exact_perspective_bias(policy, critic, cfg, device=device_of(a.device))
    if pb is not None:
        gw_bias["exact_perspective"] = pb
    if a.records:
        paths = record_paths(a.records)
        rs, ro, h_gb = from_records(critic, cfg, paths, return_gw_bias=True)
        if rs:
            tests["human records"] = unshaped(table(rs, ro), shaping)
        if h_gb is not None:
            gw_bias["human records"] = h_gb
    report = {"checkpoint": a.checkpoint, "games": len(over), "dropped": dropped, "decisions": len(samples)}
    if gw_bias:
        report["gw_bias"] = gw_bias
    report |= measure(train, tests)
    print(json.dumps(report, indent=1))
    if a.out:
        json.dump(report, open(a.out, "w"), indent=1)
    if a.phi:
        phi = report["phi"] | {"gw_weight": cfg.get("gw_weight", Config.gw_weight), "checkpoint": a.checkpoint}
        json.dump(phi, open(a.phi, "w"), indent=1)


if __name__ == "__main__":
    main()
