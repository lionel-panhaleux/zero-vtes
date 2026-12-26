//! Policy network forward pass with reusable scratch `Workspace`.

use std::cell::RefCell;

use zvtes_env::mech::{self, MECH_DIM, MECH_IS_CRYPT, MECH_IS_LIBRARY};
use zvtes_env::obs::{self, Obs};

use crate::gemm::{dot, gelu, layer_norm, linear, sigmoid, Packed};

pub(crate) struct Layer {
    pub(crate) norm1: (Vec<f32>, Vec<f32>),
    pub(crate) in_proj: (Packed, Vec<f32>),
    pub(crate) out_proj: (Packed, Vec<f32>),
    pub(crate) norm2: (Vec<f32>, Vec<f32>),
    pub(crate) linear1: (Packed, Vec<f32>),
    pub(crate) linear2: (Packed, Vec<f32>),
}

/// A two-layer head: Linear(2d → d), GELU, Linear(d → 1).
pub(crate) struct Head {
    pub(crate) hidden: (Packed, Vec<f32>),
    pub(crate) out: (Vec<f32>, Vec<f32>),
}

/// `B2` option-to-tokens cross-attention and 4-output combat outcome head
/// (docs/bot-v2.md §2, §7.3).
pub(crate) struct OptAttn {
    pub(crate) opt_ctx: Option<Vec<f32>>,
    pub(crate) norm: (Vec<f32>, Vec<f32>),
    pub(crate) q: Packed,
    pub(crate) kv: Packed,
    pub(crate) out: Packed,
    pub(crate) combat_hidden: (Packed, Vec<f32>),
    pub(crate) combat_out: (Packed, Vec<f32>),
    pub(crate) combat_in: Packed,
    pub(crate) combat_gate: bool,
}

/// Public distributional value head (`seat_return_head`, `seat_draw_head`),
/// exported optionally in `.zvp` (`docs/bot-v2.md`).
pub(crate) struct PublicValue {
    pub(crate) seat_return: (Packed, Vec<f32>),
    pub(crate) seat_draw: (Vec<f32>, Vec<f32>),
}

pub struct Net {
    /// The encoding the network was trained on (`V7` or `V8`).
    pub version: obs::Version,
    pub(crate) d: usize,
    pub(crate) heads: usize,
    pub(crate) zero: Vec<f32>,
    pub(crate) vocab: Vec<f32>,
    /// Unfolded `vocab.weight` kept for `mode_id > 0` option lookups.
    pub(crate) vocab_raw: Option<Vec<f32>>,
    /// Pre-projected `mech_proj(mode_mech)` table (`[mode_mech_len, d]`).
    pub(crate) mode_proj: Option<Vec<f32>>,
    pub(crate) token_type: Vec<f32>,
    pub(crate) tok_f: (Packed, Vec<f32>),
    pub(crate) tok_ptr_a: Vec<f32>,
    pub(crate) tok_ptr_b: Vec<f32>,
    /// Pre-trunk `T_CARD -> host T_MINION` aggregation (`V8`, [d, d]).
    pub(crate) host_agg: Option<Vec<f32>>,
    pub(crate) layers: Vec<Layer>,
    pub(crate) norm: (Vec<f32>, Vec<f32>),
    pub(crate) opt_kind: Vec<f32>,
    pub(crate) opt_f: (Packed, Vec<f32>),
    pub(crate) opt_ptr: [Vec<f32>; 3],
    pub(crate) score: Head,
    pub(crate) value: Head,
    /// Per-seat context projection onto `T_SEAT[0..N]` ([d, SEAT_CTX_LEN]).
    pub(crate) seat_ctx: Option<Vec<f32>>,
    /// Per-seat observed mechanics onto `T_SEAT[0..N]` ([d, MECH_DIM]).
    pub(crate) obs_mech: Option<Vec<f32>>,
    /// Role-bucketed remaining-deck projection (`B1`, [d, 2 * MECH_DIM]).
    pub(crate) deck_mech: Option<Vec<f32>>,
    /// Option-to-tokens cross-attention + combat outcome head (`B2`).
    pub(crate) opt_attn: Option<OptAttn>,
    /// Optional exported public distributional value head.
    pub(crate) public_value: Option<PublicValue>,
    /// Optional soft logit cap `C * tanh(z / C)` (`0.0` = uncapped).
    pub(crate) logit_cap: f32,
    /// Coalition-aware Pareto politics (`B4`): policy scores Pareto terms
    /// packages instead of deterministic `politics::terms_choice`.
    pub coalition_politics: bool,
}

