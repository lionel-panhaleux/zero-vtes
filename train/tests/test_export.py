"""The exported policy plays as the trained one: `zvtes-policy`'s forward
pass (Rust, by hand) gives `Policy.forward`'s logits and values on real
observations, from a `.zvp` file — also when the file's vocabulary is an
older pool's."""

import json

import numpy as np
import torch
import zvtes_py

from train.export import dump
from train.model import Policy, remap_vocab
from train.ppo import batch_of, forward


def observations(n, seed, obs=1):
    pool = zvtes_py.GamePool(4, ["policy", "aggro", "wall", "policy"], seed=seed, rotate=True, obs=obs)
    rng = np.random.default_rng(seed)
    for _ in range(n):
        obs = pool.observe()
        yield obs
        pool.act([int(rng.integers(k)) for k in obs["opt_n"]])


def compare(model, data, obs):
    logits, values = forward(model, batch_of(obs, "cpu"))
    for i in range(len(obs["tok_n"])):
        t, o, k = int(obs["tok_n"][i]), int(obs["opt_n"][i]), int(obs["deck_n"][i])
        got, value = zvtes_py.policy_forward(
            data,
            obs["tok_ids"][i, :t].tolist(),
            obs["tok_f"][i, :t].tolist(),
            obs["opt_ids"][i, :o].tolist(),
            obs["opt_f"][i, :o].tolist(),
            obs["deck_ids"][i, :k].tolist(),
            obs["deck_f"][i, :k].tolist(),
            obs["ctx"][i].tolist(),
        )
        np.testing.assert_allclose(got, logits[i, :o].numpy(), atol=2e-4)
        assert abs(value - float(values[i])) < 2e-4


@torch.no_grad()
def test_exported_policy_matches():
    torch.manual_seed(0)
    schema = json.loads(zvtes_py.schema())
    model = Policy(schema, d=32, layers=2).eval()
    # Untrained biases and norms are 0 and 1: randomize them, to see them read.
    for p in model.parameters():
        p.add_(0.1 * torch.randn_like(p))
    data = dump(model.state_dict(), zvtes_py.vocab_keys(), 32, 2)
    for obs in observations(40, seed=3):
        compare(model, data, obs)
    # `V3`: the deck rows pooled into the context token, alike.
    seen = 0
    for obs in observations(40, seed=4, obs=3):
        assert not (obs["tok_ids"][..., 0] == 7).any()
        seen += int(obs["deck_n"].sum())
        compare(model, data, obs)
    assert seen


@torch.no_grad()
def test_a_policy_without_the_seats_context():
    # A `.zvp` exported before the seats' context (no `ctx.weight`) plays
    # as a network whose context layer is zero: the server keeps playing
    # p14 and p15 as trained.
    torch.manual_seed(1)
    schema = json.loads(zvtes_py.schema())
    model = Policy(schema, d=32, layers=2).eval()
    for name, p in model.named_parameters():
        if name != "ctx.weight":
            p.add_(0.1 * torch.randn_like(p))
    assert not model.ctx.weight.any(), "the context layer starts at zero"
    old = {k: v for k, v in model.state_dict().items() if k != "ctx.weight"}
    data = dump(old, zvtes_py.vocab_keys(), 32, 2, obs=3)
    seen = 0
    for obs in observations(30, seed=5, obs=3):
        seen += int(np.abs(obs["ctx"]).sum() > 0)
        compare(model, data, obs)
    assert seen, "the observations carry a context"


@torch.no_grad()
def test_an_older_vocabulary_is_rekeyed():
    torch.manual_seed(1)
    schema = json.loads(zvtes_py.schema())
    model = Policy(schema, d=32, layers=1).eval()
    keys = zvtes_py.vocab_keys()
    # The file's vocabulary: the same keys in another order (ids shifted).
    order = np.random.default_rng(1).permutation(np.arange(1, len(keys)))
    order = np.concatenate([[0], order])
    state = dict(model.state_dict())
    state["vocab.weight"] = state["vocab.weight"][order]
    data = dump(state, [keys[i] for i in order], 32, 1)
    for obs in observations(10, seed=5):
        compare(model, data, obs)


