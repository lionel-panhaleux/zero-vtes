"""Tiny PPO runs end to end, evaluation included, and change the policy:
self-play, and the league (one learner seat, the exploiter, snapshots and
bots at 4- and 5-seat tables)."""

import importlib.util
import json
import pathlib

import numpy as np
import pytest
import torch
import zvtes_py

from train.league import EXP, EXPLOITER, FROZEN, League, deck_list
from train.model import remap_vocab
from train.ppo import (
    BIAS, CTX, FIELDS, HIDDEN, TEST_CLIENTS, Config, Trainer, act, batch_of, collate, collate_bias, deck_index, end,
    eval_tables, forward, games_weight, imitation, load_replays, made, rewards, sampling, shaped, start_won, step,
)


# Two human wins read whole on this engine, their winners on different
# decks, b's rushing and blocking. A record stopping partway has no winner
# to imitate (crates/host/tests/records.rs lists the stops): an engine
# change stopped this pair's predecessors twice (round 29, 34cdd29). The
# corpus' one other non-owner game reading whole, 5a98a36c, is a tie.
WON_WHOLE = (
    "data/records/zero-vtes-replay-2026-10-08T20-32-01-306Z.json",
    "data/records/zero-vtes-replay-2026-10-05T06-24-53-391Z.json",
)


def test_one_iteration(tmp_path):
    cfg = Config(
        games=8, steps=24, iterations=1, epochs=1, minibatch=64, d=32, layers=1,
        eval_every=1, eval_games=4, device="cpu", out=str(tmp_path), critic_warmup=0,
    )
    trainer = Trainer(cfg)
    before = [p.detach().clone() for p in trainer.model.parameters()]
    trainer.run()
    assert (tmp_path / "model.pt").exists() and (tmp_path / "best.pt").exists()
    assert trainer.learner.opt.param_groups[0]["lr"] == cfg.lr, "one iteration: no taper yet"
    saved = torch.load(tmp_path / "model.pt")
    assert "critic" in saved and "bots_mean" in open(tmp_path / "metrics.jsonl").read()
    assert any(not torch.equal(a, b) for a, b in zip(before, trainer.model.parameters()))


def test_league_iterations(tmp_path):
    cfg = Config(
        games=8, steps=24, iterations=2, epochs=1, minibatch=64, d=32, layers=1,
        eval_every=2, eval_games=4, device="cpu", out=str(tmp_path),
        league=True, snapshot_every=1, exploiter=True,
    )
    trainer = Trainer(cfg)
    before = [p.detach().clone() for p in trainer.exploiter.model.parameters()]
    trainer.run()
    assert trainer.league.learner_snapshots() == [1, 2]
    assert (tmp_path / "snapshots" / "1.pt").exists()
    assert any(
        not torch.equal(a, b) for a, b in zip(before, trainer.exploiter.model.parameters())
    ), "the exploiter trains"
    names = trainer.league.candidates()
    assert "aggro" in names and "net:2" in names
    for _ in range(20):
        seats = trainer.league.spec()["seats"]
        assert len(seats) in (4, 5)
        assert seats.count("net:0") == 1 and seats.count(EXP) == 1
    resumed = Trainer(Config(**{**vars(cfg), "iterations": 3, "resume": str(tmp_path / "model.pt")}))
    assert resumed.start == 3 and resumed.league.p == trainer.league.p


def test_beat_rates_move_once_per_iteration(tmp_path):
    cfg = Config(pfsp_rate=0.1, exploiter=True, exploiter_reset=100)
    league = League(cfg, np.random.default_rng(0), tmp_path)
    ep = {"truncated": False, "seats": ["net:0", "random", EXP, "aggro"]}
    for _ in range(30):
        league.record(ep, [3, 0, 2, 0])
    assert not league.step()
    assert league.p == {"random": 0.55, EXP: 0.55, "aggro": 0.55}
    league.p["random"] = 0.9
    assert "random" not in league.candidates(), "retired over retire_random"
    league.p[EXP] = 0.2
    assert league.step(), "an exploiter that beats the learner is retired"
    league.retire_exploiter(7, torch.nn.Linear(1, 1))
    assert f"net:{EXPLOITER + 7}" in league.candidates()
    assert league.p[f"net:{EXPLOITER + 7}"] == 0.2 and EXP not in league.p


def test_tournament_decks_train(tmp_path):
    cfg = Config(
        games=8, steps=16, iterations=1, epochs=1, minibatch=64, d=32, layers=1,
        eval_every=1, eval_games=4, device="cpu", out=str(tmp_path), decks="precons,twda",
    )
    trainer = Trainer(cfg)
    assert len(trainer.decks) >= 14 + 10
    trainer.run()
    try:
        Trainer(Config(**{**vars(cfg), "decks": "minis"}))
        raise AssertionError("minis are not legal decks")
    except ValueError:
        pass


def test_embeddings_follow_their_keys():
    types = torch.tensor([[0.0], [5.0]])
    old = {"vocab.weight": torch.tensor([[0.0], [1.0], [2.0]]), "token_type.weight": types,
           "opt_kind.weight": torch.tensor([[0.0], [7.0]]), "other": torch.ones(1)}
    fresh = {
        "vocab.weight": torch.full((4, 1), -1.0),
        "token_type.weight": torch.full((3, 1), -1.0),
        "opt_kind.weight": torch.full((4, 1), -1.0),
        "other": torch.zeros(1),
    }
    out = remap_vocab(old, ["none", "crypt:1", "library:9"], ["none", "crypt:1", "crypt:5", "library:9"], fresh)
    assert out["vocab.weight"].squeeze(1).tolist() == [0.0, 1.0, -1.0, 2.0]
    assert out["token_type.weight"].squeeze(1).tolist() == [0.0, 5.0, 0.0], "a new token type starts at zero"
    assert out["opt_kind.weight"].squeeze(1).tolist() == [0.0, 7.0, 0.0, 0.0], "so do new choice kinds"
    assert torch.equal(out["other"], old["other"])
    same = remap_vocab(old, ["none"], ["none"], fresh)
    assert len(same["token_type.weight"]) == 3 and torch.equal(same["vocab.weight"], old["vocab.weight"])
    assert len(same["opt_kind.weight"]) == 4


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
        games=8, steps=16, iterations=2, epochs=1, minibatch=64, d=32, layers=1,
        eval_every=10, eval_games=4, device="cpu", out=str(tmp_path),
        entropy_target=10.0, entropy_step=2.0, critic_warmup=0,
    )
    trainer = Trainer(cfg)
    trainer.run()
    # Entropy is always under 10: the coefficient doubled each iteration.
    assert abs(trainer.entropy_coef - cfg.entropy_coef * 4) < 1e-9


def test_the_critic_reads_every_hand_and_trains(tmp_path):
    cfg = Config(
        games=8, steps=24, iterations=1, epochs=1, minibatch=64, d=32, layers=1,
        eval_every=10, eval_games=4, device="cpu", out=str(tmp_path),
    )
    trainer = Trainer(cfg)
    obs = trainer.pool.observe()
    assert (obs["critic_tok_n"] >= obs["tok_n"]).all()
    assert (obs["critic_tok_n"] > obs["tok_n"]).any(), "other hands"
    # It starts as the policy's encoder and value head.
    policy = trainer.model.state_dict()
    for k, v in trainer.critic.state_dict().items():
        assert torch.equal(v, policy[k]), k
    before = [p.detach().clone() for p in trainer.critic.parameters()]
    policy_before = [p.detach().clone() for p in trainer.model.parameters()]
    trainer.run()
    assert any(not torch.equal(a, b) for a, b in zip(before, trainer.critic.parameters()))
    # Warming up: the policy is not updated.
    assert all(torch.equal(a, b) for a, b in zip(policy_before, trainer.model.parameters()))


def test_opponent_seats_are_mostly_bots(tmp_path):
    cfg = Config(bot_seats=0.6)
    league = League(cfg, np.random.default_rng(0), tmp_path)
    league.snapshots = {5: None, 6: None}
    draws = [league.draw() for _ in range(2000)]
    share = sum(d in ("aggro", "wall", "random") for d in draws) / len(draws)
    assert 0.55 < share < 0.65


