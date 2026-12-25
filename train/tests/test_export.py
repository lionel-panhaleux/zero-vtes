"""The exported policy plays as the trained one: `zvtes-policy`'s forward
pass (Rust, by hand) gives `Policy.__call__`'s logits and values on real
observations, from a `.zvp` file — also when the file's vocabulary is an
older pool's."""

import json

import mlx.core as mx
import numpy as np
import zvtes_py

from train.export import dump
from train.model import Policy, embed_vocab, load_state_dict, remap_vocab, state_dict
from train.ppo import batch_of, forward


def observations(n, seed, obs=1):
    pool = zvtes_py.GamePool(4, ["policy", "aggro", "wall", "policy"], seed=seed, rotate=True, obs=obs)
    rng = np.random.default_rng(seed)
    for _ in range(n):
        o = pool.observe()
        yield o
        pool.act([int(rng.integers(k)) for k in o["opt_n"]])


def randomize_params(model, scale=0.1, skip=()):
    sd = state_dict(model)
    updated = {
        k: v if k in skip else v + scale * mx.random.normal(v.shape)
        for k, v in sd.items()
    }
    load_state_dict(model, updated)


def compare(model, data, obs):
    logits, values = forward(model, batch_of(obs), drop_ids=False)
    mx.eval(logits, values)
    logits_np = np.asarray(logits, dtype=np.float32)
    values_np = np.asarray(values, dtype=np.float32)
    is_v6 = getattr(model, "obs", 5) >= 6
    for i in range(len(obs["tok_n"])):
        t, o, k = int(obs["tok_n"][i]), int(obs["opt_n"][i]), int(obs["deck_n"][i])
        kw = {}
        if is_v6:
            a = int(obs["ash_n"][i])
            kw = dict(
                ash_ids=obs["ash_ids"][i, :a].tolist(),
                seat_ctx=obs["seat_ctx"][i].tolist(),
                obs_mech=obs["obs_mech"][i].tolist(),
            )
        got, value = zvtes_py.policy_forward(
            data,
            obs["tok_ids"][i, :t].tolist(),
            obs["tok_f"][i, :t].tolist(),
            obs["opt_ids"][i, :o].tolist(),
            obs["opt_f"][i, :o].tolist(),
            obs["deck_ids"][i, :k].tolist(),
            obs["deck_f"][i, :k].tolist(),
            obs["ctx"][i].tolist(),
            **kw,
        )
        np.testing.assert_allclose(got, logits_np[i, :o], atol=2e-4)
        assert abs(value - float(values_np[i])) < 2e-4


def test_exported_policy_matches():
    mx.set_default_device(mx.cpu)
    mx.random.seed(0)
    schema = json.loads(zvtes_py.schema())
    model = Policy(schema, d=32, layers=2).eval()
    # Untrained biases and norms are 0 and 1: randomize them, to see them read.
    randomize_params(model, 0.1)
    data = dump(state_dict(model), zvtes_py.vocab_keys(), 32, 2)
    for obs in observations(40, seed=3):
        compare(model, data, obs)
    # `V3`: the deck rows pooled into the context token, alike.
    seen = 0
    for obs in observations(40, seed=4, obs=3):
        assert not (obs["tok_ids"][..., 0] == 7).any()
        seen += int(obs["deck_n"].sum())
        compare(model, data, obs)
    assert seen


def test_a_policy_without_the_seats_context():
    # A `.zvp` exported before the seats' context (no `ctx.weight`) plays
    # as a network whose context layer is zero.
    mx.set_default_device(mx.cpu)
    mx.random.seed(1)
    schema = json.loads(zvtes_py.schema())
    model = Policy(schema, d=32, layers=2).eval()
    randomize_params(model, 0.1, skip=("ctx.weight",))
    assert not mx.any(model.ctx.weight != 0).item(), "the context layer starts at zero"
    old = {k: v for k, v in state_dict(model).items() if k != "ctx.weight"}
    data = dump(old, zvtes_py.vocab_keys(), 32, 2, obs=3)
    seen = 0
    for obs in observations(30, seed=5, obs=3):
        seen += int(np.abs(obs["ctx"]).sum() > 0)
        compare(model, data, obs)
    assert seen, "the observations carry a context"


def test_an_older_vocabulary_is_rekeyed():
    mx.set_default_device(mx.cpu)
    mx.random.seed(1)
    schema = json.loads(zvtes_py.schema())
    model = Policy(schema, d=32, layers=1).eval()
    keys = zvtes_py.vocab_keys()
    order = np.random.default_rng(1).permutation(np.arange(1, len(keys)))
    order = np.concatenate([[0], order])
    state = dict(state_dict(model))
    state["vocab.weight"] = mx.array(np.asarray(state["vocab.weight"])[order])
    data = dump(state, [keys[i] for i in order], 32, 1)
    for obs in observations(10, seed=5):
        compare(model, data, obs)


def test_a_v2_policy_matches():
    """A network reading `V2` (ash heaps, events: a token type per choice
    kind) exports with its version and plays as trained."""
    mx.set_default_device(mx.cpu)
    mx.random.seed(2)
    schema = json.loads(zvtes_py.schema())
    model = Policy(schema, d=32, layers=1).eval()
    randomize_params(model, 0.1)
    data = dump(state_dict(model), zvtes_py.vocab_keys(), 32, 1, obs=2)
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


