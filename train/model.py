"""The policy (DESIGN §5 "Encoding sketch"): entity tokens through a
transformer trunk; each offered option is scored against the tokens it
points at (pointer-network style), so new cards and options change data, not
the network's shape. A value head reads the context token.

Inputs are `zvtes_py.GamePool.observe()` batches (see `zvtes_env::obs`): ids
`[kind/type, vocabulary, pointer, pointer(, pointer)]` with pointers as
token index + 1 (0 = none), plus float features. Observation `V3`'s deck
rows (the viewer's library and crypt, `deck_*`) are pooled into the context
token (the last), out of attention: unweighted mean for pre-`B1` models, or
copy-weighted pool plus role-bucketed mechanical counts (`deck_mech`) when
`B1` (`vocab_mech` / `mech_proj`) is enabled. The seats' context (`ctx`,
`zvtes::context`) is added to it too, through a layer started at zero.
"""

import json
import math
import os
from pathlib import Path

import mlx.core as mx
import mlx.nn as nn
import numpy as np
from mlx.utils import tree_flatten, tree_unflatten


def _linear(layer, x, dt):
    w = layer.weight.astype(dt)
    y = x @ w.T
    if "bias" in layer:
        y = y + layer.bias.astype(dt)
    return y


def _layernorm(layer, x, dt):
    return mx.fast.layer_norm(x, layer.weight.astype(dt), layer.bias.astype(dt), layer.eps)


def _mlp(layers, x, dt):
    return _linear(layers[2], nn.gelu(_linear(layers[0], x, dt)), dt)


class PadEmbedding(nn.Module):
    """Embedding table whose row 0 starts at zero and receives zero gradient
    (matching Rust `.zvp` tables)."""

    def __init__(self, num_embeddings, dims):
        super().__init__()
        w = mx.random.normal((num_embeddings, dims))
        self.weight = mx.concatenate([mx.zeros((1, dims)), w[1:]], axis=0)

    def __call__(self, ids):
        y = self.weight[ids]
        return mx.where(ids[..., None] == 0, mx.stop_gradient(y), y)


class SelfAttention(nn.Module):
    """Pre-norm multi-head self-attention with fused QKV projection matching
    `.zvp` tensor names (`in_proj_weight`, `in_proj_bias`, `out_proj.*`)."""

    def __init__(self, d, heads):
        super().__init__()
        self.heads = heads
        bound = math.sqrt(6.0 / (4 * d))
        self.in_proj_weight = mx.random.uniform(-bound, bound, (3 * d, d))
        self.in_proj_bias = mx.zeros((3 * d,))
        self.out_proj = nn.Linear(d, d)

    def __call__(self, x, mask, dt):
        b, t, d = x.shape
        hd = d // self.heads
        qkv = x @ self.in_proj_weight.astype(dt).T + self.in_proj_bias.astype(dt)
        q, k, v = mx.split(qkv, 3, axis=-1)
        q = q.reshape(b, t, self.heads, hd).transpose(0, 2, 1, 3)
        k = k.reshape(b, t, self.heads, hd).transpose(0, 2, 1, 3)
        v = v.reshape(b, t, self.heads, hd).transpose(0, 2, 1, 3)
        att = mx.fast.scaled_dot_product_attention(q, k, v, scale=hd**-0.5, mask=mask)
        att = att.transpose(0, 2, 1, 3).reshape(b, t, d)
        return _linear(self.out_proj, att, dt)


class EncoderLayer(nn.Module):
    """Pre-norm transformer encoder layer with ReLU feed-forward."""

    def __init__(self, d, heads):
        super().__init__()
        self.norm1 = nn.LayerNorm(d)
        self.self_attn = SelfAttention(d, heads)
        self.norm2 = nn.LayerNorm(d)
        self.linear1 = nn.Linear(d, 4 * d)
        self.linear2 = nn.Linear(4 * d, d)

    def __call__(self, x, mask, dt):
        x = x + self.self_attn(_layernorm(self.norm1, x, dt), mask, dt)
        ff = nn.relu(_linear(self.linear1, _layernorm(self.norm2, x, dt), dt))
        return x + _linear(self.linear2, ff, dt)


