"""A turn-level value trained offline (DESIGN §11.2, the training board's
"A turn-level value"): a `Critic` fitted, supervised, to the seat's
result — PPO's reward, (VPs + `gw_weight` × win) / 5 — on decisions sampled
from a checkpoint's self-play (every seat its policy, at the settings it
trained on, `train.position.play`), then measured as the critic is: its
explained variance by stage on held-out games and on the human records,
beside the checkpoint's own critic on the same decisions.

  uv run python -m train.value gen runs/served-p18.safetensors runs/value/train --games 20000 --keep 0.03 --seed 1
  uv run python -m train.value gen runs/served-p18.safetensors runs/value/held --games 1000 --keep 0.05 --seed 2
  uv run python -m train.value fit runs/served-p18.safetensors runs/value/train runs/value/held runs/value/v.safetensors
  uv run python -m train.value measure runs/served-p18.safetensors runs/value/v.safetensors runs/value/held --records data/records,…
"""

import argparse
import glob
import json
import os
import pickle
from functools import partial

import mlx.core as mx
import mlx.nn as nn
import mlx.optimizers as optim
import numpy as np
import zvtes_py

from train.assess import load
from train.model import (
    Critic,
    distributional_loss,
    load_checkpoint,
    load_state_dict,
    load_value,
    save_checkpoint,
    state_dict,
)
from train.position import STAGES, from_records, play, played_out, r2, record_paths, stage, table
from train.ppo import C_TOK, Config, collate_critic, device_of, rewards, scores


def gen(policy, critic, cfg, games, seed, keep, device, parallel=256, budget=20_000, critic_obs=None):
    """Per game of `games` self-play games played out, as it ends, its
    decisions kept (a `keep` share)."""
    gw = cfg.get("gw_weight", Config.gw_weight)
    turn = zvtes_py.position_names().index("turn")
    for g, ep, rows in play(
        policy, critic, cfg, games, 0, seed, device, budget, parallel, keep, critic_obs=critic_obs
    ):
        if not played_out(ep):
            continue
        r = rewards(ep, gw)
        vps, wins = scores(ep)
        n_s = len(vps)
        winner_abs = int(np.nonzero(wins)[0][0]) if wins.any() else -1
        out = []
        for s, f, v, x in rows:
            vps_rel = np.zeros(5, np.float32)
            for k in range(n_s):
                vps_rel[(k - s) % n_s] = float(vps[k])
            winner_rel = (winner_abs - s) % n_s if winner_abs >= 0 else 5
            out.append(
                {
                    "row": x,
                    "seat": s,
                    "turn": float(f[turn]),
                    "critic": v,
                    "target": float(r[s]),
                    "vps_rel": vps_rel,
                    "winner_rel": int(winner_rel),
                    "game": g,
                    "turns": ep["turns"],
                }
            )
        yield out


def stage_of(x):
    return stage(x["turn"], x["turns"])


def batches(rows, size, rng):
    """Minibatches of similar token counts, in a random order."""
    order = sorted(range(len(rows)), key=lambda i: len(rows[i]["row"][C_TOK]))
    chunks = [order[i : i + size] for i in range(0, len(order), size)]
    rng.shuffle(chunks)
    return chunks


def predict(net, rows, device, size=256):
    mx.set_default_device(device)
    dt = mx.bfloat16 if device == mx.gpu else mx.float32
    net.eval()
    v6 = net.obs >= 6
    out = np.zeros(len(rows), np.float32)
    for chunk in batches(rows, size, np.random.default_rng(0)):
        v = net.compiled_eval(dtype=dt)(*collate_critic([rows[i]["row"] for i in chunk], v6=v6))
        mx.eval(v)
        out[chunk] = np.asarray(v, dtype=np.float32)
    return out