/// Reusable scratch buffers for `Net` inference, eliminating per-decision heap
/// allocations across `encode_tokens`, `forward_into`, and `apply_batch`.
#[derive(Default)]
pub struct Workspace {
    xt: Vec<[f32; 4]>,
    tmp: Vec<f32>,
    out: Vec<f32>,
    glob: Vec<f32>,
    base: Vec<f32>,
    x: Vec<f32>,
    ctx: Vec<f32>,
    mean: Vec<f32>,
    deck_proj: Vec<f32>,
    pooled: Vec<f32>,
    total_w: Vec<f32>,
    counts: Vec<f32>,
    apool: Vec<f32>,
    aw: Vec<f32>,
    host_sum: Vec<f32>,
    host_cnt: Vec<u32>,
    x_norm: Vec<f32>,
    qkv: Vec<f32>,
    att: Vec<f32>,
    mix_all: Vec<f32>,
    ff: Vec<f32>,
    delta: Vec<f32>,
    seat_ret: Vec<f32>,
    opt: Vec<f32>,
    pairs: Vec<f32>,
    kv: Vec<f32>,
    opt_normed: Vec<f32>,
    opt_q_all: Vec<f32>,
    opt_mix: Vec<f32>,
    opt_delta: Vec<f32>,
    combat_mask: Vec<bool>,
    c_hid: Vec<f32>,
    c_raw: Vec<f32>,
    s_hid: Vec<f32>,
    v_hid: Vec<f32>,
    logits: Vec<f32>,
}

impl Workspace {
    pub fn new() -> Self {
        Self::default()
    }

    #[cfg(test)]
    pub(crate) fn total_capacity_bytes(&self) -> usize {
        use std::mem::size_of;
        self.xt.capacity() * size_of::<[f32; 4]>()
            + self.host_cnt.capacity() * size_of::<u32>()
            + self.combat_mask.capacity() * size_of::<bool>()
            + (self.tmp.capacity()
                + self.out.capacity()
                + self.glob.capacity()
                + self.base.capacity()
                + self.x.capacity()
                + self.ctx.capacity()
                + self.mean.capacity()
                + self.deck_proj.capacity()
                + self.pooled.capacity()
                + self.total_w.capacity()
                + self.counts.capacity()
                + self.apool.capacity()
                + self.aw.capacity()
                + self.host_sum.capacity()
                + self.x_norm.capacity()
                + self.qkv.capacity()
                + self.att.capacity()
                + self.mix_all.capacity()
                + self.ff.capacity()
                + self.delta.capacity()
                + self.seat_ret.capacity()
                + self.opt.capacity()
                + self.pairs.capacity()
                + self.kv.capacity()
                + self.opt_normed.capacity()
                + self.opt_q_all.capacity()
                + self.opt_mix.capacity()
                + self.opt_delta.capacity()
                + self.c_hid.capacity()
                + self.c_raw.capacity()
                + self.s_hid.capacity()
                + self.v_hid.capacity()
                + self.logits.capacity())
                * size_of::<f32>()
    }
}

thread_local! {
    static THREAD_WS: RefCell<Workspace> = RefCell::new(Workspace::new());
}

#[inline]
fn ensure<T: Copy>(v: &mut Vec<T>, n: usize, fill: T) -> &mut [T] {
    if v.len() < n {
        v.resize(n, fill);
    }
    &mut v[..n]
}

#[inline]
fn zeroed<T: Copy>(v: &mut Vec<T>, n: usize, zero: T) -> &mut [T] {
    if v.len() < n {
        v.resize(n, zero);
    }
    let s = &mut v[..n];
    s.fill(zero);
    s
}