class Trunk(nn.Module):
    def __init__(self, d, layers, heads):
        super().__init__()
        self.layers = [EncoderLayer(d, heads) for _ in range(layers)]

    def __call__(self, x, mask, dt):
        for layer in self.layers:
            x = layer(x, mask, dt)
        return x


class GRUCell(nn.Module):
    """Per-seat GRU cell matching PyTorch/Rust `.zvp` gate order `(r, z, n)`."""

    def __init__(self, d):
        super().__init__()
        bound = 1.0 / math.sqrt(d)
        self.weight_ih = mx.random.uniform(-bound, bound, (3 * d, d))
        self.bias_ih = mx.random.uniform(-bound, bound, (3 * d,))
        self.weight_hh = mx.random.uniform(-bound, bound, (3 * d, d))
        self.bias_hh = mx.random.uniform(-bound, bound, (3 * d,))

    def __call__(self, x, h):
        x32, h32 = x.astype(mx.float32), h.astype(mx.float32)
        gi = x32 @ self.weight_ih.T + self.bias_ih
        gh = h32 @ self.weight_hh.T + self.bias_hh
        ir, iz, in_ = mx.split(gi, 3, axis=-1)
        hr, hz, hn = mx.split(gh, 3, axis=-1)
        r = mx.sigmoid(ir + hr)
        z = mx.sigmoid(iz + hz)
        n = mx.tanh(in_ + r * hn)
        return (1.0 - z) * n + z * h32


def gather(x, ptr):
    """Rows of `x` [B, T, D] at pointers `ptr` [B, K] (index + 1, 0 = none:
    a zero row)."""
    b, t, d = x.shape
    padded = mx.concatenate([mx.zeros((b, 1, d), dtype=x.dtype), x], axis=1)
    idx = mx.clip(ptr.astype(mx.int32), 0, t)
    return mx.take_along_axis(padded, idx[..., None], axis=1)


def embed_vocab(net, ids, drop_ids=True, dt=mx.float32):
    """Vocabulary embedding, adding `B1` mechanical projection (`mech_proj`)
    and applying card-only ID dropout during training when `drop_ids` is set."""
    emb = net.vocab(ids).astype(dt)
    if net.mech_proj is None:
        return emb
    m = net._vocab_mech[ids].astype(dt)
    if drop_ids and net.training and net.id_dropout > 0.0:
        has_mech = (m[..., 0] + m[..., 1]) > 0
        if net.id_dropout >= 1.0:
            dropped = mx.zeros_like(emb)
        else:
            keep = (mx.random.uniform(shape=ids.shape) >= net.id_dropout).astype(dt)
            dropped = emb * keep[..., None] / (1.0 - net.id_dropout)
        emb = mx.where(has_mech[..., None], dropped, emb)
    return emb + _linear(net.mech_proj, m, dt)


def with_deck(net, base, tok_n, deck_ids, deck_f, deck_n, drop_ids=True, dt=mx.float32):
    """`base` with the remaining-deck representation added to each row's
    context token: unweighted mean for pre-`B1`, copy-weighted embedding pool
    plus role-bucketed library/crypt mechanical counts when `deck_mech` is set."""
    if deck_ids is None or deck_ids.shape[1] == 0:
        return base
    emb = (
        embed_vocab(net, deck_ids[..., 1], drop_ids=drop_ids, dt=dt)
        + net.token_type(deck_ids[..., 0]).astype(dt)
        + _linear(net.tok_f, deck_f.astype(dt), dt)
    )
    keep = mx.arange(deck_ids.shape[1])[None, :] < deck_n[:, None]
    emb_f32 = emb.astype(mx.float32)
    if net.deck_mech is None:
        pooled = (emb_f32 * keep[..., None].astype(mx.float32)).sum(axis=1) / mx.maximum(deck_n, 1)[:, None].astype(mx.float32)
        pooled = pooled.astype(dt)
    else:
        w = mx.maximum(deck_f[..., net.f_blood].astype(mx.float32) * 10.0, 0.0) * keep.astype(mx.float32)
        pooled = ((emb_f32 * w[..., None]).sum(axis=1) / mx.maximum(w.sum(axis=1), 1.0)[:, None]).astype(dt)
        m = net._vocab_mech[deck_ids[..., 1]]
        lib_counts = (m * (w * m[..., 1])[..., None]).sum(axis=1) / 10.0
        crypt_counts = (m * (w * m[..., 0])[..., None]).sum(axis=1) / 4.0
        pooled = pooled + _linear(net.deck_mech, mx.concatenate([lib_counts, crypt_counts], axis=-1).astype(dt), dt)
    at = mx.arange(base.shape[1])[None, :] == mx.maximum(tok_n - 1, 0)[:, None]
    return base + at[..., None].astype(dt) * pooled[:, None, :]