def test_frozen_opponents(tmp_path):
    """`--opponents`: every other seat a frozen checkpoint, reading the
    encoding it was trained on; `best.pt` is selected against them; the
    bots evaluated only from each multiple of `bots_every`, and last."""
    small = dict(
        games=8, steps=16, iterations=1, epochs=1, minibatch=64, d=32, layers=1,
        eval_every=1, eval_games=4, device="cpu", best_seeds=1,
    )
    Trainer(Config(**small, obs=1, out=str(tmp_path / "old"))).run()
    cfg = Config(
        **{**small, "iterations": 3}, out=str(tmp_path / "new"), league=True, bots_every=2,
        opponents=str(tmp_path / "old" / "model.pt"), resume=str(tmp_path / "old" / "model.pt"),
    )
    trainer = Trainer(cfg)
    assert trainer.legacy == [FROZEN] and trainer.warmup == cfg.critic_warmup, "a new input"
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
    assert set(row["pfsp"]) <= {"old@1"}
    assert trainer.league.frozen_labels == ["old@1"]


def test_a_v3_learner_from_a_v2_checkpoint(tmp_path):
    """`--obs 3` resumed from a `V2` run, that run frozen: the same weights
    (the deck pooled needs none), the critic warmed up again (a new input),
    the frozen network still reading `V2`; two learner seats a table."""
    small = dict(
        games=8, steps=16, iterations=1, epochs=1, minibatch=64, d=32, layers=1,
        eval_every=1, eval_games=4, device="cpu", best_seeds=1, critic_warmup=1,
    )
    Trainer(Config(**small, obs=2, out=str(tmp_path / "old"))).run()
    old = str(tmp_path / "old" / "model.pt")
    cfg = Config(
        **{**small, "iterations": 3}, obs=3, out=str(tmp_path / "new"), league=True,
        opponents=old, resume=old, learner_seats=2,
    )
    trainer = Trainer(cfg)
    assert trainer.net_obs == [(FROZEN, 2)] and trainer.warmup == 1
    assert all(trainer.league.spec()["seats"].count("net:0") == 2 for _ in range(20))
    # Paired: the second learner seat across the table, at 4 and 5 seats.
    trainer.cfg.partner_rate = 1.0
    for n in (4, 5) * 10:
        seats = trainer.league.spec(n)["seats"]
        a, b = [i for i, s in enumerate(seats) if s == "net:0"]
        assert (b - a) % n in range(2, n - 1)
    trainer.cfg.partner_rate = 0.0
    trainer.run()
    rows = [json.loads(line) for line in open(tmp_path / "new" / "metrics.jsonl").read().splitlines()]
    assert rows[-1]["iteration"] == 3 and "vs_frozen4" in rows[-1]


