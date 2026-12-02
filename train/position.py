"""The critic against the position (DESIGN §11.2): how well the omniscient
critic predicts a seat's result — (VPs + `gw_weight` × win) / 5, the reward it
learns — at a quarter, half and three quarters of the game, against a
linear fit of hand-made position features (`zvtes_py.position_names`:
the pools of the seat, its prey and predator, the minions each side has
ready, the lunge) and against both together. Fitted on self-play games
of a checkpoint (every seat its policy), scored on held-out ones and on
the human records.

`uv run python -m train.position runs/<name>/best.pt [--games 512]
[--records data/records,…] [--out report.json] [--phi phi.json]`
"""

import argparse
import dataclasses
import glob
import json
import os
from types import SimpleNamespace

import numpy as np
import torch
import zvtes_py

from train.assess import load
from train.league import deck_list
from train.ppo import C_TOK, Config, act, collate_critic, device_of, nudges, rewards, shaped

STAGES = ((0.0, 0.25), (0.25, 0.5), (0.5, 0.75), (0.75, 1.01))
CRITIC_KEYS = [f"critic_{a}_{b}" for a in ("tok", "deck") for b in ("ids", "f", "n")] + ["ctx"]


def trained_pool(cfg, games, seats, seed, budget):
    """`games` self-play games at the settings the checkpoint (`cfg`, its
    config) trained on. A pool's defaults are no politics, no chores and no
    nudges: games the network never met, which the critic reads far worse
    in the first half (DESIGN §11.2 "The critic against the position")."""
    decks = deck_list(cfg.get("decks", "precons"))
    tables = [{"seats": ["net:0"] * (seats or 4 + g % 2)} for g in range(games)]
    pool = zvtes_py.GamePool(
        games,
        ["net:0"] * (seats or 4),
        seed=seed,
        decks=decks,
        tables=tables,
        budget=budget,
        critic=True,
        obs=cfg.get("obs", 1),
        politics=cfg.get("politics", Config.politics),
        coalition_politics=cfg.get("coalition_politics", Config.coalition_politics),
        chores=cfg.get("chores", Config.chores),
    )
    settings = SimpleNamespace(**dataclasses.asdict(Config()) | cfg)
    pool.nudges = nudges(settings, cfg.get("iteration", 0))
    return pool


def critic_inputs(tok_ids, tok_f, deck_ids, deck_f, ctx):
    """The critic's inputs laid out as `train.ppo`'s rows (`collate_critic`
    reads them), the policy's items empty."""
    return (None,) * C_TOK + (tok_ids, tok_f, deck_ids, deck_f, None, ctx)


def critic_row(obs, i):
    """Row `i` of a pool observation as `critic_inputs`."""
    c, k = obs["critic_tok_n"][i], obs["critic_deck_n"][i]
    return critic_inputs(
        obs["critic_tok_ids"][i, :c].astype(np.int32),
        obs["critic_tok_f"][i, :c].astype(np.float16),
        obs["critic_deck_ids"][i, :k].astype(np.int32),
        obs["critic_deck_f"][i, :k].astype(np.float16),
        obs["ctx"][i].astype(np.float32),
    )


@torch.no_grad()
def play(policy, critic, cfg, games, seats, seed, device, budget=20_000, parallel=0, keep=None):
    """`games` self-play games, `parallel` at a time (0: all), each yielded
    as it ends: (game, its episode, its decisions' rows). A row: (seat,
    position features, critic value, the critic's inputs — `critic_row` —
    with `keep`, else None); with `keep`, only that share of the decisions,
    drawn. Games are counted in the order they began: the ones a refill
    begins past `games` are played, never yielded (counted as they end,
    the long games still running would be left out)."""
    parallel = min(parallel or games, games)
    pool = trained_pool(cfg, parallel, seats, seed, budget)
    if parallel < games:
        pool.queue([{"seats": ["net:0"] * (seats or 4 + g % 2)} for g in range(parallel, games)])
    # Refilled, so a row stays its slot's (`observe` reads every game).
    policy, critic = policy.to(device), critic.to(device)
    rng = np.random.default_rng(seed)
    # Its own stream: the draws leave the games as they are without `keep`.
    sample = np.random.default_rng(seed + 1)
    open_rows = {}
    h_state = {}
    left = games
    while left:
        obs = pool.observe()
        feats = pool.positions()
        actions, *_ = act({0: policy}, obs, device, rng, h_state=h_state)
        idx = np.arange(len(obs["tok_n"]))
        if keep is not None:
            idx = idx[sample.random(len(idx)) < keep]
        if len(idx):
            part = shaped({k: obs[k] for k in CRITIC_KEYS}, idx)
            args = [torch.from_numpy(part[k]).to(device) for k in CRITIC_KEYS]
            args = [a.long() if not k.endswith(("_f", "ctx")) else a.float() for k, a in zip(CRITIC_KEYS, args)]
            values = critic(*args).float().cpu().numpy()[: len(idx)]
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


