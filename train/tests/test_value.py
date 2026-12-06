"""The turn-level value trained offline (`train.value`; the training
board's "A turn-level value"): the games are counted as they began, the
decisions carry the seat's result, the fit never ends worse than it
began, and the measure puts it beside the critic by stage."""

import json

import mlx.core as mx
import numpy as np
import pytest
import zvtes_py

from train.model import Critic, Policy, state_dict
from train.value import fit, gen, measure, predict, stage_of

CPU = mx.cpu
CFG = {"obs": 3, "decks": "precons", "gw_weight": 5.0}


def nets():
    schema = json.loads(zvtes_py.schema())
    mx.set_default_device(CPU)
    mx.random.seed(0)
    return (
        Policy(schema, d=4, layers=1, heads=1).eval(),
        Critic(schema, d=4, layers=1, heads=1).eval(),
    )


@pytest.fixture(scope="module")
def sample_games():
    policy, critic = nets()
    return critic, list(gen(policy, critic, CFG, 3, 2, 0.3, CPU, parallel=2))


def held_mse(net, rows):
    y = np.array([x["target"] for x in rows])
    return float(((predict(net, rows, CPU) - y) ** 2).mean())


def test_games_are_counted_as_they_began(sample_games):
    _, games = sample_games
    ended = [g[0]["game"] for g in games]
    assert sorted(ended) == [0, 1, 2]
    assert ended != sorted(ended), "this seed ends a later game first"


def test_gen_measure(sample_games):
    critic, games = sample_games
    rows = [x for g in games for x in g]
    for x in rows:
        assert 0 <= x["target"] <= 2 and 0 <= stage_of(x) <= 1.01
    held = games[-1]
    assert np.allclose([x["critic"] for x in held], predict(critic, held, CPU), atol=1e-4)
    report = measure(critic, critic, CFG, held, [], CPU)
    assert report["self-play (held out)"], "a stage with enough decisions"
    for r in report["self-play (held out)"]:
        assert {"stage", "n", "critic", "value"} <= set(r)


def test_the_fit_never_ends_worse_than_it_began(sample_games):
    _, games = sample_games
    _, critic = nets()
    rows = [x for g in games for x in g]
    preds = predict(critic, rows, CPU)
    train = [x | {"target": 2.0} for x in rows]
    held = [x | {"target": float(p)} for x, p in zip(rows, preds)]
    start = held_mse(critic, held)
    state = {k: np.array(v, copy=True) for k, v in state_dict(critic).items()}
    net = fit(critic, [lambda: train], held, CPU, epochs=2, lr=1e-2, log=lambda s: None)
    assert held_mse(net, held) == start
    assert all(np.array_equal(np.asarray(v), state[k]) for k, v in state_dict(net).items())