@torch.no_grad()
def test_a_v2_policy_matches():
    """A network reading `V2` (ash heaps, events: a token type per choice
    kind) exports with its version and plays as trained."""
    torch.manual_seed(2)
    schema = json.loads(zvtes_py.schema())
    model = Policy(schema, d=32, layers=1).eval()
    for p in model.parameters():
        p.add_(0.1 * torch.randn_like(p))
    data = dump(model.state_dict(), zvtes_py.vocab_keys(), 32, 1, obs=2)
    assert b"\nobs 2\n" in data
    pool = zvtes_py.GamePool(4, ["policy", "aggro", "wall", "policy"], seed=7, rotate=True, obs=2)
    rng = np.random.default_rng(7)
    events = 0
    for _ in range(60):
        obs = pool.observe()
        events += int((obs["tok_ids"][..., 0] >= 10).sum())
        compare(model, data, obs)
        pool.act([int(rng.integers(k)) for k in obs["opt_n"]])
    assert events > 0


@torch.no_grad()
def test_a_narrower_context_layer_widens_with_zeros():
    # A feature appended to the context since a network trained (its
    # columns, one a seat, at the end): the older layer reads it as zero
    # columns, in Rust as in `remap_vocab`.
    torch.manual_seed(2)
    schema = json.loads(zvtes_py.schema())
    model = Policy(schema, d=32, layers=2).eval()
    for p in model.parameters():
        p.add_(0.1 * torch.randn_like(p))
    old = model.state_dict()
    slots = schema["ctx_slots"]
    narrow = {**old, "ctx.weight": old["ctx.weight"][:, :-slots].clone()}
    model.ctx.weight[:, -slots:] = 0
    data = dump(narrow, zvtes_py.vocab_keys(), 32, 2, obs=3)
    for obs in observations(20, seed=6, obs=3):
        compare(model, data, obs)
    widened = remap_vocab(narrow, zvtes_py.vocab_keys(), zvtes_py.vocab_keys(), model.state_dict())
    assert torch.equal(widened["ctx.weight"], model.ctx.weight)


@torch.no_grad()
def test_b1_mech_policy_matches_and_zero_shot_rekeys():
    # `B1` (`docs/bot-v2.md` §2): compositional mechanical encoder and
    # copy-weighted structured deck summary match Rust `Net::forward` on `V5`.
    torch.manual_seed(7)
    schema = json.loads(zvtes_py.schema())
    vm = zvtes_py.vocab_mech()
    assert vm.shape == (schema["vocab"], schema["mech_dim"])
    model = Policy(schema, d=32, layers=2, vocab_mech=vm).eval()
    for p in model.parameters():
        p.add_(0.1 * torch.randn_like(p))
    # Full match on V5 observations (with remaining deck rows).
    data = dump(model.state_dict(), zvtes_py.vocab_keys(), 32, 2, obs=5)
    assert b"\nobs 5\n" in data
    seen = 0
    for obs in observations(30, seed=11, obs=5):
        seen += int(obs["deck_n"].sum())
        compare(model, data, obs)
    assert seen > 0

    # Zero-shot transfer: drop half the saved keys; unseen cards get zero
    # residual vocab + `mech_proj(vocab_mech)` in Python and Rust.
    keys = zvtes_py.vocab_keys()
    kept = [0] + [i for i in range(1, len(keys)) if i % 2 == 0]
    state = dict(model.state_dict())
    state["vocab.weight"] = state["vocab.weight"][kept]
    data_partial = dump(state, [keys[i] for i in kept], 32, 2, obs=5)
    remapped = Policy(schema, d=32, layers=2, vocab_mech=vm).eval()
    remapped.load_state_dict(remap_vocab(state, [keys[i] for i in kept], keys, remapped.state_dict()))
    # Match Rust's unseen=0 (remap_vocab keeps fresh random rows for unseen).
    unseen = [i for i in range(1, len(keys)) if i % 2 == 1]
    remapped.vocab.weight[unseen] = 0.0
    for obs in observations(10, seed=12, obs=5):
        compare(remapped, data_partial, obs)


