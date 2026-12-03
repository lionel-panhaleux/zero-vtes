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

import torch
from torch import nn


def gather(x, ptr):
    """Rows of `x` [B, T, D] at pointers `ptr` [B, K] (index + 1, 0 = none:
    a zero row)."""
    b, t, d = x.shape
    padded = torch.cat([x.new_zeros(b, 1, d), x], dim=1)
    return padded.gather(1, ptr.long().clamp(0, t).unsqueeze(-1).expand(-1, -1, d))


def embed_vocab(net, ids, drop_ids=True):
    """Vocabulary embedding, adding `B1` mechanical projection (`mech_proj`)
    and applying card-only ID dropout during training when `drop_ids` is set."""
    emb = net.vocab(ids)
    if net.mech_proj is None:
        return emb
    m = net.vocab_mech[ids]
    if drop_ids and net.training and net.id_dropout > 0.0:
        has_mech = (m[..., 0] + m[..., 1]) > 0
        if net.id_dropout >= 1.0:
            dropped = torch.zeros_like(emb)
        else:
            keep = (torch.rand(ids.shape, device=ids.device) >= net.id_dropout).to(emb.dtype)
            dropped = emb * keep.unsqueeze(-1) / (1.0 - net.id_dropout)
        emb = torch.where(has_mech.unsqueeze(-1), dropped, emb)
    return emb + net.mech_proj(m)


def with_deck(net, base, tok_n, deck_ids, deck_f, deck_n, drop_ids=True):
    """`base` with the remaining-deck representation added to each row's
    context token: unweighted mean for pre-`B1`, copy-weighted embedding pool
    plus role-bucketed library/crypt mechanical counts when `deck_mech` is set."""
    if deck_ids is None or deck_ids.shape[1] == 0:
        return base
    emb = embed_vocab(net, deck_ids[..., 1], drop_ids=drop_ids) + net.token_type(deck_ids[..., 0]) + net.tok_f(deck_f)
    keep = torch.arange(deck_ids.shape[1], device=base.device)[None, :] < deck_n[:, None]
    if net.deck_mech is None:
        pooled = (emb * keep.unsqueeze(-1)).sum(1) / deck_n.clamp(min=1).unsqueeze(-1)
    else:
        w = (deck_f[..., net.f_blood] * 10.0).clamp(min=0.0) * keep.float()
        pooled = (emb * w.unsqueeze(-1)).sum(1) / w.sum(1).clamp(min=1.0).unsqueeze(-1)
        m = net.vocab_mech[deck_ids[..., 1]]
        lib_counts = (m * (w * m[..., 1]).unsqueeze(-1)).sum(1) / 10.0
        crypt_counts = (m * (w * m[..., 0]).unsqueeze(-1)).sum(1) / 4.0
        pooled = pooled + net.deck_mech(torch.cat([lib_counts, crypt_counts], dim=-1))
    at = torch.arange(base.shape[1], device=base.device)[None, :] == (tok_n - 1).clamp(min=0)[:, None]
    return base + at.unsqueeze(-1) * pooled.unsqueeze(1)


def with_ctx(net, base, tok_n, context):
    """`base` with the seats' context (`zvtes::context`, [B, LEN]) added to
    each row's context token through `net.ctx` (zeros at first: a network
    trained without it plays as before); none when `context` is None."""
    if context is None:
        return base
    at = torch.arange(base.shape[1], device=base.device)[None, :] == (tok_n - 1).clamp(min=0)[:, None]
    return base + at.unsqueeze(-1) * net.ctx(context).unsqueeze(1)


def ctx_layer(schema, d):
    """The seats' context into the model width, zeros: a resumed network
    reads it only once trained."""
    layer = nn.Linear(schema["ctx"], d, bias=False)
    nn.init.zeros_(layer.weight)
    return layer