def with_ctx(net, base, tok_n, context, dt=mx.float32):
    """`base` with the seats' context (`zvtes::context`, [B, LEN]) added to
    each row's context token through `net.ctx` (zeros at first: a network
    trained without it plays as before); none when `context` is None."""
    if context is None:
        return base
    at = mx.arange(base.shape[1])[None, :] == mx.maximum(tok_n - 1, 0)[:, None]
    return base + at[..., None].astype(dt) * _linear(net.ctx, context.astype(dt), dt)[:, None, :]


def ctx_layer(schema, d):
    """The seats' context into the model width, zeros: a resumed network
    reads it only once trained."""
    layer = nn.Linear(schema["ctx"], d, bias=False)
    layer.weight = mx.zeros_like(layer.weight)
    return layer


def init_mech(net, schema, d, vocab_mech, id_dropout):
    """Attach optional `B1` mechanical encoder layers and non-parameter table."""
    net.f_blood = schema.get("f_blood", 17)
    net.id_dropout = float(id_dropout)
    if vocab_mech is not None:
        table = mx.array(np.asarray(vocab_mech, dtype=np.float32))
        net._vocab_mech = table
        mech_dim = table.shape[1]
        net.mech_proj = nn.Linear(mech_dim, d, bias=False)
        net.deck_mech = nn.Linear(2 * mech_dim, d, bias=False)
        # Small residual vocab embedding; mechanical features carry semantics.
        w = mx.random.normal(net.vocab.weight.shape) * 0.02
        net.vocab.weight = mx.concatenate([mx.zeros((1, d)), w[1:]], axis=0)
    else:
        net._vocab_mech = None
        net.mech_proj = None
        net.deck_mech = None


