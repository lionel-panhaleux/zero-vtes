"""Tiny PPO runs end to end, evaluation included, and change the policy:
self-play, and the league (one learner seat, the exploiter, snapshots and
bots at 4- and 5-seat tables)."""

import importlib.util
import json
import pathlib

import mlx.core as mx
import mlx.nn as nn
import numpy as np
import pytest
import zvtes_py
from mlx.utils import tree_flatten

from train.batch import (
    BIAS, DECK_BUCKETS, FIELDS, OPT_BUCKETS, TOK_BUCKETS,
    _eval_chunks, act, batch_of, collate, device_of, forward, rows, shaped, sidecar_bucket,
)
from train.data import (
    HIDDEN, TEST_CLIENTS, deck_index, eval_tables, expand_held_games, games_weight,
    imitation, load_human_critic, load_replays, made, rewards, sampling, selection, start_won,
)
from train.league import EXP, EXPLOITER, FROZEN, League, deck_list
from train.model import (
    Critic, Policy, distributional_loss, hl_gauss_targets, load_checkpoint,
    load_state_dict, remap_vocab, save_checkpoint, state_dict,
)
from train.ppo import Config, Learner, Trainer, end, step


WON_WHOLE = (
    "data/records/zero-vtes-replay-2026-10-05T21-14-26-429Z.json",
    "data/records/zero-vtes-replay-2026-10-05T06-24-53-391Z.json",
)

FAST = dict(
    games=4, steps=16, iterations=1, epochs=1, minibatch=32, d=8, layers=1,
    eval_every=1, eval_games=1, best_seeds=1, budget=40, device="cpu",
)


def snapshot_params(model):
    return {k: np.array(v, copy=True) for k, v in state_dict(model).items()}


def params_changed(before, model):
    after = state_dict(model)
    return any(not np.array_equal(before[k], np.asarray(after[k])) for k in before)


def params_equal(a, b):
    return a.keys() == b.keys() and all(np.array_equal(np.asarray(a[k]), np.asarray(b[k])) for k in a)


@pytest.fixture(scope="module")
def ckpts(tmp_path_factory):
    """Reusable tiny checkpoints (no rollout/eval) for resume and frozen-opponent tests."""
    root = tmp_path_factory.mktemp("ckpts")
    out = {}
    for name, extra in (
        ("v7_plain", dict(obs=7, mech=False, cross_attn=False, decks="3,7,8,9")),
        ("v7_mech", dict(obs=7, mech=True, cross_attn=False, decks="3,7,8,9")),
        ("v7", dict(obs=7, mech=True, cross_attn=True, decks="3,7,8,9")),
        ("v8", dict(obs=8, mech=True, cross_attn=True, decks="3,7,8,9")),
    ):
        d = root / name
        t = Trainer(Config(**FAST, out=str(d), critic_warmup=0, **extra))
        t.checkpoint(1)
        out[name] = str(d / "model.safetensors")
    return out


@pytest.fixture(scope="module")
def won_whole_imitation():
    replays = load_replays(",".join(WON_WHOLE))
    return replays, imitation(replays, 8, 0)


@pytest.fixture(scope="module")
def won_whole_replays():
    return tuple(zvtes_py.replay_decisions(open(p).read(), 8)["decisions"] for p in WON_WHOLE)


def test_one_iteration(tmp_path):
    cfg = Config(**FAST, out=str(tmp_path), critic_warmup=0)
    trainer = Trainer(cfg)
    before = snapshot_params(trainer.model)
    trainer.run()
    assert (tmp_path / "model.safetensors").exists() and (tmp_path / "best.safetensors").exists()
    assert float(trainer.learner.opt.learning_rate.item()) == pytest.approx(cfg.lr), "one iteration: no taper yet"
    saved = load_checkpoint(tmp_path / "model.safetensors")
    assert "critic" in saved and "bots_mean" in open(tmp_path / "metrics.jsonl").read()
    assert params_changed(before, trainer.model)


def test_league_iterations(tmp_path):
    cfg = Config(
        **{**FAST, "iterations": 2, "eval_every": 2}, out=str(tmp_path),
        league=True, snapshot_every=1, exploiter=True,
    )
    trainer = Trainer(cfg)
    before = snapshot_params(trainer.exploiter.model)
    trainer.run()
    assert trainer.league.learner_snapshots() == [1, 2]
    assert (tmp_path / "snapshots" / "1.safetensors").exists()
    assert params_changed(before, trainer.exploiter.model), "the exploiter trains"
    names = trainer.league.candidates()
    assert "aggro" in names and "net:2" in names
    for _ in range(20):
        seats = trainer.league.spec()["seats"]
        assert len(seats) in (4, 5)
        assert seats.count("net:0") == 1 and seats.count(EXP) == 1
    resumed = Trainer(Config(**{**vars(cfg), "iterations": 3, "resume": str(tmp_path / "model.safetensors")}))
    assert resumed.start == 3 and resumed.league.p == trainer.league.p


def test_beat_rates_move_once_per_iteration(tmp_path):
    cfg = Config(pfsp_rate=0.1, exploiter=True, exploiter_reset=100)
    league = League(cfg, np.random.default_rng(0), tmp_path)
    ep = {"truncated": False, "seats": ["net:0", "random", EXP, "aggro"]}
    for _ in range(30):
        league.record(ep, [3, 0, 2, 0])
    assert not league.step()
    # Tournament-return margin (`3+5=8` vs `2` vs `0`): `random`/`aggro` move
    # further than `EXP`, all strictly above 0.5.
    want_zero = 0.5 + 0.1 * (1.0 / (1.0 + np.exp(-2.0 * 1.6)) - 0.5)
    want_two = 0.5 + 0.1 * (1.0 / (1.0 + np.exp(-2.0 * 1.2)) - 0.5)
    assert league.p["random"] == pytest.approx(want_zero, abs=1e-6)
    assert league.p["aggro"] == pytest.approx(want_zero, abs=1e-6)
    assert league.p[EXP] == pytest.approx(want_two, abs=1e-6)
    assert league.p["random"] > league.p[EXP] > 0.5
    league.p["random"] = 0.9
    assert "random" not in league.candidates(), "retired over retire_random"
    league.p[EXP] = 0.2
    assert league.step(), "an exploiter that beats the learner is retired"
    league.retire_exploiter(7, nn.Linear(1, 1))
    assert f"net:{EXPLOITER + 7}" in league.candidates()
    assert league.p[f"net:{EXPLOITER + 7}"] == 0.2 and EXP not in league.p


def test_embeddings_follow_their_keys():
    types = mx.array([[0.0], [5.0]])
    old = {
        "vocab.weight": mx.array([[0.0], [1.0], [2.0]]),
        "token_type.weight": types,
        "opt_kind.weight": mx.array([[0.0], [7.0]]),
        "other": mx.ones((1,)),
    }
    fresh = {
        "vocab.weight": mx.full((4, 1), -1.0),
        "token_type.weight": mx.full((3, 1), -1.0),
        "opt_kind.weight": mx.full((4, 1), -1.0),
        "other": mx.zeros((1,)),
    }
    out = remap_vocab(old, ["none", "crypt:1", "library:9"], ["none", "crypt:1", "crypt:5", "library:9"], fresh)
    assert out["vocab.weight"].squeeze(1).tolist() == [0.0, 1.0, -1.0, 2.0]
    assert out["token_type.weight"].squeeze(1).tolist() == [0.0, 5.0, 0.0], "a new token type starts at zero"
    assert out["opt_kind.weight"].squeeze(1).tolist() == [0.0, 7.0, 0.0, 0.0], "so do new choice kinds"
    assert np.array_equal(np.asarray(out["other"]), np.asarray(old["other"]))
    same = remap_vocab(old, ["none"], ["none"], fresh)
    assert same["token_type.weight"].shape[0] == 3 and np.array_equal(np.asarray(same["vocab.weight"]), np.asarray(old["vocab.weight"]))
    assert same["opt_kind.weight"].shape[0] == 4


def test_evaluation_seats_every_opponent_order():
    tables = eval_tables(["aggro", "wall", "aggro"], 12)
    across = set()
    for seats in tables:
        me = seats.index("net:0")
        across.add(seats[(me + 2) % 4])
    assert across == {"aggro", "wall"}, "the wall is not always across the table"
    assert sorted(t.index("net:0") for t in tables) == [0, 0, 0, 1, 1, 1, 2, 2, 2, 3, 3, 3]


def test_entropy_coefficient_tracks_its_target(tmp_path):
    cfg = Config(
        **{**FAST, "iterations": 2, "eval_every": 10}, out=str(tmp_path),
        entropy_target=10.0, entropy_step=2.0, critic_warmup=0,
    )
    trainer = Trainer(cfg)
    trainer.run()
    assert abs(trainer.entropy_coef - cfg.entropy_coef * 4) < 1e-9


def test_the_critic_reads_every_hand_and_trains(tmp_path):
    cfg = Config(**{**FAST, "eval_every": 10}, out=str(tmp_path))
    trainer = Trainer(cfg)
    obs = trainer.pool.observe()
    assert (obs["critic_tok_n"] >= obs["tok_n"]).all()
    assert (obs["critic_tok_n"] > obs["tok_n"]).any(), "other hands"
    policy = state_dict(trainer.model)
    for k, v in state_dict(trainer.critic).items():
        if k in policy:
            assert np.array_equal(np.asarray(v), np.asarray(policy[k])), k
    before = snapshot_params(trainer.critic)
    policy_before = snapshot_params(trainer.model)
    trainer.run()
    assert params_changed(before, trainer.critic)
    assert not params_changed(policy_before, trainer.model)


def test_opponent_seats_are_mostly_bots(tmp_path):
    cfg = Config(bot_seats=0.6)
    league = League(cfg, np.random.default_rng(0), tmp_path)
    league.snapshots = {5: None, 6: None}
    draws = [league.draw() for _ in range(2000)]
    share = sum(d in ("aggro", "wall", "random") for d in draws) / len(draws)
    assert 0.55 < share < 0.65


def test_frozen_opponents(tmp_path, ckpts):
    cfg = Config(
        **{**FAST, "iterations": 3, "eval_every": 2}, out=str(tmp_path / "new"), league=True, bots_every=2,
        mech=True, cross_attn=True, opponents=ckpts["v7"], resume=ckpts["v7"],
    )
    trainer = Trainer(cfg)
    assert trainer.net_obs == [(FROZEN, 7)] and trainer.warmup == cfg.critic_warmup, "a new obs version"
    assert trainer.league.candidates() == [f"net:{FROZEN}"]
    for _ in range(20):
        seats = trainer.league.spec()["seats"]
        assert len(seats) in (4, 5) and seats.count("net:0") == 1
        assert set(seats) == {"net:0", f"net:{FROZEN}"}
    trainer.run()
    rows = [json.loads(line) for line in open(tmp_path / "new" / "metrics.jsonl").read().splitlines()]
    assert [r["iteration"] for r in rows if "vs_bots4" in r] == [2, 3]
    row = rows[-1]
    assert "vs_frozen4" in row and "vs_frozen5" in row and "frozen_mean" in row
    assert "vs_random" not in row and not trainer.league.learner_snapshots()
    assert set(row["pfsp"]) <= {"v7@1"}
    assert trainer.league.frozen_labels == ["v7@1"]


def test_a_v8_learner_from_a_v7_checkpoint(tmp_path, ckpts):
    cfg = Config(
        **{**FAST, "iterations": 2}, obs=8, out=str(tmp_path / "new"), league=True,
        mech=True, cross_attn=True, opponents=ckpts["v7"], resume=ckpts["v7"], learner_seats=2, critic_warmup=1,
    )
    trainer = Trainer(cfg)
    assert trainer.net_obs == [(FROZEN, 7)] and trainer.warmup == 1
    assert all(trainer.league.spec()["seats"].count("net:0") == 2 for _ in range(20))
    trainer.cfg.partner_rate = 1.0
    for n in (4, 5) * 10:
        seats = trainer.league.spec(n)["seats"]
        a, b = [i for i, s in enumerate(seats) if s == "net:0"]
        assert (b - a) % n in range(2, n - 1)
    trainer.cfg.partner_rate = 0.0
    trainer.run()
    rows = [json.loads(line) for line in open(tmp_path / "new" / "metrics.jsonl").read().splitlines()]
    assert rows[-1]["iteration"] == 2 and "vs_frozen4" in rows[-1]


def test_habit_seats_and_starts(tmp_path, ckpts):
    with pytest.raises(ValueError):
        Trainer(Config(**FAST, out=str(tmp_path / "bad"), habit_seats=0.5))
    cfg = Config(
        **FAST, out=str(tmp_path / "new"), league=True,
        opponents=ckpts["v8"], habit_seats=0.5,
        starts="data/records/zero-vtes-replay-2026-10-04T12-09-51-567Z.json", start_tables=0.5,
    )
    trainer = Trainer(cfg)
    specs = [trainer.spec() for _ in range(60)]
    seats = {s for spec in specs for s in spec["seats"]}
    assert seats == {"net:0", f"net:{FROZEN}", f"net:{FROZEN}+habits"}
    assert any("start" in spec for spec in specs) and any("start" not in spec for spec in specs)
    assert all(len(spec["seats"]) == 4 for spec in specs if "start" in spec)
    trainer.run()
    row = json.loads(open(tmp_path / "new" / "metrics.jsonl").read().splitlines()[-1])
    assert "vs_habits4" in row and "vs_habits5" in row
    assert set(row["habits"]) == {"rescue", "burn", "diablerie", "keep", "reaction"}
    assert "starts" in row
    assert set(row["pfsp"]) <= {"v8@1", "v8@1+habits"}


