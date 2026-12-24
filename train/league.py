"""The league (DESIGN §5, P4). Every table is 4 or 5 seats (tournament
tables) with `learner_seats` seats for the learner (`net:0`, 1 by
default; on `partner_rate` of the tables a second one across the table
from the first: 2 seats away, or 3 at 5 seats) and, with `exploiter`, one for the exploiter (`net:EXPLOITER`),
a second trained network that plays only the learner's tables; the other
seats are drawn by prioritized fictitious self-play among the scripted
bots (`bots`), the learner's last `opponents_kept` snapshots
(`net:<iteration>`) and the exploiter's last retired copies
(`net:EXPLOITER + <iteration>`): weight (1 − p)² + 0.02, p
the learner's beat rate against it (pairwise tournament-return margin via
sigmoid, skipping `0-vs-0` ties), within the bots (probability `bot_seats`,
at most `table_bots` a table) or the snapshots.
Beat rates move once per iteration, by `pfsp_rate` toward the
iteration's mean. The random seat retires once the learner beats it over
`retire_random` of the time. The exploiter is retired into the pool and
restarted from the learner's weights once the learner's beat rate against
it falls under `exploiter_beaten`, or after `exploiter_reset` iterations.
With `exploiter_decks`, each exploiter plays one deck, the next of the
list at each restart, and its retired copies keep it (but at a table
begun from a human game, which keeps that game's decks).

With `opponents` (checkpoint paths, comma-separated), every other seat is
one of those frozen networks (`net:FROZEN + k`, by PFSP among them): no
bots, no learner snapshots (owner, 2026-10-03: only good opponents, the
previous bests); with `exploiter`, the exploiter's retired copies too
(what an exploiter found stays at the learner's tables), never in
`candidates`, the evaluation's. They read the encoding they were trained
on (`frozen_versions`).
With `habit_seats`, that share of the frozen seats (never the exploiter's
copies) plays with the punishing habits (`net:k+habits`,
`zvtes_env::habits`: rescues, burns others' Ⓓ-burnable cards, diablerizes,
keeps its last minion home); their beat rates are kept apart."""

import json
import math
from pathlib import Path

import numpy as np
import zvtes_py

from train.model import load_checkpoint, load_state_dict, remap_vocab, save_checkpoint, state_dict

BOTS = ["aggro", "wall", "random"]
TABLES = (4, 5)
# Network ids: 0 the learner, iterations its snapshots, EXPLOITER the live
# exploiter and EXPLOITER + iteration its retired copies.
EXPLOITER = 30_000
EXP = f"net:{EXPLOITER}"
# The frozen opponents: FROZEN + their index in `opponents`.
FROZEN = 20_000


HABITS = "+habits"


FAMILIES = ("precons", "anniversary", "sabbat", "twda")


def deck_list(spec):
    """A deck list (`--decks`, `--opponent-decks`, `--weak-decks`,
    `--exploiter-decks`): deck families (`FAMILIES`) and deck indices,
    comma-separated, as the decks' indices."""
    families, n = dict(zvtes_py.deck_families()), len(zvtes_py.deck_names())
    out = []
    for f in filter(None, (x.strip() for x in spec.split(","))):
        if f.isdigit() and int(f) < n:
            out.append(int(f))
        elif f in FAMILIES:
            out += families[f]
        else:
            raise ValueError(f"decks: {', '.join(FAMILIES)} or deck indices below {n} (got {f!r})")
    return out


def net_id(name):
    """A network seat's id (`net:k`, `net:k+habits`), else None."""
    if not name.startswith("net:"):
        return None
    return int(name[4:].removesuffix(HABITS))


def label(name, frozen=()):
    """A seat name for logs: `exploiter`, `exploiter:<it>`, `net:<it>`, a
    frozen opponent by its run and iteration (`+habits` kept)."""
    k = net_id(name)
    habits = HABITS if name.endswith(HABITS) else ""
    if k is not None and FROZEN <= k < EXPLOITER:
        k -= FROZEN
        return (frozen[k] if k < len(frozen) else f"frozen:{k}") + habits
    if k is not None and k >= EXPLOITER:
        k -= EXPLOITER
        return f"exploiter:{k}" if k else "exploiter"
    return name