class Policy(nn.Module):
    def __init__(
        self,
        schema,
        d=128,
        layers=3,
        heads=4,
        vocab_mech=None,
        id_dropout=0.0,
        cross_attn=False,
        use_gru=False,
    ):
        super().__init__()
        self._init_args = (schema, d, layers, heads, vocab_mech, id_dropout, cross_attn, use_gru)
        self._eval_cache = {}
        self.d = d
        self.layers = layers
        self.heads = heads
        self.vocab = PadEmbedding(schema["vocab"], d)
        self.token_type = PadEmbedding(schema["token_types"], d)
        self.tok_f = nn.Linear(schema["tok_f"], d)
        self.tok_ptr = nn.Linear(d, d, bias=False)
        self.trunk = Trunk(d, layers, heads)
        self.norm = nn.LayerNorm(d)
        if use_gru:
            self.gru = GRUCell(d)
            self.gru_out = nn.Linear(d, d, bias=False)
            self.gru_out.weight = mx.zeros_like(self.gru_out.weight)
            self.board_aux = nn.Linear(2 * d, 1)
        else:
            self.gru = None
            self.board_aux = None
        self.opt_kind = PadEmbedding(schema["choice_kinds"], d)
        self.opt_f = nn.Linear(schema["opt_f"], d)
        self.opt_ptr = [nn.Linear(d, d, bias=False) for _ in range(3)]
        if cross_attn:
            self.opt_norm = nn.LayerNorm(d)
            self.opt_q = nn.Linear(d, d, bias=False)
            self.opt_kv = nn.Linear(d, 2 * d, bias=False)
            self.opt_out = nn.Linear(d, d, bias=False)
            self.combat_head = [nn.Linear(2 * d, d), nn.GELU(), nn.Linear(d, 4)]
            self.combat_in = nn.Linear(4, d, bias=False)
        else:
            self.opt_q = None
        self.score = [nn.Linear(2 * d, d), nn.GELU(), nn.Linear(d, 1)]
        self.value = [nn.Linear(2 * d, d), nn.GELU(), nn.Linear(d, 1)]
        self.ctx = ctx_layer(schema, d)
        init_mech(self, schema, d, vocab_mech, id_dropout)

    @property
    def vocab_mech(self):
        return self._vocab_mech

    def clone(self):
        copy = Policy(*self._init_args)
        load_state_dict(copy, {k: mx.array(v) for k, v in state_dict(self).items()})
        return copy

    def compiled_eval(self, dtype=mx.float32, return_h=False):
        key = (dtype, return_h)
        fn = self._eval_cache.get(key)
        if fn is None:
            if return_h:
                def _f(tok_ids, tok_f, tok_n, opt_ids, opt_f, opt_n, deck_ids, deck_f, deck_n, ctx, h):
                    return self(
                        tok_ids, tok_f, tok_n, opt_ids, opt_f, opt_n, deck_ids, deck_f, deck_n, ctx,
                        h=h, return_h=True, drop_ids=False, dtype=dtype,
                    )
            else:
                def _f(tok_ids, tok_f, tok_n, opt_ids, opt_f, opt_n, deck_ids, deck_f, deck_n, ctx):
                    return self(
                        tok_ids, tok_f, tok_n, opt_ids, opt_f, opt_n, deck_ids, deck_f, deck_n, ctx,
                        drop_ids=False, dtype=dtype,
                    )
            fn = mx.compile(_f, inputs=self.state)
            self._eval_cache[key] = fn
        return fn

    def __call__(
        self,
        tok_ids,
        tok_f,
        tok_n,
        opt_ids,
        opt_f,
        opt_n,
        deck_ids=None,
        deck_f=None,
        deck_n=None,
        context=None,
        return_combat=False,
        h=None,
        return_h=False,
        return_board=False,
        drop_ids=True,
        step_counts=None,
        dtype=mx.float32,
    ):
        """Option logits [B, O] (padding at -1e9), values [B], and optional
        auxiliary outputs (`return_combat`, `return_h`, `return_board`). Dense
        option scoring avoids data-dependent shapes for `mx.compile`."""
        b, t, _ = tok_ids.shape
        o = opt_ids.shape[1]
        ar_t = mx.arange(t)
        ar_o = mx.arange(o)
        tok_keep = ar_t[None, :] < tok_n[:, None]
        opt_pad = ar_o[None, :] >= opt_n[:, None]
        attn_mask = tok_keep[:, None, None, :]

        base = (
            embed_vocab(self, tok_ids[..., 1], drop_ids=drop_ids, dt=dtype)
            + self.token_type(tok_ids[..., 0]).astype(dtype)
            + _linear(self.tok_f, tok_f.astype(dtype), dtype)
        )
        base = with_deck(self, base, tok_n, deck_ids, deck_f, deck_n, drop_ids=drop_ids, dt=dtype)
        base = with_ctx(self, base, tok_n, context, dt=dtype)
        base = base + _linear(self.tok_ptr, gather(base, tok_ids[..., 2]) + gather(base, tok_ids[..., 3]), dtype)
        x = _layernorm(self.norm, self.trunk(base, attn_mask, dtype), dtype)

        last = mx.maximum(tok_n - 1, 0)
        ctx = x[mx.arange(b), last]
        h_new = None
        if self.gru is not None:
            if step_counts is not None:
                h_cur = mx.zeros((step_counts[0], self.d), dtype=mx.float32) if h is None else h
                parts, off = [], 0
                for n_t in step_counts:
                    h_cur = self.gru(ctx[off : off + n_t], h_cur[:n_t])
                    parts.append(ctx[off : off + n_t] + _linear(self.gru_out, h_cur.astype(dtype), dtype))
                    off += n_t
                ctx = mx.concatenate(parts, axis=0)
                h_new = h_cur
            else:
                h_in = mx.zeros((b, self.d), dtype=mx.float32) if h is None else h
                h_new = self.gru(ctx, h_in)
                ctx = ctx + _linear(self.gru_out, h_new.astype(dtype), dtype)

        keep_f32 = tok_keep[..., None].astype(mx.float32)
        mean = (x.astype(mx.float32) * keep_f32).sum(axis=1) / mx.maximum(keep_f32.sum(axis=1), 1.0)
        glob = mx.concatenate([ctx.astype(mx.float32), mean], axis=-1)

        opt = (
            self.opt_kind(opt_ids[..., 0]).astype(dtype)
            + embed_vocab(self, opt_ids[..., 1], drop_ids=drop_ids, dt=dtype)
            + _linear(self.opt_f, opt_f.astype(dtype), dtype)
        )
        for k, lin in enumerate(self.opt_ptr):
            opt = opt + _linear(lin, gather(x, opt_ids[..., 2 + k]), dtype)

        ctx_exp = mx.broadcast_to(ctx.astype(mx.float32)[:, None, :], (b, o, self.d))
        combat_out = None
        if self.opt_q is not None:
            hd = self.d // self.heads
            kv = _linear(self.opt_kv, x, dtype).reshape(b, t, 2, self.heads, hd)
            k_t = kv[:, :, 0].transpose(0, 2, 1, 3)
            v_t = kv[:, :, 1].transpose(0, 2, 1, 3)
            q_o = _linear(self.opt_q, _layernorm(self.opt_norm, opt, dtype), dtype)
            q_o = q_o.reshape(b, o, self.heads, hd).transpose(0, 2, 1, 3)
            attended = mx.fast.scaled_dot_product_attention(q_o, k_t, v_t, scale=hd**-0.5, mask=attn_mask)
            attended = attended.transpose(0, 2, 1, 3).reshape(b, o, self.d)
            opt = opt + _linear(self.opt_out, attended, dtype)
            combat_raw = _mlp(self.combat_head, mx.concatenate([opt.astype(mx.float32), ctx_exp], axis=-1), mx.float32)
            c_feat = mx.concatenate([mx.sigmoid(combat_raw[..., :2]), combat_raw[..., 2:]], axis=-1)
            opt = opt + _linear(self.combat_in, c_feat.astype(dtype), dtype)
            combat_out = mx.where(opt_pad[..., None], mx.array(0.0, dtype=mx.float32), combat_raw)

        score = _mlp(self.score, mx.concatenate([opt.astype(mx.float32), ctx_exp], axis=-1), mx.float32).squeeze(-1)
        logits = mx.where(opt_pad, mx.array(-1e9, dtype=mx.float32), score)
        val = _mlp(self.value, glob, mx.float32).squeeze(-1)
        if not (return_combat or return_h or return_board):
            return logits, val
        extras = [logits, val]
        if return_combat:
            extras.append(combat_out)
        if return_h:
            extras.append(h_new)
        if return_board:
            extras.append(_linear(self.board_aux, glob, mx.float32).squeeze(-1) if self.board_aux is not None else None)
        return tuple(extras)


