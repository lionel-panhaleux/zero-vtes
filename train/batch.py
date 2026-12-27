"""Observation row packing, fixed-bucket padding, collation, and chunked
evaluation helpers shared by PPO training, assessment, and offline fitting."""

import mlx.core as mx
import mlx.nn as nn
import numpy as np

# Capture hardware default before any test sets CPU mode.
_AUTO_DEVICE = mx.default_device()


def device_of(name):
    """Map device name (`auto`, `gpu`, `metal`, `mps`, `cuda`, `cpu`) to an
    MLX device."""
    if name == "auto":
        return _AUTO_DEVICE
    if name in ("gpu", "metal", "mps", "cuda"):
        return mx.gpu
    if name == "cpu":
        return mx.cpu
    raise ValueError(f"unknown device {name!r}")


FIELDS = ("tok_ids", "tok_f", "opt_ids", "opt_f", "deck_ids", "deck_f")
(
    TOK,
    TOK_F,
    OPT,
    OPT_F,
    DECK,
    DECK_F,
    C_TOK,
    C_TOK_F,
    C_DECK,
    C_DECK_F,
    BIAS,
    ASH,
    SEAT_CTX,
    OBS_MECH,
    C_ASH,
    C_SEAT_CTX,
    C_OBS_MECH,
) = range(17)

ROW_KEYS = [
    f"{c}{k}"
    for c, ks in (("", FIELDS), ("critic_", ("tok_ids", "tok_f", "deck_ids", "deck_f")))
    for k in ks
]

POLICY_EVAL_KEYS = (*FIELDS, "tok_n", "opt_n", "deck_n", "ash_ids", "seat_ctx", "obs_mech")
CRITIC_EVAL_KEYS = [f"critic_{a}_{b}" for a in ("tok", "deck") for b in ("ids", "f", "n")] + [
    "critic_ash_ids",
    "critic_seat_ctx",
    "critic_obs_mech",
]

# Fixed bucket ladders for `(B, T, O, K, A)` so `mx.compile` caches a tiny set
# of shapes instead of recompiling on ragged batch dimensions.
ROW_BUCKETS = (4, 8, 16, 32, 64, 128, 256, 384, 512, 768, 1024, 1536, 2048)
TOK_BUCKETS = (64, 96, 128, 192, 256, 384, 512)
OPT_BUCKETS = (16, 32, 64, 128, 256)
DECK_BUCKETS = (0, 32, 64, 96, 128)
ASH_BUCKETS = (0, 64, 128, 256)


