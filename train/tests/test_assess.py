"""A game record read back as samples (`zvtes_py.replay_decisions`, the
diagnostic's input): one per recorded decision plus the one the record
ends on, each with its options, its choice and encodings that fit them."""

import base64
import gzip
import json

import numpy as np
import zvtes_py

from train.assess import evaluate
from train.model import Critic, Policy


def spec(seed):
    seats = [
        {
            "name": f"Seat {s}",
            "deck": {str(i): n for i, n in zvtes_py.deck_cards(d)},
            "player": {"type": "human"} if s == 1 else {"type": "bot", "profile": "network"},
        }
        for s, d in enumerate([0, 1, 2, 3])
    ]
    return {"seed": seed, "seats": seats}


def record(spec, log):
    """A record by option indices alone (its keys unknown)."""
    entries = [
        {"type": "decision", "decision": n, "seat": 0, "at": 0, "option": o,
         "choice": {"kind": "unknown"}, "by": "human"}
        for n, o in enumerate(log)
    ]
    return {"protocol": "1.0.0", "engine": "tests", "spec": spec, "started": 0, "entries": entries}


def test_replay_decisions():
    rng = np.random.default_rng(7)
    log = []
    for _ in range(40):
        game = zvtes_py.replay_decisions(json.dumps(record(spec(11), log)), 1)
        decisions = game["decisions"]
        assert [d["decision"] for d in decisions] == list(range(len(log) + 1))
        assert game["humans"] == [1]
        for d, chosen in zip(decisions, log):
            assert d["chosen"] == chosen < len(d["options"]) == len(d["cards"])
            assert d["opt_ids"].shape[0] == len(d["options"])
            assert d["tok_ids"].shape[0] == d["tok_f"].shape[0] > 0
            assert d["critic_tok_ids"].shape[0] >= d["tok_ids"].shape[0]
        pending = decisions[-1]
        assert pending["chosen"] is None
        log.append(int(rng.integers(len(pending["options"]))))
    schema = json.loads(zvtes_py.schema())
    policy, critic = Policy(schema, d=32, layers=1).eval(), Critic(schema, d=32, layers=1).eval()
    probs, values = evaluate(policy, critic, decisions[:-1])
    assert [len(p) for p in probs] == [len(d["options"]) for d in decisions[:-1]]
    assert all(abs(p.sum() - 1) < 1e-4 for p in probs) and len(values) == len(probs)
    # `B3` GRU policy threads per-seat hidden state sequentially in `evaluate`.
    gru_policy = Policy(schema, d=32, layers=1, use_gru=True).eval()
    g_probs, g_values = evaluate(gru_policy, critic, decisions[:-1])
    assert [len(p) for p in g_probs] == [len(d["options"]) for d in decisions[:-1]]
    assert all(abs(p.sum() - 1) < 1e-4 for p in g_probs) and len(g_values) == len(g_probs)


def test_log_refused():
    bad = record(spec(11), [999])
    game = zvtes_py.replay_decisions(json.dumps(bad), 1)
    assert "refused" in game["stopped"], "an impossible option index stops the game"
    assert [d["chosen"] for d in game["decisions"]] == [None] and "over" not in game


def test_pass_imputation_marks_imputed_and_continues():
    """Deleting a recorded optional Pass window from a 2.x record auto-imputes
    `Choice::Pass` with `imputed=True` and `entry=None`, preserving the rest of
    the game."""
    path = "data/records/5a98a36c86873c35.json"
    rec = json.loads(open(path).read())
    ref = zvtes_py.replay_decisions(json.dumps(rec), 3)
    assert "stopped" not in ref and "over" in ref
    pass_idx = next(
        i
        for i, e in enumerate(rec["entries"])
        if e.get("type") == "decision" and e["choice"]["kind"] == "pass" and i > 5
    )
    rec["entries"].pop(pass_idx)
    game = zvtes_py.replay_decisions(json.dumps(rec), 3)
    assert "stopped" not in game and "over" in game
    imputed = [d for d in game["decisions"] if d["imputed"]]
    assert len(imputed) == 1
    assert imputed[0]["entry"] is None
    assert imputed[0]["chosen"] is not None
    assert len(game["decisions"]) == len(ref["decisions"])


def test_checkpoint_resync_recovers_at_turn_t_plus_1():
    """A Turn T divergence recovers at Turn T+1 via `Entry::Checkpoint`
    (base64+gzip JSON deserialized with `#[serde(default)]`) and continues
    emitting encoded decisions without setting `stopped`."""
    s = spec(11)
    # Minimal 4-seat Turn 2 TurnSnapshot (omits most GameState/Seat fields to
    # exercise `#[serde(default)]`).
    seats = []
    copy = 100
    for _ in range(4):
        uncontrolled = [{"card": 0, "copy": copy + i} for i in range(4)]
        copy += 4
        seats.append(
            {
                "pool": 30,
                "uncontrolled": uncontrolled,
                "library": {"cards": [0, 1, 2, 3], "copies": [copy, copy + 1, copy + 2, copy + 3]},
                "hand": {"cards": [0, 1], "copies": [copy + 4, copy + 5]},
            }
        )
        copy += 6
    snap = {
        "turn": 2,
        "decision": 1,
        "next_seat": 1,
        "time_limit": 100,
        "state": {"turn": 1, "active": 0, "seats": seats, "copy_counter": copy},
        "rng": {"Legacy": {"Legacy": 11}},
    }
    blob = base64.b64encode(gzip.compress(json.dumps(snap).encode())).decode()
    rec = {
        "protocol": "2.42.0",
        "engine": "tests",
        "spec": s,
        "started": 0,
        "entries": [
            # Impossible decision on Turn 1 forces divergence.
            {
                "type": "decision",
                "decision": 0,
                "seat": 0,
                "at": 0,
                "option": 999,
                "choice": {"kind": "unknown"},
                "by": "human",
            },
            {"type": "checkpoint", "turn": 2, "decision": 1, "state": blob},
            {
                "type": "decision",
                "decision": 1,
                "seat": 1,
                "at": 0,
                "option": 0,
                "choice": {"kind": "unknown"},
                "by": "human",
            },
            {
                "type": "decision",
                "decision": 2,
                "seat": 1,
                "at": 0,
                "option": 0,
                "choice": {"kind": "unknown"},
                "by": "human",
            },
        ],
    }
    game = zvtes_py.replay_decisions(json.dumps(rec), 1)
    assert "stopped" not in game
    assert len(game["resyncs"]) == 1
    assert game["resyncs"][0]["turn"] == 2 and game["resyncs"][0]["decision"] == 1
    taken = [d for d in game["decisions"] if d["chosen"] is not None]
    assert [d["decision"] for d in taken] == [1, 2]
    assert all(d["turn"] >= 2 and not d["imputed"] for d in taken)
