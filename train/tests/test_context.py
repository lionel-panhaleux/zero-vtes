"""The seats' context as an input (the training board's "The seats' context
as an input"; DESIGN §5): every observation carries it, a network saved
before it loads with a zero layer and plays as it did, and training
moves the layer."""

import json

import mlx.core as mx
import numpy as np
import zvtes_py

from train.model import Critic, Policy, load_checkpoint, load_state_dict, remap_vocab, save_checkpoint, state_dict
from train.ppo import Config, Trainer, batch_of, forward


def test_every_observation_carries_the_context():
    schema = json.loads(zvtes_py.schema())
    pool = zvtes_py.GamePool(4, ["policy"] * 4, seed=2, obs=3)
    rng = np.random.default_rng(2)
    for _ in range(50):
        obs = pool.observe()
        assert obs["ctx"].shape == (4, schema["ctx"]) and np.isfinite(obs["ctx"]).all()
        pool.act([int(rng.integers(n)) for n in obs["opt_n"]])


def resumed(kind, schema, vocab):
    """A trained network saved before the context layer, loaded now."""
    trained = kind(schema, d=32, layers=1).eval()
    sd = {k: v + 0.1 * mx.random.normal(v.shape) for k, v in state_dict(trained).items()}
    old = {k: v for k, v in sd.items() if k != "ctx.weight"}
    net = kind(schema, d=32, layers=1).eval()
    load_state_dict(net, remap_vocab(old, vocab, vocab, state_dict(net)))
    return net


def test_a_network_saved_before_it_plays_unchanged():
    mx.set_default_device(mx.cpu)
    mx.random.seed(0)
    schema = json.loads(zvtes_py.schema())
    vocab = zvtes_py.vocab_keys()
    policy, critic = resumed(Policy, schema, vocab), resumed(Critic, schema, vocab)
    assert not mx.any(policy.ctx.weight != 0).item() and not mx.any(critic.ctx.weight != 0).item()
    pool = zvtes_py.GamePool(4, ["policy"] * 4, seed=3, obs=3, critic=True)
    rng = np.random.default_rng(3)
    for _ in range(20):
        obs = pool.observe()
        batch = batch_of(obs)
        seen = forward(policy, batch, drop_ids=False)
        batch["ctx"] = None
        blind = forward(policy, batch, drop_ids=False)
        mx.eval(seen[0], seen[1], blind[0], blind[1])
        assert np.array_equal(np.asarray(seen[0]), np.asarray(blind[0]))
        assert np.array_equal(np.asarray(seen[1]), np.asarray(blind[1]))
        args = [
            mx.array(obs[f"critic_{a}_{b}"].astype(np.float32 if b == "f" else np.int32))
            for a in ("tok", "deck")
            for b in ("ids", "f", "n")
        ]
        ctx = mx.array(obs["ctx"].astype(np.float32))
        c_seen, c_blind = critic(*args, ctx), critic(*args)
        mx.eval(c_seen, c_blind)
        assert np.array_equal(np.asarray(c_seen), np.asarray(c_blind))
        pool.act([int(rng.integers(n)) for n in obs["opt_n"]])


def test_an_exploiter_saved_before_it_resumes(tmp_path):
    small = dict(
        games=4, steps=8, iterations=1, epochs=1, minibatch=32, d=16, layers=1,
        eval_every=1, eval_games=1, best_seeds=1, budget=40, device="cpu",
        critic_warmup=0, league=True, exploiter=True,
    )
    Trainer(Config(**small, out=str(tmp_path / "old"))).checkpoint(1)
    saved = load_checkpoint(tmp_path / "old" / "model.safetensors")
    sections = {}
    meta = {}
    for k, v in saved.items():
        if k in ("model", "critic", "exploiter"):
            sections[k] = {tk: tv for tk, tv in v.items() if tk != "ctx.weight"}
        elif k in ("optimizer", "critic_optimizer", "exploiter_optimizer"):
            sections[k] = v
        else:
            meta[k] = v
    save_checkpoint(tmp_path / "old.safetensors", sections, meta)
    resumed_t = Trainer(Config(**small, out=str(tmp_path / "new"), resume=str(tmp_path / "old.safetensors")))
    assert not mx.any(resumed_t.exploiter.model.ctx.weight != 0).item()
    assert not mx.any(resumed_t.model.ctx.weight != 0).item()