def test_a_narrower_context_layer_widens_with_zeros():
    mx.set_default_device(mx.cpu)
    mx.random.seed(2)
    schema = json.loads(zvtes_py.schema())
    model = Policy(schema, d=32, layers=2).eval()
    randomize_params(model, 0.1)
    old = state_dict(model)
    slots = schema["ctx_slots"]
    narrow = {**old, "ctx.weight": mx.array(old["ctx.weight"][:, :-slots])}
    w_zero = np.asarray(old["ctx.weight"], dtype=np.float32).copy()
    w_zero[:, -slots:] = 0.0
    load_state_dict(model, {**old, "ctx.weight": mx.array(w_zero)})
    data = dump(narrow, zvtes_py.vocab_keys(), 32, 2, obs=3)
    for obs in observations(20, seed=6, obs=3):
        compare(model, data, obs)
    widened = remap_vocab(narrow, zvtes_py.vocab_keys(), zvtes_py.vocab_keys(), state_dict(model))
    assert np.array_equal(np.asarray(widened["ctx.weight"]), np.asarray(model.ctx.weight))


def test_b1_mech_policy_matches_and_zero_shot_rekeys():
    mx.set_default_device(mx.cpu)
    mx.random.seed(7)
    schema = json.loads(zvtes_py.schema())
    vm = zvtes_py.vocab_mech(5)
    assert vm.shape == (schema["vocab"], schema["mech_dim_v5"])
    model = Policy(schema, d=32, layers=2, vocab_mech=vm).eval()
    randomize_params(model, 0.1)
    data = dump(state_dict(model), zvtes_py.vocab_keys(), 32, 2, obs=5)
    assert b"\nobs 5\n" in data
    seen = 0
    for obs in observations(30, seed=11, obs=5):
        seen += int(obs["deck_n"].sum())
        compare(model, data, obs)
    assert seen > 0

    keys = zvtes_py.vocab_keys()
    kept = [0] + [i for i in range(1, len(keys)) if i % 2 == 0]
    state = dict(state_dict(model))
    state["vocab.weight"] = mx.array(np.asarray(state["vocab.weight"])[kept])
    data_partial = dump(state, [keys[i] for i in kept], 32, 2, obs=5)
    remapped = Policy(schema, d=32, layers=2, vocab_mech=vm).eval()
    remapped_sd = remap_vocab(state, [keys[i] for i in kept], keys, state_dict(remapped))
    unseen = [i for i in range(1, len(keys)) if i % 2 == 1]
    vw = np.asarray(remapped_sd["vocab.weight"], dtype=np.float32).copy()
    vw[unseen] = 0.0
    remapped_sd["vocab.weight"] = mx.array(vw)
    load_state_dict(remapped, remapped_sd)
    for obs in observations(10, seed=12, obs=5):
        compare(remapped, data_partial, obs)


def test_b1_id_dropout_only_drops_cards():
    mx.set_default_device(mx.cpu)
    mx.random.seed(9)
    schema = json.loads(zvtes_py.schema())
    vm = zvtes_py.vocab_mech(5)
    model = Policy(schema, d=32, layers=1, vocab_mech=vm, id_dropout=1.0).train()
    randomize_params(model, 0.2)
    card_id = mx.array([1, 2, 100], dtype=mx.int32)
    win_idx = next(i for i, k in enumerate(zvtes_py.vocab_keys()) if k.startswith("window:"))
    win_id = mx.array([win_idx], dtype=mx.int32)
    got_card = embed_vocab(model, card_id)
    want_card = model.mech_proj(model.vocab_mech[card_id])
    got_win = embed_vocab(model, win_id)
    want_win = model.vocab(win_id)
    mx.eval(got_card, want_card, got_win, want_win)
    np.testing.assert_allclose(np.asarray(got_card), np.asarray(want_card), atol=1e-5)
    np.testing.assert_allclose(np.asarray(got_win), np.asarray(want_win), atol=1e-5)


def test_b2_cross_attn_and_combat_head_match_rust():
    mx.set_default_device(mx.cpu)
    mx.random.seed(13)
    schema = json.loads(zvtes_py.schema())
    vm = zvtes_py.vocab_mech(5)
    for use_mech in (False, True):
        model = Policy(
            schema, d=32, layers=2, vocab_mech=vm if use_mech else None, cross_attn=True
        ).eval()
        randomize_params(model, 0.1)
        data = dump(state_dict(model), zvtes_py.vocab_keys(), 32, 2, obs=5)
        for obs in observations(25, seed=15 + int(use_mech), obs=5):
            compare(model, data, obs)


def test_b4_coalition_politics_header_exports_and_loads():
    mx.set_default_device(mx.cpu)
    schema = json.loads(zvtes_py.schema())
    model = Policy(schema, d=16, layers=1).eval()
    keys = zvtes_py.vocab_keys()
    off = dump(state_dict(model), keys, 16, 1, obs=5, coalition_politics=False)
    on = dump(state_dict(model), keys, 16, 1, obs=5, coalition_politics=True)
    assert b"\ncoalition_politics 1\n" not in off
    assert b"\ncoalition_politics 1\n" in on
    obs = next(observations(1, seed=21, obs=5))
    compare(model, on, obs)


def test_b3_gru_multi_step_matches_rust():
    mx.set_default_device(mx.cpu)
    mx.random.seed(23)
    schema = json.loads(zvtes_py.schema())
    vm = zvtes_py.vocab_mech(5)
    for full in (False, True):
        model = Policy(
            schema,
            d=32,
            layers=2,
            vocab_mech=vm if full else None,
            cross_attn=full,
            use_gru=True,
        ).eval()
        randomize_params(model, 0.1)
        data = dump(state_dict(model), zvtes_py.vocab_keys(), 32, 2, obs=5)
        assert b"board_aux." not in data
        h_py = mx.zeros((1, 32), dtype=mx.float32)
        h_rs = [0.0] * 32
        for obs in observations(12, seed=25 + int(full), obs=5):
            b = batch_of(obs)
            b0 = {k: v[:1] for k, v in b.items()}
            logits, val, h_py = forward(model, b0, h=h_py, return_h=True, drop_ids=False)
            mx.eval(logits, val, h_py)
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
            np.testing.assert_allclose(got, np.asarray(logits[0, :o]), atol=2e-4)
            assert abs(v_rs - float(val[0].item())) < 2e-4
            np.testing.assert_allclose(h_rs, np.asarray(h_py[0]), atol=2e-4)