def test_b1_id_dropout_only_drops_cards():
    # `id_dropout=1.0` in train mode zeroes card residual embeddings while
    # keeping `mech_proj` active and non-card tokens (window/clan) intact.
    torch.manual_seed(9)
    schema = json.loads(zvtes_py.schema())
    vm = zvtes_py.vocab_mech()
    model = Policy(schema, d=32, layers=1, vocab_mech=vm, id_dropout=1.0).train()
    for p in model.parameters():
        p.data.add_(0.2 * torch.randn_like(p))
    # Window token has mech_is_crypt == mech_is_library == 0 -> never dropped.
    from train.model import embed_vocab

    card_id = torch.tensor([1, 2, 100])
    win_idx = next(i for i, k in enumerate(zvtes_py.vocab_keys()) if k.startswith("window:"))
    win_id = torch.tensor([win_idx])
    torch.testing.assert_close(
        embed_vocab(model, card_id),
        model.mech_proj(model.vocab_mech[card_id]),
    )
    torch.testing.assert_close(
        embed_vocab(model, win_id),
        model.vocab(win_id),
    )


@torch.no_grad()
def test_b2_cross_attn_and_combat_head_match_rust():
    # `B2` (`docs/bot-v2.md` §2): option-to-tokens cross-attention and combat
    # outcome head export and match Rust `Net::forward` on both B2-only and
    # combined B1+B2 policies.
    torch.manual_seed(13)
    schema = json.loads(zvtes_py.schema())
    vm = zvtes_py.vocab_mech()
    for use_mech in (False, True):
        model = Policy(
            schema, d=32, layers=2, vocab_mech=vm if use_mech else None, cross_attn=True
        ).eval()
        for p in model.parameters():
            p.add_(0.1 * torch.randn_like(p))
        data = dump(model.state_dict(), zvtes_py.vocab_keys(), 32, 2, obs=5)
        for obs in observations(25, seed=15 + int(use_mech), obs=5):
            compare(model, data, obs)


@torch.no_grad()
def test_b4_coalition_politics_header_exports_and_loads():
    schema = json.loads(zvtes_py.schema())
    model = Policy(schema, d=16, layers=1).eval()
    keys = zvtes_py.vocab_keys()
    off = dump(model.state_dict(), keys, 16, 1, obs=5, coalition_politics=False)
    on = dump(model.state_dict(), keys, 16, 1, obs=5, coalition_politics=True)
    assert b"\ncoalition_politics 1\n" not in off
    assert b"\ncoalition_politics 1\n" in on
    # Confirm Rust Net::load parses the header cleanly via policy_forward.
    obs = next(observations(1, seed=21, obs=5))
    compare(model, on, obs)


@torch.no_grad()
def test_b3_gru_multi_step_matches_rust():
    # `B3` (`docs/bot-v2.md` §2): multi-step GRU sequence matches Rust
    # `Net::forward_with_state` across B3-only and full B1+B2+B3 models, and
    # training-only `board_aux` tensors are omitted from `.zvp`.
    torch.manual_seed(23)
    schema = json.loads(zvtes_py.schema())
    vm = zvtes_py.vocab_mech()
    for full in (False, True):
        model = Policy(
            schema,
            d=32,
            layers=2,
            vocab_mech=vm if full else None,
            cross_attn=full,
            use_gru=True,
        ).eval()
        for p in model.parameters():
            p.add_(0.1 * torch.randn_like(p))
        data = dump(model.state_dict(), zvtes_py.vocab_keys(), 32, 2, obs=5)
        assert b"board_aux." not in data
        h_py = torch.zeros(1, 32)
        h_rs = [0.0] * 32
        for obs in observations(12, seed=25 + int(full), obs=5):
            # Step row 0 sequentially so h evolves across real decisions.
            b = batch_of(obs, "cpu")
            b0 = {k: v[:1] for k, v in b.items()}
            logits, val, h_py = forward(model, b0, h=h_py, return_h=True)
            t, o, k = int(obs["tok_n"][0]), int(obs["opt_n"][0]), int(obs["deck_n"][0])
            got, v_rs, h_rs = zvtes_py.policy_forward_gru(
                data,
                obs["tok_ids"][0, :t].tolist(),
                obs["tok_f"][0, :t].tolist(),
                obs["opt_ids"][0, :o].tolist(),
                obs["opt_f"][0, :o].tolist(),
                obs["deck_ids"][0, :k].tolist(),
                obs["deck_f"][0, :k].tolist(),
                obs["ctx"][0].tolist(),
                h_rs,
            )
            np.testing.assert_allclose(got, logits[0, :o].numpy(), atol=2e-4)
            assert abs(v_rs - float(val[0])) < 2e-4
            np.testing.assert_allclose(h_rs, h_py[0].numpy(), atol=2e-4)
