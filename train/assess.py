"""What a network makes of a human game (DESIGN §11.2, human games as data:
step 1, the diagnostic). The game is a game record (the server's, or the
corpus's: `data/records`); every decision is replayed and encoded as the
network reads it.

`uv run python -m train.assess data/records/<game>.json [runs/<name>/best.safetensors] [--top N]`

- The human's choices the policy found least likely (where its play and a
  human's part), with the option it preferred; agreement by window.
- The bots' sharpest falls in the critic's value (its expected
  (VPs + `gw_weight` × win) / 5 for the deciding seat, at that seat's
  decisions), with what happened in between: where a bot lost the game.
- `*` marks a card no deck of the checkpoint's training pool holds (its
  embedding never trained).
"""

import argparse
import json
from collections import defaultdict

import mlx.core as mx
import numpy as np
import zvtes_py

from train.league import deck_list
from train.model import Critic, Policy, load_checkpoint, load_state_dict, remap_vocab, state_dict
from train.ppo import C_SEAT_CTX, collate, collate_critic, decision_row, forward


def load(path):
    """The checkpoint's policy and critic (None without one), its config,
    and the KRCG ids of its training decks' cards."""
    saved = load_checkpoint(path)
    cfg = saved.get("config", {})
    schema, vocab = json.loads(zvtes_py.schema()), zvtes_py.vocab_keys()
    old = saved.get("vocab", vocab)
    obs = cfg.get("obs", 1)
    c_obs = cfg.get("critic_obs") or obs
    size = dict(d=cfg.get("d", 96), layers=cfg.get("layers", 2))
    use_mech = bool(cfg.get("mech") or "mech_proj.weight" in saved["model"])
    vm = zvtes_py.vocab_mech(obs) if use_mech else None
    mm = zvtes_py.mode_mech() if (use_mech and obs >= 6) else None
    ca = bool(cfg.get("cross_attn") or "opt_q.weight" in saved["model"])
    ug = bool(cfg.get("gru") or "gru.weight_ih" in saved["model"])
    lcap = float(cfg.get("logit_cap", 0.0))
    cgate = bool(cfg.get("combat_gate", False))
    policy = Policy(
        schema, **size, vocab_mech=vm, cross_attn=ca, use_gru=ug, obs=obs, mode_mech=mm,
        logit_cap=lcap, combat_gate=cgate,
    )
    load_state_dict(policy, remap_vocab(saved["model"], old, vocab, state_dict(policy)))
    critic = None
    if "critic" in saved:
        c_use_mech = bool(cfg.get("mech") or "mech_proj.weight" in saved["critic"])
        cvm = zvtes_py.vocab_mech(c_obs) if c_use_mech else None
        critic = Critic(schema, **size, vocab_mech=cvm, obs=c_obs, gw_weight=cfg.get("gw_weight", 5.0))
        load_state_dict(critic, remap_vocab(saved["critic"], old, vocab, state_dict(critic)))
        critic.eval()
    decks = deck_list(cfg.get("decks", "precons"))
    trained = {c for d in decks for c, _ in zvtes_py.deck_cards(d)}
    return policy.eval(), critic, cfg | {"iteration": saved.get("iteration", "?")}, trained


def evaluate(policy, critic, decisions, batch=64):
    """Each decision's option probabilities and the critic's value."""
    rows = [decision_row(d) for d in decisions]
    c_v6 = critic is not None and critic.obs >= 6
    use_critic = critic is not None and (not c_v6 or (bool(rows) and rows[0][C_SEAT_CTX] is not None))
    probs, values = [], []
    if policy.gru is not None:
        h_by_seat = {}
        for d, row in zip(decisions, rows):
            b = collate([row])
            seat = d["seat"]
            h_in = h_by_seat.get(seat, mx.zeros((1, policy.d), dtype=mx.float32))
            logits, v, h_new = forward(policy, b, h=h_in, return_h=True, drop_ids=False)
            h_by_seat[seat] = h_new
            p = mx.softmax(logits, axis=-1)
            if use_critic:
                v = critic.compiled_eval()(*collate_critic([row], v6=c_v6))
            mx.eval(p, v, h_new)
            probs.append(np.asarray(p[0, : int(b["opt_n"][0].item())], dtype=np.float32))
            values.append(float(v[0].item()))
        return probs, values
    for i in range(0, len(rows), batch):
        part = rows[i : i + batch]
        b = collate(part)
        logits, v = forward(policy, b, drop_ids=False)
        p = mx.softmax(logits, axis=-1)
        if use_critic:
            v = critic.compiled_eval()(*collate_critic(part, v6=c_v6))
        mx.eval(p, v)
        p_np = np.asarray(p, dtype=np.float32)
        opt_n = np.asarray(b["opt_n"], dtype=np.int32)
        probs += [p_np[k, : int(opt_n[k])] for k in range(len(part))]
        values += np.asarray(v, dtype=np.float32).tolist()
    return probs, values