def compare_public_value(model, data, obs):
    b = batch_of(obs)
    _, _, aux = forward(model, b, drop_ids=False, return_aux=True)
    _, _, gw_logits, vp_logits, _, _ = aux
    p_gw0 = mx.softmax(gw_logits, axis=-1)[:, 0]
    vp_probs0 = mx.softmax(vp_logits[:, 0, :], axis=-1)
    bins = mx.arange(11, dtype=mx.float32) * 0.5
    evp0 = (vp_probs0 * bins[None, :]).sum(axis=-1)
    v0 = (evp0 + 5.0 * p_gw0) / 5.0
    mx.eval(v0, p_gw0, evp0)
    v0_np = np.asarray(v0, dtype=np.float32)
    pgw_np = np.asarray(p_gw0, dtype=np.float32)
    evp_np = np.asarray(evp0, dtype=np.float32)
    for i in range(len(obs["tok_n"])):
        t, o, k, a = int(obs["tok_n"][i]), int(obs["opt_n"][i]), int(obs["deck_n"][i]), int(obs["ash_n"][i])
        got = zvtes_py.policy_public_value(
            data,
            obs["tok_ids"][i, :t].tolist(),
            obs["tok_f"][i, :t].tolist(),
            obs["opt_ids"][i, :o].tolist(),
            obs["opt_f"][i, :o].tolist(),
            obs["deck_ids"][i, :k].tolist(),
            obs["deck_f"][i, :k].tolist(),
            obs["ctx"][i].tolist(),
            ash_ids=obs["ash_ids"][i, :a].tolist(),
            seat_ctx=obs["seat_ctx"][i].tolist(),
            obs_mech=obs["obs_mech"][i].tolist(),
        )
        assert got is not None
        rv, rpgw, revp = got
        assert abs(rv - float(v0_np[i])) < 2e-4
        assert abs(rpgw - float(pgw_np[i])) < 2e-4
        assert abs(revp - float(evp_np[i])) < 2e-4


def test_v6_policy_mode_mech_ash_seat_ctx_matches_rust():
    """`obs=6` Policy (108d `vocab_mech`, `mode_mech` via `opt_ids[5]`,
    `ash_ids` pooling, `seat_ctx`, `obs_mech`, `opt_ctx`, masked `T_SEAT`
    value pooling, `nudges 0` header, exported public value head, and stripped
    training-only `T_SEAT` aux heads) matches Rust `zvtes_policy::Net`."""
    mx.set_default_device(mx.cpu)
    mx.random.seed(41)
    schema = json.loads(zvtes_py.schema())
    vm = zvtes_py.vocab_mech(6)
    mm = zvtes_py.mode_mech()
    assert vm.shape == (schema["vocab"], schema["mech_dim"])
    assert mm.shape == (schema["mode_mech"], schema["mech_dim"])
    model = Policy(
        schema, d=32, layers=2, vocab_mech=vm, cross_attn=True, obs=6, mode_mech=mm
    ).eval()
    randomize_params(model, 0.1)
    data = dump(state_dict(model), zvtes_py.vocab_keys(), 32, 2, obs=6, coalition_politics=True)
    assert b"\nobs 6\n" in data
    assert b"\nnudges 0\n" in data
    assert b"tensor ctx.weight " not in data
    for prefix in (b"opp_deck_head.", b"next_oust_head.", b"opp_hand_head."):
        assert prefix not in data
    for prefix in (b"tensor seat_return_head.weight ", b"tensor seat_draw_head.weight "):
        assert prefix in data
    seen_mode = 0
    seen_ash = 0
    for obs in observations(50, seed=43, obs=6):
        seen_mode += int((obs["opt_ids"][..., 5] > 0).sum())
        seen_ash += int(obs["ash_n"].sum())
        compare(model, data, obs)
        compare_public_value(model, data, obs)
    assert seen_mode > 0
    assert seen_ash > 0


