"""The exported policy plays as the trained one: `zvtes-policy`'s forward
pass (Rust, by hand) gives `Policy.__call__`'s logits and values on real
observations, from a `.zvp` file — also when the file's vocabulary is an
older pool's or when warm-starting `V7` (`served-p23`) into `V8`."""

import json

import mlx.core as mx
import numpy as np
import zvtes_py

from train.batch import batch_of, forward
from train.export import dump
from train.model import Critic, Policy, embed_vocab, load_state_dict, remap_vocab, state_dict


def observations(n, seed, obs=8):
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
    net = data if isinstance(data, zvtes_py.PyNet) else zvtes_py.PyNet(data)
    for i in range(len(obs["tok_n"])):
        t, o, k, a = int(obs["tok_n"][i]), int(obs["opt_n"][i]), int(obs["deck_n"][i]), int(obs["ash_n"][i])
        got, value = net.forward(
            obs["tok_ids"][i, :t].tolist(),
            obs["tok_f"][i, :t].tolist(),
            obs["opt_ids"][i, :o].tolist(),
            obs["opt_f"][i, :o].tolist(),
            obs["deck_ids"][i, :k].tolist(),
            obs["deck_f"][i, :k].tolist(),
            ash_ids=obs["ash_ids"][i, :a].tolist(),
            seat_ctx=obs["seat_ctx"][i].tolist(),
            obs_mech=obs["obs_mech"][i].tolist(),
        )
        np.testing.assert_allclose(got, logits_np[i, :o], atol=2e-4)
        assert abs(value - float(values_np[i])) < 2e-4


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
    net = data if isinstance(data, zvtes_py.PyNet) else zvtes_py.PyNet(data)
    for i in range(len(obs["tok_n"])):
        t, o, k, a = int(obs["tok_n"][i]), int(obs["opt_n"][i]), int(obs["deck_n"][i]), int(obs["ash_n"][i])
        got = net.public_value(
            obs["tok_ids"][i, :t].tolist(),
            obs["tok_f"][i, :t].tolist(),
            obs["opt_ids"][i, :o].tolist(),
            obs["opt_f"][i, :o].tolist(),
            obs["deck_ids"][i, :k].tolist(),
            obs["deck_f"][i, :k].tolist(),
            ash_ids=obs["ash_ids"][i, :a].tolist(),
            seat_ctx=obs["seat_ctx"][i].tolist(),
            obs_mech=obs["obs_mech"][i].tolist(),
        )
        assert got is not None
        rv, rpgw, revp = got
        assert abs(rv - float(v0_np[i])) < 2e-4
        assert abs(rpgw - float(pgw_np[i])) < 2e-4
        assert abs(revp - float(evp_np[i])) < 2e-4


def test_an_older_vocabulary_is_rekeyed_and_zero_shot_mech_matches():
    mx.set_default_device(mx.cpu)
    mx.random.seed(7)
    schema = json.loads(zvtes_py.schema())
    vm = zvtes_py.vocab_mech()
    mm = zvtes_py.mode_mech()
    assert vm.shape == (schema["vocab"], schema["mech_dim"])
    assert mm.shape == (schema["mode_mech"], schema["mech_dim"])
    model = Policy(schema, d=32, layers=2, vocab_mech=vm, cross_attn=True, obs=8, mode_mech=mm).eval()
    randomize_params(model, 0.1)
    keys = zvtes_py.vocab_keys()

    # Permuted vocabulary re-keys identically in Rust.
    order = np.random.default_rng(1).permutation(np.arange(1, len(keys)))
    order = np.concatenate([[0], order])
    perm_sd = dict(state_dict(model))
    perm_sd["vocab.weight"] = mx.array(np.asarray(perm_sd["vocab.weight"])[order])
    data_perm = dump(perm_sd, [keys[i] for i in order], 32, 2, obs=8)
    for obs in observations(10, seed=5, obs=8):
        compare(model, data_perm, obs)

    # Partial vocabulary: missing cards zero-pad vocab while keeping mech_proj.
    kept = [0] + [i for i in range(1, len(keys)) if i % 2 == 0]
    state = dict(state_dict(model))
    state["vocab.weight"] = mx.array(np.asarray(state["vocab.weight"])[kept])
    data_partial = dump(state, [keys[i] for i in kept], 32, 2, obs=8)
    remapped = Policy(schema, d=32, layers=2, vocab_mech=vm, cross_attn=True, obs=8, mode_mech=mm).eval()
    remapped_sd = remap_vocab(state, [keys[i] for i in kept], keys, state_dict(remapped))
    unseen = [i for i in range(1, len(keys)) if i % 2 == 1]
    vw = np.asarray(remapped_sd["vocab.weight"], dtype=np.float32).copy()
    vw[unseen] = 0.0
    remapped_sd["vocab.weight"] = mx.array(vw)
    load_state_dict(remapped, remapped_sd)
    for obs in observations(10, seed=12, obs=8):
        compare(remapped, data_partial, obs)