impl Head {
    fn apply_with(&self, input: &[f32], hid: &mut Vec<f32>, xt: &mut Vec<[f32; 4]>) -> f32 {
        let h = ensure(hid, self.hidden.1.len(), 0.0);
        self.hidden
            .0
            .apply_batch(Some(&self.hidden.1), input, 1, h, xt);
        h.iter_mut().for_each(|v| *v = gelu(*v));
        let mut y = [0f32];
        linear(&self.out.0, Some(&self.out.1), h, &mut y);
        y[0]
    }
}

impl Net {
    /// Whether this checkpoint includes the exported public distributional
    /// value head (`seat_return_head` + `seat_draw_head`).
    pub fn has_public_value(&self) -> bool {
        self.public_value.is_some()
    }

    /// An embedding row; a zero row past the table (an id the checkpoint
    /// predates).
    fn row<'a>(&'a self, table: &'a [f32], i: i32) -> &'a [f32] {
        let i = i.max(0) as usize;
        table
            .get(i * self.d..(i + 1) * self.d)
            .unwrap_or(&self.zero)
    }

    /// Run the token encoder + transformer trunk into `ws.x[..t*d]`,
    /// `ws.ctx[..d]`, and `ws.mean[..d]`.
    fn encode_tokens(&self, o: &Obs, ws: &mut Workspace) {
        let d = self.d;
        let t = o.tok_ids.len();
        let tmp = ensure(&mut ws.tmp, d, 0.0);
        let out = ensure(&mut ws.out, d, 0.0);

        let base = ensure(&mut ws.base, t * d, 0.0);
        self.tok_f.0.apply_batch(
            Some(&self.tok_f.1),
            o.tok_f.as_flattened(),
            t,
            base,
            &mut ws.xt,
        );
        for i in 0..t {
            let x = &mut base[i * d..(i + 1) * d];
            let ids = &o.tok_ids[i];
            let (a, b) = (
                self.row(&self.token_type, ids[0]),
                self.row(&self.vocab, ids[1]),
            );
            for k in 0..d {
                x[k] += a[k] + b[k];
            }
        }
        let n_seats = o
            .tok_ids
            .iter()
            .take_while(|id| id[0] == obs::T_SEAT)
            .count();
        if !o.deck_ids.is_empty() && t > 0 {
            let dk = o.deck_ids.len();
            let deck_proj = ensure(&mut ws.deck_proj, dk * d, 0.0);
            self.tok_f.0.apply_batch(
                Some(&self.tok_f.1),
                o.deck_f.as_flattened(),
                dk,
                deck_proj,
                &mut ws.xt,
            );
            let s_eff = n_seats.max(1);
            let pooled = zeroed(&mut ws.pooled, s_eff * d, 0.0);
            let total_w = zeroed(&mut ws.total_w, s_eff, 0.0);
            let counts = if self.deck_mech.is_some() {
                zeroed(&mut ws.counts, s_eff * 2 * MECH_DIM, 0.0)
            } else {
                &mut []
            };
            let table = mech::vocab_mech();
            for (di, (ids, f)) in o.deck_ids.iter().zip(&o.deck_f).enumerate() {
                let s = (ids[2].max(0) as usize).min(s_eff - 1);
                let w = if self.deck_mech.is_some() {
                    (f[obs::F_BLOOD] * 10.0).max(0.0)
                } else {
                    1.0
                };
                total_w[s] += w;
                let dp = &deck_proj[di * d..(di + 1) * d];
                let (a, b) = (
                    self.row(&self.token_type, ids[0]),
                    self.row(&self.vocab, ids[1]),
                );
                let dst = &mut pooled[s * d..(s + 1) * d];
                for k in 0..d {
                    dst[k] += w * (dp[k] + a[k] + b[k]);
                }
                if self.deck_mech.is_some() {
                    if let Some(m) = table.get(ids[1].max(0) as usize) {
                        let wl = w * m[MECH_IS_LIBRARY] / 10.0;
                        let wc = w * m[MECH_IS_CRYPT] / 4.0;
                        let cdst = &mut counts[s * 2 * MECH_DIM..(s + 1) * 2 * MECH_DIM];
                        for j in 0..MECH_DIM {
                            cdst[j] += wl * m[j];
                            cdst[MECH_DIM + j] += wc * m[j];
                        }
                    }
                }
            }
            for s in 0..s_eff {
                if total_w[s] <= 0.0 {
                    continue;
                }
                let denom = total_w[s].max(1.0);
                let psrc = &pooled[s * d..(s + 1) * d];
                let bdst = &mut base[s * d..(s + 1) * d];
                for k in 0..d {
                    bdst[k] += psrc[k] / denom;
                }
                if let Some(dm) = &self.deck_mech {
                    linear(
                        dm,
                        None,
                        &counts[s * 2 * MECH_DIM..(s + 1) * 2 * MECH_DIM],
                        tmp,
                    );
                    for k in 0..d {
                        bdst[k] += tmp[k];
                    }
                }
            }
        }
        if t > 0 && n_seats > 0 {
            if !o.ash_ids.is_empty() {
                let apool = zeroed(&mut ws.apool, n_seats * d, 0.0);
                let aw = zeroed(&mut ws.aw, n_seats, 0.0);
                for &[rel_s, vid, copies] in &o.ash_ids {
                    let s = rel_s.max(0) as usize;
                    if s >= n_seats || copies <= 0 {
                        continue;
                    }
                    let w = copies as f32;
                    aw[s] += w;
                    let emb = self.row(&self.vocab, vid);
                    let dst = &mut apool[s * d..(s + 1) * d];
                    for k in 0..d {
                        dst[k] += w * emb[k];
                    }
                }
                for s in 0..n_seats {
                    if aw[s] > 0.0 {
                        let denom = aw[s].max(1.0);
                        let src = &apool[s * d..(s + 1) * d];
                        let dst = &mut base[s * d..(s + 1) * d];
                        for k in 0..d {
                            dst[k] += src[k] / denom;
                        }
                    }
                }
            }
            if let Some(w) = &self.seat_ctx {
                for (s, sc) in o.seat_ctx.iter().enumerate().take(n_seats) {
                    linear(w, None, sc, tmp);
                    let dst = &mut base[s * d..(s + 1) * d];
                    for k in 0..d {
                        dst[k] += tmp[k];
                    }
                }
            }
            if let Some(w) = &self.obs_mech {
                for (s, om) in o.obs_mech.iter().enumerate().take(n_seats) {
                    linear(w, None, om, tmp);
                    let dst = &mut base[s * d..(s + 1) * d];
                    for k in 0..d {
                        dst[k] += tmp[k];
                    }
                }
            }
        }
        let x = ensure(&mut ws.x, t * d, 0.0);
        x.copy_from_slice(base);
        for i in 0..t {
            let p0 = o.tok_ids[i][2].clamp(0, t as i32) as usize;
            let p1 = o.tok_ids[i][3].clamp(0, t as i32) as usize;
            if p0 > 0 {
                linear(&self.tok_ptr_a, None, &base[(p0 - 1) * d..p0 * d], out);
                for j in 0..d {
                    x[i * d + j] += out[j];
                }
            }
            if p1 > 0 {
                linear(&self.tok_ptr_b, None, &base[(p1 - 1) * d..p1 * d], out);
                for j in 0..d {
                    x[i * d + j] += out[j];
                }
            }
        }
        if let Some(w) = &self.host_agg {
            let host_sum = zeroed(&mut ws.host_sum, t * d, 0.0);
            let host_cnt = zeroed(&mut ws.host_cnt, t, 0);
            for i in 0..t {
                if o.tok_ids[i][0] != obs::T_CARD {
                    continue;
                }
                let p0 = o.tok_ids[i][2];
                if p0 > 0 && (p0 as usize) <= t {
                    let m = (p0 - 1) as usize;
                    host_cnt[m] += 1;
                    let src = &base[i * d..(i + 1) * d];
                    let dst = &mut host_sum[m * d..(m + 1) * d];
                    for k in 0..d {
                        dst[k] += src[k];
                    }
                }
            }
            for m in 0..t {
                let c = host_cnt[m];
                if c == 0 {
                    continue;
                }
                let inv = 1.0 / c as f32;
                let src = &host_sum[m * d..(m + 1) * d];
                for k in 0..d {
                    tmp[k] = src[k] * inv;
                }
                linear(w, None, tmp, out);
                let dst = &mut x[m * d..(m + 1) * d];
                for k in 0..d {
                    dst[k] += out[k];
                }
            }
        }

        // The trunk: pre-norm self-attention and feed-forward.
        let (h, hd) = (self.heads, d / self.heads);
        let scale = 1.0 / (hd as f32).sqrt();
        let x_norm = ensure(&mut ws.x_norm, t * d, 0.0);
        let qkv = ensure(&mut ws.qkv, t * 3 * d, 0.0);
        let att = ensure(&mut ws.att, t, 0.0);
        let mix_all = ensure(&mut ws.mix_all, t * d, 0.0);
        let ff = ensure(&mut ws.ff, t * 4 * d, 0.0);
        let delta = ensure(&mut ws.delta, t * d, 0.0);
        for layer in &self.layers {
            for i in 0..t {
                layer_norm(
                    &layer.norm1,
                    &x[i * d..(i + 1) * d],
                    &mut x_norm[i * d..(i + 1) * d],
                );
            }
            layer
                .in_proj
                .0
                .apply_batch(Some(&layer.in_proj.1), x_norm, t, qkv, &mut ws.xt);
            mix_all.fill(0.0);
            for i in 0..t {
                let mix = &mut mix_all[i * d..(i + 1) * d];
                for a in 0..h {
                    let q = &qkv[i * 3 * d + a * hd..i * 3 * d + (a + 1) * hd];
                    let mut max = f32::MIN;
                    for j in 0..t {
                        let k = &qkv[j * 3 * d + d + a * hd..j * 3 * d + d + (a + 1) * hd];
                        att[j] = dot(q, k) * scale;
                        max = max.max(att[j]);
                    }
                    let mut sum = 0f32;
                    for v in att.iter_mut() {
                        *v = (*v - max).exp();
                        sum += *v;
                    }
                    let inv_sum = 1.0 / sum;
                    for j in 0..t {
                        let v = &qkv[j * 3 * d + 2 * d + a * hd..j * 3 * d + 2 * d + (a + 1) * hd];
                        let w = att[j] * inv_sum;
                        for c in 0..hd {
                            mix[a * hd + c] += w * v[c];
                        }
                    }
                }
            }
            layer
                .out_proj
                .0
                .apply_batch(Some(&layer.out_proj.1), mix_all, t, delta, &mut ws.xt);
            for (v, dv) in x.iter_mut().zip(delta.iter()) {
                *v += *dv;
            }
            for i in 0..t {
                layer_norm(
                    &layer.norm2,
                    &x[i * d..(i + 1) * d],
                    &mut x_norm[i * d..(i + 1) * d],
                );
            }
            layer
                .linear1
                .0
                .apply_batch(Some(&layer.linear1.1), x_norm, t, ff, &mut ws.xt);
            ff.iter_mut().for_each(|v| *v = v.max(0.0));
            layer
                .linear2
                .0
                .apply_batch(Some(&layer.linear2.1), ff, t, delta, &mut ws.xt);
            for (v, dv) in x.iter_mut().zip(delta.iter()) {
                *v += *dv;
            }
        }
        let mean = zeroed(&mut ws.mean, d, 0.0);
        let mut seat_count = 0.0f32;
        for i in 0..t {
            layer_norm(&self.norm, &x[i * d..(i + 1) * d], tmp);
            x[i * d..(i + 1) * d].copy_from_slice(tmp);
            if o.tok_ids[i][0] == obs::T_SEAT {
                seat_count += 1.0;
                for j in 0..d {
                    mean[j] += tmp[j];
                }
            }
        }
        let denom = seat_count.max(1.0);
        for v in mean.iter_mut() {
            *v /= denom;
        }
        let ctx = ensure(&mut ws.ctx, d, 0.0);
        ctx.copy_from_slice(&x[(t - 1) * d..t * d]);
    }