def test_v7_policy_public_value_and_narrow_tok_opt_widening():
    """`obs=7` Policy matches Rust on both logits and exported `public_value`,
    and older `V6` checkpoints (`tok_f` 64 cols, `opt_f` 24 cols, no public value
    head) zero-pad cleanly in both `Net::load` and `remap_vocab`."""
    mx.set_default_device(mx.cpu)
    mx.random.seed(47)
    schema = json.loads(zvtes_py.schema())
    assert schema["tok_f"] == 72 and schema["opt_f"] == 32
    vm = zvtes_py.vocab_mech(7)
    mm = zvtes_py.mode_mech()
    model = Policy(
        schema, d=32, layers=2, vocab_mech=vm, cross_attn=True, obs=7, mode_mech=mm
    ).eval()
    randomize_params(model, 0.1)
    data = dump(state_dict(model), zvtes_py.vocab_keys(), 32, 2, obs=7, coalition_politics=True)
    assert b"\nobs 7\n" in data
    seen_v7_tok = 0
    seen_v7_opt = 0
    for obs in observations(40, seed=49, obs=7):
        seen_v7_tok += int((obs["tok_f"][..., 64:] != 0).any())
        seen_v7_opt += int((obs["opt_f"][..., 20:] != 0).any())
        compare(model, data, obs)
        compare_public_value(model, data, obs)
    assert seen_v7_tok > 0 and seen_v7_opt > 0

    # Legacy `V6` checkpoint (`tok_f` 64 cols, `opt_f` 24 cols, no public value)
    # widens with zeros in both Rust `Net::load` and Python `remap_vocab`.
    full_sd = state_dict(model)
    legacy_sd = {
        k: v
        for k, v in full_sd.items()
        if not k.startswith(("seat_return_head.", "seat_draw_head."))
    }
    legacy_sd["tok_f.weight"] = mx.array(full_sd["tok_f.weight"][:, :64])
    legacy_sd["opt_f.weight"] = mx.array(full_sd["opt_f.weight"][:, :24])
    legacy_zvp = dump(legacy_sd, zvtes_py.vocab_keys(), 32, 2, obs=6, coalition_politics=True)
    remapped = remap_vocab(legacy_sd, zvtes_py.vocab_keys(), zvtes_py.vocab_keys(), full_sd)
    assert remapped["tok_f.weight"].shape == (32, 72)
    assert remapped["opt_f.weight"].shape == (32, 32)
    assert not mx.any(remapped["tok_f.weight"][:, 64:] != 0).item()
    assert not mx.any(remapped["opt_f.weight"][:, 24:] != 0).item()
    v6_model = Policy(schema, d=32, layers=2, vocab_mech=vm, cross_attn=True, obs=6, mode_mech=mm).eval()
    load_state_dict(v6_model, remapped)
    for obs in observations(15, seed=51, obs=6):
        compare(v6_model, legacy_zvp, obs)
        t, o, k, a = int(obs["tok_n"][0]), int(obs["opt_n"][0]), int(obs["deck_n"][0]), int(obs["ash_n"][0])
        assert (
            zvtes_py.policy_public_value(
                legacy_zvp,
                obs["tok_ids"][0, :t].tolist(),
                obs["tok_f"][0, :t].tolist(),
                obs["opt_ids"][0, :o].tolist(),
                obs["opt_f"][0, :o].tolist(),
                obs["deck_ids"][0, :k].tolist(),
                obs["deck_f"][0, :k].tolist(),
                obs["ctx"][0].tolist(),
                ash_ids=obs["ash_ids"][0, :a].tolist(),
                seat_ctx=obs["seat_ctx"][0].tolist(),
                obs_mech=obs["obs_mech"][0].tolist(),
            )
            is None
        )