class League:
    def __init__(self, cfg, rng, out):
        if not set(cfg.bots.split(",")) <= set(BOTS):
            raise ValueError(f"bots: {', '.join(BOTS)} (got {cfg.bots!r})")
        self.cfg = cfg
        self.rng = rng
        self.dir = Path(out) / "snapshots"
        self.dir.mkdir(parents=True, exist_ok=True)
        self.snapshots = {}  # net id -> frozen model
        self.p = {}  # opponent name -> the learner's beat rate
        self.pending = {}  # opponent name -> this iteration's outcomes
        self.exploiter_since = 0
        # The exploiters restarted so far, and each retired copy's deck.
        self.generation = 0
        self.decks_of = {}
        self.exploiter_decks = deck_list(cfg.exploiter_decks)
        self.frozen = {}  # net id -> frozen opponent (`opponents`)
        self.frozen_labels = []
        self.frozen_versions = {}  # net id -> the encoding it reads
        self.frozen_configs = {}  # net id -> saved config dict
        self._rollout_nets = None

    def load_opponents(self, make, vocab):
        """The `opponents` checkpoints, each into a network `make(config)`
        builds (their sizes may differ), its embeddings remapped to `vocab`."""
        paths = [p.strip() for p in self.cfg.opponents.split(",") if p.strip()]
        for k, path in enumerate(paths):
            saved = load_checkpoint(path)
            ocfg = saved.get("config", {})
            net = make(ocfg)
            old = saved.get("vocab", vocab)
            load_state_dict(net, remap_vocab(saved["model"], old, vocab, state_dict(net)))
            self.frozen[FROZEN + k] = net.eval()
            self.frozen_versions[FROZEN + k] = ocfg.get("obs", 1)
            self.frozen_configs[FROZEN + k] = ocfg
            p = Path(path)
            name = p.parent.name if p.stem in ("model", "best") and p.parent.name else p.stem
            base = f"{name}@{saved.get('iteration', '?')}"
            lbl, suffix = base, 2
            while lbl in self.frozen_labels:
                lbl = f"{base}#{suffix}"
                suffix += 1
            self.frozen_labels.append(lbl)

    def load(self, model, vocab):
        """The snapshots saved by an earlier run, into copies of `model`
        (their embeddings remapped if the vocabulary changed since)."""
        path = self.dir / "vocab.json"
        old = json.loads(path.read_text()) if path.exists() else vocab
        for snap_path in sorted(self.dir.glob("*.safetensors"), key=lambda p: int(p.stem)):
            net = model.clone()
            state = load_checkpoint(snap_path)["model"]
            load_state_dict(net, remap_vocab(state, old, vocab, state_dict(model)))
            self.snapshots[int(snap_path.stem)] = net.eval()
            if old != vocab:
                save_checkpoint(snap_path, {"model": state_dict(net)})
        (self.dir / "vocab.json").write_text(json.dumps(vocab))
        self.trim()

    def add(self, key, model):
        net = model.clone().eval() if hasattr(model, "clone") else model.eval()
        save_checkpoint(self.dir / f"{key}.safetensors", {"model": state_dict(net)})
        self.snapshots[key] = net
        self.trim()

    def learner_snapshots(self):
        return sorted(k for k in self.snapshots if k < EXPLOITER)

    def exploiter_snapshots(self):
        return sorted(k for k in self.snapshots if k > EXPLOITER)

    def ensure(self, key, model):
        """Reload a trimmed snapshot from disk if an in-flight game still
        references it."""
        if key in self.snapshots or key in self.frozen:
            return
        snap_path = self.dir / f"{key}.safetensors"
        if not snap_path.exists():
            return
        net = model.clone()
        load_state_dict(net, load_checkpoint(snap_path)["model"])
        self.snapshots[key] = net.eval()

    def trim(self):
        # Keep snapshots in memory long enough to outlive any `budget`-length
        # game started while the snapshot was an active candidate.
        budget = getattr(self.cfg, "budget", 0)
        steps = max(1, getattr(self.cfg, "steps", 64))
        every = max(1, getattr(self.cfg, "snapshot_every", 10))
        game_snaps = (budget // steps + every - 1) // every if budget else 0
        keep = max(3 * self.cfg.opponents_kept, self.cfg.opponents_kept + game_snaps + 2)
        for k in self.learner_snapshots()[:-keep] + self.exploiter_snapshots()[:-keep]:
            del self.snapshots[k]

    def candidates(self):
        if self.frozen:
            return [f"net:{k}" for k in sorted(self.frozen)]
        n = self.cfg.opponents_kept
        bots = [
            b
            for b in self.cfg.bots.split(",")
            if not (b == "random" and self.p.get(b, 0.5) > self.cfg.retire_random)
        ]
        return (
            bots
            + [f"net:{k}" for k in self.learner_snapshots()[-n:]]
            + [f"net:{k}" for k in self.exploiter_snapshots()[-n:]]
        )

    def opponents(self):
        """The training tables' candidates: `candidates`, and with frozen
        opponents the exploiter's retired copies and (when `hybrid_snapshots`
        is set) the learner's own rolling snapshots."""
        names = self.candidates()
        if self.frozen and getattr(self.cfg, "hybrid_snapshots", False):
            names += [f"net:{k}" for k in self.learner_snapshots()[-self.cfg.opponents_kept :]]
        if self.frozen and self.cfg.exploiter:
            names += [f"net:{k}" for k in self.exploiter_snapshots()[-self.cfg.opponents_kept :]]
        return names

    def deck_of(self, name):
        """The deck an exploiter seat plays (`exploiter_decks`), else None."""
        k = net_id(name)
        if k == EXPLOITER and self.exploiter_decks:
            return self.exploiter_decks[self.generation % len(self.exploiter_decks)]
        return self.decks_of.get(k)

    def _pfsp_w(self, name):
        return (1 - self.p.get(name, 0.5)) ** 2 + 0.02

    def begin_rollout(self, max_opponents):
        """Pin at most `max_opponents` distinct non-bot net candidates via PFSP
        without replacement (`<= 0` or fewer candidates leaves all uncapped)."""
        if not max_opponents or max_opponents <= 0:
            self._rollout_nets = None
            return None
        nets = [n for n in self.opponents() if n not in BOTS]
        if len(nets) <= max_opponents:
            self._rollout_nets = None
            return nets
        h = float(getattr(self.cfg, "habit_seats", 0.0))
        weights = []
        for n in nets:
            if h > 0.0 and net_id(n) in self.frozen:
                weights.append((1.0 - h) * self._pfsp_w(n) + h * self._pfsp_w(n + HABITS))
            else:
                weights.append(self._pfsp_w(n))
        w = np.array(weights, dtype=np.float64)
        pick = self.rng.choice(len(nets), size=max_opponents, replace=False, p=w / w.sum())
        chosen = [nets[int(i)] for i in pick]
        self._rollout_nets = set(chosen)
        return chosen

    def draw(self, bots_ok=True, evaluation=False):
        """An opponent: a bot with probability `bot_seats` (else a
        snapshot, when there is one; always one once `bots_ok` is off),
        then by PFSP within the group (`+habits` frozen seats weighted by
        their own `self.p`); in `evaluation`, among `candidates` and without
        habits."""
        names = self.candidates() if evaluation else self.opponents()
        bots = [n for n in names if n in BOTS]
        nets = [n for n in names if n not in BOTS]
        if not evaluation and self._rollout_nets is not None:
            active = [n for n in nets if n in self._rollout_nets]
            if active:
                nets = active
        if bots and (not nets or (bots_ok and self.rng.random() < self.cfg.bot_seats)):
            w = [self._pfsp_w(n) for n in bots]
            return bots[self.rng.choice(len(bots), p=[x / sum(w) for x in w])]
        h = 0.0 if evaluation else float(self.cfg.habit_seats)
        pool, weights = [], []
        for n in nets:
            if h > 0.0 and net_id(n) in self.frozen:
                if h < 1.0:
                    pool.append(n)
                    weights.append((1.0 - h) * self._pfsp_w(n))
                pool.append(n + HABITS)
                weights.append(h * self._pfsp_w(n + HABITS))
            else:
                pool.append(n)
                weights.append(self._pfsp_w(n))
        total = sum(weights)
        return pool[self.rng.choice(len(pool), p=[x / total for x in weights])]

    def spec(self, n=None, at=None, evaluation=False):
        """A table: `n` seats (4 or 5 drawn when None), the learner at seat
        `at` (drawn when None); in `evaluation`, the others drawn as
        `draw` does there, no partner and no exploiter."""
        n = int(self.rng.choice(TABLES)) if n is None else n
        seats = []
        for _ in range(n):
            bots_ok = sum(x in BOTS for x in seats) < self.cfg.table_bots
            seats.append(self.draw(bots_ok, evaluation))
        order = self.rng.permutation(n)
        if at is not None:
            order = np.concatenate([[at], order[order != at]])
        k = self.cfg.learner_seats
        if not evaluation and self.cfg.partner_rate > 0 and self.rng.random() < self.cfg.partner_rate:
            mate = (order[0] + int(self.rng.choice(range(2, n - 1)))) % n
            order = np.concatenate([[order[0], mate], order[(order != order[0]) & (order != mate)]])
            k = max(k, 2)
        for i in order[:k]:
            seats[i] = "net:0"
        if self.cfg.exploiter and not evaluation:
            seats[order[k]] = EXP
        return {"seats": seats}

    def record(self, ep, vps):
        """Collect the learner's pairwise tournament-return margin outcomes of
        a finished game (skipping truncated games and `0-vs-0` ties)."""
        if ep["truncated"]:
            return
        seats = ep["seats"]
        v = np.asarray(vps, dtype=np.float32)
        best = float(v.max())
        wins = (v == best) & (best >= 2.0) & ((v == best).sum() == 1)
        gw_w = float(getattr(self.cfg, "gw_weight", 5.0))
        ret = (v + gw_w * wins) / 5.0
        for s, me in enumerate(seats):
            if me != "net:0":
                continue
            for o, them in enumerate(seats):
                if them == "net:0":
                    continue
                if ret[s] == 0.0 and ret[o] == 0.0:
                    continue
                outcome = 1.0 / (1.0 + math.exp(-2.0 * float(ret[s] - ret[o])))
                self.pending.setdefault(them, []).append(outcome)

    def step(self):
        """End of an iteration: move each beat rate toward the iteration's
        mean; whether the exploiter is due for a restart."""
        for name, outcomes in self.pending.items():
            p = self.p.get(name, 0.5)
            self.p[name] = p + self.cfg.pfsp_rate * (float(np.mean(outcomes)) - p)
        self.pending = {}
        self.exploiter_since += 1
        return self.cfg.exploiter and (
            self.p.get(EXP, 0.5) < self.cfg.exploiter_beaten
            or self.exploiter_since >= self.cfg.exploiter_reset
        )

    def retire_exploiter(self, iteration, exploiter):
        """The exploiter joins the pool as a frozen copy (its beat rate and
        deck carried over); the live one restarts at ½, on the next deck."""
        name = f"net:{EXPLOITER + iteration}"
        deck = self.deck_of(EXP)
        if deck is not None:
            self.decks_of[EXPLOITER + iteration] = deck
        self.add(EXPLOITER + iteration, exploiter)
        self.p[name] = self.p.pop(EXP, 0.5)
        self.exploiter_since = 0
        self.generation += 1

    def nets(self, learner, exploiter=None):
        nets = {0: learner, **self.snapshots, **self.frozen}
        if exploiter is not None:
            nets[EXPLOITER] = exploiter
        return nets

    def latest(self):
        snaps = self.learner_snapshots()
        return snaps[-1] if snaps else None

    def state(self):
        return {
            "p": self.p,
            "exploiter_since": self.exploiter_since,
            "generation": self.generation,
            "decks_of": self.decks_of,
        }

    def restore(self, state):
        if "p" in state:  # older checkpoints saved the beat rates alone
            self.p, self.exploiter_since = state["p"], state["exploiter_since"]
            self.generation = state.get("generation", 0)
            self.decks_of = {int(k): v for k, v in state.get("decks_of", {}).items()}
        else:
            self.p = state