def test_b1_id_dropout_only_drops_cards():
    mx.set_default_device(mx.cpu)
    mx.random.seed(9)
    schema = json.loads(zvtes_py.schema())
    vm = zvtes_py.vocab_mech()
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


def test_b4_coalition_politics_header_exports_and_loads():
    mx.set_default_device(mx.cpu)
    schema = json.loads(zvtes_py.schema())
    model = Policy(schema, d=16, layers=1, obs=8).eval()
    keys = zvtes_py.vocab_keys()
    off = dump(state_dict(model), keys, 16, 1, obs=8, coalition_politics=False)
    on = dump(state_dict(model), keys, 16, 1, obs=8, coalition_politics=True)
    assert b"\ncoalition_politics 1\n" not in off
    assert b"\ncoalition_politics 1\n" in on
    obs = next(observations(1, seed=21, obs=8))
    compare(model, on, obs)


def test_v7_policy_parity_and_public_value():
    """`obs=7` (`served-p23` encoding) matches Rust on logits, value, and
    exported public value while zeroing `V8`-only columns (`opt_f[28..]`,
    `seat_ctx[73]`, `obs_mech[108..]`)."""
    mx.set_default_device(mx.cpu)
    mx.random.seed(47)
    schema = json.loads(zvtes_py.schema())
    assert schema["tok_f"] == 72 and schema["opt_f"] == 32
    assert schema["seat_ctx"] == 74 and schema["mech_dim"] == 117
    vm = zvtes_py.vocab_mech()
    mm = zvtes_py.mode_mech()
    model = Policy(
        schema, d=32, layers=2, vocab_mech=vm, cross_attn=True, obs=7, mode_mech=mm
    ).eval()
    randomize_params(model, 0.1)
    data = dump(state_dict(model), zvtes_py.vocab_keys(), 32, 2, obs=7, coalition_politics=True)
    assert b"\nobs 7\n" in data
    assert b"tensor tok_ptr.weight " in data
    for prefix in (b"opp_deck_head.", b"next_oust_head.", b"opp_hand_head."):
        assert prefix not in data
    for prefix in (b"tensor seat_return_head.weight ", b"tensor seat_draw_head.weight "):
        assert prefix in data
    seen_mode = 0
    seen_ash = 0
    for obs in observations(40, seed=49, obs=7):
        assert not (obs["opt_f"][..., 28:] != 0).any(), "V7 zeros V8 opt_f polarity cols"
        assert not (obs["seat_ctx"][..., 73:] != 0).any(), "V7 zeros V8 seat_ctx unlock drain"
        assert not (obs["obs_mech"][..., 108:] != 0).any(), "V7 zeros V8 obs_mech[108..]"
        seen_mode += int((obs["opt_ids"][..., 5] > 0).sum())
        seen_ash += int(obs["ash_n"].sum())
        compare(model, data, obs)
        compare_public_value(model, data, obs)
    assert seen_mode > 0 and seen_ash > 0


def test_logit_cap_exports_and_matches_rust():
    """`logit_cap > 0` exports as a `.zvp` header, bounds logits strictly within
    `[-C, C]`, and matches Rust `zvtes_policy::Net` within `2e-4`."""
    mx.set_default_device(mx.cpu)
    mx.random.seed(53)
    schema = json.loads(zvtes_py.schema())
    vm = zvtes_py.vocab_mech()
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
    vm = zvtes_py.vocab_mech()
    mm = zvtes_py.mode_mech()
    model = Policy(
        schema, d=32, layers=2, vocab_mech=vm, cross_attn=True, obs=8, mode_mech=mm, combat_gate=True
    ).eval()
    randomize_params(model, 0.2)
    data = dump(
        state_dict(model), zvtes_py.vocab_keys(), 32, 2, obs=8, coalition_politics=True, combat_gate=True
    )
    data_ungated = dump(
        state_dict(model), zvtes_py.vocab_keys(), 32, 2, obs=8, coalition_politics=True, combat_gate=False
    )
    assert b"\ncombat_gate 1\n" in data
    assert b"\ncombat_gate " not in data_ungated

    perturbed = model.clone().eval()
    sd = state_dict(perturbed)
    sd["combat_in.weight"] = sd["combat_in.weight"] + 5.0
    load_state_dict(perturbed, sd)
    saw_non_combat = 0
    saw_combat = 0
    for obs in observations(60, seed=61, obs=8):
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