def test_habit_seats_and_starts(tmp_path):
    """`--habit-seats`: frozen opponents with the punishing habits, beat
    rates apart, evaluated as `vs_habits4/5`; `--starts`/`--start-tables`:
    tables begun from the owner's games; the learner's habits logged."""
    small = dict(
        games=8, steps=16, iterations=1, epochs=1, minibatch=64, d=32, layers=1,
        eval_every=1, eval_games=4, device="cpu", best_seeds=1,
    )
    Trainer(Config(**small, out=str(tmp_path / "old"))).run()
    cfg = Config(
        **small, out=str(tmp_path / "new"), league=True,
        opponents=str(tmp_path / "old" / "model.pt"), habit_seats=0.5,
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
    assert set(row["pfsp"]) <= {"old@1", "old@1+habits"}


def test_starts_from_the_human_wins_in_the_winners_seat(tmp_path):
    """`--start-winner`: only the humans' wins start tables, the learner in
    the winner's seat; `--bc-held-games` keeps games out of the starts and
    `--held-games` evaluates from them, game by game."""
    a, b, c, d = (json.loads(open(f"data/records/zero-vtes-replay-{t}.json").read()) for t in (
        "2026-10-04T12-09-51-567Z", "2026-10-04T19-47-18-904Z", "2026-10-05T06-24-53-391Z",
        "2026-10-08T20-32-01-306Z"))
    human = [i for i, s in enumerate(b["spec"]["seats"]) if s["player"]["type"] == "human"][0]
    bot = (human + 1) % len(b["spec"]["seats"])
    harvest = tmp_path / "harvest"
    harvest.mkdir()
    lost = {**b, "result": {**b["result"], "winner": bot}}
    for name, game in (("won", a), ("lost", lost), ("held-a", c), ("held-b", d)):
        (harvest / f"{name}.json").write_text(json.dumps(game))
    small = dict(games=8, steps=160, iterations=1, epochs=1, minibatch=64, d=32, layers=1,
                 eval_every=1, eval_games=4, device="cpu", best_seeds=1, seed=1)
    Trainer(Config(**{**small, "steps": 16}, out=str(tmp_path / "old"))).run()
    run = dict(league=True, opponents=str(tmp_path / "old" / "model.pt"), starts=str(harvest),
               start_tables=1.0, bc_held_games="held")
    plain = Trainer(Config(**small, out=str(tmp_path / "plain"), **run))
    assert [p.name for p, _, _ in plain.starts] == ["lost.json", "won.json"], "a held-out game is no start"
    cfg = Config(**small, out=str(tmp_path / "new"), **run, start_winner=True, held_games=4, keep_evals=True)
    trainer = Trainer(cfg)
    assert [p.name for p, _, _ in trainer.starts] == ["won.json"]
    winners = [c["result"]["winner"], d["result"]["winner"]]
    assert [(r[0].name, w) for r, w in trainer.held_starts] == list(zip(["held-a.json", "held-b.json"], winners))
    for spec in (trainer.spec() for _ in range(8)):
        assert spec["start"] == 0 and spec["seats"][a["result"]["winner"]] == "net:0"
        assert spec["seats"].count("net:0") == 1
    for g, table in enumerate(trainer.held_tables(4)):
        assert table["start"] == g % 2 and table["seats"][winners[g % 2]] == "net:0"
        assert table["seats"].count("net:0") == 1
    trainer.run()
    row = json.loads(open(tmp_path / "new" / "metrics.jsonl").read().splitlines()[-1])
    assert row["vs_held"].keys() == {"vps", "gw", "vps_2se", "gw_2se", "truncated", "by_start"}
    assert {k: v[1] for k, v in row["vs_held"]["by_start"].items()} == {"0": 2, "1": 2}
    assert 0 < row["start_won"] <= row["starts"]
    assert (tmp_path / "new" / "it-1.pt").exists()
    for bad in (dict(league=True, opponents=run["opponents"]), dict(starts=str(harvest), bc_held_games="held")):
        with pytest.raises(ValueError):
            Trainer(Config(**small, out=str(tmp_path / "bad"), held_games=4, **bad))


def test_start_won_is_the_learners_win():
    ep = {"start": (0, 10), "seats": [f"net:{FROZEN}", "net:0", f"net:{FROZEN}", f"net:{FROZEN}"], "half_vps": [0, 6, 2, 0]}
    assert start_won(ep)
    assert not start_won({**ep, "half_vps": [6, 0, 2, 0]}), "another seat's"
    assert not start_won({k: v for k, v in ep.items() if k != "start"}), "a game from the deal"


# Near zero for the tests comparing whole games whatever the action seed, and
# its inverse the scale that makes the learner's choices sure: two copies of
# a card are two options alike but for their slot (rules-qa 107.31), which an
# untrained network can score 6e-4 apart; 1e-3 leaves such a pair to chance.
NEAR_ZERO = 1e-8


def served_trainers(tmp_path, t, steps=16):
    """Two trainers with one pool and different action seeds, the frozen
    seats at temperature `t`."""
    small = dict(games=8, steps=steps, iterations=1, epochs=1, minibatch=64, d=32, layers=1,
                 eval_every=1, eval_games=4, device="cpu", best_seeds=1, budget=3000)
    Trainer(Config(**small, out=str(tmp_path / "old"))).run()
    out = []
    for k in (1, 2):
        trainer = Trainer(Config(**small, out=str(tmp_path / f"new{t}{k}"), league=True, served_temperature=t,
                                 opponents=str(tmp_path / "old" / "model.pt")))
        trainer.rng = np.random.default_rng(k)
        out.append(trainer)
    return out


def test_the_served_temperature_in_rollouts(tmp_path):
    """Frozen seats sample at `--served-temperature` in the rollout, the
    learner at 1. The learner's choices made certain, near zero the same games
    stand after a few steps whatever the action seed; at 1 the frozen seats'
    sampling parts them, and near zero the learner's own sampling does.
    (Later on, two options scored the same keep sampling at any temperature.)"""
    def after(t, certain=True):
        out = []
        for trainer in served_trainers(tmp_path, t, steps=8):
            if certain:
                with torch.no_grad():
                    trainer.model.score[-1].weight.mul_(1 / NEAR_ZERO)
            trainer.rollout()
            out.append(trainer.pool.observe()["tok_ids"])
        return out

    assert np.array_equal(*after(NEAR_ZERO))
    assert not np.array_equal(*after(1.0))
    assert not np.array_equal(*after(NEAR_ZERO, certain=False))


def test_the_served_temperature_in_evaluation(tmp_path):
    """Every seat, the learner too, plays at `--served-temperature` in
    evaluation: near zero the same tables end alike whatever the action seed."""
    def results(t):
        trainer = served_trainers(tmp_path, t)[0]
        tables = [{"seats": seats} for seats in eval_tables([f"net:{FROZEN}"] * 3, 8)]
        return [json.dumps(trainer.played(trainer.eval_pool(tables, 0), 8, seed)) for seed in (1, 2, 3)]

    assert len(set(results(NEAR_ZERO))) == 1
    assert len(set(results(1.0))) > 1


def test_the_served_temperature(tmp_path):
    """`act` divides after the nudges; `temperatures` names the frozen seats
    in training and every seat in evaluation."""
    small = dict(games=8, steps=16, iterations=1, epochs=1, minibatch=64, d=32, layers=1,
                 eval_every=1, eval_games=4, device="cpu", best_seeds=1)
    Trainer(Config(**small, out=str(tmp_path / "old"))).run()
    trainer = Trainer(Config(**small, out=str(tmp_path / "new"), league=True, served_temperature=0.5,
                             opponents=str(tmp_path / "old" / "model.pt")))
    assert trainer.temperatures(False) == {FROZEN: 0.5}
    assert trainer.temperatures(True) == {0: 0.5, FROZEN: 0.5}
    assert Trainer(Config(**small, out=str(tmp_path / "t1"))).temperatures(True) is None
    model, obs = trainer.model, trainer.pool.observe()
    obs["agent"] = np.zeros_like(obs["agent"])
    batch = batch_of(shaped({k: obs[k] for k in (*FIELDS, "tok_n", "opt_n", "deck_n", "ctx")}, np.arange(len(obs["tok_n"]))),
                     trainer.device)
    with torch.no_grad():
        logits = forward(model, batch)[0][: len(obs["tok_n"]), : obs["opt_ids"].shape[1]].float()
    logits = logits + torch.from_numpy(obs["opt_bias"])
    best, lp_best, _ = act({0: model}, obs, trainer.device, np.random.default_rng(1), {0: 1e-4})
    # An untrained network may score two options within 1e-4 of each other,
    # which this temperature cannot make certain: only clear favourites count.
    top = logits.topk(2, dim=1).values
    clear = ((top[:, 0] - top[:, 1]) > 0.01).numpy()
    assert clear.mean() > 0.5, "most rows have a clear favourite"
    assert (best[clear] == logits.argmax(1).numpy()[clear]).all() and np.allclose(lp_best[clear], 0, atol=1e-6)
    _, lp, _ = act({0: model}, obs, trainer.device, np.random.default_rng(1))
    assert (lp < -1e-3).any(), "at 1 the same options are sampled from their distribution"


def test_a_held_out_game_starts_no_table(tmp_path):
    """`--bc-held-games`: what `humanset` scores a network on stays out of
    the starts as it stays out of imitation."""
    harvest = tmp_path / "harvest"
    harvest.mkdir()
    for name, t in (("kept", "2026-10-04T19-47-18-904Z"), ("held", "2026-10-05T06-24-53-391Z")):
        (harvest / f"{name}.json").write_text(open(f"data/records/zero-vtes-replay-{t}.json").read())
    cfg = dict(games=4, steps=4, d=16, layers=1, device="cpu", starts=str(harvest), start_tables=0.5)
    assert len(Trainer(Config(**cfg, out=str(tmp_path / "all"))).starts) == 2
    trainer = Trainer(Config(**cfg, out=str(tmp_path / "t"), bc_held_games="held"))
    assert [p.name for p, _, _ in trainer.starts] == ["kept.json"]


def test_habit_seats_need_frozen_opponents(tmp_path):
    with pytest.raises(ValueError):
        Trainer(Config(games=8, d=32, layers=1, device="cpu", out=str(tmp_path), habit_seats=0.5))


def test_nudges_fade(tmp_path):
    from train.ppo import nudges

    cfg = Config(rescue_bonus=2.0, pass_bonus=4.0, nudge_from=100, nudge_until=200)
    assert [nudges(cfg, it)["rescue"] for it in (50, 100, 150, 200, 300)] == [2.0, 2.0, 1.0, 0.0, 0.0]
    assert nudges(cfg, 150) == {"rescue": 1.0, "pass": 2.0, "reaction": 0.0, "bleed": 0.0, "idle": 0.0, "draw": 0.0, "stuck": 0.0, "nightmare": 0.0}
    assert nudges(Config(reaction_bonus=1.5), 10_000)["reaction"] == 1.5
    small = dict(
        games=8, steps=16, iterations=1, epochs=1, minibatch=64, d=32, layers=1,
        eval_every=1, eval_games=4, device="cpu", best_seeds=1, critic_warmup=0,
    )
    Trainer(Config(**small, out=str(tmp_path), rescue_bonus=1.5, pass_bonus=3.0)).run()
    row = json.loads(open(tmp_path / "metrics.jsonl").read().splitlines()[-1])
    assert row["nudges"] == {"rescue": 1.5, "pass": 3.0, "reaction": 0.0, "bleed": 0.0, "idle": 0.0, "draw": 0.0, "stuck": 0.0, "nightmare": 0.0} and "habits" in row


def test_imitation_holds_out_named_games():
    """p10 (the plan): the games named held out, the rest trained on; a
    name matching no game refused."""
    a = "data/records/zero-vtes-replay-2026-10-08T20-32-01-306Z.json"
    b = "data/records/zero-vtes-replay-2026-10-09T21-51-54-561Z.json"
    replays = load_replays(",".join([a, b]))
    train, held, names, _, _, _, _ = imitation(replays, 3, 8, ["2026-10-09T21-51"])
    assert names == ["zero-vtes-replay-2026-10-09T21-51-54-561Z.json"]
    assert train and held
    alone, _, _, _, _, _, _ = imitation(replays[:1], 3, 8)
    assert len(train) == len(alone)
    with pytest.raises(ValueError, match="no replay"):
        imitation(replays, 3, 8, ["1999-01-01"])


def test_imitation_leaves_out_a_game_read_partway(tmp_path):
    """A game the engine stops reading partway (a rules change since it was
    played) gives no choice, held out or not, and is named: imitation
    would otherwise train on its prefix and shrink the held-out set unseen."""
    path = "data/records/zero-vtes-replay-2026-10-08T20-32-01-306Z.json"
    game = json.loads(open(path).read())
    entries = made(game)
    entries[len(entries) // 2]["seat"] = (entries[len(entries) // 2]["seat"] + 1) % 4
    cut = tmp_path / "cut.json"
    cut.write_text(json.dumps(game))
    assert "stopped" in zvtes_py.replay_decisions(cut.read_text(), 3)
    # Loaded apart: the same game twice is read once.
    replays = load_replays(path) + load_replays(str(cut))
    whole, _, _, none, _, _, _ = imitation(replays[:1], 3, 0)
    train, held, names, stopped, _, _, _ = imitation(replays, 3, 0, ["cut"])
    assert none == [] and stopped == ["cut.json"]
    assert len(train) == len(whole) and held == [] and names == []
    train, _, _, stopped, _, _, _ = imitation(replays, 3, 0)
    assert stopped == ["cut.json"] and len(train) == len(whole)


def test_imitation_excludes_imputed_passes_and_keeps_downstream_choices(tmp_path):
    """Generic `Pass`-imputation marks auto-imputed passes `imputed=True`:
    `imitation()` excludes them from BC loss while preserving every downstream
    human decision."""
    path = "data/records/5a98a36c86873c35.json"
    rec = json.loads(open(path).read())
    human = next(s for s, seat in enumerate(rec["spec"]["seats"]) if seat["player"]["type"] == "human")
    rec["result"] = {
        "vp_halves": [6 if s == human else 0 for s in range(len(rec["spec"]["seats"]))],
        "winner": human,
        "reason": {"type": "last_standing"},
        "turns": rec["result"]["turns"],
    }
    base = tmp_path / "whole.json"
    base.write_text(json.dumps(rec))
    whole, _, _, stopped0, _, _, _ = imitation(load_replays(str(base)), 3, 0)
    assert whole and stopped0 == []
    # Remove a human Pass decision with >= 2 shown alternatives so it would have
    # been a BC training row before deletion.
    ref = zvtes_py.replay_decisions(json.dumps(rec), 3)["decisions"]
    target = next(
        d["entry"]
        for d in ref
        if d["chosen"] is not None
        and d["seat"] == human
        and len(d["options"]) > 1
        and rec["entries"][d["entry"]]["choice"]["kind"] == "pass"
        and not rec["entries"][d["entry"]].get("shown")
    )
    rec["entries"].pop(target)
    edited = tmp_path / "imputed.json"
    edited.write_text(json.dumps(rec))
    rows, _, _, stopped, _, _, _ = imitation(load_replays(str(edited)), 3, 0)
    assert stopped == []
    assert len(rows) == len(whole) - 1


def test_imitation_keeps_the_winners_shown_choices(tmp_path):
    """Owner, 2026-10-15: only the human who won a game played out is
    imitated (a lost, unfinished or abandoned game gives nothing, its
    leader recorded as winner or not), and an option the human's settings
    hid (the record's `shown`) gets no probability in the target, read from
    the entry each decision took (`replay_decisions`' `entry`): never by
    position, which a decision read past shifts."""
    path = "data/records/zero-vtes-replay-2026-10-08T20-32-01-306Z.json"
    game = json.loads(open(path).read())
    human = game["result"]["winner"]
    assert human not in {b["seat"] for b in game["bots"]}
    won, _, _, _, _, _, _ = imitation(load_replays(path), 3, 0)
    assert won
    for name, result in (
        ("lost", {**game["result"], "winner": (human + 1) % 4}),
        ("unfinished", None),
        ("abandoned", {**game["result"], "reason": {"type": "abandoned", "seat": (human + 1) % 4}}),
    ):
        p = tmp_path / f"{name}.json"
        p.write_text(json.dumps({**game, "result": result}))
        assert imitation(load_replays(str(p)), 3, 0)[0] == [], name
    # The human's last decision with three options or more, after a
    # rider's order the reader reads past (Anarch Revolt's burn ordered
    # among the unlock riders before rules-qa 88.5): its entry is not the
    # n-th decision entry, so pairing by position would put its `shown`
    # elsewhere. One option hidden.
    told = [d for d in zvtes_py.replay_decisions(open(path).read(), 3)["decisions"] if d["chosen"] is not None]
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
    biased = [(r, c) for r, c in imitation(load_replays(str(hid)), 3, 0)[0] if (r[BIAS] < 0).any()]
    assert len(biased) == 1 and biased[0][1] == chosen
    row = biased[0][0]
    assert (row[BIAS] == 0).sum() == n - 1 and row[BIAS][(chosen + 1) % n] == HIDDEN
    # The row is that decision's.
    assert row[0].shape == told[k]["tok_ids"].shape and (row[0] == told[k]["tok_ids"]).all()
    assert (row[2] == told[k]["opt_ids"]).all()
    # A `shown` that would hide the choice or name an option past the end
    # (the replay's options moved), or one an undo took back: never read.
    for stale in ([(chosen + 1) % n], [chosen, n]):
        entry["shown"] = stale
        hid.write_text(json.dumps(game))
        assert not any((r[BIAS] < 0).any() for r, _ in imitation(load_replays(str(hid)), 3, 0)[0])
    entry["shown"] = [i for i in range(n) if i != (chosen + 1) % n]
    at = game["entries"].index(entry)
    redo = {k: v for k, v in entry.items() if k != "shown"}
    game["entries"][at + 1 : at + 1] = [{"type": "undo", "seat": human, "at": entry["at"], "to": entry["decision"]}, redo]
    hid.write_text(json.dumps(game))
    assert [e["option"] for e in made(game)] == [e["option"] for e in entries]
    assert not any((r[BIAS] < 0).any() for r, _ in imitation(load_replays(str(hid)), 3, 0)[0])
    # In the loss: an option alone shown has all the probability.
    trainer = Trainer(Config(games=2, steps=4, d=16, layers=1, device="cpu", out=str(tmp_path / "t")))
    alone = row[:BIAS] + (np.where(np.arange(n) == chosen, 0, HIDDEN).astype(np.float32), row[CTX])
    nll, acc = trainer.imitation_loss(trainer.learner.model, [(alone, chosen)])
    assert nll.item() < 1e-4 and acc == 1.0


def test_imitation_every_kth_minibatch(tmp_path):
    """`bc_every` k: the imitation term on every k-th minibatch (by the
    count of minibatches across epochs), at k times its weight."""
    record = "data/records/zero-vtes-replay-2026-10-08T20-32-01-306Z.json"
    small = dict(
        games=8, steps=32, iterations=1, epochs=2, minibatch=32, d=16, layers=1, device="cpu",
        eval_every=0, bc=record, bc_coef=0.1, bc_batch=8, critic_warmup=0,
    )
    seen = {}
    for k in (1, 3):
        trainer = Trainer(Config(**small, bc_every=k, out=str(tmp_path / f"k{k}")))
        calls, real = [], trainer.imitation_loss

        def counted(model, pairs, real=real, calls=calls):
            calls.append(len(pairs))
            return real(model, pairs)

        trainer.imitation_loss = counted
        samples, _ = trainer.rollout()
        trainer.update(trainer.learner, samples[0])
        steps = small["epochs"] * len(list(trainer.minibatches(samples[0])))
        seen[k] = (len(calls), steps)
    assert seen[1][0] == seen[1][1] and seen[1][1] > 3
    assert seen[3][0] == -(-seen[3][1] // 3)
    with pytest.raises(ValueError, match="bc-every"):
        Trainer(Config(**small, bc_every=0, out=str(tmp_path / "zero")))


def test_imitation_and_weak_decks(tmp_path):
    """p9 (owner, 2026-10-10): the cross-entropy on the owner's choices
    trained and logged (held-out games apart), a game exported twice read
    once, the learner given a weak deck (in a start, seated at one)."""
    small = dict(
        games=8, steps=16, iterations=1, epochs=1, minibatch=64, d=32, layers=1,
        eval_every=1, eval_games=4, device="cpu", best_seeds=1,
    )
    Trainer(Config(**small, out=str(tmp_path / "old"))).run()
    # The owner at seat 2, on deck 28 (a weak deck here).
    start = "data/records/zero-vtes-replay-2026-10-10T18-44-21-018Z.json"
    # The game recorded twice: early (a start of its decisions), then whole.
    game = json.loads(open(start).read())
    early = {**game, "entries": game["entries"][:100], "result": None}
    twice = [tmp_path / "a.json", tmp_path / "b.json"]
    twice[0].write_text(json.dumps(early))
    twice[1].write_text(json.dumps(game))
    assert [p.name for p, _, _ in load_replays(",".join(map(str, twice)))] == ["b.json"]
    cfg = Config(
        **small, out=str(tmp_path / "new"), league=True, opponents=str(tmp_path / "old" / "model.pt"),
        bc=",".join([start, "data/records/zero-vtes-replay-2026-10-09T21-51-54-561Z.json"]),
        bc_coef=0.1, bc_holdout=2, bc_batch=32,
        weak_decks="28,5", weak_rate=0.5, starts=start, start_tables=0.3, bots_every=0, critic_warmup=0,
        bc_weak_weight=3.0,
    )
    trainer = Trainer(cfg)
    assert trainer.bc and trainer.bc_held
    assert trainer.bc_p is not None and len(trainer.bc_p) == len(trainer.bc)
    specs = [trainer.spec() for _ in range(80)]
    for spec in specs:
        if "start" in spec:
            assert spec["seats"].index("net:0") == 2
        elif "decks" in spec:
            assert spec["decks"][spec["seats"].index("net:0")] in (28, 5)
            assert sum(d is not None for d in spec["decks"]) == 1
    assert any("decks" in s for s in specs) and any("decks" not in s and "start" not in s for s in specs)
    trainer.run()
    row = json.loads(open(tmp_path / "new" / "metrics.jsonl").read().splitlines()[-1])
    assert {"bc_nll", "bc_val_nll", "bc_val_acc", "bc_fit_nll"} <= set(row)
    assert "vs_bots4" not in row, "bots_every 0: no bots once frozen opponents select"


def test_imitation_draws_the_weak_decks_choices_more_often():
    """p14 (owner, 2026-10-21): each trained choice carries its winner's
    deck, and the minibatches draw a weak deck's choices `bc_weak_weight`
    times as often as the others."""
    a = "data/records/zero-vtes-replay-2026-10-08T20-32-01-306Z.json"
    b = "data/records/zero-vtes-replay-2026-10-04T19-47-18-904Z.json"
    replays = load_replays(",".join([a, b]))
    train, _, _, _, decks, sources, combat = imitation(replays, 3, 0)
    assert len(decks) == len(train)
    first = [deck_index(json.loads(t)["spec"]["seats"][json.loads(t)["result"]["winner"]]) for _, t, _ in replays]
    assert set(decks) == set(first)
    weak = [first[0]]
    assert sampling(decks, weak, 1.0, sources, {}, combat, 1.0) is None
    p = sampling(decks, weak, 4.0, sources, {}, combat, 1.0)
    assert p.sum() == pytest.approx(1.0)
    on, off = [x for x, d in zip(p, decks) if d in weak], [x for x, d in zip(p, decks) if d not in weak]
    assert on and off and min(on) == pytest.approx(4 * max(off))


def test_the_owners_games_weighted(tmp_path):
    """The training board's "The owner's games weighted up in --bc": named
    games' winners drawn `W` times as often (no record names its player:
    a player's games named by game, a prefix or an id), times a weak deck's
    weight."""
    # Both are the owner's (`zero-vtes-replay`), so the prefix weighs both:
    # `a` is named by its id.
    a, b = WON_WHOLE
    replays = load_replays(",".join([a, b]))
    train, _, _, _, decks, sources, combat = imitation(replays, 3, 0)
    assert len(sources) == len(train) and set(sources) == {pathlib.Path(a).name, pathlib.Path(b).name}
    assert games_weight("zero-vtes-replay=3") == {"zero-vtes-replay": 3.0}
    owner = games_weight("2026-10-08T20-32-01=3")
    assert sampling(decks, [], 1.0, sources, {}, combat, 1.0) is None
    p = sampling(decks, [], 1.0, sources, owner, combat, 1.0)
    mine = [x for x, s in zip(p, sources) if "2026-10-08T20-32-01" in s]
    other = [x for x, s in zip(p, sources) if "2026-10-08T20-32-01" not in s]
    assert mine and other and min(mine) == pytest.approx(3 * max(other))
    weak = [decks[sources.index(pathlib.Path(b).name)]]
    both = sampling(decks, weak, 2.0, sources, owner, combat, 1.0)
    assert max(both) / min(both) == pytest.approx(3 / 2), "each its own weight, multiplied"
    for bad in ("zero-vtes-replay", "x=0", "=2", "x=nan", "x=inf", "x=-1"):
        with pytest.raises(ValueError):
            games_weight(bad)
    small = dict(games=4, steps=4, d=16, layers=1, device="cpu", bc=",".join([a, b]), bc_coef=0.1, bc_holdout=0)
    trainer = Trainer(Config(**small, out=str(tmp_path / "t"), bc_games_weight="2026-10-08T20-32-01=3"))
    assert trainer.bc_p is not None and np.allclose(trainer.bc_p, p)
    with pytest.raises(ValueError, match="no trained game"):
        Trainer(Config(**small, out=str(tmp_path / "u"), bc_games_weight="1999-01-01=3"))


def test_imitation_draws_the_combat_entries_more_often(tmp_path):
    """p19 (owner, 2026-11-12): `replay_decisions` flags a choice entering
    a combat (a block, or a rush declared in the acting seat's minion phase,
    as `waste` counts one), and the minibatches draw the winners' combat
    entries `bc_combat_weight` times as often, times the other weights."""
    a, b = WON_WHOLE
    taken = [d for d in zvtes_py.replay_decisions(open(b).read(), 3)["decisions"] if d["chosen"] is not None]
    assert all(d["combat"] for d in taken if d["choice"].startswith("Block with"))
    rushes = [d for d in taken if d["combat"] and not d["choice"].startswith("Block with")]
    assert rushes and all(d["window"] == "minion_phase" for d in rushes)
    assert any(not d["combat"] and d["window"] == "minion_phase" for d in taken)
    replays = load_replays(",".join([a, b]))
    train, _, _, _, decks, sources, combat = imitation(replays, 3, 0)
    assert len(combat) == len(train) and any(combat) and not all(combat)
    assert sampling(decks, [], 1.0, sources, {}, combat, 1.0) is None
    p = sampling(decks, [], 1.0, sources, {}, combat, 3.0)
    on, off = [x for x, c in zip(p, combat) if c], [x for x, c in zip(p, combat) if not c]
    assert min(on) == pytest.approx(3 * max(off))
    weak = [decks[sources.index(pathlib.Path(b).name)]]
    both = sampling(decks, weak, 2.0, sources, {}, combat, 3.0)
    assert max(both) / min(both) == pytest.approx(6), "each its own weight, multiplied"
    small = dict(games=4, steps=4, d=16, layers=1, device="cpu", bc=",".join([a, b]), bc_coef=0.1, bc_holdout=0)
    trainer = Trainer(Config(**small, out=str(tmp_path / "t"), bc_combat_weight=3.0))
    assert np.allclose(trainer.bc_p, p)


def test_frozen_seats_play_the_opponent_decks(tmp_path):
    """p19 (owner, 2026-11-12): a share `--opponent-deck-rate` of the
    frozen seats (with habits too) at a table not begun from a human game
    plays one of `--opponent-decks`; the learner's deck is drawn as ever."""
    small = dict(games=4, steps=8, iterations=1, epochs=1, minibatch=64, d=32, layers=1,
                 eval_every=1, eval_games=4, device="cpu", best_seeds=1)
    Trainer(Config(**small, out=str(tmp_path / "old"))).run()
    cfg = Config(**small, out=str(tmp_path / "new"), league=True, opponents=str(tmp_path / "old" / "model.pt"),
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
    # Potential-based shaping (Ng 1999; DESIGN §11.2 "The critic against
    # the position"): over a game the shaped rewards sum to the result
    # less coef × Φ at the first decision, whatever Φ between.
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
    # p9-p15's reward (owner, 2026-10-10): a launch omitting the flag keeps it.
    ep = {"half_vps": [6, 2, 0, 0]}
    assert np.allclose(rewards(ep, Config().gw_weight), [8 / 5, 1 / 5, 0, 0])


def test_shaping_trains(tmp_path):
    names = zvtes_py.position_names()
    rng = np.random.default_rng(4)
    phi = {"names": names, "weights": rng.normal(size=len(names)).tolist(), "intercept": 0.1, "gw_weight": 5.0}
    (tmp_path / "phi.json").write_text(json.dumps(phi))
    small = dict(games=8, steps=24, iterations=1, epochs=1, minibatch=64, d=32, layers=1,
                 eval_every=1, eval_games=4, device="cpu", critic_warmup=0)
    cfg = Config(**small, out=str(tmp_path / "run"), shaping=str(tmp_path / "phi.json"))
    trainer = Trainer(cfg)
    phi_now = trainer.potentials(trainer.pool.observe())
    assert phi_now.shape == (8,) and np.abs(phi_now).sum() > 0
    trainer.run()
    assert (tmp_path / "run" / "model.pt").exists()
    # Turning shaping on moves the critic's returns: it warms up again.
    plain = Config(**small, out=str(tmp_path / "plain"))
    Trainer(plain).run()
    resumed = Trainer(Config(**{**vars(cfg), "out": str(tmp_path / "on"), "critic_warmup": 3,
                                "resume": str(tmp_path / "plain" / "model.pt")}))
    assert resumed.warmup == 3
    # The same potential under another path is not a new one.
    (tmp_path / "copy.json").write_text((tmp_path / "phi.json").read_text())
    same = Trainer(Config(**{**vars(cfg), "out": str(tmp_path / "same"), "critic_warmup": 3,
                             "shaping": str(tmp_path / "copy.json"), "resume": str(tmp_path / "run" / "model.pt")}))
    assert same.warmup == 0
    for bad in ({**phi, "gw_weight": 2.0}, {**phi, "names": names[::-1]}):
        (tmp_path / "bad.json").write_text(json.dumps(bad))
        with pytest.raises(ValueError):
            Trainer(Config(**small, out=str(tmp_path / "bad"), shaping=str(tmp_path / "bad.json")))


def test_shaping_by_a_value_network(tmp_path):
    # The bench's third variant (training board): Φ a `train.value fit`
    # network on the omniscient view, the learner's rows its own values;
    # named by its file's hash, refused at another game-win weight or
    # without the critic's tokens.
    from train.model import Critic

    schema = json.loads(zvtes_py.schema())
    torch.manual_seed(5)
    net = Critic(schema, d=32, layers=1)
    saved = {"value": net.state_dict(), "size": {"d": 32, "layers": 1}, "vocab": zvtes_py.vocab_keys(), "gw_weight": 5.0}
    torch.save(saved, tmp_path / "v.pt")
    small = dict(games=8, steps=24, iterations=1, epochs=1, minibatch=64, d=32, layers=1,
                 eval_every=1, eval_games=4, device="cpu", critic_warmup=0)
    cfg = Config(**small, out=str(tmp_path / "run"), shaping=str(tmp_path / "v.pt"))
    trainer = Trainer(cfg)
    obs = trainer.pool.observe()
    phi = trainer.potentials(obs)
    assert np.allclose(phi, trainer.critic_values(obs, np.zeros(8, np.float32), trainer.phi_net))
    assert np.abs(phi).sum() > 0
    trainer.run()
    assert torch.load(tmp_path / "run" / "model.pt", weights_only=False)["shaping"]["value"] == trainer.phi_sha
    (tmp_path / "copy.pt").write_bytes((tmp_path / "v.pt").read_bytes())
    same = Trainer(Config(**{**vars(cfg), "out": str(tmp_path / "same"), "critic_warmup": 3,
                             "shaping": str(tmp_path / "copy.pt"), "resume": str(tmp_path / "run" / "model.pt")}))
    assert same.warmup == 0
    torch.save({**saved, "gw_weight": 2.0}, tmp_path / "bad.pt")
    with pytest.raises(ValueError):
        Trainer(Config(**small, out=str(tmp_path / "bad"), shaping=str(tmp_path / "bad.pt")))
    with pytest.raises(ValueError):
        Trainer(Config(**small, out=str(tmp_path / "nocritic"), shaping=str(tmp_path / "v.pt"), critic=False))


def test_shaping_in_the_rollout(tmp_path):
    # A constant potential c: every step's term is c − c = 0 and the end's
    # −c, so against the same rollout unshaped (same seed, λ 1) a sample's
    # return moves by −c where its game ended, and not at all where its
    # chain is still open (bootstrapped).
    names = zvtes_py.position_names()
    c = 0.37
    phi = {"names": names, "weights": [0.0] * len(names), "intercept": c, "gw_weight": 5.0}
    (tmp_path / "phi.json").write_text(json.dumps(phi))
    small = dict(games=8, steps=160, d=32, layers=1, device="cpu", critic_warmup=0, lam=1.0, budget=60)
    plain = Trainer(Config(**small, out=str(tmp_path / "plain")))
    shaped = Trainer(Config(**small, out=str(tmp_path / "shaped"), shaping=str(tmp_path / "phi.json")))
    (a, sa), (b, sb) = plain.rollout(), shaped.rollout()
    assert sa == sb and sa["episodes"] > 0, "the same games, some of them over"
    ra = np.array([s[4] for s in a[0]])
    rb = np.array([s[4] for s in b[0]])
    assert len(ra) == len(rb) > 0
    diff = rb - ra
    assert np.all(np.isclose(diff, 0, atol=1e-5) | np.isclose(diff, -c, atol=1e-5))
    assert np.isclose(diff, -c, atol=1e-5).any() and np.isclose(diff, 0, atol=1e-5).any()


def test_distillation_draws_the_learner_to_its_teacher(tmp_path):
    """`--teacher`: a wider learner trained on KL(teacher ‖ learner) over
    its own decisions comes closer to the teacher's choices; a teacher
    read on another observation is refused."""
    small = dict(games=8, steps=24, iterations=1, epochs=1, minibatch=64, device="cpu",
                 eval_every=1, eval_games=4, critic_warmup=0)
    Trainer(Config(**small, d=32, layers=1, out=str(tmp_path / "teacher"))).run()
    teacher = str(tmp_path / "teacher" / "model.pt")
    trainer = Trainer(Config(**{**small, "epochs": 4, "critic_warmup": 5}, d=48, layers=2, teacher=teacher,
                             out=str(tmp_path / "student")))
    assert trainer.warmup == 0, "the policy term needs no values"
    samples, _ = trainer.rollout()
    samples = samples[0]

    @torch.no_grad()
    def kl():
        rows = [s[0] for s in samples]
        batch = collate(rows, trainer.device)
        bias = collate_bias(rows, batch["opt_ids"].shape[1], trainer.device)
        s = torch.log_softmax(forward(trainer.model, batch)[0] + bias, -1)
        t = torch.log_softmax(forward(trainer.teacher, batch)[0] + bias, -1)
        return float((t.exp() * (t - s)).sum(-1).mean())

    before = kl()
    out = trainer.update(trainer.learner, samples)
    assert "distill" in out and "pg" not in out
    assert kl() < 0.8 * before
    with pytest.raises(ValueError):
        Trainer(Config(**small, d=32, layers=1, obs=2, teacher=teacher, out=str(tmp_path / "other")))


def test_starts_and_imitation_read_only_players_games(tmp_path):
    """`--starts` and `--bc` over a harvest (owner, 2026-10-29: "unfinished
    game records are really of no use"): an abandoned, an unfinished, a
    bots-only and a test client's game are left out — the pool refuses the
    shortest; a test client's human seat (Succubus Club's demo replays the
    network) is never imitated — and the players' game played out starts
    tables."""
    whole = json.loads(open("data/records/zero-vtes-replay-2026-10-04T12-09-51-567Z.json").read())
    # Four other games (one game recorded twice is read once).
    a, b, c, d = (json.loads(open(f"data/records/zero-vtes-replay-{t}.json").read()) for t in (
        "2026-10-04T19-47-18-904Z", "2026-10-05T06-24-53-391Z", "2026-10-05T21-14-26-429Z",
        "2026-10-08T20-32-01-306Z"))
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
    assert imitation(load_replays(str(starts / "demo.json")), 3, 0)[0] == []
    assert imitation(load_replays("data/records/zero-vtes-replay-2026-10-08T20-32-01-306Z.json"), 3, 0)[0]
    # The report's test clients are the trainer's.
    spec = importlib.util.spec_from_file_location("games_report", "scripts/games_report.py")
    report = importlib.util.module_from_spec(spec)
    spec.loader.exec_module(report)
    assert report.TEST_CLIENTS == TEST_CLIENTS


def test_one_deck_for_the_learner(tmp_path):
    # `--deck`: the exploitability probe's learner plays one deck, in
    # training and in evaluation alike.
    old = tmp_path / "old"
    Trainer(Config(games=4, steps=8, iterations=1, epochs=1, minibatch=64, d=32, layers=1, eval_every=1,
                   eval_games=4, device="cpu", out=str(old), critic_warmup=0)).run()
    cfg = Config(games=4, steps=8, d=32, layers=1, device="cpu", out=str(tmp_path / "t"), critic_warmup=0,
                 league=True, opponents=str(old / "model.pt"), deck=5)
    trainer = Trainer(cfg)
    for _ in range(20):
        spec = trainer.spec()
        assert spec["decks"][spec["seats"].index("net:0")] == 5
    tables = trainer.evaluation_tables(trainer.league.candidates()[:1] * 3, 4)
    pool = trainer.eval_pool(tables, 0)
    done = []
    while len(done) < 4:
        done += [ep for ep in pool.act(act(trainer.nets(), pool.observe(), trainer.device, trainer.rng)[0].tolist())
                 if ep["game"] < 4]
    assert all(ep["decks"][ep["seats"].index("net:0")] == 5 for ep in done)
    assert {"vps_2se", "gw_2se"} <= set(trainer.evaluate(trainer.league.candidates()[:1] * 3, 4))


def test_deck_specialized_exploiters_against_frozen_opponents(tmp_path):
    # The run against exploiters (training board; owner, 2026-11-11): each
    # exploiter at its own rate on one deck, the next at each restart; its
    # retired copies keep their deck and join the frozen opponents at the
    # training tables, never at the evaluation's.
    old = tmp_path / "old"
    Trainer(Config(games=4, steps=8, iterations=1, epochs=1, minibatch=64, d=32, layers=1, eval_every=1,
                   eval_games=4, device="cpu", out=str(old), critic_warmup=0)).run()
    cfg = Config(games=4, steps=16, iterations=2, epochs=1, minibatch=64, d=32, layers=1, eval_every=2,
                 eval_games=4, device="cpu", out=str(tmp_path / "t"), critic_warmup=0, league=True,
                 opponents=str(old / "model.pt"), exploiter=True, exploiter_reset=1, lr=1e-4, lr_final=1.0,
                 exploiter_lr=1e-3, exploiter_decks="5,7")
    trainer = Trainer(cfg)
    spec = trainer.spec()
    assert spec["decks"][spec["seats"].index(EXP)] == 5
    trainer.run()
    assert trainer.exploiter.opt.param_groups[0]["lr"] == 1e-3
    assert trainer.learner.opt.param_groups[0]["lr"] == 1e-4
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
    resumed = Trainer(Config(**{**vars(cfg), "iterations": 3, "resume": str(tmp_path / "t" / "model.pt")}))
    assert resumed.league.generation == 2 and resumed.league.decks_of == league.decks_of
    for _ in range(20):
        seats = league.spec(4, 0, evaluation=True)["seats"]
        assert seats[0] == "net:0" and set(seats[1:]) <= set(league.candidates()), "vs_held: p17 frozen only"
    # Resumed from a league run without an exploiter, the first exploiter
    # starts fresh: its count, the deck rotation, no beat rate.
    plain = Trainer(Config(**{**vars(cfg), "exploiter": False, "exploiter_decks": "", "out": str(tmp_path / "plain")}))
    plain.league.p[EXP], plain.league.generation = 0.1, 3
    plain.run()
    first = Trainer(Config(**{**vars(cfg), "out": str(tmp_path / "first"), "iterations": 4,
                              "resume": str(tmp_path / "plain" / "model.pt")}))
    assert first.league.exploiter_since == 0 and first.league.generation == 0 and EXP not in first.league.p
    # The rates as `run` tapers them, with no restart after.
    tapered = Trainer(Config(**{**vars(cfg), "out": str(tmp_path / "taper"), "exploiter_reset": 10,
                                "lr_final": 0.5}))
    tapered.run()
    assert np.isclose(tapered.exploiter.opt.param_groups[0]["lr"], 5e-4)
    assert np.isclose(tapered.learner.opt.param_groups[0]["lr"], 5e-5)


def test_decks_by_family_or_index():
    # The bench (training board) names its decks one by one, beside the
    # families.
    families = dict(zvtes_py.deck_families())
    assert deck_list("precons") == families["precons"]
    assert deck_list("0, 3,5,9,111") == [0, 3, 5, 9, 111]
    assert deck_list("sabbat,7") == families["sabbat"] + [7]
    for bad in ("minis", "-1", str(len(zvtes_py.deck_names()))):
        with pytest.raises(ValueError):
            deck_list(bad)


def test_b1_mech_trains_and_resumes_from_pre_b1(tmp_path):
    """`B1` (`docs/bot-v2.md` §2): resuming a pre-B1 checkpoint with `--mech`
    zero-inits `mech_proj` and `deck_mech`, and a `V5` PPO step updates both."""
    base = dict(
        games=4, steps=16, iterations=1, epochs=1, minibatch=32, d=32, layers=1,
        eval_every=10, eval_games=4, device="cpu", best_seeds=1, critic_warmup=0,
    )
    Trainer(Config(**base, obs=3, mech=False, out=str(tmp_path / "pre"))).run()
    # Resume pre-B1 into B1 (`mech=True`, `obs=5`, `id_dropout=0.25`).
    b1 = Trainer(Config(
        **{**base, "iterations": 2},
        obs=5,
        mech=True,
        id_dropout=0.25,
        resume=str(tmp_path / "pre" / "model.pt"),
        out=str(tmp_path / "b1"),
    ))
    assert not b1.model.mech_proj.weight.any(), "resumed mech_proj starts at zero"
    assert not b1.model.deck_mech.weight.any(), "resumed deck_mech starts at zero"
    assert b1.critic.id_dropout == 0.0, "bootstrapped PPO critic must not use id_dropout"
    # During critic_warmup (zero policy steps), `id_dropout` must not perturb
    # PPO ratios (`kl == 0`, `clipfrac == 0`).
    b1.warmup = 1
    samples, _ = b1.rollout()
    b1.model.train()
    m_warm = b1.update(b1.learner, samples[0])
    b1.model.eval()
    assert m_warm["kl"] < 1e-4 and m_warm["clipfrac"] == 0.0, f"dropout leaked into PPO: {m_warm}"
    b1.warmup = 0
    b1.run()
    assert b1.model.mech_proj.weight.abs().sum() > 0, "mech_proj receives gradients"
    assert b1.model.deck_mech.weight.abs().sum() > 0, "deck_mech receives gradients"


def test_b2_cross_attn_resumes_identically_and_trains_combat_head(tmp_path):
    """`B2` (`docs/bot-v2.md` §2): resuming pre-B2 into `--cross-attn` leaves
    initial logits unchanged (zero `opt_out` and `combat_in`), and a PPO step
    with rush/block decks collects combat outcomes and trains `combat_head`."""
    base = dict(
        games=8, steps=200, iterations=1, epochs=1, minibatch=64, d=32, layers=1,
        eval_every=10, eval_games=4, device="cpu", best_seeds=1, critic_warmup=0,
        decks="3,7,8,9",
    )
    pre = Trainer(Config(
        **{**base, "steps": 16}, obs=5, mech=True, cross_attn=False, out=str(tmp_path / "pre")
    ))
    pre.run()
    b2 = Trainer(Config(
        **{**base, "iterations": 2},
        obs=5,
        mech=True,
        cross_attn=True,
        resume=str(tmp_path / "pre" / "model.pt"),
        out=str(tmp_path / "b2"),
    ))
    assert not b2.model.opt_out.weight.any(), "resumed opt_out starts at zero"
    assert not b2.model.combat_in.weight.any(), "resumed combat_in starts at zero"
    obs = b2.pool.observe()
    batch = batch_of(obs, "cpu")
    with torch.no_grad():
        l_pre, _ = forward(pre.model, batch)
        l_b2, _ = forward(b2.model, batch)
    torch.testing.assert_close(l_b2, l_pre, atol=1e-5, rtol=0.0)
    b2.run()
    assert b2.model.opt_out.weight.abs().sum() > 0, "opt_out receives gradients"
    assert b2.model.combat_in.weight.abs().sum() > 0, "combat_in receives gradients"
    row = json.loads((tmp_path / "b2" / "metrics.jsonl").read_text().splitlines()[-1])
    assert row.get("combat_n", 0) > 0 and row.get("combat_loss", 0) > 0, f"no combat aux loss: {row}"


def test_b3_gru_resumes_identically_and_trains_bptt(tmp_path):
    """`B3` (`docs/bot-v2.md` §2): resuming pre-B3 into `--gru true` leaves
    initial logits unchanged (zero `gru_out`), and full Bot v2 (`B1`+`B2`+`B3`+
    `B4`) trains via truncated BPTT, updates GRU weights, and logs `board_loss`."""
    base = dict(
        games=8, steps=64, iterations=1, epochs=1, minibatch=64, d=32, layers=1,
        eval_every=2, eval_games=4, device="cpu", best_seeds=1, critic_warmup=0,
        decks="3,7,8,9",
    )
    pre = Trainer(Config(
        **{**base, "steps": 16},
        obs=5,
        mech=True,
        cross_attn=True,
        gru=False,
        out=str(tmp_path / "pre"),
    ))
    pre.run()
    b3 = Trainer(Config(
        **{**base, "iterations": 2},
        obs=5,
        mech=True,
        cross_attn=True,
        gru=True,
        bptt=8,
        coalition_politics=True,
        resume=str(tmp_path / "pre" / "model.pt"),
        out=str(tmp_path / "b3"),
    ))
    assert not b3.model.gru_out.weight.any(), "resumed gru_out starts at zero"
    obs = b3.pool.observe()
    batch = batch_of(obs, "cpu")
    with torch.no_grad():
        l_pre, v_pre = forward(pre.model, batch)
        l_b3, v_b3 = forward(b3.model, batch)
    torch.testing.assert_close(l_b3, l_pre, atol=1e-5, rtol=0.0)
    torch.testing.assert_close(v_b3, v_pre, atol=1e-5, rtol=0.0)
    w_before = b3.model.gru.weight_ih.detach().clone()
    b3.run()
    assert b3.model.gru_out.weight.abs().sum() > 0, "gru_out receives gradients"
    assert not torch.equal(b3.model.gru.weight_ih, w_before), "GRUCell trains via BPTT"
    row = json.loads((tmp_path / "b3" / "metrics.jsonl").read_text().splitlines()[-1])
    assert row.get("board_loss", 0) > 0, f"expected board_aux loss in metrics: {row}"


def test_b3_batched_bptt_matches_sequential_forward_and_gradients():
    """Batched `step_counts` BPTT in `Policy.forward` must match step-by-step
    `GRUCell` unrolling on ragged segments across logits, values, combat_pred,
    board_pred, and every parameter gradient."""
    from train.model import Policy
    from train.ppo import collate, rows as obs_rows

    torch.manual_seed(7)
    pool = zvtes_py.GamePool(4, ["net:0"] * 4, seed=11, decks=[3, 7, 8, 9], obs=5)
    schema = json.loads(zvtes_py.schema())
    mech = zvtes_py.vocab_mech()
    model = Policy(
        schema, d=32, layers=1, heads=4, vocab_mech=mech, id_dropout=0.25,
        cross_attn=True, use_gru=True,
    )
    # Non-zero `gru_out` weights so GRU state affects every downstream head.
    with torch.no_grad():
        model.gru_out.weight.normal_(0.0, 0.2)
    # Gather 11 real observations and arrange into 4 ragged segments of lengths
    # [5, 3, 2, 1] (sorted descending, matching `update_gru`).
    rows = []
    while len(rows) < 11:
        obs = pool.observe()
        rows.extend(obs_rows(obs)[: 11 - len(rows)])
        pool.act([0] * len(obs["tok_n"]))
    segs = [rows[0:5], rows[5:8], rows[8:10], rows[10:11]]
    h0 = torch.randn(len(segs), 32)
    step_counts, flat_rows = [], []
    for t in range(len(segs[0])):
        n_t = 0
        for seg in segs:
            if t < len(seg):
                flat_rows.append(seg[t])
                n_t += 1
        step_counts.append(n_t)

    # Batched forward + backward.
    model.zero_grad()
    batch_all = collate(flat_rows, "cpu")
    l_bat, v_bat, c_bat, b_bat = forward(
        model, batch_all, return_combat=True, h=h0, return_board=True,
        drop_ids=False, step_counts=step_counts,
    )
    opt_mask = torch.arange(l_bat.shape[1])[None, :] < batch_all["opt_n"][:, None]
    loss_bat = (
        l_bat[opt_mask].sum()
        + v_bat.sum()
        + c_bat[opt_mask].sum()
        + b_bat.sum()
    )
    loss_bat.backward()
    grads_bat = {k: p.grad.detach().clone() for k, p in model.named_parameters() if p.grad is not None}

    # Sequential step-by-step reference forward + backward.
    model.zero_grad()
    h_cur = h0
    l_seq_list, v_seq_list, c_seq_list, b_seq_list = [], [], [], []
    loss_seq = 0.0
    for t in range(len(segs[0])):
        n_t = step_counts[t]
        rows_t = [segs[j][t] for j in range(n_t)]
        bt = collate(rows_t, "cpu")
        lt, vt, ct, h_cur, bt_pred = forward(
            model, bt, return_combat=True, h=h_cur[:n_t], return_h=True,
            return_board=True, drop_ids=False,
        )
        mt = torch.arange(lt.shape[1])[None, :] < bt["opt_n"][:, None]
        loss_seq = loss_seq + lt[mt].sum() + vt.sum() + ct[mt].sum() + bt_pred.sum()
        l_seq_list.append(lt[mt].detach())
        v_seq_list.append(vt.detach())
        c_seq_list.append(ct[mt].detach())
        b_seq_list.append(bt_pred.detach())
    loss_seq.backward()
    grads_seq = {k: p.grad.detach().clone() for k, p in model.named_parameters() if p.grad is not None}

    torch.testing.assert_close(l_bat[opt_mask].detach(), torch.cat(l_seq_list), atol=1e-4, rtol=1e-4)
    torch.testing.assert_close(v_bat.detach(), torch.cat(v_seq_list), atol=1e-4, rtol=1e-4)
    torch.testing.assert_close(c_bat[opt_mask].detach(), torch.cat(c_seq_list), atol=1e-4, rtol=1e-4)
    torch.testing.assert_close(b_bat.detach(), torch.cat(b_seq_list), atol=1e-4, rtol=1e-4)
    assert set(grads_bat) == set(grads_seq)
    for k in grads_bat:
        torch.testing.assert_close(grads_bat[k], grads_seq[k], atol=1e-4, rtol=1e-4, msg=f"grad mismatch on {k}")


def test_cuda_auto_bf16_and_stage1_distill_resume(tmp_path, monkeypatch):
    """Stage 1 (`p21`, `docs/bot-v2.md` §3): `device_of('auto')` selects CUDA
    first; `Policy` and `Critic` stay float32 at heads under bf16 autocast; and
    `d21` distillation from a small `B1+B2+B4` teacher into a wider student
    resumes cleanly into PPO."""
    from train.model import Critic, Policy
    from train.ppo import device_of

    monkeypatch.setattr(torch.cuda, "is_available", lambda: True)
    assert device_of("auto").type == "cuda"
    monkeypatch.setattr(torch.cuda, "is_available", lambda: False)

    pool = zvtes_py.GamePool(4, ["net:0"] * 4, seed=5, decks=[3, 7, 8, 9], obs=5, critic=True)
    schema = json.loads(zvtes_py.schema())
    mech = zvtes_py.vocab_mech()
    pol = Policy(schema, d=64, layers=2, heads=4, vocab_mech=mech, id_dropout=0.25, cross_attn=True)
    crit = Critic(schema, d=64, layers=2, heads=4, vocab_mech=mech, id_dropout=0.0)
    obs = pool.observe()
    batch = batch_of(obs, "cpu")
    with torch.amp.autocast("cpu", dtype=torch.bfloat16):
        logits, val, combat = forward(pol, batch, return_combat=True, drop_ids=False)
        cval = crit(
            torch.from_numpy(obs["critic_tok_ids"]).long(),
            torch.from_numpy(obs["critic_tok_f"]).float(),
            torch.from_numpy(obs["critic_tok_n"]).long(),
            torch.from_numpy(obs["critic_deck_ids"]).long(),
            torch.from_numpy(obs["critic_deck_f"]).float(),
            torch.from_numpy(obs["critic_deck_n"]).long(),
            torch.from_numpy(obs["ctx"]).float(),
        )
    assert logits.dtype == torch.float32 and val.dtype == torch.float32
    assert combat.dtype == torch.float32 and cval.dtype == torch.float32
    (logits.masked_fill(logits < -1e8, 0.0).sum() + val.sum() + combat.sum() + cval.sum()).backward()
    assert all(torch.isfinite(p.grad).all() for p in pol.parameters() if p.grad is not None)
    assert all(torch.isfinite(p.grad).all() for p in crit.parameters() if p.grad is not None)

    base = dict(
        games=4, steps=16, epochs=1, minibatch=32, eval_every=1, eval_games=4,
        device="cpu", best_seeds=1, decks="3,7,8,9", obs=5, mech=True,
        id_dropout=0.25, cross_attn=True, combat_aux_coef=0.25,
        coalition_politics=True, critic=True, critic_warmup=0,
    )
    teacher = Trainer(Config(**base, d=32, layers=1, iterations=1, out=str(tmp_path / "t")))
    teacher.run()
    d21 = Trainer(Config(
        **base, d=64, layers=2, iterations=1,
        teacher=str(tmp_path / "t" / "model.pt"),
        out=str(tmp_path / "d21"),
    ))
    assert d21.warmup == 0 and d21.teacher is not None
    d21.run()
    p21 = Trainer(Config(
        **base, d=64, layers=2, iterations=2,
        resume=str(tmp_path / "d21" / "model.pt"),
        out=str(tmp_path / "p21"),
    ))
    assert p21.start == 2 and p21.warmup == 0 and p21.teacher is None
    p21.run()
    row = json.loads((tmp_path / "p21" / "metrics.jsonl").read_text().splitlines()[-1])
    assert "pg" in row and row["panics"] == 0