def bucket_of(n, ladder, step=128):
    for b in ladder:
        if n <= b:
            return b
    return -(-n // step) * step


def shaped(obs, idx):
    """Rows `idx` of a pool observation trimmed to their live max lengths and
    padded to fixed `(B, T, O, K, A)` buckets (rows repeat the first;
    tokens/options/deck/ash zero-pad past counts)."""
    b = bucket_of(len(idx), ROW_BUCKETS, step=512)
    idx_p = np.concatenate([idx, np.full(b - len(idx), idx[0])]) if b > len(idx) else idx
    out = {}
    for k, v in obs.items():
        if v.ndim == 3:
            if "seat_ctx" in k or "obs_mech" in k:
                out[k] = v[idx_p]
                continue
            prefix = "critic_" if k.startswith("critic_") else ""
            if k.startswith("opt"):
                ladder, cnt_key, floor = OPT_BUCKETS, "opt_n", 1
            elif "deck" in k:
                ladder, cnt_key, floor = DECK_BUCKETS, f"{prefix}deck_n", 0
            elif "ash" in k:
                ladder, cnt_key, floor = ASH_BUCKETS, f"{prefix}ash_n", 0
            else:
                ladder, cnt_key, floor = TOK_BUCKETS, f"{prefix}tok_n", 1
            live = min(v.shape[1], max(floor, int(obs[cnt_key][idx].max()))) if cnt_key in obs else v.shape[1]
            target = bucket_of(live, ladder)
            if target > live:
                buf = np.zeros((b, target, v.shape[2]), v.dtype)
                if live > 0:
                    buf[:, :live] = v[idx_p, :live]
                out[k] = buf
            else:
                out[k] = v[idx_p, :live]
        else:
            out[k] = v[idx_p]
    return out


def decision_row(d, bias=None):
    """Build a trimmed row tuple (`TOK` … `C_OBS_MECH`) from a replay decision dict."""
    base = tuple(d.get(k) for k in ROW_KEYS) + (bias,)
    v_seat = (d["ash_ids"], d["seat_ctx"].astype(np.float16), d["obs_mech"].astype(np.float16))
    has_c = "critic_seat_ctx" in d and d["critic_seat_ctx"].shape[0] > 0
    c_seat = (
        (d["critic_ash_ids"], d["critic_seat_ctx"].astype(np.float16), d["critic_obs_mech"].astype(np.float16))
        if has_c
        else (None, None, None)
    )
    return base + v_seat + c_seat


def sidecar_bucket(turn):
    """Quarter-stratified turn bucket (`0..3`) for the episode sidecar reservoir."""
    if turn <= 12:
        return 0
    if turn <= 24:
        return 1
    if turn <= 40:
        return 2
    return 3


def critic_sidecar_row(tgts, j):
    """Pack row `j` of randomized-viewer `sidecar_targets` into a `collate_critic` tuple."""
    c, ck = int(tgts["critic_tok_n"][j]), int(tgts["critic_deck_n"][j])
    ca = int(tgts["critic_ash_n"][j]) if "critic_ash_n" in tgts else 0
    return (None,) * C_TOK + (
        tgts["critic_tok_ids"][j, :c].copy(),
        tgts["critic_tok_f"][j, :c].astype(np.float16),
        tgts["critic_deck_ids"][j, :ck].copy(),
        tgts["critic_deck_f"][j, :ck].astype(np.float16),
        None,
        None,
        None,
        None,
        tgts["critic_ash_ids"][j, :ca].copy(),
        tgts["critic_seat_ctx"][j].astype(np.float16),
        tgts["critic_obs_mech"][j].astype(np.float16),
    )


def rows(obs, indices=None):
    """Per-game observations for `indices` (all rows when `None`), trimmed to
    their token and option counts: tuples of the items `TOK` … `C_OBS_MECH`."""
    out = []
    critic = "critic_tok_n" in obs
    for i in range(len(obs["tok_n"])) if indices is None else indices:
        t, o, k, a = obs["tok_n"][i], obs["opt_n"][i], obs["deck_n"][i], obs["ash_n"][i]
        row = (
            obs["tok_ids"][i, :t],
            obs["tok_f"][i, :t].astype(np.float16),
            obs["opt_ids"][i, :o],
            obs["opt_f"][i, :o].astype(np.float16),
            obs["deck_ids"][i, :k],
            obs["deck_f"][i, :k].astype(np.float16),
        )
        if critic:
            c, ck = obs["critic_tok_n"][i], obs["critic_deck_n"][i]
            row += (
                obs["critic_tok_ids"][i, :c],
                obs["critic_tok_f"][i, :c].astype(np.float16),
                obs["critic_deck_ids"][i, :ck],
                obs["critic_deck_f"][i, :ck].astype(np.float16),
            )
        else:
            row += (None, None, None, None)
        row += (
            None,
            obs["ash_ids"][i, :a],
            obs["seat_ctx"][i].astype(np.float16),
            obs["obs_mech"][i].astype(np.float16),
        )
        if critic:
            ca = obs["critic_ash_n"][i]
            row += (
                obs["critic_ash_ids"][i, :ca],
                obs["critic_seat_ctx"][i].astype(np.float16),
                obs["critic_obs_mech"][i].astype(np.float16),
            )
        else:
            row += (None, None, None)
        out.append(row)
    return out


def pad_rows(samples, ids, f, prefix, ladder=TOK_BUCKETS):
    """Items `ids` and `f` of the rows padded into `{prefix}_ids`,
    `{prefix}_f`, `{prefix}_n` MLX arrays using fixed `ladder` buckets."""
    b = len(samples)
    t = bucket_of(max(s[ids].shape[0] for s in samples), ladder)
    out_ids = np.zeros((b, t, samples[0][ids].shape[1]), np.int32)
    out_f = np.zeros((b, t, samples[0][f].shape[1]), np.float32)
    n = np.zeros(b, np.int32)
    for i, s in enumerate(samples):
        ni = s[ids].shape[0]
        n[i] = ni
        out_ids[i, :ni] = s[ids]
        out_f[i, :ni] = s[f]
    return {
        f"{prefix}_ids": mx.array(out_ids),
        f"{prefix}_f": mx.array(out_f),
        f"{prefix}_n": mx.array(n),
    }


def pad_ash(samples, idx):
    """Pad `ash_ids` (`[A, 3]`) rows into a fixed-bucket `[B, A_bucket, 3]` MLX array."""
    b = len(samples)
    max_a = max((s[idx].shape[0] for s in samples if s[idx] is not None), default=0)
    a = bucket_of(max_a, ASH_BUCKETS)
    out = np.zeros((b, a, 3), np.int32)
    if a > 0:
        for i, s in enumerate(samples):
            arr = s[idx]
            if arr is not None and arr.shape[0] > 0:
                out[i, : arr.shape[0]] = arr
    return mx.array(out)


def collate_seat_arr(samples, idx, width, slots=5):
    """Pad per-seat `[S, width]` arrays (`seat_ctx` or `obs_mech`) to `[B, slots, width]`."""
    out = np.zeros((len(samples), slots, width), np.float32)
    for i, s in enumerate(samples):
        arr = s[idx]
        if arr is not None and arr.shape[0] > 0:
            n = min(arr.shape[0], slots)
            out[i, :n] = arr[:n]
    return mx.array(out)


def collate_bias(samples, width):
    """The rows' option biases, padded to `width`."""
    out = np.zeros((len(samples), width), np.float32)
    for i, s in enumerate(samples):
        out[i, : len(s[BIAS])] = s[BIAS]
    return mx.array(out)


def collate_ref_logp(logps, width):
    """Pad per-row reference log-probabilities (`teacher` or `ema`) to `[B, width]`."""
    out = np.full((len(logps), width), -1e9, np.float32)
    for i, lp in enumerate(logps):
        if lp is not None:
            n = min(len(lp), width)
            out[i, :n] = lp[:n]
    return mx.array(out)


def collate_critic(samples):
    """The critic's inputs padded into fixed-bucket MLX arrays."""
    tok = pad_rows(samples, C_TOK, C_TOK_F, "tok", TOK_BUCKETS)
    deck = pad_rows(samples, C_DECK, C_DECK_F, "deck", DECK_BUCKETS)
    sc_w = samples[0][C_SEAT_CTX].shape[1]
    om_w = samples[0][C_OBS_MECH].shape[1]
    return (
        tok["tok_ids"],
        tok["tok_f"],
        tok["tok_n"],
        deck["deck_ids"],
        deck["deck_f"],
        deck["deck_n"],
        pad_ash(samples, C_ASH),
        collate_seat_arr(samples, C_SEAT_CTX, sc_w),
        collate_seat_arr(samples, C_OBS_MECH, om_w),
    )


def collate_tokens(samples):
    """The policy's token/seat inputs (without options) padded into
    fixed-bucket MLX arrays, for `Policy.forward_aux`."""
    tok = pad_rows(samples, TOK, TOK_F, "tok", TOK_BUCKETS)
    deck = pad_rows(samples, DECK, DECK_F, "deck", DECK_BUCKETS)
    sc_w = samples[0][SEAT_CTX].shape[1]
    om_w = samples[0][OBS_MECH].shape[1]
    return (
        tok["tok_ids"],
        tok["tok_f"],
        tok["tok_n"],
        deck["deck_ids"],
        deck["deck_f"],
        deck["deck_n"],
        pad_ash(samples, ASH),
        collate_seat_arr(samples, SEAT_CTX, sc_w),
        collate_seat_arr(samples, OBS_MECH, om_w),
    )


def collate(samples):
    """Pad trimmed observations into fixed-bucket MLX arrays."""
    b = len(samples)
    o = bucket_of(max(s[OPT].shape[0] for s in samples), OPT_BUCKETS)
    opt_ids = np.zeros((b, o, samples[0][OPT].shape[1]), np.int32)
    opt_f = np.zeros((b, o, samples[0][OPT_F].shape[1]), np.float32)
    opt_n = np.zeros(b, np.int32)
    for i, s in enumerate(samples):
        ni = s[OPT].shape[0]
        opt_n[i] = ni
        opt_ids[i, :ni] = s[OPT]
        opt_f[i, :ni] = s[OPT_F]
    batch = pad_rows(samples, TOK, TOK_F, "tok", TOK_BUCKETS)
    batch |= pad_rows(samples, DECK, DECK_F, "deck", DECK_BUCKETS)
    batch["opt_ids"] = mx.array(opt_ids)
    batch["opt_f"] = mx.array(opt_f)
    batch["opt_n"] = mx.array(opt_n)
    batch["ash_ids"] = pad_ash(samples, ASH)
    batch["seat_ctx"] = collate_seat_arr(samples, SEAT_CTX, samples[0][SEAT_CTX].shape[1])
    batch["obs_mech"] = collate_seat_arr(samples, OBS_MECH, samples[0][OBS_MECH].shape[1])
    return batch


def batch_of(obs):
    return {
        "tok_ids": mx.array(obs["tok_ids"].astype(np.int32, copy=False)),
        "tok_f": mx.array(obs["tok_f"].astype(np.float32, copy=False)),
        "tok_n": mx.array(obs["tok_n"].astype(np.int32, copy=False)),
        "opt_ids": mx.array(obs["opt_ids"].astype(np.int32, copy=False)),
        "opt_f": mx.array(obs["opt_f"].astype(np.float32, copy=False)),
        "opt_n": mx.array(obs["opt_n"].astype(np.int32, copy=False)),
        "deck_ids": mx.array(obs["deck_ids"].astype(np.int32, copy=False)),
        "deck_f": mx.array(obs["deck_f"].astype(np.float32, copy=False)),
        "deck_n": mx.array(obs["deck_n"].astype(np.int32, copy=False)),
        "ash_ids": mx.array(obs["ash_ids"].astype(np.int32, copy=False)),
        "seat_ctx": mx.array(obs["seat_ctx"].astype(np.float32, copy=False)),
        "obs_mech": mx.array(obs["obs_mech"].astype(np.float32, copy=False)),
    }


def forward(
    model,
    batch,
    return_combat=False,
    return_aux=False,
    drop_ids=True,
    dtype=mx.float32,
):
    return model(
        batch["tok_ids"],
        batch["tok_f"],
        batch["tok_n"],
        batch["opt_ids"],
        batch["opt_f"],
        batch["opt_n"],
        batch["deck_ids"],
        batch["deck_f"],
        batch["deck_n"],
        return_combat=return_combat,
        drop_ids=drop_ids,
        dtype=dtype,
        ash_ids=batch["ash_ids"],
        seat_ctx=batch["seat_ctx"],
        obs_mech=batch["obs_mech"],
        return_aux=return_aux,
    )


def eval_args(batch):
    """Positional tuple matching `Policy.compiled_eval`."""
    return (
        batch["tok_ids"], batch["tok_f"], batch["tok_n"],
        batch["opt_ids"], batch["opt_f"], batch["opt_n"],
        batch["deck_ids"], batch["deck_f"], batch["deck_n"],
        batch["ash_ids"], batch["seat_ctx"], batch["obs_mech"],
    )


def _eval_chunks(obs, idx, budget, tok_key="tok_n", opt_key="opt_n"):
    """Partition `idx` into chunks within `budget` (sorting by option/token
    count so rare wide windows isolate into small tail chunks)."""
    if len(idx) == 0:
        return []
    if not budget or budget <= 0:
        return [idx]
    tn = obs[tok_key][idx]
    on = obs[opt_key][idx] if opt_key and opt_key in obs else None
    order = np.lexsort((tn, on)) if on is not None else np.argsort(tn, kind="stable")
    ordered = idx[order]
    tn_s = tn[order]
    on_s = on[order] if on is not None else None
    out = []
    start = 0
    n = len(ordered)
    while start < n:
        end = start + 1
        t_max = int(tn_s[start])
        o_max = int(on_s[start]) if on_s is not None else 0
        while end < n:
            nt = max(t_max, int(tn_s[end]))
            no = max(o_max, int(on_s[end])) if on_s is not None else 0
            t_b = bucket_of(max(1, nt), TOK_BUCKETS)
            o_b = bucket_of(max(1, no), OPT_BUCKETS) if on_s is not None else 0
            b_b = bucket_of(end - start + 1, ROW_BUCKETS, step=512)
            if b_b * max(t_b * t_b, o_b * t_b, o_b * 128) > budget:
                break
            t_max, o_max = nt, no
            end += 1
        out.append(ordered[start:end])
        start = end
    return out


def eval_policy_chunks(net, obs, idx, budget=None, dtype=mx.float32):
    """Yield `(sub, logits[:len(sub), :o_sub], values[:len(sub)])` across
    budget-sized chunks of `obs[idx]` using `net.compiled_eval`."""
    keys = POLICY_EVAL_KEYS + (("ash_n",) if "ash_n" in obs else ())
    view = {k: obs[k] for k in keys}
    compiled = net.compiled_eval(dtype=dtype)
    for sub in _eval_chunks(obs, idx, budget):
        o_sub = max(1, int(obs["opt_n"][sub].max()))
        logits, v = compiled(*eval_args(batch_of(shaped(view, sub))))
        yield sub, logits[: len(sub), :o_sub], v[: len(sub)]


def critic_chunks_lazy(net, obs, idx, budget=None, dtype=mx.float32):
    """Build lazy `(sub, values)` pairs for `net` on `obs[idx]` without
    calling `mx.eval`, so callers can batch across models."""
    if len(idx) == 0:
        return []
    shape_keys = CRITIC_EVAL_KEYS + (["critic_ash_n"] if "critic_ash_n" in obs else [])
    view = {k: obs[k] for k in shape_keys}
    compiled = net.compiled_eval(dtype=dtype)
    out = []
    for sub in _eval_chunks(obs, idx, budget, tok_key="critic_tok_n", opt_key=None):
        part = shaped(view, sub)
        args = [
            mx.array(
                part[k].astype(
                    np.float32 if k.endswith(("_f", "ctx", "obs_mech")) else np.int32,
                    copy=False,
                )
            )
            for k in CRITIC_EVAL_KEYS
        ]
        out.append((sub, compiled(*args)[: len(sub)]))
    return out


def eval_critic_chunks(net, obs, idx, budget=None, dtype=mx.float32):
    """Evaluate `net` on `obs[idx]` in budget-sized chunks, returning float32
    values aligned with `idx`."""
    out = np.zeros(len(idx), np.float32)
    entries = critic_chunks_lazy(net, obs, idx, budget=budget, dtype=dtype)
    if not entries:
        return out
    mx.eval(*(v for _, v in entries))
    pos = {int(s): i for i, s in enumerate(idx)}
    for sub, v in entries:
        vals = np.asarray(v, dtype=np.float32)
        for j, s in enumerate(sub):
            out[pos[int(s)]] = vals[j]
    return out


def act_lazy(nets, obs, rng, temperature=None, dtype=mx.float32, budget=None):
    """Build lazy `(sub, a_mx, lp_mx, v)` tuples for every agent in `obs`
    without calling `mx.eval`, allowing a single GPU sync per step."""
    entries = []
    for agent in np.unique(obs["agent"]):
        idx = np.nonzero(obs["agent"] == agent)[0]
        net = nets[int(agent)]
        temp = float(temperature.get(int(agent), 1.0)) if temperature else 1.0
        for sub, logits, v in eval_policy_chunks(net, obs, idx, budget=budget, dtype=dtype):
            if temp != 1.0:
                logits = logits / temp
            log_probs = nn.log_softmax(logits, axis=-1)
            a_mx = mx.random.categorical(
                log_probs, axis=-1, key=mx.random.key(int(rng.integers(0, 2**32)))
            ).astype(mx.int32)
            lp_mx = mx.take_along_axis(log_probs, a_mx[:, None], axis=-1).squeeze(-1)
            entries.append((sub, a_mx, lp_mx, v))
    return entries


def unpack_act(b, entries):
    """Materialize numpy `(actions, logp, values)` from evaluated `act_lazy` entries."""
    actions, logp, values = np.zeros(b, np.int64), np.zeros(b), np.zeros(b, np.float32)
    for sub, a_mx, lp_mx, v in entries:
        actions[sub] = np.asarray(a_mx, dtype=np.int64)
        logp[sub] = np.asarray(lp_mx, dtype=np.float64)
        values[sub] = np.asarray(v, dtype=np.float32)
    return actions, logp, values


def act(nets, obs, rng, temperature=None, dtype=mx.float32, budget=None):
    """Sample every row's option from its network (`obs["agent"]` → `nets`),
    at its `temperature` ({agent: t}, 1 for one not named, as `NetAgent`):
    actions, their log-probabilities and the values."""
    entries = act_lazy(nets, obs, rng, temperature=temperature, dtype=dtype, budget=budget)
    if entries:
        mx.eval(*(arr for _, a_mx, lp_mx, v in entries for arr in (a_mx, lp_mx, v)))
    return unpack_act(len(obs["tok_n"]), entries)