    /// Public distributional value `(v0, p_gw0, evp0)` reusing caller scratch
    /// `ws`, skipping option scoring.
    pub fn public_value_detail_with(&self, o: &Obs, ws: &mut Workspace) -> Option<(f32, f32, f32)> {
        let pv = self.public_value.as_ref()?;
        let n_seats = o
            .tok_ids
            .iter()
            .take_while(|id| id[0] == obs::T_SEAT)
            .count();
        if n_seats == 0 || o.tok_ids.is_empty() {
            return None;
        }
        let d = self.d;
        self.encode_tokens(o, ws);
        let seat_ret = ensure(&mut ws.seat_ret, n_seats * 12, 0.0);
        pv.seat_return.0.apply_batch(
            Some(&pv.seat_return.1),
            &ws.x[..n_seats * d],
            n_seats,
            seat_ret,
            &mut ws.xt,
        );
        let glob = ensure(&mut ws.glob, 2 * d, 0.0);
        glob[..d].copy_from_slice(&ws.ctx[..d]);
        glob[d..].copy_from_slice(&ws.mean[..d]);
        let mut draw = [0f32; 1];
        linear(&pv.seat_draw.0, Some(&pv.seat_draw.1), glob, &mut draw);

        let mut gw_max = draw[0];
        for s in 0..n_seats {
            gw_max = gw_max.max(seat_ret[s * 12]);
        }
        let mut gw_sum = (draw[0] - gw_max).exp();
        let mut gw0 = 0.0f32;
        for s in 0..n_seats {
            let e = (seat_ret[s * 12] - gw_max).exp();
            if s == 0 {
                gw0 = e;
            }
            gw_sum += e;
        }
        let p_gw0 = gw0 / gw_sum;

        let vp = &seat_ret[1..12];
        let vp_max = vp.iter().copied().fold(f32::MIN, f32::max);
        let mut vp_sum = 0.0f32;
        let mut evp0 = 0.0f32;
        for (k, &logit) in vp.iter().enumerate() {
            let e = (logit - vp_max).exp();
            vp_sum += e;
            evp0 += e * (k as f32 * 0.5);
        }
        evp0 /= vp_sum;
        let v0 = (evp0 + 5.0 * p_gw0) / 5.0;
        Some((v0, p_gw0, evp0))
    }