def test_convert_pt_roundtrips_without_torch(tmp_path):
    """One-time `.pt` converter (`train.convert_pt`) reads legacy PyTorch zip
    archives without `torch` and preserves exact `.zvp` logit/value parity."""
    import collections
    import io
    import pickle
    import zipfile

    from train.assess import load
    from train.convert_pt import convert_pt
    from train.export import export

    mx.set_default_device(mx.cpu)
    mx.random.seed(31)
    schema = json.loads(zvtes_py.schema())
    vm = zvtes_py.vocab_mech(5)
    model = Policy(schema, d=16, layers=1, vocab_mech=vm, cross_attn=True).eval()
    randomize_params(model, 0.1)
    sd = {k: np.asarray(v, dtype=np.float32) for k, v in state_dict(model).items()}
    keys = zvtes_py.vocab_keys()

    # Build a minimal PyTorch-format zip archive (`data.pkl` + `data/N`).
    class _FakeStorage:
        def __init__(self, idx, arr):
            self.idx, self.arr = idx, arr

    class _FakeTensor:
        def __init__(self, storage):
            self.storage = storage

    _FloatStorage = type("FloatStorage", (), {"__module__": "torch", "__qualname__": "FloatStorage"})

    def _rebuild_tensor_v2(*args):
        raise AssertionError("unpickler should intercept")

    _rebuild_tensor_v2.__module__ = "torch._utils"
    _rebuild_tensor_v2.__qualname__ = "_rebuild_tensor_v2"

    class _PtPickler(pickle.Pickler):
        def __init__(self, f):
            super().__init__(f, protocol=2)
            self.blobs = {}

        def persistent_id(self, obj):
            if isinstance(obj, _FakeStorage):
                self.blobs[str(obj.idx)] = np.ascontiguousarray(obj.arr, dtype="<f4").tobytes()
                return ("storage", _FloatStorage, str(obj.idx), "cpu", obj.arr.size)
            return None

        def reducer_override(self, obj):
            if isinstance(obj, _FakeTensor):
                arr = obj.storage.arr
                strides = tuple(s // arr.dtype.itemsize for s in arr.strides)
                return (_rebuild_tensor_v2, (obj.storage, 0, arr.shape, strides, False, collections.OrderedDict()))
            return NotImplemented

    import sys
    import types

    fake_torch = types.ModuleType("torch")
    fake_torch.FloatStorage = _FloatStorage
    fake_utils = types.ModuleType("torch._utils")
    fake_utils._rebuild_tensor_v2 = _rebuild_tensor_v2
    sys.modules["torch"] = fake_torch
    sys.modules["torch._utils"] = fake_utils
    try:
        payload = {
            "model": collections.OrderedDict((k, _FakeTensor(_FakeStorage(i, arr))) for i, (k, arr) in enumerate(sd.items())),
            "optimizer": {"state": {}},
            "iteration": 42,
            "config": {"d": 16, "layers": 1, "obs": 5, "mech": True, "cross_attn": True, "coalition_politics": True},
            "vocab": keys,
            "best": 1.25,
            "pfsp": {"p": {"aggro": 0.6}, "exploiter_since": 0, "generation": 1, "decks_of": {30001: 5}},
        }
        buf = io.BytesIO()
        pickler = _PtPickler(buf)
        pickler.dump(payload)
    finally:
        sys.modules.pop("torch", None)
        sys.modules.pop("torch._utils", None)

    pt_path = tmp_path / "legacy.pt"
    with zipfile.ZipFile(pt_path, "w") as zf:
        zf.writestr("archive/data.pkl", buf.getvalue())
        for idx, raw in pickler.blobs.items():
            zf.writestr(f"archive/data/{idx}", raw)

    st_path = tmp_path / "converted.safetensors"
    zvp_path = tmp_path / "converted.zvp"
    convert_pt(pt_path, st_path)
    export(st_path, zvp_path)
    loaded_pol, _, cfg, _ = load(st_path)
    assert cfg["iteration"] == 42 and cfg["coalition_politics"] is True
    data = zvp_path.read_bytes()
    for obs in observations(5, seed=33, obs=5):
        compare(loaded_pol, data, obs)
        compare(model, data, obs)


def test_logit_cap_exports_and_matches_rust():
    """`logit_cap > 0` exports as a `.zvp` header, bounds logits strictly within
    `[-C, C]`, and matches Rust `zvtes_policy::Net` within `2e-4`."""
    mx.set_default_device(mx.cpu)
    mx.random.seed(53)
    schema = json.loads(zvtes_py.schema())
    vm = zvtes_py.vocab_mech(7)
    mm = zvtes_py.mode_mech()
    model = Policy(
        schema, d=32, layers=2, vocab_mech=vm, cross_attn=True, obs=7, mode_mech=mm, logit_cap=5.0
    ).eval()
    randomize_params(model, 0.8)
    data = dump(state_dict(model), zvtes_py.vocab_keys(), 32, 2, obs=7, coalition_politics=True, logit_cap=5.0)
    data_uncapped = dump(state_dict(model), zvtes_py.vocab_keys(), 32, 2, obs=7, coalition_politics=True)
    assert b"\nlogit_cap 5\n" in data
    assert b"\nlogit_cap " not in data_uncapped
    for obs in observations(25, seed=55, obs=7):
        logits, _ = forward(model, batch_of(obs), drop_ids=False)
        mx.eval(logits)
        l_np = np.asarray(logits, dtype=np.float32)
        for i in range(len(obs["tok_n"])):
            o = int(obs["opt_n"][i])
            assert np.all(np.abs(l_np[i, :o]) <= 5.0 + 1e-5)
        compare(model, data, obs)


def test_combat_gate_exports_and_matches_rust():
    """`combat_gate=True` exports as `combat_gate 1` in `.zvp`, matches Rust
    within `2e-4`, and zeroes `combat_in` on non-Rush / non-DeclareBlock options."""
    mx.set_default_device(mx.cpu)
    mx.random.seed(59)
    schema = json.loads(zvtes_py.schema())
    vm = zvtes_py.vocab_mech(7)
    mm = zvtes_py.mode_mech()
    model = Policy(
        schema, d=32, layers=2, vocab_mech=vm, cross_attn=True, obs=7, mode_mech=mm, combat_gate=True
    ).eval()
    randomize_params(model, 0.2)
    data = dump(
        state_dict(model), zvtes_py.vocab_keys(), 32, 2, obs=7, coalition_politics=True, combat_gate=True
    )
    data_ungated = dump(
        state_dict(model), zvtes_py.vocab_keys(), 32, 2, obs=7, coalition_politics=True, combat_gate=False
    )
    assert b"\ncombat_gate 1\n" in data
    assert b"\ncombat_gate " not in data_ungated

    perturbed = model.clone().eval()
    sd = state_dict(perturbed)
    sd["combat_in.weight"] = sd["combat_in.weight"] + 5.0
    load_state_dict(perturbed, sd)
    saw_non_combat = 0
    saw_combat = 0
    for obs in observations(60, seed=61, obs=7):
        compare(model, data, obs)
        b = batch_of(obs)
        l1, _ = forward(model, b, drop_ids=False)
        l2, _ = forward(perturbed, b, drop_ids=False)
        mask = model._combat_gate_mask(b["opt_ids"], b["opt_f"])
        mx.eval(l1, l2, mask)
        l1_np, l2_np, m_np = np.asarray(l1), np.asarray(l2), np.asarray(mask)
        for i in range(len(obs["tok_n"])):
            o = int(obs["opt_n"][i])
            non_c = ~m_np[i, :o]
            is_c = m_np[i, :o]
            if non_c.any():
                saw_non_combat += int(non_c.sum())
                np.testing.assert_allclose(l1_np[i, :o][non_c], l2_np[i, :o][non_c], atol=1e-6)
            if is_c.any():
                saw_combat += int(is_c.sum())
                assert np.max(np.abs(l1_np[i, :o][is_c] - l2_np[i, :o][is_c])) > 1e-2
    assert saw_non_combat > 0 and saw_combat > 0


def test_v8_asymmetric_pointers_host_agg_parity_and_p23_warm_start():
    """`obs=8` splits `tok_ptr` into asymmetric `tok_ptr_a`/`tok_ptr_b`, adds
    zero-init `host_agg` (`T_CARD -> host T_MINION`), matches Rust `<= 2e-4`,
    and warm-starts identically from an `obs=7` (`p23`) Policy and Critic."""
    from train.model import Critic

    mx.set_default_device(mx.cpu)
    mx.random.seed(67)
    schema = json.loads(zvtes_py.schema())
    vm = zvtes_py.vocab_mech(8)
    mm = zvtes_py.mode_mech()
    keys = zvtes_py.vocab_keys()

    # 1. Rust/Python parity: distinct tok_ptr_a != tok_ptr_b, non-zero host_agg.
    model = Policy(
        schema, d=32, layers=2, vocab_mech=vm, cross_attn=True, obs=8, mode_mech=mm, combat_gate=True
    ).eval()
    assert not mx.any(model.host_agg.weight != 0).item(), "host_agg starts at zero"
    randomize_params(model, 0.15)
    assert mx.any(model.host_agg.weight != 0).item()
    assert mx.any(model.tok_ptr_a.weight != model.tok_ptr_b.weight).item()
    data = dump(
        state_dict(model), keys, 32, 2, obs=8, coalition_politics=True, combat_gate=True
    )
    assert b"\nobs 8\n" in data
    assert b"tensor tok_ptr_a.weight " in data and b"tensor tok_ptr_b.weight " in data
    assert b"tensor host_agg.weight " in data
    assert b"tensor tok_ptr.weight " not in data
    saw_attached = 0
    for obs in observations(60, seed=71, obs=8):
        compare(model, data, obs)
        compare_public_value(model, data, obs)
        t_card = schema["t_card"]
        saw_attached += int(((obs["tok_ids"][..., 0] == t_card) & (obs["tok_ids"][..., 2] > 0)).sum())
    assert saw_attached > 0, "expected attached T_CARD tokens in parity sweep"

    # 2. Exact p23 (obs=7 -> obs=8) step-0 warm-start on Policy and Critic.
    p7 = Policy(
        schema, d=32, layers=2, vocab_mech=vm, cross_attn=True, obs=7, mode_mech=mm, combat_gate=True
    ).eval()
    c7 = Critic(schema, d=32, layers=2, vocab_mech=vm, obs=7).eval()
    randomize_params(p7, 0.15)
    randomize_params(c7, 0.15)

    p8 = Policy(
        schema, d=32, layers=2, vocab_mech=vm, cross_attn=True, obs=8, mode_mech=mm, combat_gate=True
    ).eval()
    c8 = Critic(schema, d=32, layers=2, vocab_mech=vm, obs=8).eval()
    p8_sd = remap_vocab(state_dict(p7), keys, keys, state_dict(p8))
    c8_sd = remap_vocab(state_dict(c7), keys, keys, state_dict(c8))
    load_state_dict(p8, p8_sd)
    load_state_dict(c8, c8_sd)
    assert not mx.any(p8.host_agg.weight != 0).item()
    assert not mx.any(c8.host_agg.weight != 0).item()
    np.testing.assert_array_equal(np.asarray(p8.tok_ptr_a.weight), np.asarray(p7.tok_ptr.weight))
    np.testing.assert_array_equal(np.asarray(p8.tok_ptr_b.weight), np.asarray(p7.tok_ptr.weight))
    np.testing.assert_array_equal(np.asarray(c8.tok_ptr_a.weight), np.asarray(c7.tok_ptr.weight))
    np.testing.assert_array_equal(np.asarray(c8.tok_ptr_b.weight), np.asarray(c7.tok_ptr.weight))

    for obs in observations(25, seed=73, obs=7):
        b = batch_of(obs)
        l7, v7, aux7 = forward(p7, b, drop_ids=False, return_aux=True)
        l8, v8, aux8 = forward(p8, b, drop_ids=False, return_aux=True)
        cv7, gw7, vp7, _ = c7(
            b["tok_ids"], b["tok_f"], b["tok_n"], b["deck_ids"], b["deck_f"], b["deck_n"], None,
            ash_ids=b["ash_ids"], seat_ctx=b["seat_ctx"], obs_mech=b["obs_mech"], return_dist=True,
        )
        cv8, gw8, vp8, _ = c8(
            b["tok_ids"], b["tok_f"], b["tok_n"], b["deck_ids"], b["deck_f"], b["deck_n"], None,
            ash_ids=b["ash_ids"], seat_ctx=b["seat_ctx"], obs_mech=b["obs_mech"], return_dist=True,
        )
        mx.eval(l7, v7, l8, v8, aux7[2], aux8[2], cv7, gw7, vp7, cv8, gw8, vp8)
        np.testing.assert_allclose(np.asarray(l8), np.asarray(l7), atol=1e-5)
        np.testing.assert_allclose(np.asarray(v8), np.asarray(v7), atol=1e-5)
        np.testing.assert_allclose(np.asarray(aux8[2]), np.asarray(aux7[2]), atol=1e-5)
        np.testing.assert_allclose(np.asarray(cv8), np.asarray(cv7), atol=1e-5)
        np.testing.assert_allclose(np.asarray(gw8), np.asarray(gw7), atol=1e-5)
        np.testing.assert_allclose(np.asarray(vp8), np.asarray(vp7), atol=1e-5)


def test_v9_target_polarity_parity_and_backward_compat():
    """`obs=9` widens `OPT_F` (`28 -> 32`) and `MECH_DIM` (`108 -> 110`) with
    AST target-polarity features, matches Rust `<= 2e-4`, loads narrower
    `obs <= 8` `.zvp` files identically, and warm-starts from `obs=7` (`p23`)
    and `obs=8` at exact step-0 equivalence even on `obs=9` inputs."""
    from train.model import Critic

    mx.set_default_device(mx.cpu)
    mx.random.seed(79)
    schema = json.loads(zvtes_py.schema())
    assert schema["opt_f"] >= 32 and schema["mech_dim"] >= 110
    vm = zvtes_py.vocab_mech(9)
    mm = zvtes_py.mode_mech()
    keys = zvtes_py.vocab_keys()

    # 1. Rust/Python parity on `obs=9` with active target-polarity features.
    model = Policy(
        schema, d=32, layers=2, vocab_mech=vm, cross_attn=True, obs=9, mode_mech=mm, combat_gate=True
    ).eval()
    randomize_params(model, 0.15)
    data = dump(
        state_dict(model), keys, 32, 2, obs=9, coalition_politics=True, combat_gate=True
    )
    assert b"\nobs 9\n" in data
    seen_pol = 0
    for obs in observations(60, seed=83, obs=9):
        compare(model, data, obs)
        compare_public_value(model, data, obs)
        seen_pol += int((obs["opt_f"][..., 28:] != 0).sum())
    assert seen_pol > 0, "expected active V9 target-polarity option features"

    # 2. Legacy `obs=7` (`p23` shape: opt_f=28, mech=108, deck_mech=216) loads
    # in Rust `Net::load` and `remap_vocab` into `obs=9` at exact parity.
    p7 = Policy(
        schema, d=32, layers=2, vocab_mech=vm, cross_attn=True, obs=7, mode_mech=mm
    ).eval()
    c7 = Critic(schema, d=32, layers=2, vocab_mech=vm, obs=7).eval()
    randomize_params(p7, 0.15)
    randomize_params(c7, 0.15)
    p7_sd = state_dict(p7)
    c7_sd = state_dict(c7)
    mdim = schema["mech_dim"]
    narrow_p7 = dict(p7_sd)
    narrow_p7["opt_f.weight"] = mx.array(p7_sd["opt_f.weight"][:, :28])
    narrow_p7["seat_ctx.weight"] = mx.array(p7_sd["seat_ctx.weight"][:, :73])
    narrow_p7["mech_proj.weight"] = mx.array(p7_sd["mech_proj.weight"][:, :108])
    narrow_p7["obs_mech.weight"] = mx.array(p7_sd["obs_mech.weight"][:, :108])
    narrow_p7["deck_mech.weight"] = mx.concatenate(
        [p7_sd["deck_mech.weight"][:, :108], p7_sd["deck_mech.weight"][:, mdim:mdim + 108]],
        axis=1,
    )
    narrow_c7 = dict(c7_sd)
    narrow_c7["seat_ctx.weight"] = mx.array(c7_sd["seat_ctx.weight"][:, :73])
    narrow_c7["mech_proj.weight"] = mx.array(c7_sd["mech_proj.weight"][:, :108])
    narrow_c7["obs_mech.weight"] = mx.array(c7_sd["obs_mech.weight"][:, :108])
    narrow_c7["deck_mech.weight"] = mx.concatenate(
        [c7_sd["deck_mech.weight"][:, :108], c7_sd["deck_mech.weight"][:, mdim:mdim + 108]],
        axis=1,
    )

    # Zero-padded `obs=7` reference matches narrow legacy `.zvp` in Rust.
    p7_ref = Policy(
        schema, d=32, layers=2, vocab_mech=vm, cross_attn=True, obs=7, mode_mech=mm
    ).eval()
    load_state_dict(p7_ref, remap_vocab(narrow_p7, keys, keys, state_dict(p7_ref)))
    legacy_zvp = dump(narrow_p7, keys, 32, 2, obs=7, coalition_politics=True)
    for obs in observations(15, seed=89, obs=7):
        compare(p7_ref, legacy_zvp, obs)

    # Warm-started `obs=9` Policy + Critic match narrow `obs=7` on `obs=9`
    # inputs (new opt_f[28..32] and mech[108..110] columns are exact zeros).
    p9 = Policy(
        schema, d=32, layers=2, vocab_mech=vm, cross_attn=True, obs=9, mode_mech=mm
    ).eval()
    c9 = Critic(schema, d=32, layers=2, vocab_mech=vm, obs=9).eval()
    load_state_dict(p9, remap_vocab(narrow_p7, keys, keys, state_dict(p9)))
    load_state_dict(c9, remap_vocab(narrow_c7, keys, keys, state_dict(c9)))
    c7_ref = Critic(schema, d=32, layers=2, vocab_mech=vm, obs=7).eval()
    load_state_dict(c7_ref, remap_vocab(narrow_c7, keys, keys, state_dict(c7_ref)))
    for obs in observations(20, seed=97, obs=9):
        b = batch_of(obs)
        l7, v7, aux7 = forward(p7_ref, b, drop_ids=False, return_aux=True)
        l9, v9, aux9 = forward(p9, b, drop_ids=False, return_aux=True)
        cv7, gw7, vp7, _ = c7_ref(
            b["tok_ids"], b["tok_f"], b["tok_n"], b["deck_ids"], b["deck_f"], b["deck_n"], None,
            ash_ids=b["ash_ids"], seat_ctx=b["seat_ctx"], obs_mech=b["obs_mech"], return_dist=True,
        )
        cv9, gw9, vp9, _ = c9(
            b["tok_ids"], b["tok_f"], b["tok_n"], b["deck_ids"], b["deck_f"], b["deck_n"], None,
            ash_ids=b["ash_ids"], seat_ctx=b["seat_ctx"], obs_mech=b["obs_mech"], return_dist=True,
        )
        mx.eval(l7, v7, l9, v9, aux7[2], aux9[2], cv7, gw7, vp7, cv9, gw9, vp9)
        np.testing.assert_allclose(np.asarray(l9), np.asarray(l7), atol=1e-5)
        np.testing.assert_allclose(np.asarray(v9), np.asarray(v7), atol=1e-5)
        np.testing.assert_allclose(np.asarray(aux9[2]), np.asarray(aux7[2]), atol=1e-5)
        np.testing.assert_allclose(np.asarray(cv9), np.asarray(cv7), atol=1e-5)
        np.testing.assert_allclose(np.asarray(gw9), np.asarray(gw7), atol=1e-5)
        np.testing.assert_allclose(np.asarray(vp9), np.asarray(vp7), atol=1e-5)


def test_v10_tactical_features_parity_and_backward_compat():
    """`obs=10` widens `MECH_DIM` (`110 -> 117`) and `SEAT_CTX` (`73 -> 74`),
    matches Rust `<= 2e-4`, loads narrower `obs=7` and `obs=9` `.zvp` files
    identically, and warm-starts from `obs=7` and `obs=9` Policy + Critic at
    exact step-0 equivalence."""
    from train.model import Critic

    mx.set_default_device(mx.cpu)
    mx.random.seed(101)
    schema = json.loads(zvtes_py.schema())
    assert schema["mech_dim"] == 117
    assert schema["seat_ctx"] == 74
    vm = zvtes_py.vocab_mech(10)
    mm = zvtes_py.mode_mech()
    keys = zvtes_py.vocab_keys()

    # 1. Rust/Python parity on `obs=10` `.zvp` export.
    model = Policy(
        schema, d=32, layers=2, vocab_mech=vm, cross_attn=True, obs=10, mode_mech=mm,
        combat_gate=True,
    ).eval()
    randomize_params(model, 0.15)
    data = dump(
        state_dict(model), keys, 32, 2, obs=10, coalition_politics=True, combat_gate=True
    )
    assert b"\nobs 10\n" in data
    for obs in observations(50, seed=103, obs=10):
        compare(model, data, obs)
        compare_public_value(model, data, obs)

    # 2. Narrow `obs=9` (seat_ctx=73, mech=110) loads in Rust and warm-starts
    # into `obs=10` Policy + Critic at exact step-0 parity on `obs=9` inputs.
    p9 = Policy(
        schema, d=32, layers=2, vocab_mech=vm, cross_attn=True, obs=9, mode_mech=mm
    ).eval()
    c9 = Critic(schema, d=32, layers=2, vocab_mech=vm, obs=9).eval()
    randomize_params(p9, 0.15)
    randomize_params(c9, 0.15)
    p9_sd = state_dict(p9)
    c9_sd = state_dict(c9)
    narrow_p9 = dict(p9_sd)
    narrow_p9["seat_ctx.weight"] = mx.array(p9_sd["seat_ctx.weight"][:, :73])
    narrow_p9["mech_proj.weight"] = mx.array(p9_sd["mech_proj.weight"][:, :110])
    narrow_p9["obs_mech.weight"] = mx.array(p9_sd["obs_mech.weight"][:, :110])
    narrow_p9["deck_mech.weight"] = mx.concatenate(
        [p9_sd["deck_mech.weight"][:, :110], p9_sd["deck_mech.weight"][:, 117:227]],
        axis=1,
    )
    narrow_c9 = dict(c9_sd)
    narrow_c9["seat_ctx.weight"] = mx.array(c9_sd["seat_ctx.weight"][:, :73])
    narrow_c9["mech_proj.weight"] = mx.array(c9_sd["mech_proj.weight"][:, :110])
    narrow_c9["obs_mech.weight"] = mx.array(c9_sd["obs_mech.weight"][:, :110])
    narrow_c9["deck_mech.weight"] = mx.concatenate(
        [c9_sd["deck_mech.weight"][:, :110], c9_sd["deck_mech.weight"][:, 117:227]],
        axis=1,
    )
    p9_ref = Policy(
        schema, d=32, layers=2, vocab_mech=vm, cross_attn=True, obs=9, mode_mech=mm
    ).eval()
    load_state_dict(p9_ref, remap_vocab(narrow_p9, keys, keys, state_dict(p9_ref)))
    legacy9_zvp = dump(narrow_p9, keys, 32, 2, obs=9, coalition_politics=True)
    for obs in observations(15, seed=107, obs=9):
        compare(p9_ref, legacy9_zvp, obs)

    p10 = Policy(
        schema, d=32, layers=2, vocab_mech=vm, cross_attn=True, obs=10, mode_mech=mm
    ).eval()
    c10 = Critic(schema, d=32, layers=2, vocab_mech=vm, obs=10).eval()
    c9_ref = Critic(schema, d=32, layers=2, vocab_mech=vm, obs=9).eval()
    load_state_dict(p10, remap_vocab(narrow_p9, keys, keys, state_dict(p10)))
    load_state_dict(c10, remap_vocab(narrow_c9, keys, keys, state_dict(c10)))
    load_state_dict(c9_ref, remap_vocab(narrow_c9, keys, keys, state_dict(c9_ref)))
    for obs in observations(20, seed=109, obs=9):
        b = batch_of(obs)
        l9, v9, aux9 = forward(p9_ref, b, drop_ids=False, return_aux=True)
        l10, v10, aux10 = forward(p10, b, drop_ids=False, return_aux=True)
        cv9, gw9, vp9, _ = c9_ref(
            b["tok_ids"], b["tok_f"], b["tok_n"], b["deck_ids"], b["deck_f"], b["deck_n"], None,
            ash_ids=b["ash_ids"], seat_ctx=b["seat_ctx"], obs_mech=b["obs_mech"], return_dist=True,
        )
        cv10, gw10, vp10, _ = c10(
            b["tok_ids"], b["tok_f"], b["tok_n"], b["deck_ids"], b["deck_f"], b["deck_n"], None,
            ash_ids=b["ash_ids"], seat_ctx=b["seat_ctx"], obs_mech=b["obs_mech"], return_dist=True,
        )
        mx.eval(l9, v9, l10, v10, aux9[2], aux10[2], cv9, gw9, vp9, cv10, gw10, vp10)
        np.testing.assert_allclose(np.asarray(l10), np.asarray(l9), atol=1e-5)
        np.testing.assert_allclose(np.asarray(v10), np.asarray(v9), atol=1e-5)
        np.testing.assert_allclose(np.asarray(aux10[2]), np.asarray(aux9[2]), atol=1e-5)
        np.testing.assert_allclose(np.asarray(cv10), np.asarray(cv9), atol=1e-5)
        np.testing.assert_allclose(np.asarray(gw10), np.asarray(gw9), atol=1e-5)
        np.testing.assert_allclose(np.asarray(vp10), np.asarray(vp9), atol=1e-5)

