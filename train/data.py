"""Human game records, imitation dataset loading, sampling weights, scoring,
and evaluation seating schedules."""

import itertools
import json
import math
from pathlib import Path

import numpy as np
import zvtes_py

from train.batch import C_TOK, decision_row, sidecar_bucket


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


def timed_out(ep):
    """Whether a finished episode ended on the time limit (>1 survivor)."""
    return not ep["truncated"] and len(ep["seats"]) - len(ep["oust_order"]) > 1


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
    keys = [json.dumps(g["spec"], sort_keys=True) for g in parsed]
    by_spec = {}
    for i, key in enumerate(keys):
        by_spec.setdefault(key, []).append(i)
    out = []
    for i, ((p, text), g, key) in enumerate(zip(games, parsed, keys)):
        n = len(g["log"])
        longer = any(
            j != i
            and parsed[j]["log"][:n] == g["log"]
            and (len(parsed[j]["log"]) > n or j < i)
            for j in by_spec[key]
        )
        if not longer:
            out.append((p, text, len(g["spec"]["seats"])))
    return out


DECK_INDEX = None


def deck_index(seat):
    """A replay seat's deck (KRCG id -> count) as a pool deck index, None
    when it is none of them (a human's own list)."""
    global DECK_INDEX
    if DECK_INDEX is None:
        n = len(zvtes_py.deck_names())
        DECK_INDEX = {frozenset(zvtes_py.deck_cards(d)): d for d in range(n)}
    return DECK_INDEX.get(frozenset((int(k), v) for k, v in seat["deck"].items()))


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
    among the options both shown (`shown`) and allowed by
    `zvtes_policy::filter_decision`."""
    for part in games:
        if not any(part in path.name for path, _, _ in replays):
            raise ValueError(f"no replay named like {part!r} to hold out")
    train, held, names, stopped, decks, sources, combat, rare = [], [], [], [], [], [], [], []
    deck_keys, bot_hashes = [], []
    for g, (path, text, _) in enumerate(replays):
        record = json.loads(text)
        winner = human_winner(record)
        if winner is None:
            continue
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
        deck = deck_index(record["spec"]["seats"][winner])
        dkey = frozenset((int(k), v) for k, v in record["spec"]["seats"][winner]["deck"].items())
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
            c_row = (None,) * C_TOK + (
                d["critic_tok_ids"].astype(np.int32),
                d["critic_tok_f"].astype(np.float16),
                d["critic_deck_ids"].astype(np.int32),
                d["critic_deck_f"].astype(np.float16),
                None,
                None,
                None,
                None,
                d["critic_ash_ids"].astype(np.int32),
                d["critic_seat_ctx"].astype(np.float16),
                d["critic_obs_mech"].astype(np.float16),
            )
            buckets[q][pos] = {
                "critic_row": c_row,
                "critic_vps_rel": vps_rel,
                "critic_winner_rel": int(winner_rel),
            }
        for bkt in buckets:
            items.extend(x for x in bkt if x is not None)
    return items