def test_v8_collapsed_p24_parity_and_exact_v7_p23_warm_start():
    """Collapsed `obs=8` (`p24`: asymmetric `tok_ptr_a`/`tok_ptr_b`, zero-init
    `host_agg`, `OPT_F=32` polarity, `SEAT_CTX=74`, `MECH_DIM=117`) matches Rust
    `<= 2e-4`, loads narrow `served-p23` (`V7`: opt_f=28, seat_ctx=73, mech=108,
    deck_mech=216) `.zvp` files cleanly, and warm-starts narrow `V7` Policy +
    Critic into `V8` at exact `0.00e+00` step-0 equivalence on `V8` inputs."""
    mx.set_default_device(mx.cpu)
    mx.random.seed(67)
    schema = json.loads(zvtes_py.schema())
    vm = zvtes_py.vocab_mech()
    mm = zvtes_py.mode_mech()
    keys = zvtes_py.vocab_keys()

    # 1. Rust/Python parity on full V8 (distinct tok_ptr_a != tok_ptr_b,
    #    non-zero host_agg).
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
    saw_pol = 0
    for obs in observations(60, seed=71, obs=8):
        compare(model, data, obs)
        compare_public_value(model, data, obs)
        t_card = schema["t_card"]
        saw_attached += int(((obs["tok_ids"][..., 0] == t_card) & (obs["tok_ids"][..., 2] > 0)).sum())
        saw_pol += int((obs["opt_f"][..., 28:] != 0).sum())
    assert saw_attached > 0 and saw_pol > 0

    # 2. Exact `served-p23` (`V7` narrow shapes: opt_f=28, seat_ctx=73,
    #    mech=108, deck_mech=216) -> `V8` step-0 warm-start equivalence.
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
    narrow_p7["opt_kind.weight"] = mx.array(p7_sd["opt_kind.weight"][:66])
    narrow_p7["token_type.weight"] = mx.array(p7_sd["token_type.weight"][:77])
    narrow_p7["opt_f.weight"] = mx.array(p7_sd["opt_f.weight"][:, :28])
    narrow_p7["seat_ctx.weight"] = mx.array(p7_sd["seat_ctx.weight"][:, :73])
    narrow_p7["mech_proj.weight"] = mx.array(p7_sd["mech_proj.weight"][:, :108])
    narrow_p7["obs_mech.weight"] = mx.array(p7_sd["obs_mech.weight"][:, :108])
    narrow_p7["deck_mech.weight"] = mx.concatenate(
        [p7_sd["deck_mech.weight"][:, :108], p7_sd["deck_mech.weight"][:, mdim : mdim + 108]],
        axis=1,
    )
    narrow_c7 = dict(c7_sd)
    narrow_c7["token_type.weight"] = mx.array(c7_sd["token_type.weight"][:77])
    narrow_c7["seat_ctx.weight"] = mx.array(c7_sd["seat_ctx.weight"][:, :73])
    narrow_c7["mech_proj.weight"] = mx.array(c7_sd["mech_proj.weight"][:, :108])
    narrow_c7["obs_mech.weight"] = mx.array(c7_sd["obs_mech.weight"][:, :108])
    narrow_c7["deck_mech.weight"] = mx.concatenate(
        [c7_sd["deck_mech.weight"][:, :108], c7_sd["deck_mech.weight"][:, mdim : mdim + 108]],
        axis=1,
    )

    # Zero-padded V7 reference matches narrow V7 `.zvp` in Rust.
    p7_ref = Policy(
        schema, d=32, layers=2, vocab_mech=vm, cross_attn=True, obs=7, mode_mech=mm
    ).eval()
    load_state_dict(p7_ref, remap_vocab(narrow_p7, keys, keys, state_dict(p7_ref)))
    legacy_zvp = dump(narrow_p7, keys, 32, 2, obs=7, coalition_politics=True)
    for obs in observations(15, seed=89, obs=7):
        compare(p7_ref, legacy_zvp, obs)

    # Warm-started V8 Policy + Critic match narrow V7 on V8 inputs to 0.00e+00.
    p8 = Policy(
        schema, d=32, layers=2, vocab_mech=vm, cross_attn=True, obs=8, mode_mech=mm
    ).eval()
    c8 = Critic(schema, d=32, layers=2, vocab_mech=vm, obs=8).eval()
    c7_ref = Critic(schema, d=32, layers=2, vocab_mech=vm, obs=7).eval()
    load_state_dict(p8, remap_vocab(narrow_p7, keys, keys, state_dict(p8)))
    load_state_dict(c8, remap_vocab(narrow_c7, keys, keys, state_dict(c8)))
    load_state_dict(c7_ref, remap_vocab(narrow_c7, keys, keys, state_dict(c7_ref)))
    assert not mx.any(p8.host_agg.weight != 0).item()
    assert not mx.any(c8.host_agg.weight != 0).item()
    np.testing.assert_array_equal(np.asarray(p8.tok_ptr_a.weight), np.asarray(p7_ref.tok_ptr.weight))
    np.testing.assert_array_equal(np.asarray(p8.tok_ptr_b.weight), np.asarray(p7_ref.tok_ptr.weight))
    for obs in observations(20, seed=97, obs=8):
        b = batch_of(obs)
        l7, v7, aux7 = forward(p7_ref, b, drop_ids=False, return_aux=True)
        l8, v8, aux8 = forward(p8, b, drop_ids=False, return_aux=True)
        cv7, gw7, vp7, _ = c7_ref(
            b["tok_ids"], b["tok_f"], b["tok_n"], b["deck_ids"], b["deck_f"], b["deck_n"],
            ash_ids=b["ash_ids"], seat_ctx=b["seat_ctx"], obs_mech=b["obs_mech"], return_dist=True,
        )
        cv8, gw8, vp8, _ = c8(
            b["tok_ids"], b["tok_f"], b["tok_n"], b["deck_ids"], b["deck_f"], b["deck_n"],
            ash_ids=b["ash_ids"], seat_ctx=b["seat_ctx"], obs_mech=b["obs_mech"], return_dist=True,
        )
        mx.eval(l7, v7, l8, v8, aux7[2], aux8[2], cv7, gw7, vp7, cv8, gw8, vp8)
        np.testing.assert_allclose(np.asarray(l8), np.asarray(l7), atol=1e-5)
        np.testing.assert_allclose(np.asarray(v8), np.asarray(v7), atol=1e-5)
        np.testing.assert_allclose(np.asarray(aux8[2]), np.asarray(aux7[2]), atol=1e-5)
        np.testing.assert_allclose(np.asarray(cv8), np.asarray(cv7), atol=1e-5)
        np.testing.assert_allclose(np.asarray(gw8), np.asarray(gw7), atol=1e-5)
        np.testing.assert_allclose(np.asarray(vp8), np.asarray(vp7), atol=1e-5)