def mark(card, trained):
    return "*" if card is not None and card not in trained else ""


def human_report(game, probs, trained, top):
    names = game["names"]
    for seat in game["humans"]:
        mine = [
            (d, p)
            for d, p in zip(game["decisions"], probs)
            if d["seat"] == seat
            and d["chosen"] is not None
            and not d.get("imputed")
            and len(d["options"]) > 1
        ]
        if not mine:
            continue
        agree = [int(np.argmax(p)) == d["chosen"] for d, p in mine]
        nll = -np.mean([np.log(max(p[d["chosen"]], 1e-9)) for d, p in mine])
        print(f"\n== {names[seat]}: {len(mine)} choices with an alternative")
        print(f"the policy's favourite was the human's {np.mean(agree):.0%} of the time;")
        print(f"mean -log p(human's choice) {nll:.2f}")
        by_window = defaultdict(list)
        for (d, _), a in zip(mine, agree):
            by_window[d["window"]].append(a)
        print("\nagreement by window (choices):")
        for w, a in sorted(by_window.items(), key=lambda kv: -len(kv[1])):
            print(f"  {np.mean(a):4.0%}  {len(a):3}  {w}")
        print(f"\nthe {top} human choices the policy found least likely:")
        surprises = sorted(
            (x for x, a in zip(mine, agree) if not a), key=lambda x: x[1][x[0]["chosen"]]
        )
        for d, p in surprises[:top]:
            c, best = d["chosen"], int(np.argmax(p))
            print(f"#{d['decision']} turn {d['turn']}, {d['window']} ({len(p)} options)")
            print(f"    human  {p[c]:5.1%}  {d['options'][c]}{mark(d['cards'][c], trained)}")
            print(f"    policy {p[best]:5.1%}  {d['options'][best]}{mark(d['cards'][best], trained)}")


def bot_report(game, values, top):
    names, decisions = game["names"], game["decisions"]
    bots = [s for s in range(len(names)) if s not in game["humans"]]
    at = defaultdict(list)
    for i, d in enumerate(decisions):
        at[d["seat"]].append(i)
    print("\n== The critic's value per seat (start → lowest → last decision)")
    for s in range(len(names)):
        v = [values[i] for i in at[s]]
        if v:
            print(f"  {names[s]}: {v[0]:+.2f} → {min(v):+.2f} → {v[-1]:+.2f}")
    falls = []
    for s in bots:
        idx = at[s]
        for i, j in zip(idx, idx[1:]):
            falls.append((values[j] - values[i], s, i, j))
    falls.sort()
    print(f"\n== The bots' {top} sharpest falls in value (between two of its decisions)")
    for fall, s, i, j in falls[:top]:
        a, b = decisions[i], decisions[j]
        print(
            f"\n{names[s]}: {values[i]:+.2f} → {values[j]:+.2f} ({fall:+.2f}), "
            f"#{a['decision']} turn {a['turn']} → #{b['decision']} turn {b['turn']}"
        )
        lines = [f"  #{a['decision']} {names[s]} ({a['window']}): {a.get('choice')}"]
        for k in range(i + 1, j + 1):
            d = decisions[k]
            lines += [f"      · {e}" for e in d["before"]]
            if k < j:
                lines.append(f"  #{d['decision']} {names[d['seat']]} ({d['window']}): {d.get('choice')}")
        shown = 30
        print("\n".join(lines[:shown]))
        if len(lines) > shown:
            print(f"  … {len(lines) - shown} more lines")


def main():
    parser = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    parser.add_argument("replay", help="a game record (JSON)")
    parser.add_argument("checkpoint", nargs="?", default="runs/served-p18.safetensors")
    parser.add_argument("--top", type=int, default=15)
    args = parser.parse_args()
    policy, critic, cfg, trained = load(args.checkpoint)
    obs = cfg.get("obs", 1)
    with open(args.replay) as f:
        game = zvtes_py.replay_decisions(f.read(), obs)
    decisions = game["decisions"]
    if decisions and decisions[-1]["chosen"] is None:
        decisions.pop()
    probs, values = evaluate(policy, critic, decisions)
    over = game.get("over", {}).get("vps")
    print(f"{args.replay}: {len(decisions)} decisions, VPs {over or 'unfinished'}")
    if "stopped" in game:
        print(f"replays up to {game['stopped']}")
    print(
        f"{args.checkpoint} (iteration {cfg['iteration']}, "
        f"obs V{obs}, {'critic' if critic is not None else 'no critic: the policy value'})"
    )
    human_report(game, probs, trained, args.top)
    bot_report(game, values, args.top)


if __name__ == "__main__":
    main()