def from_records(critic, cfg, paths):
    """The records' decisions read whole: (game, seat, features, critic
    value), and per game its turns and per-seat targets."""
    out, over = [], {}
    for g, path in enumerate(paths):
        try:
            game = zvtes_py.replay_decisions(open(path).read(), cfg.get("obs", 1))
        except ValueError:
            continue
        if "over" not in game:
            continue
        vps = np.array(game["over"]["vps"], np.float32)
        ep = {"half_vps": (vps * 2).astype(int).tolist()}
        decisions = game["decisions"]
        turns = max(d["turn"] for d in decisions)
        over[g] = (turns, rewards(ep, cfg.get("gw_weight", Config.gw_weight)))
        values = critic_values(critic, decisions)
        out += [(g, d["seat"], np.array(d["position"], np.float32), v) for d, v in zip(decisions, values)]
    return out, over


@torch.no_grad()
def critic_values(critic, decisions, batch=64):
    keys = ("critic_tok_ids", "critic_tok_f", "critic_deck_ids", "critic_deck_f", "ctx")
    rows = [critic_inputs(*(d[k] for k in keys)) for d in decisions]
    values = []
    for i in range(0, len(rows), batch):
        values += critic(*collate_critic(rows[i : i + batch], "cpu")).tolist()
    return values


def table(samples, over):
    """Arrays: features X, critic values v, targets y, stages (the
    decision's turn over the game's), games."""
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
    result: a critic trained with shaping (`train.ppo --shaping`, the
    checkpoint's `shaping`) learns the result less coef × Φ, so Φ goes
    back on."""
    if not shaping:
        return t
    X, v, y, stage, games = t
    phi = X @ np.array(shaping["weights"]) + shaping["intercept"]
    return X, v + shaping["coef"] * phi, y, stage, games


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
    """Per stage, fit on `train` (self-play) and score on each of `tests`:
    the explained variance of the critic as it is, of the features' fit,
    of the whole-game fit (`phi`) and of both together (the critic's
    value as one more feature); the features' weights scaled by their
    spread (a weight per standard deviation of the feature); and the
    whole-game fit itself (`report["phi"]`, `--phi`'s)."""
    names = zvtes_py.position_names()
    report = {"weights": {}}
    fits = {}
    X, v, y, stage, _ = train
    # One fit over the whole game: a potential the position alone gives
    # (no stage, which needs the game's end), `--phi`'s.
    w_all = fit(X, y)
    report["phi"] = {"names": names, "weights": w_all[:-1].tolist(), "intercept": float(w_all[-1])}
    for lo, hi in STAGES:
        m = (stage >= lo) & (stage < hi)
        key = f"{lo:.2f}-{min(hi, 1):.2f}"
        w_f = fit(X[m], y[m])
        w_b = fit(np.hstack([X[m], v[m, None]]), y[m])
        fits[key] = (lo, hi, w_f, w_b)
        sd = X[m].std(0)
        report["weights"][key] = dict(zip(names, (w_f[:-1] * sd).round(3).tolist()))
    for name, (X, v, y, stage, _) in tests.items():
        rows = []
        for key, (lo, hi, w_f, w_b) in fits.items():
            m = (stage >= lo) & (stage < hi)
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
    shaping = torch.load(a.checkpoint, map_location="cpu").get("shaping")
    # A value network's potential cannot be added back as `unshaped` adds
    # a linear one.
    if shaping and "weights" not in shaping:
        raise SystemExit("the checkpoint trained with a value network's potential: its critic does not predict the result")
    samples, over, dropped = self_play(policy, critic, cfg, a.games, a.seats, a.seed, device_of(a.device), a.budget)
    t = unshaped(table(samples, over), shaping)
    games = sorted(over)
    held = set(games[: len(games) * 3 // 10])
    train, test = split(t, held)
    tests = {"self-play (held out)": test}
    if a.records:
        paths = record_paths(a.records)
        rs, ro = from_records(critic.cpu(), cfg, paths)
        if rs:
            tests["human records"] = unshaped(table(rs, ro), shaping)
    report = {"checkpoint": a.checkpoint, "games": len(over), "dropped": dropped, "decisions": len(samples)}
    report |= measure(train, tests)
    print(json.dumps(report, indent=1))
    if a.out:
        json.dump(report, open(a.out, "w"), indent=1)
    if a.phi:
        phi = report["phi"] | {"gw_weight": cfg.get("gw_weight", Config.gw_weight), "checkpoint": a.checkpoint}
        json.dump(phi, open(a.phi, "w"), indent=1)


if __name__ == "__main__":
    main()