class Critic(nn.Module):
    """The omniscient value network (DESIGN §5 "asymmetric critic"): the
    policy's token encoder and value head, reading `encode_critic`'s
    tokens (every hand, every uncontrolled vampire). Its parameter names
    match the policy's, so it starts as a copy of a trained policy's
    encoder and value head (`load_state_dict(critic, state_dict(policy), strict=False)`)."""

    def __init__(self, schema, d=128, layers=3, heads=4, vocab_mech=None, id_dropout=0.0):
        super().__init__()
        self._init_args = (schema, d, layers, heads, vocab_mech, id_dropout)
        self._eval_cache = {}
        self.d = d
        self.layers = layers
        self.heads = heads
        self.vocab = PadEmbedding(schema["vocab"], d)
        self.token_type = PadEmbedding(schema["token_types"], d)
        self.tok_f = nn.Linear(schema["tok_f"], d)
        self.tok_ptr = nn.Linear(d, d, bias=False)
        self.trunk = Trunk(d, layers, heads)
        self.norm = nn.LayerNorm(d)
        self.value = [nn.Linear(2 * d, d), nn.GELU(), nn.Linear(d, 1)]
        self.ctx = ctx_layer(schema, d)
        init_mech(self, schema, d, vocab_mech, id_dropout)

    @property
    def vocab_mech(self):
        return self._vocab_mech

    def clone(self):
        copy = Critic(*self._init_args)
        load_state_dict(copy, {k: mx.array(v) for k, v in state_dict(self).items()})
        return copy

    def compiled_eval(self, dtype=mx.float32):
        fn = self._eval_cache.get(dtype)
        if fn is None:
            def _f(tok_ids, tok_f, tok_n, deck_ids, deck_f, deck_n, ctx):
                return self(tok_ids, tok_f, tok_n, deck_ids, deck_f, deck_n, ctx, dtype=dtype)
            fn = mx.compile(_f, inputs=self.state)
            self._eval_cache[dtype] = fn
        return fn

    def __call__(self, tok_ids, tok_f, tok_n, deck_ids=None, deck_f=None, deck_n=None, context=None, dtype=mx.float32):
        """Values [B]."""
        b, t, _ = tok_ids.shape
        tok_keep = mx.arange(t)[None, :] < tok_n[:, None]
        attn_mask = tok_keep[:, None, None, :]
        base = (
            embed_vocab(self, tok_ids[..., 1], dt=dtype)
            + self.token_type(tok_ids[..., 0]).astype(dtype)
            + _linear(self.tok_f, tok_f.astype(dtype), dtype)
        )
        base = with_deck(self, base, tok_n, deck_ids, deck_f, deck_n, dt=dtype)
        base = with_ctx(self, base, tok_n, context, dt=dtype)
        base = base + _linear(self.tok_ptr, gather(base, tok_ids[..., 2]) + gather(base, tok_ids[..., 3]), dtype)
        x = _layernorm(self.norm, self.trunk(base, attn_mask, dtype), dtype)
        last = mx.maximum(tok_n - 1, 0)
        ctx = x[mx.arange(b), last]
        keep_f32 = tok_keep[..., None].astype(mx.float32)
        mean = (x.astype(mx.float32) * keep_f32).sum(axis=1) / mx.maximum(keep_f32.sum(axis=1), 1.0)
        return _mlp(self.value, mx.concatenate([ctx.astype(mx.float32), mean], axis=-1), mx.float32).squeeze(-1)