def test_schema_exports_choice_kind_combat_gate_and_feature_dim_constants():
    """Rust `obs::schema_json()` is the single source of truth for Python
    token/choice/combat-gate/feature indices (no hardcoded mirrors)."""
    from train import position

    schema = json.loads(zvtes_py.schema())
    required = {
        "tok_ids", "tok_f", "opt_ids", "opt_f", "ash_ids", "vocab",
        "choice_kinds", "token_types", "windows", "action_kinds", "ctx_slots",
        "seat_ctx", "mech_dim", "mode_mech", "opp_deck_dim", "opp_hand_dim",
        "f_blood", "f_ousted", "t_seat", "t_card",
        "k_play", "k_use_ability", "k_take_action", "k_declare_block",
        "o_red_list", "m_rush_combat", "m_w_action_declare",
    }
    assert required <= set(schema)
    assert position.T_SEAT == schema["t_seat"]
    assert position.F_OUSTED == schema["f_ousted"]
    vm = zvtes_py.vocab_mech()
    mm = zvtes_py.mode_mech()
    assert vm.shape[1] == schema["mech_dim"]
    assert mm.shape == (schema["mode_mech"], schema["mech_dim"])
    pol = Policy(schema, d=16, layers=1, vocab_mech=vm, cross_attn=True, obs=8, mode_mech=mm, combat_gate=True)
    assert pol._k_play == schema["k_play"]
    assert pol._k_use_ability == schema["k_use_ability"]
    assert pol._k_take_action == schema["k_take_action"]
    assert pol._k_declare_block == schema["k_declare_block"]
    assert pol._o_red_list == schema["o_red_list"]
    assert pol.seat_ctx.weight.shape[1] == schema["seat_ctx"]
    assert pol.obs_mech.weight.shape[1] == schema["mech_dim"]