def fit(net, shards, held, device, epochs=10, lr=1e-4, size=256, seed=0, log=print):
    """`net` fitted to the targets of `shards` by MSE (`obs <= 5`) or
    distributional `(GW, VP)` loss (`obs >= 6`) and AdamW, the weights of its
    best epoch on `held` kept — its starting ones if none beats them."""
    mx.set_default_device(device)
    dt = mx.bfloat16 if device == mx.gpu else mx.float32
    rng = np.random.default_rng(seed)
    opt = optim.AdamW(learning_rate=lr, weight_decay=1e-4, bias_correction=True)
    v6 = net.obs >= 6
    use_dist = v6 and bool(held) and "vps_rel" in held[0]

    if use_dist:
        def loss_fn(tok_ids, tok_f, tok_n, deck_ids, deck_f, deck_n, ash_ids, seat_ctx, obs_mech, vps_rel, winner_rel):
            _, gw_logits, vp_logits, seat_mask = net(
                tok_ids, tok_f, tok_n, deck_ids, deck_f, deck_n, None,
                ash_ids=ash_ids, seat_ctx=seat_ctx, obs_mech=obs_mech, return_dist=True, dtype=dt,
            )
            return distributional_loss(gw_logits, vp_logits, seat_mask, vps_rel, winner_rel)
    elif v6:
        def loss_fn(tok_ids, tok_f, tok_n, deck_ids, deck_f, deck_n, ash_ids, seat_ctx, obs_mech, y):
            v = net(
                tok_ids, tok_f, tok_n, deck_ids, deck_f, deck_n, None,
                ash_ids=ash_ids, seat_ctx=seat_ctx, obs_mech=obs_mech, dtype=dt,
            )
            return ((v - y) ** 2).mean()
    else:
        def loss_fn(tok_ids, tok_f, tok_n, deck_ids, deck_f, deck_n, ctx, y):
            v = net(tok_ids, tok_f, tok_n, deck_ids, deck_f, deck_n, ctx, dtype=dt)
            return ((v - y) ** 2).mean()

    vg = nn.value_and_grad(net, loss_fn)
    state = [net.state, opt.state]

    @partial(mx.compile, inputs=state, outputs=state)
    def step(*args):
        loss, grads = vg(*args)
        grads, _ = optim.clip_grad_norm(grads, 1.0)
        opt.update(net, grads)
        return loss

    y_held = np.array([x["target"] for x in held], np.float32)
    best = float(((predict(net, held, device) - y_held) ** 2).mean())
    best_state = {k: mx.array(v) for k, v in state_dict(net).items()}
    mx.eval(best_state)
    log(json.dumps({"epoch": -1, "held_mse": round(best, 4)}))
    for epoch in range(epochs):
        net.train()
        loss_sum, n = 0.0, 0
        for k in rng.permutation(len(shards)):
            train = shards[k]()
            for chunk in batches(train, size, rng):
                c_args = collate_critic([train[i]["row"] for i in chunk], v6=v6)
                if use_dist:
                    vps_b = mx.array(np.stack([train[i]["vps_rel"] for i in chunk]), dtype=mx.float32)
                    win_b = mx.array([train[i]["winner_rel"] for i in chunk], dtype=mx.int32)
                    loss = step(*c_args, vps_b, win_b)
                else:
                    y = mx.array([train[i]["target"] for i in chunk], dtype=mx.float32)
                    loss = step(*c_args, y)
                mx.eval(loss, state)
                loss_sum, n = loss_sum + float(loss.item()) * len(chunk), n + len(chunk)
        mse = float(((predict(net, held, device) - y_held) ** 2).mean())
        log(json.dumps({"epoch": epoch, "train_loss": round(loss_sum / max(n, 1), 4), "held_mse": round(mse, 4)}))
        if mse < best:
            best = mse
            best_state = {k: mx.array(v) for k, v in state_dict(net).items()}
            mx.eval(best_state)
    load_state_dict(net, best_state)
    return net.eval()


def by_stage(y, preds, stages):
    """Per stage (`train.position.STAGES`), the explained variance of each
    of `preds` ({name: values})."""
    out = []
    for lo, hi in STAGES:
        m = (stages >= lo) & (stages < hi)
        if m.sum() < 20:
            continue
        out.append({"stage": f"{lo:.2f}-{min(hi, 1):.2f}", "n": int(m.sum())} | {k: round(r2(y[m], p[m]), 3) for k, p in preds.items()})
    return out


def measure(net, critic, cfg, held, records, device):
    """The value (`value`) beside the checkpoint's critic (`critic`), by
    stage, on the held-out self-play decisions and on the human records."""
    y = np.array([x["target"] for x in held], np.float64)
    report = {
        "self-play (held out)": by_stage(
            y,
            {"critic": np.array([x["critic"] for x in held]), "value": predict(net, held, device).astype(np.float64)},
            np.array([stage_of(x) for x in held]),
        )
    }
    if records:
        cols = {}
        for name, model in (("critic", critic), ("value", net)):
            _, cols[name], y, stages, _ = table(*from_records(model, cfg, records))
        report["human records"] = by_stage(y, cols, stages)
    return report


def save_rows(rows, path):
    os.makedirs(path, exist_ok=True)
    idx = len(glob.glob(os.path.join(path, "shard-*.pkl")))
    with open(os.path.join(path, f"shard-{idx:03d}.pkl"), "wb") as f:
        pickle.dump(rows, f, protocol=pickle.HIGHEST_PROTOCOL)


def shard_loaders(path):
    return [
        lambda f=f: pickle.load(open(f, "rb"))
        for f in sorted(glob.glob(os.path.join(path, "shard-*.pkl")))
    ]