    /// Public distributional value `(v0, p_gw0, evp0)` from exported
    /// `seat_return_head` + `seat_draw_head` (`v0 = (evp0 + 5 * p_gw0) / 5`),
    /// skipping option scoring.
    pub fn public_value_detail(&self, o: &Obs) -> Option<(f32, f32, f32)> {
        THREAD_WS.with(|cell| self.public_value_detail_with(o, &mut cell.borrow_mut()))
    }

    /// Public expected return `(evp0 + 5 * p_gw0) / 5` from the exported
    /// distributional head, or `None` if this `.zvp` lacks it.
    pub fn public_value(&self, o: &Obs) -> Option<f32> {
        self.public_value_detail(o).map(|(v, _, _)| v)
    }

    /// Forward pass writing option logits into `ws` and returning
    /// `(logits, value)` with zero per-decision heap allocations once warmed.
    pub fn forward_into<'a>(&self, o: &Obs, ws: &'a mut Workspace) -> (&'a [f32], f32) {
        let d = self.d;
        let t = o.tok_ids.len();
        self.encode_tokens(o, ws);

        let n_opts = o.opt_ids.len();
        let opt = ensure(&mut ws.opt, n_opts * d, 0.0);
        self.opt_f.0.apply_batch(
            Some(&self.opt_f.1),
            o.opt_f.as_flattened(),
            n_opts,
            opt,
            &mut ws.xt,
        );
        let x = &ws.x[..t * d];
        let out = ensure(&mut ws.out, d, 0.0);
        for (oi, ids) in o.opt_ids.iter().enumerate() {
            let dst = &mut opt[oi * d..(oi + 1) * d];
            let a = self.row(&self.opt_kind, ids[0]);
            if ids[5] > 0 {
                if let (Some(vr), Some(mp)) = (&self.vocab_raw, &self.mode_proj) {
                    let b = self.row(vr, ids[1]);
                    let m = self.row(mp, ids[5]);
                    for j in 0..d {
                        dst[j] += a[j] + b[j] + m[j];
                    }
                } else {
                    let b = self.row(&self.vocab, ids[1]);
                    for j in 0..d {
                        dst[j] += a[j] + b[j];
                    }
                }
            } else {
                let b = self.row(&self.vocab, ids[1]);
                for j in 0..d {
                    dst[j] += a[j] + b[j];
                }
            }
            for (k, w) in self.opt_ptr.iter().enumerate() {
                let ptr = ids[2 + k].clamp(0, t as i32) as usize;
                if ptr > 0 {
                    linear(w, None, &x[(ptr - 1) * d..ptr * d], out);
                    for j in 0..d {
                        dst[j] += out[j];
                    }
                }
            }
        }

        let ctx = &ws.ctx[..d];
        let pairs = ensure(&mut ws.pairs, n_opts * 2 * d, 0.0);
        if let Some(oa) = &self.opt_attn {
            if let Some(oc) = &oa.opt_ctx {
                linear(oc, None, ctx, out);
                for oi in 0..n_opts {
                    let dst = &mut opt[oi * d..(oi + 1) * d];
                    for j in 0..d {
                        dst[j] += out[j];
                    }
                }
            }
            let kv = ensure(&mut ws.kv, t * 2 * d, 0.0);
            oa.kv.apply_batch(None, x, t, kv, &mut ws.xt);
            let opt_normed = ensure(&mut ws.opt_normed, n_opts * d, 0.0);
            for oi in 0..n_opts {
                layer_norm(
                    &oa.norm,
                    &opt[oi * d..(oi + 1) * d],
                    &mut opt_normed[oi * d..(oi + 1) * d],
                );
            }
            let opt_q_all = ensure(&mut ws.opt_q_all, n_opts * d, 0.0);
            oa.q.apply_batch(None, opt_normed, n_opts, opt_q_all, &mut ws.xt);
            let (h, hd) = (self.heads, d / self.heads);
            let scale = 1.0 / (hd as f32).sqrt();
            let att = ensure(&mut ws.att, t, 0.0);
            let mix_all = zeroed(&mut ws.opt_mix, n_opts * d, 0.0);
            for oi in 0..n_opts {
                let opt_q = &opt_q_all[oi * d..(oi + 1) * d];
                let mix = &mut mix_all[oi * d..(oi + 1) * d];
                for a in 0..h {
                    let q = &opt_q[a * hd..(a + 1) * hd];
                    let mut max = f32::MIN;
                    for j in 0..t {
                        let k = &kv[j * 2 * d + a * hd..j * 2 * d + (a + 1) * hd];
                        att[j] = dot(q, k) * scale;
                        max = max.max(att[j]);
                    }
                    let mut sum = 0f32;
                    for v in att.iter_mut() {
                        *v = (*v - max).exp();
                        sum += *v;
                    }
                    let inv_sum = 1.0 / sum;
                    for j in 0..t {
                        let v = &kv[j * 2 * d + d + a * hd..j * 2 * d + d + (a + 1) * hd];
                        let w = att[j] * inv_sum;
                        for c in 0..hd {
                            mix[a * hd + c] += w * v[c];
                        }
                    }
                }
            }
            let delta = ensure(&mut ws.opt_delta, n_opts * d, 0.0);
            oa.out.apply_batch(None, mix_all, n_opts, delta, &mut ws.xt);
            for (v, dv) in opt.iter_mut().zip(delta.iter()) {
                *v += *dv;
            }
            let any_combat = if oa.combat_gate {
                ws.combat_mask.clear();
                let mut any = false;
                for oi in 0..n_opts {
                    let kind = o.opt_ids[oi][0];
                    let target = o.opt_ids[oi][4];
                    let keep = kind == obs::K_DECLARE_BLOCK
                        || (kind == obs::K_TAKE_ACTION
                            && target > 0
                            && o.opt_f[oi][obs::O_RED_LIST] > 0.5)
                        || ((kind == obs::K_PLAY || kind == obs::K_USE_ABILITY)
                            && target > 0
                            && if self.mode_proj.is_some() {
                                let mid = o.opt_ids[oi][5] as usize;
                                mech::mode_mech().get(mid).is_some_and(|m| {
                                    m[mech::M_RUSH_COMBAT] > 0.5
                                        && m[mech::M_W_ACTION_DECLARE] > 0.5
                                })
                            } else {
                                false
                            });
                    any |= keep;
                    ws.combat_mask.push(keep);
                }
                any
            } else {
                true
            };
            if any_combat {
                for oi in 0..n_opts {
                    pairs[oi * 2 * d..oi * 2 * d + d].copy_from_slice(&opt[oi * d..(oi + 1) * d]);
                    pairs[oi * 2 * d + d..(oi + 1) * 2 * d].copy_from_slice(ctx);
                }
                let c_hid = ensure(&mut ws.c_hid, n_opts * d, 0.0);
                oa.combat_hidden.0.apply_batch(
                    Some(&oa.combat_hidden.1),
                    pairs,
                    n_opts,
                    c_hid,
                    &mut ws.xt,
                );
                c_hid.iter_mut().for_each(|v| *v = gelu(*v));
                let c_raw = ensure(&mut ws.c_raw, n_opts * 4, 0.0);
                oa.combat_out.0.apply_batch(
                    Some(&oa.combat_out.1),
                    c_hid,
                    n_opts,
                    c_raw,
                    &mut ws.xt,
                );
                for chunk in c_raw.as_chunks_mut::<4>().0 {
                    chunk[0] = sigmoid(chunk[0]);
                    chunk[1] = sigmoid(chunk[1]);
                }
                oa.combat_in
                    .apply_batch(None, c_raw, n_opts, delta, &mut ws.xt);
                if oa.combat_gate {
                    for (oi, &keep) in ws.combat_mask.iter().enumerate() {
                        if keep {
                            for j in 0..d {
                                opt[oi * d + j] += delta[oi * d + j];
                            }
                        }
                    }
                } else {
                    for (v, dv) in opt.iter_mut().zip(delta.iter()) {
                        *v += *dv;
                    }
                }
            }
        }
        for oi in 0..n_opts {
            pairs[oi * 2 * d..oi * 2 * d + d].copy_from_slice(&opt[oi * d..(oi + 1) * d]);
            pairs[oi * 2 * d + d..(oi + 1) * 2 * d].copy_from_slice(ctx);
        }
        let s_hid = ensure(&mut ws.s_hid, n_opts * d, 0.0);
        self.score.hidden.0.apply_batch(
            Some(&self.score.hidden.1),
            pairs,
            n_opts,
            s_hid,
            &mut ws.xt,
        );
        s_hid.iter_mut().for_each(|v| *v = gelu(*v));
        let logits = ensure(&mut ws.logits, n_opts, 0.0);
        for oi in 0..n_opts {
            let mut z = dot(&self.score.out.0, &s_hid[oi * d..(oi + 1) * d]) + self.score.out.1[0];
            if self.logit_cap > 0.0 {
                z = self.logit_cap * (z / self.logit_cap).tanh();
            }
            logits[oi] = z;
        }

        let glob = ensure(&mut ws.glob, 2 * d, 0.0);
        glob[..d].copy_from_slice(ctx);
        glob[d..].copy_from_slice(&ws.mean[..d]);
        let val = self.value.apply_with(glob, &mut ws.v_hid, &mut ws.xt);
        (&ws.logits[..n_opts], val)
    }

    /// The options' logits and the value of one observation, reusing `ws`.
    pub fn forward_with(&self, o: &Obs, ws: &mut Workspace) -> (Vec<f32>, f32) {
        let (logits, val) = self.forward_into(o, ws);
        (logits.to_vec(), val)
    }

    /// Run `forward_into` using the thread-local `Workspace` and pass borrowed
    /// `(logits, value)` to `f`. Trap: `f` must not re-enter `Net::forward` or
    /// `Net::public_value*` on the same thread (`THREAD_WS` is borrowed mut).
    pub(crate) fn with_forward<R>(&self, o: &Obs, f: impl FnOnce(&[f32], f32) -> R) -> R {
        THREAD_WS.with(|cell| {
            let mut ws = cell.borrow_mut();
            let (logits, val) = self.forward_into(o, &mut ws);
            f(logits, val)
        })
    }

    /// The options' logits and the value of one observation (reuses a
    /// thread-local `Workspace`).
    pub fn forward(&self, o: &Obs) -> (Vec<f32>, f32) {
        self.with_forward(o, |logits, val| (logits.to_vec(), val))
    }
}