def test_starts_from_the_human_wins_in_the_winners_seat(tmp_path, ckpts):
    a, b, c, d = (json.loads(open(f"data/records/zero-vtes-replay-{t}.json").read()) for t in (
        "2026-10-04T12-09-51-567Z", "2026-10-04T19-47-18-904Z", "2026-10-05T06-24-53-391Z",
        "2026-10-05T21-14-26-429Z"))
    human = [i for i, s in enumerate(b["spec"]["seats"]) if s["player"]["type"] == "human"][0]
    bot = (human + 1) % len(b["spec"]["seats"])
    harvest = tmp_path / "harvest"
    harvest.mkdir()
    lost = {**b, "result": {**b["result"], "winner": bot}}
    for name, game in (("won", a), ("lost", lost), ("held-a", c), ("held-b", d)):
        (harvest / f"{name}.json").write_text(json.dumps(game))
    small = dict(**{**FAST, "games": 4, "steps": 32, "budget": 60, "seed": 1})
    run = dict(league=True, opponents=ckpts["v8"], starts=str(harvest),
               start_tables=1.0, bc_held_games="held")
    plain = Trainer(Config(**small, out=str(tmp_path / "plain"), **run))
    assert [p.name for p, _, _ in plain.starts] == ["lost.json", "won.json"], "a held-out game is no start"
    cfg = Config(**small, out=str(tmp_path / "new"), **run, start_winner=True, held_games=2, keep_evals=True, bots_every=0)
    trainer = Trainer(cfg)
    assert [p.name for p, _, _ in trainer.starts] == ["won.json"]
    winners = [c["result"]["winner"], d["result"]["winner"]]
    assert [(r[0].name, w) for r, w in trainer.held_starts] == list(zip(["held-a.json", "held-b.json"], winners))
    for spec in (trainer.spec() for _ in range(8)):
        assert spec["start"] == 0 and spec["seats"][a["result"]["winner"]] == "net:0"
        assert spec["seats"].count("net:0") == 1
    for g, table in enumerate(trainer.held_tables(2)):
        assert table["start"] == g % 2 and table["seats"][winners[g % 2]] == "net:0"
        assert table["seats"].count("net:0") == 1
    trainer.run()
    row = json.loads(open(tmp_path / "new" / "metrics.jsonl").read().splitlines()[-1])
    assert row["vs_held"].keys() == {"vps", "gw", "vps_2se", "gw_2se", "turns", "timeouts", "truncated", "by_start"}
    assert {k: v[1] for k, v in row["vs_held"]["by_start"].items()} == {"0": 1, "1": 1}
    assert 0 < row["start_won"] <= row["starts"]
    assert (tmp_path / "new" / "it-1.safetensors").exists()
    for bad in (dict(league=True, opponents=run["opponents"]), dict(starts=str(harvest), bc_held_games="held")):
        with pytest.raises(ValueError):
            Trainer(Config(**small, out=str(tmp_path / "bad"), held_games=2, **bad))


def test_start_won_is_the_learners_win():
    ep = {"start": (0, 10), "seats": [f"net:{FROZEN}", "net:0", f"net:{FROZEN}", f"net:{FROZEN}"], "half_vps": [0, 6, 2, 0]}
    assert start_won(ep)
    assert not start_won({**ep, "half_vps": [6, 0, 2, 0]}), "another seat's"
    assert not start_won({k: v for k, v in ep.items() if k != "start"}), "a game from the deal"


NEAR_ZERO = 1e-8


def served_trainers(tmp_path, old, t, steps=8, budget=60, **extra):
    small = dict(**{**FAST, "steps": steps, "budget": budget, **extra})
    out = []
    for k in (1, 2):
        trainer = Trainer(Config(**small, out=str(tmp_path / f"new{t}{k}"), league=True, served_temperature=t,
                                 opponents=old))
        trainer.rng = np.random.default_rng(k)
        out.append(trainer)
    return out


def test_the_served_temperature_in_rollouts(tmp_path, ckpts):
    def after(t, certain=True):
        out = []
        for trainer in served_trainers(tmp_path, ckpts["v8"], t, steps=8):
            if certain:
                sd = state_dict(trainer.model)
                sd["score.2.weight"] = sd["score.2.weight"] * (1.0 / NEAR_ZERO)
                load_state_dict(trainer.model, sd)
            trainer.rollout()
            out.append(trainer.pool.observe()["tok_ids"])
        return out

    assert np.array_equal(*after(NEAR_ZERO))
    assert not np.array_equal(*after(1.0))
    assert not np.array_equal(*after(NEAR_ZERO, certain=False))


def test_the_served_temperature_in_evaluation(tmp_path, ckpts):
    def results(t):
        trainer = served_trainers(tmp_path, ckpts["v8"], t, budget=1200, decks="3")[0]
        tables = [{"seats": seats} for seats in eval_tables([f"net:{FROZEN}"] * 3, 2)]
        return [json.dumps(trainer.played(trainer.eval_pool(tables, 0), 2, seed)) for seed in (1, 2, 3, 4)]

    assert len(set(results(NEAR_ZERO))) == 1
    assert len(set(results(1.0))) > 1


def test_the_served_temperature(tmp_path, ckpts):
    trainer = Trainer(Config(**{**FAST, "games": 8}, out=str(tmp_path / "new"), league=True, served_temperature=0.5,
                             opponents=ckpts["v8"]))
    assert trainer.temperatures(False) == {FROZEN: 0.5}
    assert trainer.temperatures(True) == {0: 0.5, FROZEN: 0.5}
    assert Trainer(Config(**FAST, out=str(tmp_path / "t1"))).temperatures(True) is None
    model, obs = trainer.model, trainer.pool.observe()
    # Scale the untrained output head so initial logit gaps clear 0.01 noise.
    model.score[-1].weight = model.score[-1].weight * 5.0
    obs["agent"] = np.zeros_like(obs["agent"])
    keys = (*FIELDS, "tok_n", "opt_n", "deck_n", "ash_ids", "ash_n", "seat_ctx", "obs_mech")
    batch = batch_of(shaped({k: obs[k] for k in keys}, np.arange(len(obs["tok_n"]))))
    logits = forward(model, batch, drop_ids=False)[0][: len(obs["tok_n"]), : obs["opt_ids"].shape[1]]
    mx.eval(logits)
    logits_np = np.asarray(logits, dtype=np.float32)
    best, lp_best, _ = act({0: model}, obs, np.random.default_rng(1), {0: 1e-4})
    top2 = np.sort(logits_np, axis=1)[:, -2:]
    clear = (top2[:, 1] - top2[:, 0]) > 0.01
    assert clear.mean() > 0.5, "most rows have a clear favourite"
    assert (best[clear] == logits_np.argmax(1)[clear]).all() and np.allclose(lp_best[clear], 0, atol=1e-6)
    _, lp, _ = act({0: model}, obs, np.random.default_rng(1))
    assert (lp < -1e-3).any(), "at 1 the same options are sampled from their distribution"


def test_imitation_holds_out_named_games(won_whole_imitation):
    replays, (all_rows, _, _, _, _, sources, _) = won_whole_imitation
    train, held, names, _, _, _, _ = imitation(replays, 8, 8, ["2026-10-05T06-24"])
    assert names == ["zero-vtes-replay-2026-10-05T06-24-53-391Z.json"]
    assert train and held
    a_name = pathlib.Path(WON_WHOLE[0]).name
    assert len(train) == sum(1 for s in sources if s == a_name)
    assert len(train) + len(held) == len(all_rows)
    with pytest.raises(ValueError, match="no replay"):
        imitation(replays, 8, 8, ["1999-01-01"])