def state_dict(model):
    """Flat `{param_name: mx.array}` matching `.zvp` tensor names."""
    return dict(tree_flatten(model.parameters()))


def load_state_dict(model, state, strict=True):
    """Load flat `{param_name: mx.array}` into `model`."""
    expected = set(state_dict(model))
    if strict:
        missing = expected - set(state)
        extra = set(state) - expected
        if missing or extra:
            raise KeyError(f"state_dict mismatch: missing={sorted(missing)}, extra={sorted(extra)}")
        filtered = state
    else:
        filtered = {k: v for k, v in state.items() if k in expected}
    model.update(tree_unflatten([(k, v.astype(mx.float32)) for k, v in filtered.items()]))
    mx.eval(model.parameters())


def flatten_opt_state(opt):
    """Flat `{key: mx.array}` for an MLX optimizer's state."""
    return {k: (v if isinstance(v, mx.array) else mx.array(v)) for k, v in tree_flatten(opt.state)}


def load_opt_state(opt, flat):
    """Restore an MLX optimizer's state from flat `{key: mx.array}`."""
    opt.state = tree_unflatten(list(flat.items()))
    mx.eval(opt.state)


def save_checkpoint(path, sections, meta=None):
    """Atomically save tensor sections and JSON metadata to `.safetensors`."""
    path = Path(path)
    path.parent.mkdir(parents=True, exist_ok=True)
    arrays = {}
    for sec, flat in sections.items():
        for k, v in flat.items():
            arrays[f"{sec}.{k}"] = v if isinstance(v, mx.array) else mx.array(v)
    metadata = {"meta": json.dumps(meta or {})}
    tmp = path.with_name(f".{path.name}.tmp")
    with open(tmp, "wb") as f:
        mx.save_safetensors(f, arrays, metadata=metadata)
    os.replace(tmp, path)


def load_checkpoint(path):
    """Load a `.safetensors` checkpoint into `{**meta, section: {key: mx.array}}`."""
    arrays, metadata = mx.load(str(path), return_metadata=True)
    out = json.loads(metadata["meta"]) if metadata and "meta" in metadata else {}
    for full_k, v in arrays.items():
        sec, _, k = full_k.partition(".")
        if k:
            out.setdefault(sec, {})[k] = v
        else:
            out.setdefault("model", {})[full_k] = v
    return out