def load_rows(path):
    return [x for load_shard in shard_loaders(path) for x in load_shard()]


def main():
    ap = argparse.ArgumentParser()
    sub = ap.add_subparsers(dest="cmd", required=True)
    g = sub.add_parser("gen")
    g.add_argument("checkpoint")
    g.add_argument("out")
    g.add_argument("--games", type=int, default=1000)
    g.add_argument("--shard", type=int, default=500, help="games a shard")
    g.add_argument("--keep", type=float, default=0.1, help="share of the decisions kept")
    g.add_argument("--seed", type=int, default=1)
    g.add_argument("--parallel", type=int, default=256)
    g.add_argument("--critic-obs", type=int, default=0, help="critic obs version override (0: checkpoint's)")
    f = sub.add_parser("fit")
    f.add_argument("checkpoint")
    f.add_argument("train")
    f.add_argument("held")
    f.add_argument("out")
    f.add_argument("--init", choices=("critic", "fresh"), default="critic", help="from the checkpoint's critic, or new")
    f.add_argument("--d", type=int, default=0, help="a fresh network's width (0: the checkpoint's)")
    f.add_argument("--layers", type=int, default=0)
    f.add_argument("--epochs", type=int, default=10)
    f.add_argument("--lr", type=float, default=1e-4)
    f.add_argument("--critic-obs", type=int, default=0, help="critic obs version override (0: checkpoint's)")
    m = sub.add_parser("measure")
    m.add_argument("checkpoint")
    m.add_argument("value")
    m.add_argument("held")
    m.add_argument("--records", default="")
    m.add_argument("--out", default="")
    for p in (g, f, m):
        p.add_argument("--device", default="auto")
    a = ap.parse_args()
    device = device_of(a.device)
    policy, critic, cfg, _ = load(a.checkpoint)
    if critic is None:
        raise SystemExit("the checkpoint has no critic")
    if load_checkpoint(a.checkpoint).get("shaping"):
        raise SystemExit("the checkpoint trained with shaping: its critic does not predict the result")
    if a.cmd == "gen":
        if shard_loaders(a.out):
            raise SystemExit(f"{a.out} already holds shards")
        shard, n = [], 0
        for rows in gen(
            policy, critic, cfg, a.games, a.seed, a.keep, device, a.parallel, critic_obs=a.critic_obs or None
        ):
            shard += rows
            n += 1
            if n % a.shard == 0:
                save_rows(shard, a.out)
                shard = []
                print(json.dumps({"games": n}), flush=True)
        if shard:
            save_rows(shard, a.out)
        print(json.dumps({"games": n, "done": True}), flush=True)
    elif a.cmd == "fit":
        held = load_rows(a.held)
        c_obs = a.critic_obs or cfg.get("critic_obs") or cfg.get("obs", 1)
        if a.init == "critic" and critic.obs == c_obs:
            net = critic
        else:
            schema = json.loads(zvtes_py.schema())
            vm = zvtes_py.vocab_mech(c_obs) if cfg.get("mech") else None
            net = Critic(
                schema,
                d=a.d or cfg.get("d", 96),
                layers=a.layers or cfg.get("layers", 2),
                vocab_mech=vm,
                obs=c_obs,
                gw_weight=cfg.get("gw_weight", Config.gw_weight),
            )
        net = fit(net, shard_loaders(a.train), held, device, a.epochs, a.lr, log=lambda s: print(s, flush=True))
        size = {"d": net.d, "layers": len(net.trunk.layers)}
        gw = cfg.get("gw_weight", Config.gw_weight)
        save_checkpoint(
            a.out,
            {"value": state_dict(net)},
            {"size": size, "vocab": zvtes_py.vocab_keys(), "checkpoint": a.checkpoint, "gw_weight": gw, "obs": net.obs},
        )
    else:
        peek = load_checkpoint(a.value)
        v_obs = peek.get(
            "obs",
            8 if "tok_ptr_a.weight" in peek["value"] else (6 if "seat_ctx.weight" in peek["value"] else 5),
        )
        v_vm = zvtes_py.vocab_mech(v_obs) if "mech_proj.weight" in peek["value"] else None
        net, _ = load_value(a.value, json.loads(zvtes_py.schema()), zvtes_py.vocab_keys(), vocab_mech=v_vm)
        report = {"checkpoint": a.checkpoint, "value": a.value}
        report |= measure(net, critic, cfg, load_rows(a.held), record_paths(a.records), device)
        print(json.dumps(report, indent=1))
        if a.out:
            json.dump(report, open(a.out, "w"), indent=1)


if __name__ == "__main__":
    main()