def test_imitation_leaves_out_a_game_read_partway(tmp_path):
    path = "data/records/zero-vtes-replay-2026-10-04T12-09-51-567Z.json"
    game = json.loads(open(path).read())
    entries = made(game)
    entries[len(entries) // 2]["seat"] = (entries[len(entries) // 2]["seat"] + 1) % 4
    cut = tmp_path / "cut.json"
    cut.write_text(json.dumps(game))
    assert "stopped" in zvtes_py.replay_decisions(cut.read_text(), 8)
    replays = load_replays(path) + load_replays(str(cut))
    whole, _, _, none, _, _, _ = imitation(replays[:1], 8, 0)
    train, held, names, stopped, _, _, _ = imitation(replays, 8, 0, ["cut"])
    assert none == [] and stopped == ["cut.json"]
    assert len(train) == len(whole) and held == [] and names == []
    train, _, _, stopped, _, _, _ = imitation(replays, 8, 0)
    assert stopped == ["cut.json"] and len(train) == len(whole)


def test_imitation_excludes_imputed_passes_and_keeps_downstream_choices(tmp_path):
    path = "data/records/5a98a36c86873c35.json"
    rec = json.loads(open(path).read())
    human = next(s for s, seat in enumerate(rec["spec"]["seats"]) if seat["player"]["type"] == "human")
    # End at turn 10 before decision 562's Great Symposium rules stop while
    # keeping protocol 2.10.0 window+digest entries for pass imputation.
    rec["spec"]["time_limit"] = 10
    rec["result"] = {
        "vp_halves": [6 if s == human else 0 for s in range(len(rec["spec"]["seats"]))],
        "winner": human,
        "reason": {"type": "last_standing"},
        "turns": 10,
    }
    base_imputed = {
        d["decision"]
        for d in zvtes_py.replay_decisions(json.dumps(rec), 8)["decisions"]
        if d["imputed"]
    }
    target = next(
        i for i, e in enumerate(rec["entries"])
        if e.get("type") == "decision"
        and e["seat"] == human
        and e["choice"]["kind"] == "pass"
        and not e.get("shown")
        and e["decision"] > 40
    )
    rec["entries"].pop(target)
    edited_text = json.dumps(rec)
    ed = zvtes_py.replay_decisions(edited_text, 8)
    assert "stopped" not in ed and "over" in ed
    imputed = [d for d in ed["decisions"] if d["imputed"]]
    added = [d for d in imputed if d["decision"] not in base_imputed]
    assert len(imputed) == len(base_imputed) + 1
    assert all(d["entry"] is None and d["chosen"] is not None for d in imputed)
    assert len(added) == 1 and added[0]["seat"] == human and len(added[0]["options"]) > 1
    expected_bc = sum(
        1 for d in ed["decisions"]
        if d["chosen"] is not None and not d["imputed"] and d["seat"] == human and len(d["options"]) > 1
    )
    assert expected_bc > 0
    edited = tmp_path / "imputed.json"
    edited.write_text(edited_text)
    rows, _, _, stopped, _, _, _ = imitation(load_replays(str(edited)), 8, 0)
    assert stopped == []
    assert len(rows) == expected_bc


def test_imitation_keeps_the_winners_shown_choices(tmp_path, won_whole_imitation, won_whole_replays):
    path = WON_WHOLE[0]
    game = json.loads(open(path).read())
    human = game["result"]["winner"]
    assert human not in {b["seat"] for b in game["bots"]}
    assert won_whole_imitation[1][0]
    for name, result in (
        ("lost", {**game["result"], "winner": (human + 1) % 4}),
        ("unfinished", None),
        ("abandoned", {**game["result"], "reason": {"type": "abandoned", "seat": (human + 1) % 4}}),
    ):
        p = tmp_path / f"{name}.json"
        p.write_text(json.dumps({**game, "result": result}))
        assert imitation(load_replays(str(p)), 8, 0)[0] == [], name
    base_rows = imitation(load_replays(path), 8, 0)[0]
    base_biased = sum(1 for r, _ in base_rows if (r[BIAS] < 0).any())
    told = [d for d in won_whole_replays[0] if d["chosen"] is not None]
    entries = made(game)
    k = max(
        i for i, d in enumerate(told)
        if d["seat"] == human and len(d["options"]) >= 3
        and entries.index(game["entries"][d["entry"]]) != i
    )
    d = told[k]
    entry = game["entries"][d["entry"]]
    n, chosen = len(d["options"]), d["chosen"]
    entry["shown"] = [i for i in range(n) if i != (chosen + 1) % n]
    hid = tmp_path / "hid.json"
    hid.write_text(json.dumps(game))
    biased = [(r, c) for r, c in imitation(load_replays(str(hid)), 8, 0)[0] if (r[BIAS] < 0).any()]
    assert len(biased) == base_biased + 1
    row, got_chosen = next(
        (r, c) for r, c in biased
        if r[0].shape == told[k]["tok_ids"].shape
        and (r[0] == told[k]["tok_ids"]).all()
        and (r[2] == told[k]["opt_ids"]).all()
    )
    assert got_chosen == chosen
    assert (row[BIAS] == 0).sum() == n - 1 and row[BIAS][(chosen + 1) % n] == HIDDEN
    other_k = next(
        i for i, td in enumerate(told)
        if i != k and td["seat"] == human and len(td["options"]) >= 3
    )
    od = told[other_k]
    other_entry = game["entries"][od["entry"]]
    entry["shown"] = [(chosen + 1) % n]
    other_entry["shown"] = [od["chosen"], len(od["options"])]
    hid.write_text(json.dumps(game))
    assert sum(1 for r, _ in imitation(load_replays(str(hid)), 8, 0)[0] if (r[BIAS] < 0).any()) == base_biased
    other_entry.pop("shown")
    entry["shown"] = [i for i in range(n) if i != (chosen + 1) % n]
    at = game["entries"].index(entry)
    redo = {k: v for k, v in entry.items() if k != "shown"}
    game["entries"][at + 1 : at + 1] = [{"type": "undo", "seat": human, "at": entry["at"], "to": entry["decision"]}, redo]
    hid.write_text(json.dumps(game))
    assert [e["option"] for e in made(game)] == [e["option"] for e in entries]
    assert sum(1 for r, _ in imitation(load_replays(str(hid)), 8, 0)[0] if (r[BIAS] < 0).any()) == base_biased
    trainer = Trainer(Config(games=2, steps=4, d=16, layers=1, device="cpu", out=str(tmp_path / "t")))
    alone = row[:BIAS] + (np.where(np.arange(n) == chosen, 0, HIDDEN).astype(np.float32),) + row[BIAS + 1 :]
    nll, acc = trainer.imitation_loss(trainer.learner.model, [(alone, chosen)])
    assert float(nll.item()) < 1e-4 and acc == 1.0


def test_imitation_every_kth_minibatch(tmp_path):
    record = "data/records/zero-vtes-replay-2026-10-04T12-09-51-567Z.json"
    small = dict(
        games=4, steps=24, iterations=1, epochs=2, minibatch=16, d=8, layers=1, device="cpu",
        eval_every=0, bc=record, bc_coef=0.1, bc_batch=8, critic_warmup=0,
    )
    seen = {}
    for k in (1, 3):
        trainer = Trainer(Config(**small, bc_every=k, out=str(tmp_path / f"k{k}")))
        calls, real = [], trainer._bc_step_grads

        def counted(learner, pairs, scale, real=real, calls=calls):
            calls.append((len(pairs), scale))
            return real(learner, pairs, scale)

        trainer._bc_step_grads = counted
        samples, _ = trainer.rollout()
        trainer.update(trainer.learner, samples[0])
        steps = small["epochs"] * len(list(trainer.minibatches(samples[0])))
        assert all(scale == pytest.approx(k * small["bc_coef"]) for _, scale in calls)
        seen[k] = (len(calls), steps)
    assert seen[1][0] == seen[1][1] and seen[1][1] > 3
    assert seen[3][0] == -(-seen[3][1] // 3)
    with pytest.raises(ValueError, match="bc-every"):
        Trainer(Config(**small, bc_every=0, out=str(tmp_path / "zero")))


def test_imitation_and_weak_decks(tmp_path, ckpts):
    start = "data/records/zero-vtes-replay-2026-10-10T15-16-15-595Z.json"
    game = json.loads(open(start).read())
    early = {**game, "entries": game["entries"][:100], "result": None}
    twice = [tmp_path / "a.json", tmp_path / "b.json"]
    twice[0].write_text(json.dumps(early))
    twice[1].write_text(json.dumps(game))
    assert [p.name for p, _, _ in load_replays(",".join(map(str, twice)))] == ["b.json"]
    cfg = Config(
        **FAST, out=str(tmp_path / "new"), league=True, opponents=ckpts["v8"],
        bc=",".join([start, WON_WHOLE[0]]),
        bc_coef=0.1, bc_holdout=2, bc_batch=32,
        weak_decks="28,0", weak_rate=0.5, starts=start, start_tables=0.3, bots_every=0, critic_warmup=0,
        bc_weak_weight=3.0,
    )
    trainer = Trainer(cfg)
    assert trainer.bc and trainer.bc_held
    assert trainer.bc_p is not None and len(trainer.bc_p) == len(trainer.bc)
    specs = [trainer.spec() for _ in range(80)]
    for spec in specs:
        if "start" in spec:
            assert spec["seats"].index("net:0") == 1
        elif "decks" in spec:
            assert spec["decks"][spec["seats"].index("net:0")] in (28, 0)
            assert sum(d is not None for d in spec["decks"]) == 1
    assert any("decks" in s for s in specs) and any("decks" not in s and "start" not in s for s in specs)
    trainer.run()
    row = json.loads(open(tmp_path / "new" / "metrics.jsonl").read().splitlines()[-1])
    assert {"bc_nll", "bc_val_nll", "bc_val_acc", "bc_fit_nll"} <= set(row)
    assert "vs_bots4" not in row, "bots_every 0: no bots once frozen opponents select"


def test_imitation_sampling_weights(tmp_path, won_whole_imitation, won_whole_replays):
    a, b = WON_WHOLE
    replays, (train, _, _, _, decks, sources, combat) = won_whole_imitation
    assert len(decks) == len(sources) == len(combat) == len(train)
    assert set(sources) == {pathlib.Path(a).name, pathlib.Path(b).name}
    assert any(combat) and not all(combat)
    first = [deck_index(json.loads(t)["spec"]["seats"][json.loads(t)["result"]["winner"]]) for _, t, _ in replays]
    assert set(decks) == set(first)

    weak = [first[0]]
    assert sampling(decks, weak, 1.0, sources, {}, combat, 1.0) is None
    pw = sampling(decks, weak, 4.0, sources, {}, combat, 1.0)
    assert pw.sum() == pytest.approx(1.0)
    on, off = [x for x, d in zip(pw, decks) if d in weak], [x for x, d in zip(pw, decks) if d not in weak]
    assert on and off and min(on) == pytest.approx(4 * max(off))

    assert games_weight("zero-vtes-replay=3") == {"zero-vtes-replay": 3.0}
    owner = games_weight("2026-10-05T21-14-26=3")
    pg = sampling(decks, [], 1.0, sources, owner, combat, 1.0)
    mine = [x for x, s in zip(pg, sources) if "2026-10-05T21-14-26" in s]
    other = [x for x, s in zip(pg, sources) if "2026-10-05T21-14-26" not in s]
    assert mine and other and min(mine) == pytest.approx(3 * max(other))
    weak_b = [decks[sources.index(pathlib.Path(b).name)]]
    both_gw = sampling(decks, weak_b, 2.0, sources, owner, combat, 1.0)
    assert max(both_gw) / min(both_gw) == pytest.approx(3 / 2), "each its own weight, multiplied"
    for bad in ("zero-vtes-replay", "x=0", "=2", "x=nan", "x=inf", "x=-1"):
        with pytest.raises(ValueError):
            games_weight(bad)

    taken = [d for d in won_whole_replays[1] if d["chosen"] is not None]
    assert all(d["combat"] for d in taken if d["choice"].startswith("Block with"))
    rushes = [d for d in taken if d["combat"] and not d["choice"].startswith("Block with")]
    assert rushes and all(d["window"] == "minion_phase" for d in rushes)
    assert any(not d["combat"] and d["window"] == "minion_phase" for d in taken)
    pc = sampling(decks, [], 1.0, sources, {}, combat, 3.0)
    con, coff = [x for x, c in zip(pc, combat) if c], [x for x, c in zip(pc, combat) if not c]
    assert min(con) == pytest.approx(3 * max(coff))
    both_cw = sampling(decks, weak_b, 2.0, sources, {}, combat, 3.0)
    assert max(both_cw) / min(both_cw) == pytest.approx(6), "each its own weight, multiplied"

    small = dict(games=4, steps=4, d=16, layers=1, device="cpu", bc=",".join([a, b]), bc_coef=0.1, bc_holdout=0)
    trainer = Trainer(Config(
        **small, out=str(tmp_path / "t"), bc_games_weight="2026-10-05T21-14-26=3", bc_combat_weight=3.0,
    ))
    want = sampling(decks, [], 1.0, sources, owner, combat, 3.0)
    assert trainer.bc_p is not None and np.allclose(trainer.bc_p, want)
    with pytest.raises(ValueError, match="no trained game"):
        Trainer(Config(**{**small, "bc": a}, out=str(tmp_path / "u"), bc_games_weight="1999-01-01=3"))


def test_frozen_seats_play_the_opponent_decks(tmp_path, ckpts):
    cfg = Config(**FAST, out=str(tmp_path / "new"), league=True, opponents=ckpts["v8"],
                 habit_seats=0.5, opponent_decks="5,7", opponent_deck_rate=0.5,
                 starts="data/records/zero-vtes-replay-2026-10-04T12-09-51-567Z.json", start_tables=0.3)
    trainer = Trainer(cfg)
    frozen = []
    for _ in range(300):
        spec = trainer.spec()
        if "start" in spec:
            assert "decks" not in spec
            continue
        for s, d in zip(spec["seats"], spec["decks"]):
            if s == "net:0":
                assert d is None
            else:
                assert s.startswith(f"net:{FROZEN}") and d in (None, 5, 7)
                frozen.append(d)
    assert {5, 7} <= set(frozen) and 0.4 < sum(d is not None for d in frozen) / len(frozen) < 0.6
    trainer.run()
    for bad in (dict(opponent_decks=""), dict(opponent_deck_rate=0.0), dict(opponents="", habit_seats=0.0)):
        with pytest.raises(ValueError, match="--opponent-deck-rate"):
            Trainer(Config(**{**vars(cfg), "out": str(tmp_path / "bad"), **bad}))


def test_shaping_telescopes():
    rng = np.random.default_rng(3)
    cfg = Config(shaping_coef=0.7)
    for _ in range(20):
        phi = rng.normal(size=int(rng.integers(1, 30)))
        chain = []
        for p in phi:
            step(chain, [None, 0, 0.0, 0.0, 0.0, False, float(p)], cfg)
        end(chain, 1.4, cfg)
        assert abs(sum(t[4] for t in chain) - (1.4 - 0.7 * phi[0])) < 1e-9
        assert chain[-1][5] and not any(t[5] for t in chain[:-1])
        if len(phi) > 1:
            assert abs(chain[0][4] - 0.7 * (phi[1] - phi[0])) < 1e-9


def test_a_game_win_weighs_five_vps_by_default():
    ep = {"half_vps": [6, 2, 0, 0]}
    assert np.allclose(rewards(ep, Config().gw_weight), [8 / 5, 1 / 5, 0, 0])


def test_shaping_trains(tmp_path, ckpts):
    names = zvtes_py.position_names()
    rng = np.random.default_rng(4)
    phi = {"names": names, "weights": rng.normal(size=len(names)).tolist(), "intercept": 0.1, "gw_weight": 5.0}
    (tmp_path / "phi.json").write_text(json.dumps(phi))
    small = dict(**FAST, critic_warmup=0)
    cfg = Config(**small, out=str(tmp_path / "run"), shaping=str(tmp_path / "phi.json"))
    trainer = Trainer(cfg)
    phi_now = trainer.potentials(trainer.pool.observe())
    assert phi_now.shape == (4,) and np.abs(phi_now).sum() > 0
    trainer.run()
    assert (tmp_path / "run" / "model.safetensors").exists()
    resumed = Trainer(Config(**{**vars(cfg), "out": str(tmp_path / "on"), "critic_warmup": 3,
                                "resume": ckpts["v7_plain"]}))
    assert resumed.warmup == 3
    (tmp_path / "copy.json").write_text((tmp_path / "phi.json").read_text())
    same = Trainer(Config(**{**vars(cfg), "out": str(tmp_path / "same"), "critic_warmup": 3,
                             "shaping": str(tmp_path / "copy.json"), "resume": str(tmp_path / "run" / "model.safetensors")}))
    assert same.warmup == 0
    for bad in ({**phi, "gw_weight": 2.0}, {**phi, "names": names[::-1]}):
        (tmp_path / "bad.json").write_text(json.dumps(bad))
        with pytest.raises(ValueError):
            Trainer(Config(**small, out=str(tmp_path / "bad"), shaping=str(tmp_path / "bad.json")))


def test_shaping_by_a_value_network(tmp_path):
    schema = json.loads(zvtes_py.schema())
    mx.set_default_device(mx.cpu)
    mx.random.seed(5)
    net = Critic(schema, d=16, layers=1)
    mx.eval(net.parameters())
    meta = {"size": {"d": 16, "layers": 1}, "vocab": zvtes_py.vocab_keys(), "gw_weight": 5.0}
    save_checkpoint(tmp_path / "v.safetensors", {"value": state_dict(net)}, meta)
    small = dict(**FAST, critic_warmup=0)
    cfg = Config(**small, out=str(tmp_path / "run"), shaping=str(tmp_path / "v.safetensors"))
    trainer = Trainer(cfg)
    obs = trainer.pool.observe()
    phi = trainer.potentials(obs)
    assert np.allclose(phi, trainer.critic_values(obs, np.zeros(4, np.float32), trainer.phi_net))
    assert np.abs(phi).sum() > 0
    trainer.run()
    assert load_checkpoint(tmp_path / "run" / "model.safetensors")["shaping"]["value"] == trainer.phi_sha
    (tmp_path / "copy.safetensors").write_bytes((tmp_path / "v.safetensors").read_bytes())
    same = Trainer(Config(**{**vars(cfg), "out": str(tmp_path / "same"), "critic_warmup": 3,
                             "shaping": str(tmp_path / "copy.safetensors"), "resume": str(tmp_path / "run" / "model.safetensors")}))
    assert same.warmup == 0
    save_checkpoint(tmp_path / "bad.safetensors", {"value": state_dict(net)}, {**meta, "gw_weight": 2.0})
    with pytest.raises(ValueError):
        Trainer(Config(**small, out=str(tmp_path / "bad"), shaping=str(tmp_path / "bad.safetensors")))
    with pytest.raises(ValueError):
        Trainer(Config(**small, out=str(tmp_path / "nocritic"), shaping=str(tmp_path / "v.safetensors"), critic=False))


def test_shaping_in_the_rollout(tmp_path):
    names = zvtes_py.position_names()
    c = 0.37
    phi = {"names": names, "weights": [0.0] * len(names), "intercept": c, "gw_weight": 5.0}
    (tmp_path / "phi.json").write_text(json.dumps(phi))
    small = dict(games=2, steps=80, d=8, layers=1, device="cpu", critic_warmup=0, lam=1.0, budget=60)
    plain = Trainer(Config(**small, out=str(tmp_path / "plain")))
    shaped_t = Trainer(Config(**small, out=str(tmp_path / "shaped"), shaping=str(tmp_path / "phi.json")))
    (a, sa), (b, sb) = plain.rollout(), shaped_t.rollout()
    assert sa == sb and sa["episodes"] > 0, "the same games, some of them over"
    ra = np.array([s[4] for s in a[0]])
    rb = np.array([s[4] for s in b[0]])
    assert len(ra) == len(rb) > 0
    diff = rb - ra
    assert np.all(np.isclose(diff, 0, atol=1e-5) | np.isclose(diff, -c, atol=1e-5))
    assert np.isclose(diff, -c, atol=1e-5).any() and np.isclose(diff, 0, atol=1e-5).any()


def test_distillation_draws_the_learner_to_its_teacher(tmp_path, ckpts):
    teacher = ckpts["v8"]
    trainer = Trainer(Config(**{**FAST, "epochs": 4, "d": 24, "layers": 2}, critic_warmup=5, teacher=teacher,
                             out=str(tmp_path / "student")))
    assert trainer.warmup == 0, "the policy term needs no values"
    samples, _ = trainer.rollout()
    samples = samples[0]

    def kl():
        rows_s = [s[0] for s in samples]
        batch = collate(rows_s)
        s = nn.log_softmax(forward(trainer.model, batch, drop_ids=False)[0], axis=-1)
        t = nn.log_softmax(forward(trainer.teacher, batch, drop_ids=False)[0], axis=-1)
        val = (mx.exp(t) * (t - s)).sum(axis=-1).mean()
        mx.eval(val)
        return float(val.item())

    before = kl()
    out = trainer.update(trainer.learner, samples)
    assert "distill" in out and "pg" not in out
    assert kl() < 0.8 * before
    # Cross-obs distillation (`docs/bot-v2.md` §7.5) is supported cleanly.
    cross = Trainer(Config(**FAST, obs=8, teacher=ckpts["v7"], out=str(tmp_path / "other")))
    assert cross.teacher_obs == 7
    csamples, _ = cross.rollout()
    cout = cross.update(cross.learner, csamples[0])
    assert "distill" in cout and cout["distill"] >= 0.0


def test_starts_and_imitation_read_only_players_games(tmp_path):
    whole = json.loads(open("data/records/zero-vtes-replay-2026-10-04T12-09-51-567Z.json").read())
    a, b, c, d = (json.loads(open(f"data/records/zero-vtes-replay-{t}.json").read()) for t in (
        "2026-10-04T19-47-18-904Z", "2026-10-05T06-24-53-391Z", "2026-10-05T21-14-26-429Z",
        "2026-10-10T09-00-31-909Z"))
    bots = {**c["spec"], "seats": [{**s, "player": {"type": "bot", "profile": "network"}} for s in c["spec"]["seats"]]}
    starts = tmp_path / "harvest"
    starts.mkdir()
    for name, game in (
        ("whole", whole),
        ("unfinished", {**a, "entries": a["entries"][:3], "result": None}),
        ("abandoned", {**b, "result": {**b["result"], "reason": {"type": "abandoned", "seat": 0}}}),
        ("bots", {**c, "spec": bots}),
        ("demo", {**d, "spec": {**d["spec"], "client": "succubus-club-demo"}}),
    ):
        (starts / f"{name}.json").write_text(json.dumps(game))
    with pytest.raises(ValueError, match="reads only"):
        zvtes_py.GamePool(1, ["policy"] * 4, seed=0, replays=[(starts / "unfinished.json").read_text()])
    trainer = Trainer(Config(games=4, steps=4, d=16, layers=1, device="cpu", out=str(tmp_path / "t"),
                             starts=str(starts), start_tables=0.5))
    assert [p.name for p, _, _ in trainer.starts] == ["whole.json"]
    assert imitation(load_replays(str(starts / "demo.json")), 8, 0)[0] == []
    assert imitation(load_replays("data/records/zero-vtes-replay-2026-10-10T09-00-31-909Z.json"), 8, 0)[0]
    spec = importlib.util.spec_from_file_location("games_report", "scripts/games_report.py")
    report = importlib.util.module_from_spec(spec)
    spec.loader.exec_module(report)
    assert report.TEST_CLIENTS == TEST_CLIENTS


def test_one_deck_for_the_learner(tmp_path, ckpts):
    cfg = Config(**FAST, out=str(tmp_path / "t"), critic_warmup=0,
                 league=True, opponents=ckpts["v8"], deck=5)
    trainer = Trainer(cfg)
    for _ in range(20):
        spec = trainer.spec()
        assert spec["decks"][spec["seats"].index("net:0")] == 5
    tables = trainer.evaluation_tables(trainer.league.candidates()[:1] * 3, 2)
    pool = trainer.eval_pool(tables, 0)
    done = []
    while len(done) < 2:
        done += [ep for ep in pool.act(act(trainer.nets(), pool.observe(), trainer.rng)[0].tolist())
                 if ep["game"] < 2]
    assert all(ep["decks"][ep["seats"].index("net:0")] == 5 for ep in done)
    assert {"vps_2se", "gw_2se"} <= set(trainer.evaluate(trainer.league.candidates()[:1] * 3, 2))


def test_deck_specialized_exploiters_against_frozen_opponents(tmp_path, ckpts):
    cfg = Config(**{**FAST, "iterations": 2, "eval_every": 2}, out=str(tmp_path / "t"),
                 critic_warmup=0, league=True, opponents=ckpts["v8"], bots_every=0,
                 exploiter=True, exploiter_reset=1, lr=1e-4, lr_final=1.0,
                 exploiter_lr=1e-3, exploiter_decks="5,7")
    trainer = Trainer(cfg)
    spec = trainer.spec()
    assert spec["decks"][spec["seats"].index(EXP)] == 5
    trainer.run()
    assert float(trainer.exploiter.opt.learning_rate.item()) == pytest.approx(1e-3)
    assert float(trainer.learner.opt.learning_rate.item()) == pytest.approx(1e-4)
    league = trainer.league
    copies = [f"net:{k}" for k in league.exploiter_snapshots()]
    assert league.generation == 2 and [league.deck_of(c) for c in copies] == [5, 7]
    assert league.deck_of(EXP) == 5, "the third exploiter starts the list again"
    assert set(copies) <= set(league.opponents()) and not set(copies) & set(league.candidates())
    seen = set()
    for _ in range(200):
        spec = trainer.spec()
        for s, d in zip(spec["seats"], spec["decks"]):
            if s in copies:
                assert d == league.deck_of(s)
                seen.add(s)
    assert seen == set(copies), "the retired copies are drawn"
    resumed = Trainer(Config(**{**vars(cfg), "iterations": 3, "resume": str(tmp_path / "t" / "model.safetensors")}))
    assert resumed.league.generation == 2 and resumed.league.decks_of == league.decks_of
    for _ in range(20):
        seats = league.spec(4, 0, evaluation=True)["seats"]
        assert seats[0] == "net:0" and set(seats[1:]) <= set(league.candidates()), "vs_held: p17 frozen only"
    plain = Trainer(Config(**{**vars(cfg), "exploiter": False, "exploiter_decks": "", "out": str(tmp_path / "plain")}))
    plain.league.p[EXP], plain.league.generation = 0.1, 3
    plain.checkpoint(2)
    first = Trainer(Config(**{**vars(cfg), "out": str(tmp_path / "first"), "iterations": 4,
                              "resume": str(tmp_path / "plain" / "model.safetensors")}))
    assert first.league.exploiter_since == 0 and first.league.generation == 0 and EXP not in first.league.p
    tapered = Trainer(Config(**{**vars(cfg), "out": str(tmp_path / "taper"), "eval_every": 10,
                                "exploiter_reset": 10, "lr_final": 0.5}))
    tapered.run()
    assert np.isclose(float(tapered.exploiter.opt.learning_rate.item()), 5e-4)
    assert np.isclose(float(tapered.learner.opt.learning_rate.item()), 5e-5)


def test_decks_by_family_or_index(tmp_path):
    families = dict(zvtes_py.deck_families())
    assert deck_list("precons") == families["precons"]
    assert deck_list("0, 3,5,9,111") == [0, 3, 5, 9, 111]
    assert deck_list("sabbat,7") == families["sabbat"] + [7]
    for bad in ("minis", "-1", str(len(zvtes_py.deck_names()))):
        with pytest.raises(ValueError):
            deck_list(bad)
    trainer = Trainer(Config(**FAST, out=str(tmp_path / "twda"), decks="precons,twda"))
    assert len(trainer.decks) >= 14 + 10
    with pytest.raises(ValueError):
        Trainer(Config(**FAST, out=str(tmp_path / "minis"), decks="minis"))


def test_b1_mech_trains_and_resumes_from_pre_b1(tmp_path, ckpts):
    b1 = Trainer(Config(
        **{**FAST, "iterations": 2, "eval_every": 10},
        obs=7,
        mech=True,
        id_dropout=0.25,
        critic_warmup=0,
        resume=ckpts["v7_plain"],
        out=str(tmp_path / "b1"),
    ))
    assert not mx.any(b1.model.mech_proj.weight != 0).item(), "resumed mech_proj starts at zero"
    assert not mx.any(b1.model.deck_mech.weight != 0).item(), "resumed deck_mech starts at zero"
    assert b1.critic.id_dropout == 0.0, "bootstrapped PPO critic must not use id_dropout"
    b1.warmup = 1
    samples, _ = b1.rollout()
    b1.model.train()
    m_warm = b1.update(b1.learner, samples[0])
    b1.model.eval()
    assert m_warm["kl"] < 1e-4 and m_warm["clipfrac"] == 0.0, f"dropout leaked into PPO: {m_warm}"
    b1.warmup = 0
    b1.run()
    assert float(mx.abs(b1.model.mech_proj.weight).sum().item()) > 0, "mech_proj receives gradients"
    assert float(mx.abs(b1.model.deck_mech.weight).sum().item()) > 0, "deck_mech receives gradients"


def test_b2_cross_attn_resumes_identically_and_trains_combat_head(tmp_path, ckpts):
    pre = Trainer(Config(
        **FAST, obs=7, mech=True, cross_attn=False, decks="3,7,8,9", critic_warmup=0,
        resume=ckpts["v7_mech"], out=str(tmp_path / "pre"),
    ))
    b2 = Trainer(Config(
        **{**FAST, "games": 12, "steps": 256, "iterations": 2, "eval_every": 10, "budget": 500},
        obs=7,
        mech=True,
        cross_attn=True,
        decks="3,7,8,9",
        critic_warmup=0,
        resume=ckpts["v7_mech"],
        out=str(tmp_path / "b2"),
    ))
    assert not mx.any(b2.model.opt_out.weight != 0).item(), "resumed opt_out starts at zero"
    assert not mx.any(b2.model.combat_in.weight != 0).item(), "resumed combat_in starts at zero"
    obs = b2.pool.observe()
    batch = batch_of(obs)
    l_pre, _ = forward(pre.model, batch, drop_ids=False)
    l_b2, _ = forward(b2.model, batch, drop_ids=False)
    mx.eval(l_pre, l_b2)
    np.testing.assert_allclose(np.asarray(l_b2), np.asarray(l_pre), atol=1e-5, rtol=0.0)
    samples, _ = b2.rollout()
    b2.model.train()
    metrics = b2.update(b2.learner, samples[0])
    assert float(mx.abs(b2.model.opt_out.weight).sum().item()) > 0, "opt_out receives gradients"
    assert float(mx.abs(b2.model.combat_in.weight).sum().item()) > 0, "combat_in receives gradients"
    assert metrics.get("combat_n", 0) > 0 and metrics.get("combat_loss", 0) > 0, f"no combat aux loss: {metrics}"


def test_mlx_bf16_bucketing_and_stage1_distill_resume(tmp_path, ckpts):
    """MLX migration (`docs/bot-v2.md` §3): `device_of` resolves GPU/CPU;
    `(T, O, K)` pad to fixed bucket ladders; `Policy` and `Critic` keep
    float32 heads and finite gradients under `bfloat16` compute; and `d21`
    distillation resumes cleanly into `p21` PPO."""
    assert device_of("gpu") == mx.gpu and device_of("cuda") == mx.gpu and device_of("cpu") == mx.cpu

    mx.set_default_device(mx.cpu)
    pool = zvtes_py.GamePool(4, ["net:0"] * 4, seed=5, decks=[3, 7, 8, 9], obs=8, critic=True)
    schema = json.loads(zvtes_py.schema())
    mech = zvtes_py.vocab_mech()
    pol = Policy(schema, d=32, layers=2, heads=4, vocab_mech=mech, id_dropout=0.25, cross_attn=True, obs=8)
    crit = Critic(schema, d=32, layers=2, heads=4, vocab_mech=mech, id_dropout=0.0, obs=8)
    obs = pool.observe()
    keys = (*FIELDS, "tok_n", "opt_n", "deck_n", "ash_ids", "ash_n", "seat_ctx", "obs_mech")
    part = shaped({k: obs[k] for k in keys}, np.arange(len(obs["tok_n"])))
    assert part["tok_ids"].shape[1] in TOK_BUCKETS
    assert part["opt_ids"].shape[1] in OPT_BUCKETS
    assert part["deck_ids"].shape[1] in DECK_BUCKETS

    batch = batch_of(part)
    c_args = (
        mx.array(obs["critic_tok_ids"].astype(np.int32)),
        mx.array(obs["critic_tok_f"].astype(np.float32)),
        mx.array(obs["critic_tok_n"].astype(np.int32)),
        mx.array(obs["critic_deck_ids"].astype(np.int32)),
        mx.array(obs["critic_deck_f"].astype(np.float32)),
        mx.array(obs["critic_deck_n"].astype(np.int32)),
    )
    c_kw = dict(
        ash_ids=mx.array(obs["critic_ash_ids"].astype(np.int32)),
        seat_ctx=mx.array(obs["critic_seat_ctx"].astype(np.float32)),
        obs_mech=mx.array(obs["critic_obs_mech"].astype(np.float32)),
    )

    def pol_loss():
        logits, val, combat = forward(pol, batch, return_combat=True, drop_ids=False, dtype=mx.bfloat16)
        loss = mx.where(logits < -1e8, 0.0, logits).sum() + val.sum() + combat.sum()
        return loss, (logits, val, combat)

    def crit_loss():
        cval = crit(*c_args, dtype=mx.bfloat16, **c_kw)
        return cval.sum(), cval

    (_, (logits, val, combat)), g_pol = nn.value_and_grad(pol, pol_loss)()
    (_, cval), g_crit = nn.value_and_grad(crit, crit_loss)()
    mx.eval(logits, val, combat, cval, g_pol, g_crit)
    assert logits.dtype == mx.float32 and val.dtype == mx.float32
    assert combat.dtype == mx.float32 and cval.dtype == mx.float32
    assert all(mx.all(mx.isfinite(g)).item() for _, g in tree_flatten(g_pol))
    assert all(mx.all(mx.isfinite(g)).item() for _, g in tree_flatten(g_crit))

    base = dict(
        **{**FAST, "d": 32, "layers": 2}, decks="3,7,8,9", obs=8, mech=True,
        id_dropout=0.25, cross_attn=True, combat_aux_coef=0.25,
        coalition_politics=True, critic=True, critic_warmup=0,
    )
    d21 = Trainer(Config(
        **base,
        teacher=ckpts["v7"],
        out=str(tmp_path / "d21"),
    ))
    assert d21.warmup == 0 and d21.teacher is not None
    d21.run()
    p21 = Trainer(Config(
        **{**base, "iterations": 2},
        resume=str(tmp_path / "d21" / "model.safetensors"),
        out=str(tmp_path / "p21"),
    ))
    assert p21.start == 2 and p21.warmup == 0 and p21.teacher is None
    p21.run()
    row = json.loads((tmp_path / "p21" / "metrics.jsonl").read_text().splitlines()[-1])
    assert "pg" in row and row["panics"] == 0


def test_stage2_d22_cross_obs_distillation_and_p22_training_loop(tmp_path, ckpts):
    """Cross-obs distillation (`obs=7` teacher -> `obs=8` student +
    distributional Critic + `T_SEAT` sidecar aux), `.zvp` export parity, and
    PPO resume with turn-clocked GAE, normalized entropy, `AdamW`, `NashPG`
    EMA-KL, hybrid snapshot league, and `vs_2v2` eval."""
    from train.export import export

    mx.set_default_device(mx.cpu)
    # 1. Cross-obs distillation: obs=7 teacher -> obs=8 student + sidecar.
    d22_base = dict(
        **{
            **FAST,
            "games": 8,
            "steps": 180,
            "iterations": 2,
            "eval_every": 2,
            "eval_games": 1,
            "d": 8,
            "layers": 1,
            "budget": 4000,
        },
        decks="3,7,8,9",
        obs=8,
        mech=True,
        id_dropout=0.25,
        cross_attn=True,
        combat_aux_coef=0.25,
        coalition_politics=True,
        critic=True,
        critic_warmup=0,
        adamw_wd=1e-4,
        sidecar_per_game=16,
        sidecar_iters=2,
        sidecar_batch=32,
    )
    d22 = Trainer(Config(**d22_base, teacher=ckpts["v7"], out=str(tmp_path / "d22")))
    assert d22.teacher_obs == 7 and d22.model.obs == 8 and d22.critic.obs == 8
    assert d22.sidecar_enabled and d22.warmup == 0
    d22.run()
    d22_rows = [json.loads(line) for line in (tmp_path / "d22" / "metrics.jsonl").read_text().splitlines()]
    assert "distill" in d22_rows[-1] and d22_rows[-1]["panics"] == 0
    assert any(r.get("sidecar_n", 0) > 0 for r in d22_rows), "completed games populate episode sidecar"
    sc_row = next(r for r in d22_rows if r.get("sidecar_n", 0) > 0)
    for k in ("dist_critic", "aux_deck", "aux_oust", "aux_return", "aux_hand"):
        assert k in sc_row and np.isfinite(sc_row[k]), f"missing/non-finite sidecar metric {k}: {sc_row}"

    # Export `.zvp` and verify `obs 8`, aux strip, Rust parity.
    zvp_path = tmp_path / "d22" / "policy.zvp"
    export(tmp_path / "d22" / "model.safetensors", zvp_path)
    zvp_bytes = zvp_path.read_bytes()
    assert b"\nobs 8\n" in zvp_bytes and b"\nnudges " not in zvp_bytes
    for prefix in (b"opp_deck_head.", b"next_oust_head.", b"opp_hand_head."):
        assert prefix not in zvp_bytes
    for prefix in (b"tensor seat_return_head.weight ", b"tensor seat_draw_head.weight "):
        assert prefix in zvp_bytes
    obs8 = d22.pool.observe()
    logits_py, val_py = forward(d22.model.eval(), batch_of(obs8), drop_ids=False)
    mx.eval(logits_py, val_py)
    t, o, k, a = int(obs8["tok_n"][0]), int(obs8["opt_n"][0]), int(obs8["deck_n"][0]), int(obs8["ash_n"][0])
    got, v_rs = zvtes_py.policy_forward(
        zvp_bytes,
        obs8["tok_ids"][0, :t].tolist(),
        obs8["tok_f"][0, :t].tolist(),
        obs8["opt_ids"][0, :o].tolist(),
        obs8["opt_f"][0, :o].tolist(),
        obs8["deck_ids"][0, :k].tolist(),
        obs8["deck_f"][0, :k].tolist(),
        ash_ids=obs8["ash_ids"][0, :a].tolist(),
        seat_ctx=obs8["seat_ctx"][0].tolist(),
        obs_mech=obs8["obs_mech"][0].tolist(),
    )
    np.testing.assert_allclose(got, np.asarray(logits_py[0, :o], dtype=np.float32), atol=2e-4)
    assert abs(v_rs - float(val_py[0].item())) < 2e-4

    # 2. PPO resume with turn-clocked GAE, norm entropy, NashPG EMA-KL,
    #    hybrid snapshot league vs frozen obs=7 opponent.
    p22 = Trainer(
        Config(
            **{**d22_base, "iterations": 3, "eval_every": 3, "steps": 64},
            resume=str(tmp_path / "d22" / "model.safetensors"),
            lam_intra=0.995,
            lam_turn=0.94,
            norm_entropy=True,
            entropy_target=0.35,
            ema_kl_coef=0.02,
            ema_decay=0.99,
            league=True,
            opponents=ckpts["v7"],
            hybrid_snapshots=True,
            snapshot_every=1,
            out=str(tmp_path / "p22"),
        )
    )
    assert p22.ema_model is not None
    assert p22.league.frozen_versions == {20_000: 7}
    p22.run()
    p22_rows = [json.loads(line) for line in (tmp_path / "p22" / "metrics.jsonl").read_text().splitlines()]
    last = p22_rows[-1]
    assert "pg" in last and "ema_kl" in last and last["panics"] == 0
    assert "vs_2v2" in last and "vs_frozen4" in last and "vs_frozen5" in last
    assert p22.league.candidates() == ["net:20000"], "eval candidates stay frozen-only"
    assert len(p22.league.opponents()) > 1, "hybrid_snapshots adds rolling learner snapshots to training pool"
    saved_p22 = load_checkpoint(tmp_path / "p22" / "model.safetensors")
    assert "ema" in saved_p22 and "critic" in saved_p22


def test_turn_clocked_gae_and_bc_guardrails(tmp_path):
    """Turn-clocked GAE (`dt == 0 -> lam_intra`, `dt > 0 -> lam_turn ** dt`),
    masked BC label smoothing, cosine taper, opponent SHA weights, and per-deck cap."""
    mx.set_default_device(mx.cpu)
    trainer = Trainer(
        Config(
            **{**FAST, "iterations": 10},
            obs=8,
            mech=True,
            lam_intra=0.995,
            lam_turn=0.94,
            bc=WON_WHOLE[0],
            bc_holdout=0,
            bc_coef=0.015,
            bc_coef_final=0.002 / 0.015,
            bc_label_smooth=0.1,
            out=str(tmp_path / "gae"),
        )
    )
    assert trainer.bc, "obs=8 replay yields BC choices"
    trainer.model.train()
    nll, g_bc = trainer._bc_step_grads(trainer.learner, trainer.bc[:8], 0.015)
    mx.eval(nll, g_bc, mx.random.state)
    assert np.isfinite(float(nll.item())) and float(nll.item()) > 0.0
    # 3-step chain: t0(turn=1) -> t1(turn=1, dt=0) -> t2(turn=3, dt=2, done).
    dummy_row = None
    chain = [
        [dummy_row, 0, -0.5, 0.0, 0.0, False, 0.0, (0, 0, 0), 1, None],
        [dummy_row, 0, -0.5, 0.0, 0.0, False, 0.0, (0, 0, 1), 1, None],
        [dummy_row, 0, -0.5, 0.0, 1.0, True, 0.0, (0, 0, 2), 3, None],
    ]
    out = trainer.advantages(chain, bootstrap=None)
    assert abs(out[2][3] - 1.0) < 1e-6
    assert abs(out[1][3] - (0.94 ** 2)) < 1e-6, "cross-turn dt=2 decays by lam_turn**2"
    assert abs(out[0][3] - (0.995 * (0.94 ** 2))) < 1e-6, "intra-turn dt=0 decays by lam_intra"

    # Cosine BC taper: start == bc_coef, end == bc_coef * bc_coef_final.
    assert abs(trainer._bc_coef(1) - 0.015) < 1e-6
    assert abs(trainer._bc_coef(10) - 0.002) < 1e-6

    # Opponent-strength weights and per-deck sample cap in `sampling`.
    deck_a = frozenset([(1, 10)])
    deck_b = frozenset([(2, 10)])
    p = sampling(
        [None, None, None, None],
        [],
        1.0,
        ["g1", "g1", "g1", "g2"],
        {},
        [False, False, False, False],
        1.0,
        deck_keys=[deck_a, deck_a, deck_a, deck_b],
        deck_cap=1,
        opp_hashes=[("p21sha",), ("p21sha",), ("p21sha",), ("p18sha",)],
        opp_weights={"p21": 2.0},
    )
    # deck_a capped to 1 * 2.0 across 3 rows; deck_b has 1 * 1.0.
    assert abs(p[:3].sum() - 2.0 / 3.0) < 1e-6
    assert abs(p[3] - 1.0 / 3.0) < 1e-6


def test_league_trim_and_ensure_reloads_evicted_snapshot(tmp_path):
    """`League.trim` retains enough snapshots for a `budget`-length game and
    `League.ensure` reloads an evicted snapshot from disk on cache miss."""
    from train.league import League
    from train.model import Policy

    schema = json.loads(zvtes_py.schema())
    model = Policy(schema, d=16, layers=1, obs=8)
    cfg = Config(
        bots="aggro",
        opponents_kept=1,
        budget=128,
        steps=64,
        snapshot_every=1,
        exploiter_decks="",
    )
    lg = League(cfg, np.random.default_rng(0), tmp_path)
    # budget=128, steps=64, snapshot_every=1 -> game_snaps=2 -> keep=5.
    for k in range(1, 8):
        lg.add(k, model)
    assert sorted(lg.snapshots) == [3, 4, 5, 6, 7]
    assert 1 not in lg.snapshots
    lg.ensure(1, model)
    assert 1 in lg.snapshots


def test_replay_decisions_winner_only_matches_full(tmp_path):
    """`winner_only=True` skips narration, critic, position, and non-winner
    seats while returning identical policy encodings for every non-imputed
    human-winner decision and identical `stopped` detection."""
    text = pathlib.Path(WON_WHOLE[0]).read_text()
    rec = json.loads(text)
    winner = rec["result"]["winner"]
    full = zvtes_py.replay_decisions(text, 7)
    fast = zvtes_py.replay_decisions(text, 7, winner_only=True)
    assert "stopped" not in fast and "over" in fast
    assert fast["humans"] == full["humans"] and fast["names"] == full["names"]
    expected = [
        d
        for d in full["decisions"]
        if d["chosen"] is not None and not d["imputed"] and d["seat"] == winner and d["seat"] in full["humans"]
    ]
    assert len(fast["decisions"]) == len(expected) and len(expected) > 0
    for got, want in zip(fast["decisions"], expected):
        assert "critic_tok_ids" not in got and "options" not in got and "before" not in got and "position" not in got
        for key in ("decision", "seat", "turn", "window", "chosen", "entry", "combat"):
            assert got[key] == want[key]
        for arr_key in ("tok_ids", "tok_f", "opt_ids", "opt_f", "deck_ids", "deck_f", "ash_ids", "seat_ctx", "obs_mech"):
            np.testing.assert_array_equal(got[arr_key], want[arr_key])

    # A cut record still reports `stopped` under `winner_only=True`.
    entries = made(rec)
    entries[len(entries) // 2]["seat"] = (entries[len(entries) // 2]["seat"] + 1) % len(rec["spec"]["seats"])
    cut_fast = zvtes_py.replay_decisions(json.dumps(rec), 7, winner_only=True)
    assert "stopped" in cut_fast


def test_hl_gauss_targets_and_masked_distributional_loss():
    """HL-Gauss 11-bin VP targets sum to 1, peak at the true VP bin, and
    `sample_mask` cleanly zeros out incomplete episodes in `distributional_loss`."""
    mx.set_default_device(mx.cpu)
    vals = mx.array([0.0, 1.5, 2.75, 5.0], dtype=mx.float32)
    probs = hl_gauss_targets(vals, n_bins=11, low=0.0, high=5.0, sigma=0.375)
    mx.eval(probs)
    p_np = np.asarray(probs, dtype=np.float32)
    assert p_np.shape == (4, 11)
    np.testing.assert_allclose(p_np.sum(axis=-1), np.ones(4), atol=1e-5)
    assert p_np[0].argmax() == 0 and p_np[1].argmax() == 3 and p_np[3].argmax() == 10
    assert p_np[1, 3] > p_np[1, 2] > p_np[1, 1] > p_np[1, 0] > 0.0

    gw_logits = mx.zeros((2, 6), dtype=mx.float32)
    vp_logits = mx.zeros((2, 5, 11), dtype=mx.float32)
    seat_mask = mx.ones((2, 5), dtype=mx.float32)
    vps_rel = mx.array([[1.0, 2.0, 0.0, 0.5, 0.0], [4.0, 0.0, 0.0, 0.0, 0.0]], dtype=mx.float32)
    winner_rel = mx.array([1, 0], dtype=mx.int32)
    zero_loss = distributional_loss(
        gw_logits, vp_logits, seat_mask, vps_rel, winner_rel, hl_sigma=0.375,
        sample_mask=mx.array([0.0, 0.0], dtype=mx.float32),
    )
    half_loss = distributional_loss(
        gw_logits, vp_logits, seat_mask, vps_rel, winner_rel, hl_sigma=0.375,
        sample_mask=mx.array([1.0, 0.0], dtype=mx.float32),
    )
    first_only = distributional_loss(
        gw_logits[:1], vp_logits[:1], seat_mask[:1], vps_rel[:1], winner_rel[:1], hl_sigma=0.375,
    )
    mx.eval(zero_loss, half_loss, first_only)
    assert float(zero_loss.item()) == 0.0
    assert abs(float(half_loss.item()) - float(first_only.item())) < 1e-5


def test_zero_residual_depth_warmstart():
    """Zero-residual depth expansion (`L=2 -> L=4`) preserves step-0 logits
    and values identically while passing non-zero gradients into the newly
    added transformer layers."""
    mx.set_default_device(mx.cpu)
    mx.random.seed(61)
    schema = json.loads(zvtes_py.schema())
    vm = zvtes_py.vocab_mech()
    mm = zvtes_py.mode_mech()
    keys = zvtes_py.vocab_keys()
    pool = zvtes_py.GamePool(4, ["net:0"] * 4, seed=9, decks=[3, 7, 8, 9], obs=7)
    obs = pool.observe()
    for _ in range(10):
        if int(obs["opt_n"].max()) >= 3:
            break
        pool.act([0] * len(obs["opt_n"]))
        obs = pool.observe()
    assert int(obs["opt_n"].max()) >= 3
    row_i = int(np.argmax(obs["opt_n"]))
    o_n = int(obs["opt_n"][row_i])
    part = shaped({k: obs[k] for k in (*FIELDS, "tok_n", "opt_n", "deck_n", "ash_ids", "ash_n", "seat_ctx", "obs_mech")}, np.array([row_i]))
    batch = batch_of(part)

    base = Policy(schema, d=32, layers=2, heads=4, vocab_mech=vm, cross_attn=True, obs=7, mode_mech=mm).eval()
    base_sd = {k: v + 0.1 * mx.random.normal(v.shape) for k, v in state_dict(base).items()}
    load_state_dict(base, base_sd)
    base_logits, base_val = forward(base, batch, drop_ids=False)
    mx.eval(base_logits, base_val)

    deep = Policy(schema, d=32, layers=4, heads=4, vocab_mech=vm, cross_attn=True, obs=7, mode_mech=mm).eval()
    deep_sd = remap_vocab(base_sd, keys, keys, state_dict(deep))
    load_state_dict(deep, deep_sd)
    dl, dv = forward(deep, batch, drop_ids=False)
    mx.eval(dl, dv)
    np.testing.assert_allclose(np.asarray(dl[0, :o_n]), np.asarray(base_logits[0, :o_n]), atol=1e-5)
    assert abs(float(dv[0].item()) - float(base_val[0].item())) < 1e-5

    def loss_fn():
        l, v = forward(deep, batch, drop_ids=False)
        return (l[0, :o_n] ** 2).sum() + v.sum()

    _, grads = nn.value_and_grad(deep, loss_fn)()
    mx.eval(grads)
    flat_g = dict(tree_flatten(grads))
    for layer_i in (2, 3):
        out_g = np.asarray(flat_g[f"trunk.layers.{layer_i}.self_attn.out_proj.weight"])
        ff_g = np.asarray(flat_g[f"trunk.layers.{layer_i}.linear2.weight"])
        assert np.abs(out_g).max() > 0.0 and np.abs(ff_g).max() > 0.0


def test_p23_pipeline_bounds_starts_and_2v2_selection(tmp_path, ckpts):
    """End-to-end `p23` pipeline invariants: `@file` holdout expansion,
    rare-action BC weights, `norm_entropy` unmasked denominator, logit cap +
    z-loss + soft-capped teacher distill, `critic_dist_align`, periodic NashPG
    magnet, `start_defender`, `weak_matchup_decks`, and `best_2v2_weight`
    selection."""
    mx.set_default_device(mx.cpu)
    # 1. `@file` holdout expansion on locked 24-game p22 slice.
    held_ids = expand_held_games("@data/p22-holdout.txt")
    assert len(held_ids) == 24 and len(set(held_ids)) == 24

    # 2. Rare-action tagging and `sampling(..., rare_weight=...)`.
    replays = load_replays(WON_WHOLE[0])
    dec = zvtes_py.replay_decisions(open(WON_WHOLE[0]).read(), 7, winner_only=True)["decisions"]
    assert all("rare" in d and isinstance(d["rare"], bool) for d in dec)
    _, _, _, _, _, _, _, _, _, rare_flags = imitation(replays, 7, 0, return_meta=True)
    assert any(rare_flags) and not all(rare_flags)
    p_rare = sampling(
        [None, None], [], 1.0, ["g1", "g1"], {}, [False, False], 1.0,
        rare=[True, False], rare_weight=3.0,
    )
    assert abs(p_rare[0] - 0.75) < 1e-6 and abs(p_rare[1] - 0.25) < 1e-6

    # 3. `norm_entropy` divides by `log(opt_n)` so uniform logits give 1.0.
    t_ent = Trainer(Config(**{**FAST, "d": 16, "layers": 1}, obs=7, mech=True, norm_entropy=True, out=str(tmp_path / "ent")))
    sd_z = state_dict(t_ent.model)
    sd_z["score.2.weight"] = mx.zeros_like(sd_z["score.2.weight"])
    sd_z["score.2.bias"] = mx.zeros_like(sd_z["score.2.bias"])
    load_state_dict(t_ent.model, sd_z)
    pool = zvtes_py.GamePool(4, ["net:0"] * 4, seed=11, decks=[3, 7, 8, 9], obs=7)
    obs = pool.observe()
    for _ in range(10):
        if int(obs["opt_n"].max()) >= 4:
            break
        pool.act([0] * len(obs["opt_n"]))
        obs = pool.observe()
    ri = int(np.argmax(obs["opt_n"]))
    part = shaped({k: obs[k] for k in (*FIELDS, "tok_n", "opt_n", "deck_n", "ash_ids", "ash_n", "seat_ctx", "obs_mech")}, np.array([ri]))
    b_unmasked = batch_of(part)
    o_w = int(b_unmasked["opt_ids"].shape[1])
    z_ref = mx.zeros((1, o_w), dtype=mx.float32)
    stats_vec, _ = t_ent._policy_chunk_fn(t_ent.learner, False, False)(
        b_unmasked["tok_ids"], b_unmasked["tok_f"], b_unmasked["tok_n"],
        b_unmasked["opt_ids"], b_unmasked["opt_f"], b_unmasked["opt_n"],
        b_unmasked["deck_ids"], b_unmasked["deck_f"], b_unmasked["deck_n"],
        b_unmasked["ash_ids"], b_unmasked["seat_ctx"], b_unmasked["obs_mech"],
        z_ref,
        mx.array([0], dtype=mx.int32), mx.array([0.0], dtype=mx.float32),
        mx.array([0.0], dtype=mx.float32), mx.array([0.0], dtype=mx.float32),
        mx.zeros((1, 4), dtype=mx.float32), mx.zeros((1,), dtype=mx.float32),
        mx.array(0.01, dtype=mx.float32),
    )
    mx.eval(stats_vec)
    assert abs(float(stats_vec[2].item()) - 1.0) < 1e-5, "uniform over valid options has norm_entropy == 1.0"

    # 4. Soft-capped distill (`d23`), `logit_cap`, z-loss, `critic_dist_align`.
    base = dict(
        **{**FAST, "games": 4, "steps": 48, "iterations": 1, "eval_every": 1, "eval_games": 1, "d": 16, "layers": 1, "budget": 80},
        decks="3,7,8,9",
        obs=8,
        mech=True,
        cross_attn=True,
        coalition_politics=True,
        critic=True,
        critic_warmup=0,
        logit_cap=15.0,
        z_loss_coef=1e-4,
        hl_gauss_sigma=0.375,
        critic_dist_align=0.5,
        sidecar_per_game=8,
        sidecar_iters=2,
        sidecar_batch=16,
    )
    d23 = Trainer(Config(**base, teacher=ckpts["v7"], teacher_logit_cap=10.0, out=str(tmp_path / "d23")))
    d23.run()
    d23_row = json.loads((tmp_path / "d23" / "metrics.jsonl").read_text().splitlines()[-1])
    assert "distill" in d23_row and np.isfinite(d23_row["distill"]) and d23_row["panics"] == 0

    # 5. PPO resume with periodic `ema_sync_every`, `weak_matchup_decks`,
    #    `start_defender`, and `best_2v2_weight`.
    p23 = Trainer(
        Config(
            **{**base, "iterations": 2, "eval_every": 2},
            resume=str(tmp_path / "d23" / "model.safetensors"),
            league=True,
            opponents=ckpts["v7"],
            ema_kl_coef=0.02,
            ema_decay=0.99,
            ema_sync_every=1,
            bc=WON_WHOLE[0],
            bc_holdout=0,
            bc_coef=0.01,
            bc_rare_weight=3.0,
            starts=WON_WHOLE[0],
            start_tables=1.0,
            start_winner=False,
            start_defender=True,
            weak_decks="7,8",
            weak_rate=1.0,
            weak_matchup_decks="3,9",
            weak_matchup_rate=1.0,
            best_2v2_weight=0.5,
            out=str(tmp_path / "p23"),
        )
    )
    assert p23.weak_matchup == [3, 9]
    rec0 = json.loads(open(WON_WHOLE[0]).read())
    winner0 = rec0["result"]["winner"]
    for _ in range(10):
        sp = p23.spec()
        assert "start" in sp and sp["seats"][winner0] != "net:0" and sp["seats"].count("net:0") == 1
    p23.cfg.start_tables = 0.0
    for _ in range(10):
        sp = p23.spec()
        learner_seat = sp["seats"].index("net:0")
        pred_seat = (learner_seat - 1) % len(sp["seats"])
        assert sp["decks"][learner_seat] in (7, 8)
        assert sp["decks"][pred_seat] in (3, 9)
    p23.cfg.start_tables = 1.0
    p23.run()
    p23_row = json.loads((tmp_path / "p23" / "metrics.jsonl").read_text().splitlines()[-1])
    assert "ema_kl" in p23_row and np.isfinite(p23_row["ema_kl"]) and p23_row["panics"] == 0
    assert "vs_2v2" in p23_row and "frozen_mean" in p23_row
    # Selection mixes 2v2 score (`vps + gw_weight * gw / 2`) with 1v3 mean.
    e4 = {"vps": 1.0, "gw": 0.2}
    e5 = {"vps": 1.0, "gw": 0.2}
    e2 = {"vps": 2.0, "gw": 0.8}
    m_1v3 = selection(e4, e5, 5.0)
    m_mix = selection(e4, e5, 5.0, e2=e2, w2=0.5)
    assert abs(m_1v3 - 2.0) < 1e-6
    assert abs(m_mix - (0.5 * 2.0 + 0.5 * (2.0 + 5.0 * 0.4))) < 1e-6

    # 6. `start_opponent` prefix filtering and unreadable-start skipping.
    sdir = tmp_path / "starts_filter"
    sdir.mkdir()
    bad_rec = {**rec0, "entries": rec0["entries"][:3]}
    (sdir / "good.json").write_text(json.dumps(rec0))
    (sdir / "short.json").write_text(json.dumps(bad_rec))
    bot_sha = next((b["weights"][:8] for b in (rec0.get("bots") or ()) if b.get("weights")), "")
    t_ok = Trainer(Config(**FAST, obs=7, starts=str(sdir), start_tables=1.0, start_opponent=bot_sha, out=str(tmp_path / "st_ok")))
    assert [p.name for p, _, _ in t_ok.starts] == ["good.json"]
    if bot_sha:
        with pytest.raises(ValueError, match="--start-tables needs --starts"):
            Trainer(Config(**FAST, obs=7, starts=str(sdir), start_tables=1.0, start_opponent="deadbeef", out=str(tmp_path / "st_no")))


def test_eval_chunks_and_shaped_trim_wide_options():
    obs = {
        "tok_n": np.array([12, 16, 20, 18, 24, 14], dtype=np.int32),
        "opt_n": np.array([4, 8, 2000, 6, 5, 10], dtype=np.int32),
        "deck_n": np.array([0, 0, 0, 0, 0, 0], dtype=np.int32),
        "tok_ids": np.zeros((6, 128, 3), dtype=np.int32),
        "tok_f": np.zeros((6, 128, 4), dtype=np.float32),
        "opt_ids": np.zeros((6, 2048, 4), dtype=np.int32),
        "opt_f": np.zeros((6, 2048, 4), dtype=np.float32),
        "deck_ids": np.zeros((6, 0, 2), dtype=np.int32),
        "deck_f": np.zeros((6, 0, 2), dtype=np.float32),
    }
    chunks = _eval_chunks(obs, np.arange(6), budget=1_200_000)
    # The single 2000-option outlier isolates into its own tail chunk while
    # the 5 normal rows trim down to OPT_BUCKETS[0]=16 instead of 2048.
    assert len(chunks) == 2
    assert list(chunks[1]) == [2]
    assert set(chunks[0].tolist()) == {0, 1, 3, 4, 5}
    part_small = shaped(obs, chunks[0])
    assert part_small["opt_ids"].shape[1] == 16
    assert part_small["tok_ids"].shape[1] == 64

    # Budget-chunked `act` matches unchunked `act` on values.
    schema = json.loads(zvtes_py.schema())
    pool = zvtes_py.GamePool(8, ["net:0"] * 4, decks=[0, 1, 2, 3], obs=7)
    real_obs = pool.observe()
    net = Policy(schema, d=32, layers=1, obs=7, cross_attn=True).eval()
    mx.eval(net.parameters())
    _, _, v_full = act({0: net}, real_obs, np.random.default_rng(7), budget=None)
    _, _, v_chunk = act({0: net}, real_obs, np.random.default_rng(7), budget=1)
    assert np.allclose(v_full, v_chunk, atol=1e-5)


def test_rows_filtered_matches_full():
    pool = zvtes_py.GamePool(8, ["net:0"] * 4, decks=[0, 1, 2, 3], obs=7, critic=True)
    obs = pool.observe()
    full = rows(obs)
    idx = np.array([1, 4, 7], dtype=np.int64)
    filtered = rows(obs, idx)
    assert len(filtered) == len(idx)
    for got, want in zip(filtered, [full[int(i)] for i in idx]):
        assert len(got) == len(want)
        for a, b in zip(got, want):
            if a is None:
                assert b is None
            else:
                assert a.dtype == b.dtype and np.array_equal(a, b)
    assert rows(obs, np.array([], dtype=np.int64)) == []


def test_act_on_device_sampling_logp_exact():
    schema = json.loads(zvtes_py.schema())
    pool = zvtes_py.GamePool(8, ["net:0"] * 4, decks=[0, 1, 2, 3], obs=7)
    obs = pool.observe()
    net = Policy(schema, d=32, layers=1, obs=7, cross_attn=True).eval()
    mx.eval(net.parameters())

    keys = (*FIELDS, "tok_n", "opt_n", "deck_n", "ash_ids", "ash_n", "seat_ctx", "obs_mech")
    b_len = len(obs["tok_n"])
    o_max = max(1, int(obs["opt_n"].max()))
    part = shaped({k: obs[k] for k in keys}, np.arange(b_len))
    raw_logits, _ = forward(net, batch_of(part), drop_ids=False)
    raw_logits = raw_logits[:b_len, :o_max]
    mx.eval(raw_logits)

    for temp in (None, {0: 0.5}):
        a1, lp1, v1 = act({0: net}, obs, np.random.default_rng(123), temperature=temp)
        a2, lp2, v2 = act({0: net}, obs, np.random.default_rng(123), temperature=temp)
        assert np.array_equal(a1, a2) and np.array_equal(lp1, lp2) and np.array_equal(v1, v2)
        scaled = raw_logits / float(temp[0]) if temp else raw_logits
        want_lp = np.asarray(nn.log_softmax(scaled, axis=-1), dtype=np.float64)
        for i in range(b_len):
            assert 0 <= int(a1[i]) < int(obs["opt_n"][i])
            assert lp1[i] == pytest.approx(want_lp[i, int(a1[i])], abs=1e-5)


def test_league_max_opponents_per_rollout(tmp_path):
    cfg = Config(bot_seats=0.0, opponents_kept=4, hybrid_snapshots=True)
    league = League(cfg, np.random.default_rng(0), tmp_path)
    league.frozen = {FROZEN + k: None for k in range(3)}
    league.snapshots = {10: None, 20: None, 30: None, 40: None}
    assert len(league.opponents()) == 7

    chosen = league.begin_rollout(3)
    assert len(chosen) == 3 and len(set(chosen)) == 3
    seen = set()
    for _ in range(100):
        for s in league.spec()["seats"]:
            if s != "net:0":
                seen.add(s)
    assert seen <= set(chosen) and len(seen) <= 3

    eval_seen = set()
    for _ in range(100):
        for s in league.spec(evaluation=True)["seats"]:
            if s != "net:0":
                eval_seen.add(s)
    assert eval_seen == set(league.candidates())

    assert league.begin_rollout(0) is None
    uncapped = {s for _ in range(200) for s in league.spec()["seats"] if s != "net:0"}
    assert len(uncapped) > 3


def test_imitation_applies_bot_mask():
    replays = load_replays(",".join(WON_WHOLE))
    raw = zvtes_py.replay_decisions(replays[0][1], 7, winner_only=True, coalition_politics=True, chores=True)
    masked_decs = [d for d in raw["decisions"] if d["bot_mask"] is not None and not d["bot_mask"].all()]
    assert masked_decs, "WON_WHOLE[0] has decisions where zvtes_policy::filter_decision filters options"
    pairs, *_ = imitation(replays[:1], 7, 0, coalition_politics=True, chores=True)
    assert any((r[BIAS] <= HIDDEN / 2).any() for r, _ in pairs)
    for r, c in pairs:
        assert r[BIAS][c] == 0.0, "chosen option is never masked out"
        assert (r[BIAS] == 0.0).sum() > 1, "at least two unmasked options remain"


def test_independent_ppo_bc_aux_grad_clipping(tmp_path):
    from mlx.utils import tree_flatten, tree_map

    cfg = Config(
        **FAST, obs=7, mech=True, cross_attn=True, combat_gate=True, critic_warmup=0,
        bc=WON_WHOLE[0], bc_coef=0.1, bc_label_smooth=0.05, bc_batch=4,
        sidecar_per_game=4, sidecar_every=1, sidecar_batch=4,
        aux_deck_coef=100.0, aux_oust_coef=100.0, aux_return_coef=100.0, aux_hand_coef=100.0,
        out=str(tmp_path),
    )
    tr = Trainer(cfg)

    def l2_norm(tree):
        sq = sum(float((v * v).sum().item()) for _, v in tree_flatten(tree))
        return sq ** 0.5

    # 1. Both `_bc_step_grads` and `_sidecar_aux_step_grads` clip to `<= 1.0`.
    _, g_bc = tr._bc_step_grads(tr.learner, tr.bc[:4], 10_000.0)
    mx.eval(g_bc)
    assert l2_norm(g_bc) <= 1.0 + 1e-4

    samples, _ = tr.rollout()
    obs = tr.pool.observe()
    r0 = rows(obs, np.array([0], dtype=np.int64))[0]
    tgts = tr.pool.sidecar_targets([0])
    sc_item = {
        "row": r0,
        "vps_rel": np.array([2.0, 1.0, 0.0, 0.0, 0.0], dtype=np.float32),
        "winner_rel": 0,
        "next_oust_rel": 1,
        "opp_deck": tgts["opp_deck"][0].astype(np.float16, copy=True),
        "opp_hand": tgts["opp_hand"][0].astype(np.uint8, copy=True),
        "seat_alive": tgts["seat_alive"][0].astype(np.uint8, copy=True),
    }
    _, g_aux = tr._sidecar_aux_step_grads([sc_item, sc_item])
    mx.eval(g_aux)
    assert l2_norm(g_aux) <= 1.0 + 1e-4

    # 2. `Learner.apply_grads` must not re-clip already-clipped component sums:
    # adding an orthogonal norm-1.0 `g_ppo` must not shrink `g_bc`'s step.
    from mlx.utils import tree_unflatten

    base_sd = state_dict(tr.model)
    first_k = next(k for k in base_sd if base_sd[k].ndim == 2 and "score" in k)
    second_k = next(k for k in base_sd if base_sd[k].ndim == 2 and k != first_k)
    g_ppo_flat = {k: mx.zeros_like(v) for k, v in base_sd.items()}
    g_ppo_flat[first_k] = mx.full(
        base_sd[first_k].shape, 1.0 / (base_sd[first_k].size ** 0.5), dtype=mx.float32
    )
    g_bc_flat = {k: mx.zeros_like(v) for k, v in base_sd.items()}
    g_bc_flat[second_k] = mx.full(
        base_sd[second_k].shape, 0.5 / (base_sd[second_k].size ** 0.5), dtype=mx.float32
    )
    g_ppo = tree_unflatten(list(g_ppo_flat.items()))
    g_bc_small = tree_unflatten(list(g_bc_flat.items()))
    g_sum = tree_map(lambda x, y: x + y, g_ppo, g_bc_small)
    assert l2_norm(g_sum) > 1.1

    la = Learner(0, tr.model.clone(), 1e-2)
    lb = Learner(0, tr.model.clone(), 1e-2)
    la.apply_grads(g_bc_small)
    lb.apply_grads(g_sum)
    np.testing.assert_allclose(
        np.asarray(state_dict(la.model)[second_k]),
        np.asarray(state_dict(lb.model)[second_k]),
        atol=1e-6,
    )

    # 3. Full `Trainer.update()` with PPO + BC + sidecar aux runs cleanly.
    tr.sidecar_queue = [[sc_item, sc_item]]
    before = snapshot_params(tr.model)
    m = tr.update(tr.learner, samples[0], bc_coef=0.1)
    assert np.isfinite(m["bc_nll"]) and np.isfinite(m["aux_deck"])
    assert params_changed(before, tr.model)


def test_league_pfsp_habits_margin_and_labels(tmp_path, ckpts):
    # 1. `+habits` uses `self.p[n + HABITS]` even under default `bot_seats=0.6`.
    cfg = Config(bot_seats=0.6, habit_seats=0.2)
    league = League(cfg, np.random.default_rng(0), tmp_path)
    n0 = f"net:{FROZEN}"
    league.frozen = {FROZEN: None}
    league.p[n0] = 0.95
    league.p[n0 + "+habits"] = 0.05
    draws = [league.draw() for _ in range(2000)]
    h_share = sum(d == n0 + "+habits" for d in draws) / len(draws)
    assert h_share > 0.80, f"hard +habits opponent must dominate PFSP draw (got {h_share:.3f})"

    # 2. `0-vs-0` ties are skipped; tournament-return margin separates scores.
    league2 = League(Config(pfsp_rate=0.5), np.random.default_rng(0), tmp_path)
    ep = {"truncated": False, "seats": ["net:0", "a", "b", "c"]}
    league2.record(ep, [0.0, 4.0, 0.0, 0.0])
    assert "a" in league2.pending and "b" not in league2.pending and "c" not in league2.pending
    assert league2.pending["a"][0] < 0.05
    league2.pending.clear()
    league2.record(ep, [0.5, 0.0, 0.0, 0.0])
    assert 0.52 < league2.pending["a"][0] < 0.60, "0.5 VP timeout edge is slight, not 1.0"

    # 3. Flat checkpoints in one directory do not collide in `frozen_labels`.
    import shutil

    runs_dir = tmp_path / "runs"
    runs_dir.mkdir()
    p_a = runs_dir / "served-a.safetensors"
    p_b = runs_dir / "served-b.safetensors"
    shutil.copy(ckpts["v8"], p_a)
    shutil.copy(ckpts["v8"], p_b)
    tr = Trainer(Config(
        **FAST, out=str(tmp_path / "run"), league=True,
        opponents=f"{p_a},{p_b}", habit_seats=0.2,
    ))
    assert tr.league.frozen_labels == ["served-a@1", "served-b@1"]
    # Duplicate `best.safetensors` under same parent name deduplicates cleanly.
    d1, d2 = tmp_path / "x" / "dup", tmp_path / "y" / "dup"
    d1.mkdir(parents=True)
    d2.mkdir(parents=True)
    shutil.copy(ckpts["v8"], d1 / "best.safetensors")
    shutil.copy(ckpts["v8"], d2 / "best.safetensors")
    tr2 = Trainer(Config(
        **FAST, out=str(tmp_path / "run2"), league=True,
        opponents=f"{d1 / 'best.safetensors'},{d2 / 'best.safetensors'}",
    ))
    assert tr2.league.frozen_labels == ["dup@1", "dup@1#2"]

    # 4. Empty `nets` with `table_bots < n` still falls back to bots cleanly.
    bot_league = League(Config(league=True, table_bots=2), np.random.default_rng(0), tmp_path)
    seats4 = bot_league.spec(4)["seats"]
    assert len(seats4) == 4 and seats4.count("net:0") == 1


def test_sidecar_quarter_stratified_in_loop_critic_and_human_mix(tmp_path):
    assert [sidecar_bucket(t) for t in (1, 12, 13, 24, 25, 40, 41, 90)] == [0, 0, 1, 1, 2, 2, 3, 3]
    cfg = Config(
        **{**FAST, "games": 8, "steps": 32}, obs=7, mech=True, cross_attn=True,
        critic=True, critic_warmup=1, sidecar_per_game=8, sidecar_every=1, sidecar_batch=4,
        sidecar_human_rate=0.5, bc=",".join(WON_WHOLE), bc_coef=0.0,
        bc_held_games="2026-10-05T06-24", out=str(tmp_path),
    )
    tr = Trainer(cfg)
    assert not hasattr(tr, "update_sidecar"), "sidecar Critic updates are folded into update()"
    assert tr.human_critic_items, "non-holdout human games loaded into human_critic_items"
    held_only = load_human_critic(load_replays(WON_WHOLE[1]), 7, 0, ["2026-10-05T06-24"])
    assert held_only == [], "held-out human games are excluded from human_critic_items"

    samples, _ = tr.rollout()
    for open_res in tr.sidecar_open.values():
        assert len(open_res["buckets"]) == 4
        for bkt in open_res["buckets"]:
            assert len(bkt) <= 2
            for item in bkt:
                if item is not None:
                    assert "critic_row" in item and "critic_seat" in item

    before_c = snapshot_params(tr.critic)
    before_p = snapshot_params(tr.model)
    tr.critic.train()
    m = tr.update(tr.learner, samples[0], bc_coef=0.0)
    assert "dist_critic" in m and np.isfinite(m["dist_critic"])
    assert params_changed(before_c, tr.critic)
    assert not params_changed(before_p, tr.model), "critic_warmup freezes policy while updating Critic"


def test_kept_p24_config_logs_timeouts_turns_and_dedups_bc_replays(tmp_path):
    from train.data import timed_out

    assert timed_out({"truncated": False, "seats": ["a"] * 4, "oust_order": [0, 1], "half_vps": [0, 0, 4, 2]})
    assert not timed_out({"truncated": False, "seats": ["a"] * 4, "oust_order": [0, 1, 2], "half_vps": [1, 0, 0, 5]})
    assert not timed_out({"truncated": False, "seats": ["a"] * 4, "oust_order": [0, 1, 2, 3], "half_vps": [2, 2, 2, 2]})
    assert not timed_out({"truncated": True, "seats": ["a"] * 4, "oust_order": [], "half_vps": [0, 0, 0, 0]})

    base = json.loads(open(WON_WHOLE[0]).read())
    human = base["result"]["winner"]
    lost = {
        **base,
        "spec": {**base["spec"], "seed": 999_999},
        "result": {**base["result"], "winner": (human + 1) % 4},
    }
    short = {**base, "entries": base["entries"][: len(base["entries"]) // 2]}
    d = tmp_path / "rec"
    d.mkdir()
    (d / "a-short.json").write_text(json.dumps(short))
    (d / "b-full.json").write_text(json.dumps(base))
    (d / "c-lost.json").write_text(json.dumps(lost))
    loaded = load_replays(str(d))
    assert [p.name for p, _, _ in loaded] == ["b-full.json", "c-lost.json"]
    pairs, _, _, stopped, *_ = imitation(loaded, 8, 0)
    assert stopped == [] and pairs

    tr = Trainer(Config(
        **{**FAST, "games": 8, "steps": 32, "iterations": 1, "eval_every": 1, "eval_games": 4},
        obs=8, mech=True, cross_attn=True, combat_gate=True,
        logit_cap=15.0, z_loss_coef=1e-4, critic_warmup=0,
        out=str(tmp_path / "p24"),
    ))
    tr.run()
    row = json.loads((tmp_path / "p24" / "metrics.jsonl").read_text().splitlines()[-1])
    assert row["panics"] == 0 and row["timeouts"] == 0
    assert row["vs_bots4"]["timeouts"] == 0 and row["vs_bots4"]["turns"] > 0


def test_m6_training_loop_optimizations_parity(tmp_path):
    import mlx.optimizers as optim
    from mlx.utils import tree_map
    from train.batch import (
        OPT, act_lazy, collate_tokens, critic_chunks_lazy, eval_critic_chunks, unpack_act,
    )

    tr = Trainer(Config(
        **{**FAST, "games": 8, "steps": 8, "d": 16, "layers": 1, "minibatch": 4},
        obs=8, mech=True, cross_attn=True, combat_gate=True, critic_warmup=0,
        out=str(tmp_path / "opt_parity"),
    ))
    # Non-zero `host_agg` weights so pooling runs in both fp32 and bf16.
    tr.model.host_agg.weight = mx.random.normal(tr.model.host_agg.weight.shape) * 0.1
    mx.eval(tr.model.parameters())
    tr.model.eval()
    tr.critic.eval()

    # Step past Turn 1 so `with_seat_ash` and `host_agg` both run on live data.
    step_rng = np.random.default_rng(7)
    t_card = tr.model.t_card
    obs = tr.pool.observe()
    has_hosted = False
    for _ in range(250):
        obs = tr.pool.observe()
        tok_ids = obs["tok_ids"]
        has_ash = int(obs["ash_n"].sum()) > 0
        has_hosted = bool(((tok_ids[..., 0] == t_card) & (tok_ids[..., 2] > 0)).any())
        if has_ash and has_hosted:
            break
        tr.pool.act([int(step_rng.integers(int(n))) for n in obs["opt_n"]])
    assert int(obs["ash_n"].sum()) > 0 and has_hosted

    row_list = rows(obs)
    b = collate(row_list)
    t_args = collate_tokens(row_list)
    assert b["ash_ids"].shape[1] > 0

    # 1. `forward_aux` + `collate_tokens` matches `Policy(return_aux=True)`.
    _, _, aux_full = forward(tr.model, b, return_aux=True, drop_ids=False, dtype=mx.float32)
    aux_fast = tr.model.forward_aux(*t_args[:6], drop_ids=False, dtype=mx.float32,
                                    ash_ids=t_args[6], seat_ctx=t_args[7], obs_mech=t_args[8])
    mx.eval(*aux_full, *aux_fast)
    for x, y in zip(aux_full, aux_fast):
        assert np.allclose(np.asarray(x), np.asarray(y), atol=1e-6)

    # 2. `bfloat16` aggregation/pooling stays numerically faithful to `float32`.
    logits_f32, val_f32 = forward(tr.model, b, drop_ids=False, dtype=mx.float32)
    logits_bf16, val_bf16 = forward(tr.model, b, drop_ids=False, dtype=mx.bfloat16)
    mx.eval(logits_f32, val_f32, logits_bf16, val_bf16)
    valid = np.asarray(mx.arange(logits_f32.shape[1])[None, :] < b["opt_n"][:, None])
    assert np.allclose(np.asarray(logits_f32)[valid], np.asarray(logits_bf16)[valid], atol=5e-2)
    assert np.allclose(np.asarray(val_f32), np.asarray(val_bf16), atol=5e-2)

    # 3. `act_lazy`/`unpack_act` and `critic_chunks_lazy` match eager helpers.
    nets = {0: tr.model}
    a1, lp1, v1 = act(nets, obs, np.random.default_rng(77), budget=32_000_000)
    entries = act_lazy(nets, obs, np.random.default_rng(77), budget=32_000_000)
    mx.eval(*(t for _, a_m, lp_m, v_m in entries for t in (a_m, lp_m, v_m)))
    a2, lp2, v2 = unpack_act(len(obs["tok_n"]), entries)
    assert np.array_equal(a1, a2) and np.allclose(lp1, lp2) and np.allclose(v1, v2)

    idx = np.arange(len(obs["tok_n"]))
    c1 = eval_critic_chunks(tr.critic, obs, idx, budget=32_000_000)
    c_entries = critic_chunks_lazy(tr.critic, obs, idx, budget=32_000_000)
    mx.eval(*(v for _, v in c_entries))
    c2 = np.zeros(len(idx), np.float32)
    for sub, v in c_entries:
        c2[sub] = np.asarray(v, dtype=np.float32)
    assert np.allclose(c1, c2, atol=1e-6)

    # 4. Compiled gradient clipping matches `optim.clip_grad_norm(g, 1.0)`.
    g_p = tree_map(lambda v: mx.full(v.shape, 2.0, dtype=mx.float32), tr.model.parameters())
    g_c = tree_map(lambda v: mx.full(v.shape, 2.0, dtype=mx.float32), tr.critic.parameters())
    gp_ref, _ = optim.clip_grad_norm(g_p, 1.0)
    gc_ref, _ = optim.clip_grad_norm(g_c, 1.0)
    gp_cmp = tr.learner.clip_grads(g_p)
    gc_cmp = tr._clip_critic_grads(g_c)
    mx.eval(gp_ref, gc_ref, gp_cmp, gc_cmp)
    fp_ref = dict(tree_flatten(gp_ref))
    fp_cmp = dict(tree_flatten(gp_cmp))
    fc_ref = dict(tree_flatten(gc_ref))
    fc_cmp = dict(tree_flatten(gc_cmp))
    assert fp_ref and fc_ref and fp_ref.keys() == fp_cmp.keys() and fc_ref.keys() == fc_cmp.keys()
    for k in fp_ref:
        assert np.allclose(np.asarray(fp_cmp[k]), np.asarray(fp_ref[k]), atol=1e-6), k
    for k in fc_ref:
        assert np.allclose(np.asarray(fc_cmp[k]), np.asarray(fc_ref[k]), atol=1e-6), k

    # 5. `(tok_bucket, opt_bucket)` sort isolates rare wide-option rows.
    base_r = row_list[0]
    narrow_r = list(base_r)
    narrow_r[OPT] = np.zeros((4, base_r[OPT].shape[1]), np.int32)
    narrow_r = tuple(narrow_r)
    wide_r = list(base_r)
    wide_r[OPT] = np.zeros((100, base_r[OPT].shape[1]), np.int32)
    wide_r = tuple(wide_r)
    syn = [(narrow_r, 0, 0.0, 0.0, 0.0, None, None, None)] * 14 + [
        (wide_r, 0, 0.0, 0.0, 0.0, None, None, None)
    ] * 2
    mbs = tr.minibatches(syn)
    max_opts = sorted(max(syn[i][0][OPT].shape[0] for i in mb) for mb in mbs)
    assert max_opts == [4, 4, 4, 100], f"wide-option rows polluted narrow minibatches: {max_opts}"


def test_p24_holdouts_and_stage4_launcher_dry_run():
    import argparse
    import dataclasses
    import shlex
    import subprocess

    p22 = expand_held_games("@data/p22-holdout.txt")
    p23 = expand_held_games("@data/p23-holdout.txt")
    combined = expand_held_games("@data/p22-holdout.txt,@data/p23-holdout.txt")
    assert len(p22) == 24 and len(p23) == 24
    assert len(set(p22)) == 24 and len(set(p23)) == 24
    assert set(p22).isdisjoint(p23)
    assert combined == p22 + p23

    res = subprocess.run(
        ["bash", "scripts/stage4_p24.sh", "--dry-run"],
        check=True,
        capture_output=True,
        text=True,
    )
    parser = argparse.ArgumentParser()
    for f in dataclasses.fields(Config):
        kind = type(f.default)
        if kind is bool:
            kind = lambda s: s.lower() in ("1", "true", "yes")  # noqa: E731
        parser.add_argument("--" + f.name.replace("_", "-"), type=kind, default=f.default)

    ppo_cfgs = []
    for line in res.stdout.splitlines():
        if not line.startswith("+ "):
            continue
        tokens = shlex.split(line[2:])
        if "train.ppo" in tokens:
            args = tokens[tokens.index("train.ppo") + 1 :]
            ppo_cfgs.append(Config(**vars(parser.parse_args(args))))
    assert len(ppo_cfgs) == 2, "dry-run emits Phase 4A (d24) and Phase 4B (p24)"
    d24, p24 = ppo_cfgs
    assert d24.obs == 8 and d24.combat_gate and d24.critic_dist_align == 0.0
    assert d24.sidecar_human_rate == pytest.approx(0.10) and d24.teacher_logit_cap == pytest.approx(0.0)
    assert p24.obs == 8 and p24.combat_gate and p24.critic_dist_align == 0.0
    assert p24.resume == "runs/d24/model.safetensors"
    assert p24.sidecar_human_rate == pytest.approx(0.10) and p24.hybrid_snapshots
    assert p24.bc_held_games == "@data/p22-holdout.txt,@data/p23-holdout.txt"
    assert p24.bc_opponent_weights == "8f34b993=4,51de4a97=3,c35682a6=2"
    assert p24.start_opponent == "8f34b993,51de4a97"
    assert len(deck_list(p24.weak_decks)) == 38
    assert len(deck_list(p24.weak_matchup_decks)) == 13