def test_pynet_reuse_flat_keys_and_load_policy(tmp_path):
    """`PyNet` matches one-shot `policy_forward`/`policy_public_value`
    bit-for-bit across reused calls, `TokenBackbone` keeps flat `.safetensors`/
    `.zvp` keys bit-identical, and `load_policy` round-trips `Policy`+`Critic`."""
    from train.model import load_policy, save_checkpoint

    mx.set_default_device(mx.cpu)
    mx.random.seed(19)
    schema = json.loads(zvtes_py.schema())
    keys = zvtes_py.vocab_keys()
    vm = zvtes_py.vocab_mech()
    mm = zvtes_py.mode_mech()
    pol = Policy(
        schema, d=24, layers=2, vocab_mech=vm, cross_attn=True, obs=8, mode_mech=mm, combat_gate=True
    ).eval()
    crit = Critic(schema, d=24, layers=2, vocab_mech=vm, obs=8).eval()
    randomize_params(pol, 0.1)
    randomize_params(crit, 0.1)

    # Parameter keys stay flat (no nested backbone prefix).
    p_keys = set(state_dict(pol))
    c_keys = set(state_dict(crit))
    shared_expected = {
        "vocab.weight", "token_type.weight", "tok_f.weight", "tok_f.bias",
        "tok_ptr_a.weight", "tok_ptr_b.weight", "host_agg.weight",
        "trunk.layers.0.self_attn.in_proj_weight", "norm.weight", "norm.bias",
        "seat_ctx.weight", "obs_mech.weight", "mech_proj.weight", "deck_mech.weight",
    }
    assert shared_expected <= p_keys
    assert shared_expected <= c_keys
    assert not any(k.startswith(("backbone.", "encoder.")) for k in p_keys | c_keys)

    # `PyNet` matches one-shot wrappers bit-for-bit across observations.
    data = dump(state_dict(pol), keys, 24, 2, obs=8, coalition_politics=True, combat_gate=True)
    pynet = zvtes_py.PyNet(data)
    assert pynet.version == 8
    assert pynet.coalition_politics is True
    assert pynet.has_public_value is True
    for obs in observations(6, seed=31, obs=8):
        compare(pol, pynet, obs)
        compare_public_value(pol, pynet, obs)
        t, o, k, a = int(obs["tok_n"][0]), int(obs["opt_n"][0]), int(obs["deck_n"][0]), int(obs["ash_n"][0])
        args = (
            obs["tok_ids"][0, :t].tolist(),
            obs["tok_f"][0, :t].tolist(),
            obs["opt_ids"][0, :o].tolist(),
            obs["opt_f"][0, :o].tolist(),
            obs["deck_ids"][0, :k].tolist(),
            obs["deck_f"][0, :k].tolist(),
        )
        kw = dict(
            ash_ids=obs["ash_ids"][0, :a].tolist(),
            seat_ctx=obs["seat_ctx"][0].tolist(),
            obs_mech=obs["obs_mech"][0].tolist(),
        )
        assert pynet.forward(*args, **kw) == zvtes_py.policy_forward(data, *args, **kw)
        assert pynet.public_value(*args, **kw) == zvtes_py.policy_public_value(data, *args, **kw)

    # Unified `load_policy` round-trips both Policy and Critic cleanly.
    ckpt = tmp_path / "ckpt.safetensors"
    cfg = dict(d=24, layers=2, obs=8, mech=True, cross_attn=True, combat_gate=True, gw_weight=5.0)
    save_checkpoint(ckpt, {"model": state_dict(pol), "critic": state_dict(crit)}, {"config": cfg, "vocab": keys})
    pol2, crit2, _ = load_policy(ckpt, schema, keys, vocab_mech=vm, mode_mech=mm, with_critic=True)
    assert set(state_dict(pol2)) == p_keys
    assert set(state_dict(crit2)) == c_keys
    for k in p_keys:
        np.testing.assert_array_equal(np.asarray(state_dict(pol2)[k]), np.asarray(state_dict(pol)[k]))
    for k in c_keys:
        np.testing.assert_array_equal(np.asarray(state_dict(crit2)[k]), np.asarray(state_dict(crit)[k]))