def init_mech(net, schema, d, vocab_mech, id_dropout):
    """Attach optional `B1` mechanical encoder layers and non-persistent table."""
    net.f_blood = schema.get("f_blood", 17)
    net.id_dropout = float(id_dropout)
    if vocab_mech is not None:
        table = torch.as_tensor(vocab_mech, dtype=torch.float32)
        net.register_buffer("vocab_mech", table, persistent=False)
        mech_dim = table.shape[1]
        net.mech_proj = nn.Linear(mech_dim, d, bias=False)
        net.deck_mech = nn.Linear(2 * mech_dim, d, bias=False)
        # Small residual vocab embedding; mechanical features carry semantics.
        with torch.no_grad():
            nn.init.normal_(net.vocab.weight, std=0.02)
            net.vocab.weight[0].zero_()
    else:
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
        self.d = d
        self.heads = heads
        self.vocab = nn.Embedding(schema["vocab"], d, padding_idx=0)
        self.token_type = nn.Embedding(schema["token_types"], d, padding_idx=0)
        self.tok_f = nn.Linear(schema["tok_f"], d)
        self.tok_ptr = nn.Linear(d, d, bias=False)
        layer = nn.TransformerEncoderLayer(
            d, heads, dim_feedforward=4 * d, dropout=0.0, batch_first=True, norm_first=True
        )
        self.trunk = nn.TransformerEncoder(layer, layers, enable_nested_tensor=False)
        self.norm = nn.LayerNorm(d)
        if use_gru:
            self.gru = nn.GRUCell(d, d)
            self.gru_out = nn.Linear(d, d, bias=False)
            nn.init.zeros_(self.gru_out.weight)
            self.board_aux = nn.Linear(2 * d, 1)
        else:
            self.gru = None
            self.board_aux = None
        self.opt_kind = nn.Embedding(schema["choice_kinds"], d, padding_idx=0)
        self.opt_f = nn.Linear(schema["opt_f"], d)
        self.opt_ptr = nn.ModuleList(nn.Linear(d, d, bias=False) for _ in range(3))
        if cross_attn:
            self.opt_norm = nn.LayerNorm(d)
            self.opt_q = nn.Linear(d, d, bias=False)
            self.opt_kv = nn.Linear(d, 2 * d, bias=False)
            self.opt_out = nn.Linear(d, d, bias=False)
            self.combat_head = nn.Sequential(nn.Linear(2 * d, d), nn.GELU(), nn.Linear(d, 4))
            self.combat_in = nn.Linear(4, d, bias=False)
        else:
            self.opt_q = None
        self.score = nn.Sequential(nn.Linear(2 * d, d), nn.GELU(), nn.Linear(d, 1))
        self.value = nn.Sequential(nn.Linear(2 * d, d), nn.GELU(), nn.Linear(d, 1))
        self.ctx = ctx_layer(schema, d)
        init_mech(self, schema, d, vocab_mech, id_dropout)

    def forward(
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
    ):
        """Option logits [B, O] (padding at -1e9), values [B], and optional
        auxiliary outputs (`return_combat`, `return_h`, `return_board`). When
        `step_counts` is given (non-increasing active counts per BPTT step for
        segments sorted by descending length), the transformer and cross-
        attention run once over all `B = sum(step_counts)` steps and only the
        `GRUCell` recurrence steps sequentially."""
        b, t, _ = tok_ids.shape
        o = opt_ids.shape[1]
        ar_t = torch.arange(t, device=tok_ids.device)
        ar_o = torch.arange(o, device=tok_ids.device)
        tok_pad = ar_t[None, :] >= tok_n[:, None]
        opt_pad = ar_o[None, :] >= opt_n[:, None]

        base = (
            embed_vocab(self, tok_ids[..., 1], drop_ids=drop_ids)
            + self.token_type(tok_ids[..., 0])
            + self.tok_f(tok_f)
        )
        base = with_deck(self, base, tok_n, deck_ids, deck_f, deck_n, drop_ids=drop_ids)
        base = with_ctx(self, base, tok_n, context)
        # A card's host, the context's minions: the pointed token's base.
        base = base + self.tok_ptr(gather(base, tok_ids[..., 2]) + gather(base, tok_ids[..., 3]))
        x = self.norm(self.trunk(base, src_key_padding_mask=tok_pad))

        # The context token is the last one; with the mean of all tokens.
        last = (tok_n - 1).clamp(min=0)
        ctx = x[torch.arange(b, device=x.device), last]
        h_new = None
        if self.gru is not None:
            if step_counts is not None:
                h_cur = ctx.new_zeros(step_counts[0], ctx.shape[-1]) if h is None else h
                parts, off = [], 0
                for n_t in step_counts:
                    h_cur = self.gru(ctx[off : off + n_t], h_cur[:n_t])
                    parts.append(ctx[off : off + n_t] + self.gru_out(h_cur))
                    off += n_t
                ctx = torch.cat(parts, dim=0)
                h_new = h_cur
            else:
                h_in = ctx.new_zeros(b, ctx.shape[-1]) if h is None else h
                h_new = self.gru(ctx, h_in)
                ctx = ctx + self.gru_out(h_new)
        keep = (~tok_pad).unsqueeze(-1).float()
        mean = (x * keep).sum(1) / keep.sum(1).clamp(min=1.0)
        glob = torch.cat([ctx, mean], dim=-1)

        # Only the offered options are scored (ragged: a batch's option
        # counts vary from 1 to 100+), then scattered into [B, O].
        bi, oi = (~opt_pad).nonzero(as_tuple=True)
        ids, f = opt_ids[bi, oi], opt_f[bi, oi]
        opt = self.opt_kind(ids[:, 0]) + embed_vocab(self, ids[:, 1], drop_ids=drop_ids) + self.opt_f(f)
        # Pointers into the flattened tokens: row 0 is the zero row (none).
        flat = torch.cat([x.new_zeros(1, x.shape[-1]), x.reshape(b * t, -1)])
        for k, lin in enumerate(self.opt_ptr):
            ptr = ids[:, 2 + k].long()
            opt = opt + lin(flat[torch.where(ptr > 0, bi * t + ptr.clamp(max=t), 0)])
        combat_raw = None
        if self.opt_q is not None:
            d = x.shape[-1]
            h_heads, hd = self.heads, d // self.heads
            opt_mat = x.new_zeros(b, o, d)
            opt_mat[bi, oi] = opt
            kv = self.opt_kv(x).view(b, t, 2, h_heads, hd)
            k_t, v_t = kv[:, :, 0].transpose(1, 2), kv[:, :, 1].transpose(1, 2)
            q_o = self.opt_q(self.opt_norm(opt_mat)).view(b, o, h_heads, hd).transpose(1, 2)
            att = torch.matmul(q_o, k_t.transpose(-2, -1)) * (hd**-0.5)
            att = att.masked_fill(tok_pad[:, None, None, :], float("-inf"))
            w = torch.softmax(att, dim=-1)
            attended = torch.matmul(w, v_t).transpose(1, 2).reshape(b, o, d)
            opt = opt + self.opt_out(attended)[bi, oi]
            combat_raw = self.combat_head(torch.cat([opt, ctx[bi]], dim=-1)).float()
            c_feat = torch.cat([torch.sigmoid(combat_raw[:, :2]), combat_raw[:, 2:]], dim=-1)
            opt = opt + self.combat_in(c_feat.to(opt.dtype))
        score = self.score(torch.cat([opt, ctx[bi]], dim=-1)).squeeze(-1).float()
        logits = torch.full((b, o), -1e9, device=x.device)
        logits[bi, oi] = score
        val = self.value(glob).squeeze(-1).float()
        if not (return_combat or return_h or return_board):
            return logits, val
        extras = [logits, val]
        if return_combat:
            combat_out = None
            if combat_raw is not None:
                combat_out = logits.new_zeros(b, o, 4)
                combat_out[bi, oi] = combat_raw
            extras.append(combat_out)
        if return_h:
            extras.append(h_new)
        if return_board:
            extras.append(self.board_aux(glob).squeeze(-1).float() if self.board_aux is not None else None)
        return tuple(extras)