def remap_vocab(state, old_keys, new_keys, fresh):
    """A state dict saved under vocabulary `old_keys`, for a network built
    on `new_keys` (the pool grew, ids shifted): each embedding row follows
    its key; rows of new keys come from `fresh` (a new network's state).
    Choice kinds appended since, and their event token types, start at
    zero, and so does the seats' context layer of a network saved before it, or
    its columns for the context's features appended since
    (`zvtes_env::context`)."""
    out = dict(state)
    if "ctx.weight" in fresh:
        w = state.get("ctx.weight", mx.zeros((fresh["ctx.weight"].shape[0], 0), dtype=mx.float32))
        width = fresh["ctx.weight"].shape[1]
        if w.shape[1] < width:
            out["ctx.weight"] = mx.concatenate([w, mx.zeros((w.shape[0], width - w.shape[1]), dtype=w.dtype)], axis=1)
    if "mech_proj.weight" in fresh:
        if "mech_proj.weight" not in state:
            out["mech_proj.weight"] = mx.zeros_like(fresh["mech_proj.weight"])
        else:
            w = state["mech_proj.weight"]
            width = fresh["mech_proj.weight"].shape[1]
            if w.shape[1] < width:
                out["mech_proj.weight"] = mx.concatenate(
                    [w, mx.zeros((w.shape[0], width - w.shape[1]), dtype=w.dtype)], axis=1
                )
    if "deck_mech.weight" in fresh:
        if "deck_mech.weight" not in state:
            out["deck_mech.weight"] = mx.zeros_like(fresh["deck_mech.weight"])
        else:
            w = state["deck_mech.weight"]
            full = fresh["deck_mech.weight"].shape[1]
            if w.shape[1] < full:
                half_old, half_new = w.shape[1] // 2, full // 2
                pad = half_new - half_old
                z = mx.zeros((w.shape[0], pad), dtype=w.dtype)
                out["deck_mech.weight"] = mx.concatenate([w[:, :half_old], z, w[:, half_old:], z], axis=1)
    for key in (
        "opt_norm.weight", "opt_norm.bias", "opt_q.weight", "opt_kv.weight",
        "combat_head.0.weight", "combat_head.0.bias", "combat_head.2.weight", "combat_head.2.bias",
        "gru.weight_ih", "gru.bias_ih", "gru.weight_hh", "gru.bias_hh",
        "board_aux.weight", "board_aux.bias",
    ):
        if key in fresh and key not in state:
            out[key] = mx.array(fresh[key])
    for key in ("opt_out.weight", "combat_in.weight", "gru_out.weight"):
        if key in fresh and key not in state:
            out[key] = mx.zeros_like(fresh[key])
    for key in ("token_type.weight", "opt_kind.weight"):
        if key in fresh and state[key].shape[0] < fresh[key].shape[0]:
            rows = state[key]
            pad = mx.zeros((fresh[key].shape[0] - rows.shape[0], rows.shape[1]), dtype=rows.dtype)
            out[key] = mx.concatenate([rows, pad], axis=0)
    if list(old_keys) == list(new_keys):
        return out
    old = {k: i for i, k in enumerate(old_keys)}
    src = np.asarray(state["vocab.weight"], dtype=np.float32)
    rows = np.array(fresh["vocab.weight"], dtype=np.float32, copy=True)
    for i, k in enumerate(new_keys):
        if k in old:
            rows[i] = src[old[k]]
    out["vocab.weight"] = mx.array(rows)
    return out


def load_value(path, schema, vocab, vocab_mech=None):
    """A `train.value fit` checkpoint: its network (vocabulary remapped to
    `vocab`, in eval mode) and the saved dict (`gw_weight`, `checkpoint`)."""
    saved = load_checkpoint(path)
    use_mech = "mech_proj.weight" in saved["value"]
    if use_mech and vocab_mech is None:
        raise ValueError(f"{path}: B1 value checkpoint requires vocab_mech")
    net = Critic(schema, **saved["size"], vocab_mech=vocab_mech if use_mech else None)
    load_state_dict(net, remap_vocab(saved["value"], saved["vocab"], vocab, state_dict(net)))
    return net.eval(), saved