class Critic(nn.Module):
    """The omniscient value network (DESIGN §5 "asymmetric critic"): the
    policy's token encoder and value head, reading `encode_critic`'s
    tokens (every hand, every uncontrolled vampire). Its parameter names
    match the policy's, so it starts as a copy of a trained policy's
    encoder and value head (`load_state_dict(policy, strict=False)`)."""

    def __init__(self, schema, d=128, layers=3, heads=4, vocab_mech=None, id_dropout=0.0):
        super().__init__()
        self.vocab = nn.Embedding(schema["vocab"], d, padding_idx=0)
        self.token_type = nn.Embedding(schema["token_types"], d, padding_idx=0)
        self.tok_f = nn.Linear(schema["tok_f"], d)
        self.tok_ptr = nn.Linear(d, d, bias=False)
        layer = nn.TransformerEncoderLayer(
            d, heads, dim_feedforward=4 * d, dropout=0.0, batch_first=True, norm_first=True
        )
        self.trunk = nn.TransformerEncoder(layer, layers, enable_nested_tensor=False)
        self.norm = nn.LayerNorm(d)
        self.value = nn.Sequential(nn.Linear(2 * d, d), nn.GELU(), nn.Linear(d, 1))
        self.ctx = ctx_layer(schema, d)
        init_mech(self, schema, d, vocab_mech, id_dropout)

    def forward(self, tok_ids, tok_f, tok_n, deck_ids=None, deck_f=None, deck_n=None, context=None):
        """Values [B]."""
        b, t, _ = tok_ids.shape
        tok_pad = torch.arange(t, device=tok_ids.device)[None, :] >= tok_n[:, None]
        base = embed_vocab(self, tok_ids[..., 1]) + self.token_type(tok_ids[..., 0]) + self.tok_f(tok_f)
        base = with_deck(self, base, tok_n, deck_ids, deck_f, deck_n)
        base = with_ctx(self, base, tok_n, context)
        base = base + self.tok_ptr(gather(base, tok_ids[..., 2]) + gather(base, tok_ids[..., 3]))
        x = self.norm(self.trunk(base, src_key_padding_mask=tok_pad))
        last = (tok_n - 1).clamp(min=0)
        ctx = x[torch.arange(b, device=x.device), last]
        keep = (~tok_pad).unsqueeze(-1).float()
        mean = (x * keep).sum(1) / keep.sum(1).clamp(min=1.0)
        return self.value(torch.cat([ctx, mean], dim=-1)).squeeze(-1).float()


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
        w = state.get("ctx.weight", fresh["ctx.weight"][:, :0])
        width = fresh["ctx.weight"].shape[1]
        if w.shape[1] < width:
            out["ctx.weight"] = torch.cat([w, w.new_zeros(w.shape[0], width - w.shape[1])], dim=1)
    if "mech_proj.weight" in fresh:
        if "mech_proj.weight" not in state:
            out["mech_proj.weight"] = torch.zeros_like(fresh["mech_proj.weight"])
        else:
            w = state["mech_proj.weight"]
            width = fresh["mech_proj.weight"].shape[1]
            if w.shape[1] < width:
                out["mech_proj.weight"] = torch.cat([w, w.new_zeros(w.shape[0], width - w.shape[1])], dim=1)
    if "deck_mech.weight" in fresh:
        if "deck_mech.weight" not in state:
            out["deck_mech.weight"] = torch.zeros_like(fresh["deck_mech.weight"])
        else:
            w = state["deck_mech.weight"]
            full = fresh["deck_mech.weight"].shape[1]
            if w.shape[1] < full:
                half_old, half_new = w.shape[1] // 2, full // 2
                pad = half_new - half_old
                out["deck_mech.weight"] = torch.cat(
                    [w[:, :half_old], w.new_zeros(w.shape[0], pad), w[:, half_old:], w.new_zeros(w.shape[0], pad)],
                    dim=1,
                )
    for key in ("opt_norm.weight", "opt_norm.bias", "opt_q.weight", "opt_kv.weight",
                "combat_head.0.weight", "combat_head.0.bias", "combat_head.2.weight", "combat_head.2.bias",
                "gru.weight_ih", "gru.bias_ih", "gru.weight_hh", "gru.bias_hh",
                "board_aux.weight", "board_aux.bias"):
        if key in fresh and key not in state:
            out[key] = fresh[key].clone()
    for key in ("opt_out.weight", "combat_in.weight", "gru_out.weight"):
        if key in fresh and key not in state:
            out[key] = torch.zeros_like(fresh[key])
    for key in ("token_type.weight", "opt_kind.weight"):
        if key in fresh and len(state[key]) < len(fresh[key]):
            rows = state[key]
            out[key] = torch.cat([rows, rows.new_zeros(len(fresh[key]) - len(rows), rows.shape[1])])
    if list(old_keys) == list(new_keys):
        return out
    old = {k: i for i, k in enumerate(old_keys)}
    rows = fresh["vocab.weight"].clone()
    for i, k in enumerate(new_keys):
        if k in old:
            rows[i] = state["vocab.weight"][old[k]]
    out["vocab.weight"] = rows
    return out


def load_value(path, schema, vocab, vocab_mech=None):
    """A `train.value fit` checkpoint: its network (vocabulary remapped to
    `vocab`, in eval mode) and the saved dict (`gw_weight`, `checkpoint`)."""
    saved = torch.load(path, map_location="cpu")
    use_mech = "mech_proj.weight" in saved["value"]
    if use_mech and vocab_mech is None:
        raise ValueError(f"{path}: B1 value checkpoint requires vocab_mech")
    net = Critic(schema, **saved["size"], vocab_mech=vocab_mech if use_mech else None)
    net.load_state_dict(remap_vocab(saved["value"], saved["vocab"], vocab, net.state_dict()))
    return net.eval(), saved
