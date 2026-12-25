//! The trained policy's inference (docs/online-plan.md "The bots"): the forward
//! pass of `train/model.py`'s `Policy`, written by hand for one decision —
//! no padding, no batch — and an [`Agent`] sampling from it. The network is
//! small and fixed in form (embeddings, pre-norm transformer layers with a
//! ReLU feed-forward, GELU heads, pointer-scored options), so this costs no
//! dependency and runs wherever the engine does; the price is keeping it in
//! step with `train/model.py` (`train/tests/test_export.py` compares the
//! two on real observations).
//!
//! Weights come as a `.zvp` file (`python -m train.export`): a text header
//! — `zvp 1`, `d`, `layers`, `heads`, optionally `obs <version>` (the
//! observation it reads, `obs::Version`: 1 when absent, every file written
//! before 2026-10-03), optionally `coalition_politics 1` (`B4`), one `vocab`
//! `<key>` line per vocabulary row, one `tensor <name> <dims…>` line per
//! tensor — a blank line, then the tensors' f32 values, little-endian, in
//! header order. The vocabulary is re-keyed on load (as `remap_vocab` does):
//! a checkpoint trained on an older pool still plays, its unknown cards as
//! zero rows.

use std::collections::HashMap;

pub mod chores;
pub mod profiles;
pub mod search;

use zvtes::agent::Agent;
use zvtes::cards::Stat;
use zvtes::decision::{ActionKind, Choice, DecisionRequest, WindowLabel};
use zvtes::game::Engine;
use zvtes::ids::SeatId;
use zvtes::library::{CardType, LIBRARY};
use zvtes::rng::Rng;
use zvtes_env::context::SEAT_CTX_LEN;
use zvtes_env::habits::{self, Habit};
use zvtes_env::mech::{self, MECH_DIM, MECH_DIM_V5, MECH_IS_CRYPT, MECH_IS_LIBRARY};
use zvtes_env::obs::{self, Obs};
use zvtes_env::politics;

/// Row-major `[rows, cols]` weight matrix packed at load time into contiguous
/// 8-row panels `[ceil(rows / 8), cols, 8]` for cache-tiled outer-product GEMM.
struct Packed {
    data: Vec<[f32; 8]>,
    rows: usize,
    cols: usize,
}

impl Packed {
    fn new(w: &[f32], rows: usize, cols: usize) -> Self {
        let panels = rows.div_ceil(8);
        let mut data = vec![[0f32; 8]; panels * cols];
        for p in 0..panels {
            let r0 = p * 8;
            let r_len = (rows - r0).min(8);
            let dst = &mut data[p * cols..(p + 1) * cols];
            for j in 0..r_len {
                let src = &w[(r0 + j) * cols..(r0 + j + 1) * cols];
                for k in 0..cols {
                    dst[k][j] = src[k];
                }
            }
        }
        Self { data, rows, cols }
    }

    /// Batched `out[t] = W · x[t] (+ b)` (`x`: `[n, cols]`, `out`: `[n, rows]`)
    /// tiled across 4 tokens × 8 output rows with packed 4-token input tiles
    /// for zero-dep SIMD auto-vectorization on both ARM64 and x86-64.
    fn apply_batch(&self, b: Option<&[f32]>, x: &[f32], n: usize, out: &mut [f32]) {
        let (rows, cols) = (self.rows, self.cols);
        if n == 0 || rows == 0 {
            return;
        }
        let panels = rows.div_ceil(8);
        const TB: usize = 32;
        let mut xt = vec![[0f32; 4]; (n.min(TB) / 4) * cols];
        let mut t_blk = 0;
        while t_blk < n {
            let t_end = (t_blk + TB).min(n);
            let n4 = (t_end - t_blk) / 4;
            for g in 0..n4 {
                let t = t_blk + g * 4;
                let x0 = &x[t * cols..(t + 1) * cols];
                let x1 = &x[(t + 1) * cols..(t + 2) * cols];
                let x2 = &x[(t + 2) * cols..(t + 3) * cols];
                let x3 = &x[(t + 3) * cols..(t + 4) * cols];
                let dst = &mut xt[g * cols..(g + 1) * cols];
                for k in 0..cols {
                    dst[k] = [x0[k], x1[k], x2[k], x3[k]];
                }
            }
            let rem_start = t_blk + n4 * 4;
            for p in 0..panels {
                let r0 = p * 8;
                let r_len = (rows - r0).min(8);
                let panel = &self.data[p * cols..(p + 1) * cols];
                let mut bias = [0f32; 8];
                if let Some(b) = b {
                    bias[..r_len].copy_from_slice(&b[r0..r0 + r_len]);
                }
                for g in 0..n4 {
                    let t = t_blk + g * 4;
                    let xg = &xt[g * cols..(g + 1) * cols];
                    let (mut a0, mut a1, mut a2, mut a3) = (bias, bias, bias, bias);
                    for (u, v) in panel.iter().zip(xg) {
                        let (v0, v1, v2, v3) = (v[0], v[1], v[2], v[3]);
                        for j in 0..8 {
                            a0[j] += v0 * u[j];
                            a1[j] += v1 * u[j];
                            a2[j] += v2 * u[j];
                            a3[j] += v3 * u[j];
                        }
                    }
                    out[t * rows + r0..t * rows + r0 + r_len].copy_from_slice(&a0[..r_len]);
                    out[(t + 1) * rows + r0..(t + 1) * rows + r0 + r_len]
                        .copy_from_slice(&a1[..r_len]);
                    out[(t + 2) * rows + r0..(t + 2) * rows + r0 + r_len]
                        .copy_from_slice(&a2[..r_len]);
                    out[(t + 3) * rows + r0..(t + 3) * rows + r0 + r_len]
                        .copy_from_slice(&a3[..r_len]);
                }
                for t in rem_start..t_end {
                    let xrow = &x[t * cols..(t + 1) * cols];
                    let mut a = bias;
                    for (u, &v) in panel.iter().zip(xrow) {
                        for j in 0..8 {
                            a[j] += v * u[j];
                        }
                    }
                    out[t * rows + r0..t * rows + r0 + r_len].copy_from_slice(&a[..r_len]);
                }
            }
            t_blk = t_end;
        }
    }
}

struct Layer {
    norm1: (Vec<f32>, Vec<f32>),
    in_proj: (Packed, Vec<f32>),
    out_proj: (Packed, Vec<f32>),
    norm2: (Vec<f32>, Vec<f32>),
    linear1: (Packed, Vec<f32>),
    linear2: (Packed, Vec<f32>),
}

/// A two-layer head: Linear(2d → d), GELU, Linear(d → 1).
struct Head {
    hidden: (Packed, Vec<f32>),
    out: (Vec<f32>, Vec<f32>),
}

/// `B2` option-to-tokens cross-attention and 4-output combat outcome head
/// (docs/bot-v2.md §2, §7.3).
struct OptAttn {
    opt_ctx: Option<Vec<f32>>,
    norm: (Vec<f32>, Vec<f32>),
    q: Packed,
    kv: Packed,
    out: Packed,
    combat_hidden: (Packed, Vec<f32>),
    combat_out: (Packed, Vec<f32>),
    combat_in: Packed,
    combat_gate: bool,
}

/// `B3` per-seat GRUCell episodic memory and residual output projection
/// (docs/bot-v2.md §2).
struct Gru {
    weight_ih: Vec<f32>,
    bias_ih: Vec<f32>,
    weight_hh: Vec<f32>,
    bias_hh: Vec<f32>,
    out: Vec<f32>,
}

/// `obs >= 6` public distributional value head (`seat_return_head`,
/// `seat_draw_head`), exported optionally in `.zvp` (`docs/bot-v2.md`).
struct PublicValue {
    seat_return: (Packed, Vec<f32>),
    seat_draw: (Vec<f32>, Vec<f32>),
}

pub struct Net {
    /// The encoding the network was trained on.
    pub version: obs::Version,
    /// Whether this checkpoint expects served external logit nudges (`true`
    /// for `obs <= 5` unless header says `nudges 0`; `false` for `obs >= 6`
    /// unless header says `nudges 1`).
    pub nudges: bool,
    d: usize,
    heads: usize,
    zero: Vec<f32>,
    vocab: Vec<f32>,
    /// Unfolded `vocab.weight` kept for `obs=6` `mode_id > 0` option lookups.
    vocab_raw: Option<Vec<f32>>,
    /// Pre-projected `mech_proj(mode_mech)` table (`[mode_mech_len, d]`).
    mode_proj: Option<Vec<f32>>,
    token_type: Vec<f32>,
    tok_f: (Packed, Vec<f32>),
    tok_ptr_a: Vec<f32>,
    tok_ptr_b: Vec<f32>,
    /// Pre-trunk `T_CARD -> host T_MINION` aggregation (`obs >= 8`, [d, d]).
    host_agg: Option<Vec<f32>>,
    layers: Vec<Layer>,
    norm: (Vec<f32>, Vec<f32>),
    opt_kind: Vec<f32>,
    opt_f: (Packed, Vec<f32>),
    opt_ptr: [Vec<f32>; 3],
    score: Head,
    value: Head,
    /// The seats' context into the context token (`ctx`, [d, LEN]); none
    /// in a network trained before it or in `obs >= 6`.
    ctx: Option<Vec<f32>>,
    /// Per-seat context projection onto `T_SEAT[0..N]`
    /// (`obs >= 6`, [d, SEAT_CTX_LEN]).
    seat_ctx: Option<Vec<f32>>,
    /// Per-seat observed mechanics onto `T_SEAT[0..N]`
    /// (`obs >= 6`, [d, MECH_DIM]).
    obs_mech: Option<Vec<f32>>,
    /// Role-bucketed remaining-deck projection (`B1`, [d, 2 * MECH_DIM(_V5)]);
    /// none in pre-B1 networks.
    deck_mech: Option<Vec<f32>>,
    /// Option-to-tokens cross-attention + combat outcome head (`B2`); none in
    /// pre-B2 networks.
    opt_attn: Option<OptAttn>,
    /// Per-seat GRUCell episodic memory (`B3`); none in pre-B3 networks.
    gru: Option<Gru>,
    /// Optional exported public distributional value head (`obs >= 6`).
    public_value: Option<PublicValue>,
    /// Optional soft logit cap `C * tanh(z / C)` (`0.0` = uncapped).
    logit_cap: f32,
    /// Whether `mech_proj.weight` was loaded (`B1`).
    has_mech: bool,
    /// Coalition-aware Pareto politics (`B4`): policy scores Pareto terms
    /// packages instead of deterministic `politics::terms_choice`.
    pub coalition_politics: bool,
}

/// `out = W · x (+ b)`, `W` row-major with `x.len()` columns.
fn linear(w: &[f32], b: Option<&[f32]>, x: &[f32], out: &mut [f32]) {
    let cols = x.len();
    for (r, o) in out.iter_mut().enumerate() {
        *o = dot(&w[r * cols..(r + 1) * cols], x) + b.map_or(0.0, |b| b[r]);
    }
}

/// Eight accumulators: the compiler vectorizes them.
fn dot(a: &[f32], b: &[f32]) -> f32 {
    let mut acc = [0f32; 8];
    let ((ca, ta), (cb, tb)) = (a.as_chunks::<8>(), b.as_chunks::<8>());
    for (x, y) in ca.iter().zip(cb) {
        for k in 0..8 {
            acc[k] += x[k] * y[k];
        }
    }
    let tail: f32 = ta.iter().zip(tb).map(|(x, y)| x * y).sum();
    acc.iter().sum::<f32>() + tail
}

fn layer_norm(p: &(Vec<f32>, Vec<f32>), x: &[f32], out: &mut [f32]) {
    let n = x.len() as f32;
    let mean = x.iter().sum::<f32>() / n;
    let var = x.iter().map(|v| (v - mean) * (v - mean)).sum::<f32>() / n;
    let inv = 1.0 / (var + 1e-5).sqrt();
    for i in 0..x.len() {
        out[i] = (x[i] - mean) * inv * p.0[i] + p.1[i];
    }
}

/// The error function (Abramowitz & Stegun 7.1.26, |error| ≤ 1.5e-7) —
/// `f32` has none, and the heads' GELU is the exact one.
fn erf(x: f32) -> f32 {
    let (sign, x) = (x.signum(), x.abs() as f64);
    let t = 1.0 / (1.0 + 0.3275911 * x);
    let poly = ((((1.061405429 * t - 1.453152027) * t + 1.421413741) * t - 0.284496736) * t
        + 0.254829592)
        * t;
    sign * (1.0 - poly * (-x * x).exp()) as f32
}

fn gelu(x: f32) -> f32 {
    0.5 * x * (1.0 + erf(x * std::f32::consts::FRAC_1_SQRT_2))
}

fn sigmoid(x: f32) -> f32 {
    1.0 / (1.0 + (-x).exp())
}

impl Head {
    fn apply(&self, input: &[f32]) -> f32 {
        let mut hid = vec![0f32; self.hidden.1.len()];
        self.hidden
            .0
            .apply_batch(Some(&self.hidden.1), input, 1, &mut hid);
        hid.iter_mut().for_each(|v| *v = gelu(*v));
        let mut y = [0f32];
        linear(&self.out.0, Some(&self.out.1), &hid, &mut y);
        y[0]
    }
}

impl Net {
    /// A network from a `.zvp` file, its vocabulary re-keyed to the
    /// engine's (`obs::vocab_keys`).
    pub fn load(bytes: &[u8]) -> Result<Net, String> {
        let split = bytes
            .windows(2)
            .position(|w| w == b"\n\n")
            .ok_or("no header")?;
        let header = std::str::from_utf8(&bytes[..split]).map_err(|e| e.to_string())?;
        let mut data = &bytes[split + 2..];
        let mut lines = header.lines();
        if lines.next() != Some("zvp 1") {
            return Err("not a zvp 1 file".into());
        }
        let mut meta: HashMap<&str, usize> = HashMap::new();
        let mut logit_cap: f32 = 0.0;
        let mut keys: Vec<&str> = Vec::new();
        let mut tensors: HashMap<&str, (Vec<usize>, Vec<f32>)> = HashMap::new();
        for line in lines {
            let (kind, rest) = line
                .split_once(' ')
                .ok_or_else(|| format!("bad line: {line}"))?;
            match kind {
                "d" | "layers" | "heads" | "obs" | "coalition_politics" | "nudges"
                | "combat_gate" => {
                    meta.insert(kind, rest.parse().map_err(|_| format!("bad line: {line}"))?);
                }
                "logit_cap" => {
                    logit_cap = rest.parse().map_err(|_| format!("bad line: {line}"))?;
                }
                "vocab" => keys.push(rest),
                "tensor" => {
                    let mut it = rest.split(' ');
                    let name = it.next().ok_or("unnamed tensor")?;
                    let shape: Vec<usize> = it
                        .map(|v| v.parse().map_err(|_| format!("bad line: {line}")))
                        .collect::<Result<_, _>>()?;
                    let n: usize = shape.iter().product();
                    if data.len() < 4 * n {
                        return Err(format!("{name}: truncated"));
                    }
                    let values = data[..4 * n]
                        .as_chunks::<4>()
                        .0
                        .iter()
                        .map(|c| f32::from_le_bytes(*c))
                        .collect();
                    data = &data[4 * n..];
                    tensors.insert(name, (shape, values));
                }
                _ => return Err(format!("bad line: {line}")),
            }
        }
        let get = |k: &str| meta.get(k).copied().ok_or_else(|| format!("no {k}"));
        let (d, n_layers, heads) = (get("d")?, get("layers")?, get("heads")?);
        let coalition_politics = meta.get("coalition_politics").copied().unwrap_or(0) != 0;
        let combat_gate = meta.get("combat_gate").copied().unwrap_or(0) != 0;
        let version = match meta.get("obs").copied().unwrap_or(1) {
            1 => obs::Version::V1,
            2 => obs::Version::V2,
            3 => obs::Version::V3,
            4 => obs::Version::V4,
            5 => obs::Version::V5,
            6 => obs::Version::V6,
            7 => obs::Version::V7,
            8 => obs::Version::V8,
            9 => obs::Version::V9,
            10 => obs::Version::V10,
            v => return Err(format!("unknown obs version {v}")),
        };
        let nudges = meta
            .get("nudges")
            .map_or(version < obs::Version::V6, |&v| v != 0);
        // The seats' context layer, if the network has one: [d, its LEN],
        // features appended since read as zero columns.
        let ctx_saved = tensors.remove("ctx.weight");
        let seat_ctx_saved = tensors.remove("seat_ctx.weight");
        let obs_mech_saved = tensors.remove("obs_mech.weight");
        let opt_ctx_saved = tensors.remove("opt_ctx.weight");
        let mech_saved = tensors.remove("mech_proj.weight");
        let deck_mech_saved = tensors.remove("deck_mech.weight");
        let tok_f_saved = tensors.remove("tok_f.weight");
        let opt_f_saved = tensors.remove("opt_f.weight");
        let has_opt_attn = tensors.contains_key("opt_q.weight");
        let has_gru = tensors.contains_key("gru.weight_ih");
        let has_public_value = tensors.contains_key("seat_return_head.weight")
            && tensors.contains_key("seat_draw_head.weight");
        let has_ptr_a = tensors.contains_key("tok_ptr_a.weight");
        let has_host_agg = tensors.contains_key("host_agg.weight");
        let mut take = |name: &str, shape: &[usize]| -> Result<Vec<f32>, String> {
            let (s, v) = tensors
                .remove(name)
                .ok_or_else(|| format!("no tensor {name}"))?;
            if !shape.is_empty() && s != shape {
                return Err(format!("{name}: shape {s:?}, expected {shape:?}"));
            }
            Ok(v)
        };
        let pad_weight = |name: &str,
                          saved: Option<(Vec<usize>, Vec<f32>)>,
                          rows: usize,
                          max_cols: usize|
         -> Result<Vec<f32>, String> {
            let (s, v) = saved.ok_or_else(|| format!("no tensor {name}"))?;
            if s.len() != 2 || s[0] != rows || s[1] > max_cols {
                return Err(format!(
                    "{name}: shape {s:?}, expected [{rows}, ≤{max_cols}]"
                ));
            }
            if s[1] == max_cols {
                return Ok(v);
            }
            let mut w = vec![0.0; rows * max_cols];
            for r in 0..rows {
                w[r * max_cols..r * max_cols + s[1]].copy_from_slice(&v[r * s[1]..(r + 1) * s[1]]);
            }
            Ok(w)
        };

        let tok_f = (
            Packed::new(
                &pad_weight("tok_f.weight", tok_f_saved, d, obs::TOK_F)?,
                d,
                obs::TOK_F,
            ),
            take("tok_f.bias", &[d])?,
        );
        let opt_f = (
            Packed::new(
                &pad_weight("opt_f.weight", opt_f_saved, d, obs::OPT_F)?,
                d,
                obs::OPT_F,
            ),
            take("opt_f.bias", &[d])?,
        );
        let norm = (take("norm.weight", &[d])?, take("norm.bias", &[d])?);
        let mut layers = Vec::new();
        for l in 0..n_layers {
            let n = |s: &str| format!("trunk.layers.{l}.{s}");
            layers.push(Layer {
                norm1: (
                    take(&n("norm1.weight"), &[d])?,
                    take(&n("norm1.bias"), &[d])?,
                ),
                in_proj: (
                    Packed::new(
                        &take(&n("self_attn.in_proj_weight"), &[3 * d, d])?,
                        3 * d,
                        d,
                    ),
                    take(&n("self_attn.in_proj_bias"), &[3 * d])?,
                ),
                out_proj: (
                    Packed::new(&take(&n("self_attn.out_proj.weight"), &[d, d])?, d, d),
                    take(&n("self_attn.out_proj.bias"), &[d])?,
                ),
                norm2: (
                    take(&n("norm2.weight"), &[d])?,
                    take(&n("norm2.bias"), &[d])?,
                ),
                linear1: (
                    Packed::new(&take(&n("linear1.weight"), &[4 * d, d])?, 4 * d, d),
                    take(&n("linear1.bias"), &[4 * d])?,
                ),
                linear2: (
                    Packed::new(&take(&n("linear2.weight"), &[d, 4 * d])?, d, 4 * d),
                    take(&n("linear2.bias"), &[d])?,
                ),
            });
        }
        let mut head = |name: &str| -> Result<Head, String> {
            Ok(Head {
                hidden: (
                    Packed::new(&take(&format!("{name}.0.weight"), &[d, 2 * d])?, d, 2 * d),
                    take(&format!("{name}.0.bias"), &[d])?,
                ),
                out: (
                    take(&format!("{name}.2.weight"), &[1, d])?,
                    take(&format!("{name}.2.bias"), &[1])?,
                ),
            })
        };
        let (score, value) = (head("score")?, head("value")?);
        let opt_attn = if has_opt_attn {
            let opt_ctx = match opt_ctx_saved {
                Some((s, v)) => {
                    if s != [d, d] {
                        return Err(format!("opt_ctx.weight: shape {s:?}, expected [{d}, {d}]"));
                    }
                    Some(v)
                }
                None => None,
            };
            Some(OptAttn {
                opt_ctx,
                norm: (take("opt_norm.weight", &[d])?, take("opt_norm.bias", &[d])?),
                q: Packed::new(&take("opt_q.weight", &[d, d])?, d, d),
                kv: Packed::new(&take("opt_kv.weight", &[2 * d, d])?, 2 * d, d),
                out: Packed::new(&take("opt_out.weight", &[d, d])?, d, d),
                combat_hidden: (
                    Packed::new(&take("combat_head.0.weight", &[d, 2 * d])?, d, 2 * d),
                    take("combat_head.0.bias", &[d])?,
                ),
                combat_out: (
                    Packed::new(&take("combat_head.2.weight", &[4, d])?, 4, d),
                    take("combat_head.2.bias", &[4])?,
                ),
                combat_in: Packed::new(&take("combat_in.weight", &[d, 4])?, d, 4),
                combat_gate,
            })
        } else {
            None
        };
        let gru = if has_gru {
            Some(Gru {
                weight_ih: take("gru.weight_ih", &[3 * d, d])?,
                bias_ih: take("gru.bias_ih", &[3 * d])?,
                weight_hh: take("gru.weight_hh", &[3 * d, d])?,
                bias_hh: take("gru.bias_hh", &[3 * d])?,
                out: take("gru_out.weight", &[d, d])?,
            })
        } else {
            None
        };
        let public_value = if has_public_value {
            Some(PublicValue {
                seat_return: (
                    Packed::new(&take("seat_return_head.weight", &[12, d])?, 12, d),
                    take("seat_return_head.bias", &[12])?,
                ),
                seat_draw: (
                    take("seat_draw_head.weight", &[1, 2 * d])?,
                    take("seat_draw_head.bias", &[1])?,
                ),
            })
        } else {
            None
        };
        let opt_ptr = [
            take("opt_ptr.0.weight", &[d, d])?,
            take("opt_ptr.1.weight", &[d, d])?,
            take("opt_ptr.2.weight", &[d, d])?,
        ];
        let (tok_ptr_a, tok_ptr_b) = if has_ptr_a {
            (
                take("tok_ptr_a.weight", &[d, d])?,
                take("tok_ptr_b.weight", &[d, d])?,
            )
        } else {
            let tok_ptr = take("tok_ptr.weight", &[d, d])?;
            (tok_ptr.clone(), tok_ptr)
        };
        let host_agg = if has_host_agg {
            Some(take("host_agg.weight", &[d, d])?)
        } else {
            None
        };
        let opt_kind = take("opt_kind.weight", &[])?;

        // Embedding rows follow their key; a key the file lacks is a zero
        // row. Token types are appended over time: missing ones are zero
        // rows too (`row`).
        let saved = take("vocab.weight", &[keys.len(), d])?;
        let at: HashMap<&str, usize> = keys.iter().enumerate().map(|(i, &k)| (k, i)).collect();
        let mut vocab = Vec::new();
        for key in obs::vocab_keys() {
            match at.get(key.as_str()) {
                Some(&i) => vocab.extend_from_slice(&saved[i * d..(i + 1) * d]),
                None => vocab.extend(std::iter::repeat_n(0.0, d)),
            }
        }
        let is_v6 = version >= obs::Version::V6;
        let mdim = if is_v6 { MECH_DIM } else { MECH_DIM_V5 };
        let has_mech = mech_saved.is_some();
        let (vocab_raw, mode_proj) = if let Some((s, v)) = mech_saved {
            if s.len() != 2 || s[0] != d || s[1] > mdim {
                return Err(format!(
                    "mech_proj.weight: shape {s:?}, expected [{d}, ≤{mdim}]"
                ));
            }
            let m = s[1];
            let mut proj = vec![0.0; d];
            if is_v6 {
                let raw = vocab.clone();
                for (i, row) in mech::vocab_mech().iter().enumerate() {
                    linear(&v, None, &row[..m], &mut proj);
                    let dst = &mut vocab[i * d..(i + 1) * d];
                    for (a, b) in dst.iter_mut().zip(&proj) {
                        *a += *b;
                    }
                }
                let modes = mech::mode_mech();
                let mut mproj = vec![0.0; modes.len() * d];
                for (i, row) in modes.iter().enumerate() {
                    linear(&v, None, &row[..m], &mut mproj[i * d..(i + 1) * d]);
                }
                (Some(raw), Some(mproj))
            } else {
                for (i, row) in mech::vocab_mech_v5().iter().enumerate() {
                    linear(&v, None, &row[..m], &mut proj);
                    let dst = &mut vocab[i * d..(i + 1) * d];
                    for (a, b) in dst.iter_mut().zip(&proj) {
                        *a += *b;
                    }
                }
                (None, None)
            }
        } else {
            (None, None)
        };
        let deck_mech = match deck_mech_saved {
            Some((s, v)) => {
                if s.len() != 2 || s[0] != d || s[1] % 2 != 0 || s[1] / 2 > mdim {
                    return Err(format!(
                        "deck_mech.weight: shape {s:?}, expected [{d}, ≤{}]",
                        2 * mdim
                    ));
                }
                let half = s[1] / 2;
                let full = 2 * mdim;
                let mut w = vec![0.0; d * full];
                for r in 0..d {
                    w[r * full..r * full + half].copy_from_slice(&v[r * s[1]..r * s[1] + half]);
                    w[r * full + mdim..r * full + mdim + half]
                        .copy_from_slice(&v[r * s[1] + half..(r + 1) * s[1]]);
                }
                Some(w)
            }
            None => None,
        };
        let token_type = take("token_type.weight", &[])?;
        let ctx = match ctx_saved {
            Some((s, v)) => {
                let len = zvtes_env::context::LEN;
                if s.len() != 2 || s[0] != d || s[1] > len {
                    return Err(format!("ctx.weight: shape {s:?}, expected [{d}, ≤{len}]"));
                }
                let mut w = vec![0.0; d * len];
                for r in 0..d {
                    w[r * len..r * len + s[1]].copy_from_slice(&v[r * s[1]..(r + 1) * s[1]]);
                }
                Some(w)
            }
            None => None,
        };
        let seat_ctx = match seat_ctx_saved {
            Some((s, v)) => {
                if s.len() != 2 || s[0] != d || s[1] > SEAT_CTX_LEN {
                    return Err(format!(
                        "seat_ctx.weight: shape {s:?}, expected [{d}, ≤{SEAT_CTX_LEN}]"
                    ));
                }
                let mut w = vec![0.0; d * SEAT_CTX_LEN];
                for r in 0..d {
                    w[r * SEAT_CTX_LEN..r * SEAT_CTX_LEN + s[1]]
                        .copy_from_slice(&v[r * s[1]..(r + 1) * s[1]]);
                }
                Some(w)
            }
            None => None,
        };
        let obs_mech = match obs_mech_saved {
            Some((s, v)) => {
                if s.len() != 2 || s[0] != d || s[1] > MECH_DIM {
                    return Err(format!(
                        "obs_mech.weight: shape {s:?}, expected [{d}, ≤{MECH_DIM}]"
                    ));
                }
                let mut w = vec![0.0; d * MECH_DIM];
                for r in 0..d {
                    w[r * MECH_DIM..r * MECH_DIM + s[1]]
                        .copy_from_slice(&v[r * s[1]..(r + 1) * s[1]]);
                }
                Some(w)
            }
            None => None,
        };

        Ok(Net {
            version,
            nudges,
            d,
            heads,
            zero: vec![0.0; d],
            vocab,
            vocab_raw,
            mode_proj,
            token_type,
            tok_f,
            tok_ptr_a,
            tok_ptr_b,
            host_agg,
            layers,
            norm,
            opt_kind,
            opt_f,
            opt_ptr,
            score,
            value,
            ctx,
            seat_ctx,
            obs_mech,
            deck_mech,
            opt_attn,
            gru,
            public_value,
            logit_cap,
            has_mech,
            coalition_politics,
        })
    }

    /// Whether this checkpoint includes the exported `obs >= 6` public
    /// distributional value head (`seat_return_head` + `seat_draw_head`).
    pub fn has_public_value(&self) -> bool {
        self.public_value.is_some()
    }

    /// Hidden-state dimension of the per-seat GRU (`B3`), or `0` when absent.
    pub fn gru_dim(&self) -> usize {
        if self.gru.is_some() {
            self.d
        } else {
            0
        }
    }

    /// An embedding row; a zero row past the table (an id the checkpoint
    /// predates).
    fn row<'a>(&'a self, table: &'a [f32], i: i32) -> &'a [f32] {
        let i = i.max(0) as usize;
        table
            .get(i * self.d..(i + 1) * self.d)
            .unwrap_or(&self.zero)
    }

    /// The options' logits and the value of one observation (stateless; zero
    /// GRU state if the network has a `B3` GRU).
    pub fn forward(&self, o: &Obs) -> (Vec<f32>, f32) {
        self.forward_with_state(o, None)
    }

    /// Run the token encoder + transformer trunk + optional GRU, returning
    /// `(x [t * d], ctx [d], mean [d])`. When `hidden` is `Some`, updates the
    /// GRU state in place; otherwise reads `read_hidden` without mutating it.
    fn encode_tokens(
        &self,
        o: &Obs,
        hidden: Option<&mut Vec<f32>>,
        read_hidden: Option<&[f32]>,
    ) -> (Vec<f32>, Vec<f32>, Vec<f32>) {
        let d = self.d;
        let t = o.tok_ids.len();
        let mut tmp = vec![0f32; d];
        let mut out = vec![0f32; d];

        // Tokens: vocabulary + type + features, then the pointed tokens'
        // bases (a card's host, the context's minions).
        let mut base = vec![0f32; t * d];
        self.tok_f
            .0
            .apply_batch(Some(&self.tok_f.1), o.tok_f.as_flattened(), t, &mut base);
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
        // `V3`–`V5`: deck rows pooled into `T_CONTEXT` (`t - 1`).
        // `V6`: deck rows pooled onto `T_SEAT[rel_seat]` (`rel_seat = ids[2]`,
        // `0` for Policy viewer) plus packed `ash_ids`, `seat_ctx`, and
        // `obs_mech` on `T_SEAT[0..N]`.
        let is_v6 = self.version >= obs::Version::V6;
        if !o.deck_ids.is_empty() && t > 0 {
            let dk = o.deck_ids.len();
            let mut deck_proj = vec![0f32; dk * d];
            self.tok_f.0.apply_batch(
                Some(&self.tok_f.1),
                o.deck_f.as_flattened(),
                dk,
                &mut deck_proj,
            );
            if is_v6 {
                let n_seats = o
                    .tok_ids
                    .iter()
                    .take_while(|id| id[0] == obs::T_SEAT)
                    .count()
                    .max(1);
                let mut pooled = vec![0f32; n_seats * d];
                let mut total_w = vec![0f32; n_seats];
                let mut counts = if self.deck_mech.is_some() {
                    vec![0f32; n_seats * 2 * MECH_DIM]
                } else {
                    Vec::new()
                };
                let table = mech::vocab_mech();
                for (di, (ids, f)) in o.deck_ids.iter().zip(&o.deck_f).enumerate() {
                    let s = (ids[2].max(0) as usize).min(n_seats - 1);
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
                for s in 0..n_seats {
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
                            &mut tmp,
                        );
                        for k in 0..d {
                            bdst[k] += tmp[k];
                        }
                    }
                }
            } else {
                let mut pooled = vec![0f32; d];
                if let Some(dm) = &self.deck_mech {
                    let table = mech::vocab_mech_v5();
                    let mut counts = vec![0f32; 2 * MECH_DIM_V5];
                    let mut total_w = 0f32;
                    for (di, (ids, f)) in o.deck_ids.iter().zip(&o.deck_f).enumerate() {
                        let w = (f[obs::F_BLOOD] * 10.0).max(0.0);
                        total_w += w;
                        let dp = &deck_proj[di * d..(di + 1) * d];
                        let (a, b) = (
                            self.row(&self.token_type, ids[0]),
                            self.row(&self.vocab, ids[1]),
                        );
                        for k in 0..d {
                            pooled[k] += w * (dp[k] + a[k] + b[k]);
                        }
                        if let Some(m) = table.get(ids[1].max(0) as usize) {
                            let wl = w * m[MECH_IS_LIBRARY] / 10.0;
                            let wc = w * m[MECH_IS_CRYPT] / 4.0;
                            for j in 0..MECH_DIM_V5 {
                                counts[j] += wl * m[j];
                                counts[MECH_DIM_V5 + j] += wc * m[j];
                            }
                        }
                    }
                    let denom = total_w.max(1.0);
                    linear(dm, None, &counts, &mut tmp);
                    for k in 0..d {
                        base[(t - 1) * d + k] += pooled[k] / denom + tmp[k];
                    }
                } else {
                    for (di, ids) in o.deck_ids.iter().enumerate() {
                        let dp = &deck_proj[di * d..(di + 1) * d];
                        let (a, b) = (
                            self.row(&self.token_type, ids[0]),
                            self.row(&self.vocab, ids[1]),
                        );
                        for k in 0..d {
                            pooled[k] += dp[k] + a[k] + b[k];
                        }
                    }
                    let n = dk as f32;
                    for k in 0..d {
                        base[(t - 1) * d + k] += pooled[k] / n;
                    }
                }
            }
        }
        if is_v6 && t > 0 {
            let n_seats = o
                .tok_ids
                .iter()
                .take_while(|id| id[0] == obs::T_SEAT)
                .count();
            if !o.ash_ids.is_empty() && n_seats > 0 {
                let mut apool = vec![0f32; n_seats * d];
                let mut aw = vec![0f32; n_seats];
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
                    linear(w, None, sc, &mut tmp);
                    let dst = &mut base[s * d..(s + 1) * d];
                    for k in 0..d {
                        dst[k] += tmp[k];
                    }
                }
            }
            if let Some(w) = &self.obs_mech {
                for (s, om) in o.obs_mech.iter().enumerate().take(n_seats) {
                    linear(w, None, om, &mut tmp);
                    let dst = &mut base[s * d..(s + 1) * d];
                    for k in 0..d {
                        dst[k] += tmp[k];
                    }
                }
            }
        } else if let Some(w) = &self.ctx {
            // `V1`–`V5`: flat seats' context onto the context token.
            debug_assert_eq!(o.ctx.len(), zvtes_env::context::LEN, "the seats' context");
            if t > 0 {
                linear(w, None, &o.ctx, &mut tmp);
                for k in 0..d {
                    base[(t - 1) * d + k] += tmp[k];
                }
            }
        }
        let mut x = base.clone();
        for i in 0..t {
            let p0 = o.tok_ids[i][2].clamp(0, t as i32) as usize;
            let p1 = o.tok_ids[i][3].clamp(0, t as i32) as usize;
            if p0 > 0 {
                linear(&self.tok_ptr_a, None, &base[(p0 - 1) * d..p0 * d], &mut out);
                for j in 0..d {
                    x[i * d + j] += out[j];
                }
            }
            if p1 > 0 {
                linear(&self.tok_ptr_b, None, &base[(p1 - 1) * d..p1 * d], &mut out);
                for j in 0..d {
                    x[i * d + j] += out[j];
                }
            }
        }
        if let Some(w) = &self.host_agg {
            let mut host_sum = vec![0.0f32; t * d];
            let mut host_cnt = vec![0u32; t];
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
                linear(w, None, &tmp, &mut out);
                let dst = &mut x[m * d..(m + 1) * d];
                for k in 0..d {
                    dst[k] += out[k];
                }
            }
        }

        // The trunk: pre-norm self-attention and feed-forward.
        let (h, hd) = (self.heads, d / self.heads);
        let scale = 1.0 / (hd as f32).sqrt();
        let mut x_norm = vec![0f32; t * d];
        let mut qkv = vec![0f32; t * 3 * d];
        let mut att = vec![0f32; t];
        let mut mix_all = vec![0f32; t * d];
        let mut ff = vec![0f32; t * 4 * d];
        let mut delta = vec![0f32; t * d];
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
                .apply_batch(Some(&layer.in_proj.1), &x_norm, t, &mut qkv);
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
                .apply_batch(Some(&layer.out_proj.1), &mix_all, t, &mut delta);
            for (v, dv) in x.iter_mut().zip(&delta) {
                *v += dv;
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
                .apply_batch(Some(&layer.linear1.1), &x_norm, t, &mut ff);
            ff.iter_mut().for_each(|v| *v = v.max(0.0));
            layer
                .linear2
                .0
                .apply_batch(Some(&layer.linear2.1), &ff, t, &mut delta);
            for (v, dv) in x.iter_mut().zip(&delta) {
                *v += dv;
            }
        }
        let mut mean = vec![0f32; d];
        let mut seat_count = 0.0f32;
        for i in 0..t {
            layer_norm(&self.norm, &x[i * d..(i + 1) * d], &mut tmp);
            x[i * d..(i + 1) * d].copy_from_slice(&tmp);
            if is_v6 {
                if o.tok_ids[i][0] == obs::T_SEAT {
                    seat_count += 1.0;
                    for j in 0..d {
                        mean[j] += tmp[j];
                    }
                }
            } else {
                for j in 0..d {
                    mean[j] += tmp[j] / t as f32;
                }
            }
        }
        if is_v6 {
            let denom = seat_count.max(1.0);
            for v in &mut mean {
                *v /= denom;
            }
        }

        let mut ctx = x[(t - 1) * d..].to_vec();
        if let Some(g) = &self.gru {
            let h_in: &[f32] = match hidden.as_deref().map(Vec::as_slice).or(read_hidden) {
                Some(buf) if buf.len() == d => buf,
                _ => &self.zero,
            };
            let mut gi = vec![0f32; 3 * d];
            let mut gh = vec![0f32; 3 * d];
            linear(&g.weight_ih, Some(&g.bias_ih), &ctx, &mut gi);
            linear(&g.weight_hh, Some(&g.bias_hh), h_in, &mut gh);
            let mut h_new = vec![0f32; d];
            for j in 0..d {
                let r = sigmoid(gi[j] + gh[j]);
                let z = sigmoid(gi[d + j] + gh[d + j]);
                let n = (gi[2 * d + j] + r * gh[2 * d + j]).tanh();
                h_new[j] = (1.0 - z) * n + z * h_in[j];
            }
            linear(&g.out, None, &h_new, &mut tmp);
            for j in 0..d {
                ctx[j] += tmp[j];
            }
            if let Some(h_buf) = hidden {
                *h_buf = h_new;
            }
        }
        (x, ctx, mean)
    }

    /// Public distributional value `(v0, p_gw0, evp0)` from exported
    /// `seat_return_head` + `seat_draw_head` (`v0 = (evp0 + 5 * p_gw0) / 5`),
    /// skipping option scoring and never mutating `hidden`.
    pub fn public_value_detail(&self, o: &Obs, hidden: Option<&[f32]>) -> Option<(f32, f32, f32)> {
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
        let (x, ctx, mean) = self.encode_tokens(o, None, hidden);
        let mut seat_ret = vec![0f32; n_seats * 12];
        pv.seat_return.0.apply_batch(
            Some(&pv.seat_return.1),
            &x[..n_seats * d],
            n_seats,
            &mut seat_ret,
        );
        let mut glob = Vec::with_capacity(2 * d);
        glob.extend_from_slice(&ctx);
        glob.extend_from_slice(&mean);
        let mut draw = [0f32; 1];
        linear(&pv.seat_draw.0, Some(&pv.seat_draw.1), &glob, &mut draw);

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

    /// Public expected return `(evp0 + 5 * p_gw0) / 5` from the exported
    /// distributional head, or `None` if this `.zvp` lacks it.
    pub fn public_value(&self, o: &Obs, hidden: Option<&[f32]>) -> Option<f32> {
        self.public_value_detail(o, hidden).map(|(v, _, _)| v)
    }

    /// The options' logits and the value of one observation, updating the
    /// optional per-seat GRU hidden state `h` in place (`B3`).
    pub fn forward_with_state(&self, o: &Obs, hidden: Option<&mut Vec<f32>>) -> (Vec<f32>, f32) {
        let d = self.d;
        let t = o.tok_ids.len();
        let is_v6 = self.version >= obs::Version::V6;
        let (x, ctx, mean) = self.encode_tokens(o, hidden, None);

        let n_opts = o.opt_ids.len();
        let mut opt = vec![0f32; n_opts * d];
        self.opt_f.0.apply_batch(
            Some(&self.opt_f.1),
            o.opt_f.as_flattened(),
            n_opts,
            &mut opt,
        );
        let mut out = vec![0f32; d];
        for (oi, ids) in o.opt_ids.iter().enumerate() {
            let dst = &mut opt[oi * d..(oi + 1) * d];
            let a = self.row(&self.opt_kind, ids[0]);
            if is_v6 && ids[5] > 0 {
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
                    linear(w, None, &x[(ptr - 1) * d..ptr * d], &mut out);
                    for j in 0..d {
                        dst[j] += out[j];
                    }
                }
            }
        }

        let mut pairs = vec![0f32; n_opts * 2 * d];
        if let Some(oa) = &self.opt_attn {
            if let Some(oc) = &oa.opt_ctx {
                linear(oc, None, &ctx, &mut out);
                for oi in 0..n_opts {
                    let dst = &mut opt[oi * d..(oi + 1) * d];
                    for j in 0..d {
                        dst[j] += out[j];
                    }
                }
            }
            let mut kv = vec![0f32; t * 2 * d];
            oa.kv.apply_batch(None, &x, t, &mut kv);
            let mut opt_normed = vec![0f32; n_opts * d];
            for oi in 0..n_opts {
                layer_norm(
                    &oa.norm,
                    &opt[oi * d..(oi + 1) * d],
                    &mut opt_normed[oi * d..(oi + 1) * d],
                );
            }
            let mut opt_q_all = vec![0f32; n_opts * d];
            oa.q.apply_batch(None, &opt_normed, n_opts, &mut opt_q_all);
            let (h, hd) = (self.heads, d / self.heads);
            let scale = 1.0 / (hd as f32).sqrt();
            let mut att = vec![0f32; t];
            let mut mix_all = vec![0f32; n_opts * d];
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
            let mut delta = vec![0f32; n_opts * d];
            oa.out.apply_batch(None, &mix_all, n_opts, &mut delta);
            for (v, dv) in opt.iter_mut().zip(&delta) {
                *v += dv;
            }
            let combat_mask: Option<Vec<bool>> = oa.combat_gate.then(|| {
                (0..n_opts)
                    .map(|oi| {
                        let kind = o.opt_ids[oi][0];
                        let target = o.opt_ids[oi][4];
                        kind == 23
                            || (kind == 22 && target > 0 && o.opt_f[oi][19] > 0.5)
                            || ((kind == 5 || kind == 6)
                                && target > 0
                                && if self.mode_proj.is_some() {
                                    let mid = o.opt_ids[oi][5] as usize;
                                    mech::mode_mech().get(mid).is_some_and(|m| {
                                        m[mech::M_RUSH_COMBAT] > 0.5
                                            && m[mech::M_W_ACTION_DECLARE] > 0.5
                                    })
                                } else if self.has_mech {
                                    let vid = o.opt_ids[oi][1] as usize;
                                    mech::vocab_mech_v5().get(vid).is_some_and(|m| {
                                        m[mech::M_RUSH_COMBAT_V5] > 0.5
                                            && m[mech::M_W_ACTION_DECLARE_V5] > 0.5
                                    })
                                } else {
                                    false
                                })
                    })
                    .collect()
            });
            if combat_mask.as_ref().is_none_or(|m| m.iter().any(|&b| b)) {
                for oi in 0..n_opts {
                    pairs[oi * 2 * d..oi * 2 * d + d].copy_from_slice(&opt[oi * d..(oi + 1) * d]);
                    pairs[oi * 2 * d + d..(oi + 1) * 2 * d].copy_from_slice(&ctx);
                }
                let mut c_hid = vec![0f32; n_opts * d];
                oa.combat_hidden.0.apply_batch(
                    Some(&oa.combat_hidden.1),
                    &pairs,
                    n_opts,
                    &mut c_hid,
                );
                c_hid.iter_mut().for_each(|v| *v = gelu(*v));
                let mut c_raw = vec![0f32; n_opts * 4];
                oa.combat_out
                    .0
                    .apply_batch(Some(&oa.combat_out.1), &c_hid, n_opts, &mut c_raw);
                for chunk in c_raw.as_chunks_mut::<4>().0 {
                    chunk[0] = sigmoid(chunk[0]);
                    chunk[1] = sigmoid(chunk[1]);
                }
                oa.combat_in.apply_batch(None, &c_raw, n_opts, &mut delta);
                match &combat_mask {
                    None => {
                        for (v, dv) in opt.iter_mut().zip(&delta) {
                            *v += dv;
                        }
                    }
                    Some(mask) => {
                        for (oi, &keep) in mask.iter().enumerate() {
                            if keep {
                                for j in 0..d {
                                    opt[oi * d + j] += delta[oi * d + j];
                                }
                            }
                        }
                    }
                }
            }
        }
        for oi in 0..n_opts {
            pairs[oi * 2 * d..oi * 2 * d + d].copy_from_slice(&opt[oi * d..(oi + 1) * d]);
            pairs[oi * 2 * d + d..(oi + 1) * 2 * d].copy_from_slice(&ctx);
        }
        let mut s_hid = vec![0f32; n_opts * d];
        self.score
            .hidden
            .0
            .apply_batch(Some(&self.score.hidden.1), &pairs, n_opts, &mut s_hid);
        s_hid.iter_mut().for_each(|v| *v = gelu(*v));
        let mut logits = vec![0f32; n_opts];
        for oi in 0..n_opts {
            let mut z = dot(&self.score.out.0, &s_hid[oi * d..(oi + 1) * d]) + self.score.out.1[0];
            if self.logit_cap > 0.0 {
                z = self.logit_cap * (z / self.logit_cap).tanh();
            }
            logits[oi] = z;
        }

        let mut glob = Vec::with_capacity(2 * d);
        glob.extend_from_slice(&ctx);
        glob.extend_from_slice(&mean);
        (logits, self.value.apply(&glob))
    }
}

/// Nudges on the network's logits (owner, 2026-10-05: "a guiding harness
/// like we do for the votes", "until it learns by itself"): added before
/// sampling, inside the distribution training learns from (`opt_bias` in
/// `crates/py`), faded out over a run. Every option stays offered and
/// legal (rules-qa 17.4): a nudge only makes one likelier.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Nudges {
    /// Added to a rescue of one's own vampire (`habits::Habit::Rescue`).
    pub rescue: f32,
    /// Added to passing one's discard phase when a card could be cycled:
    /// the hand kept (the network cycles in 95% of its discard phases, the
    /// owner in 53%).
    pub pass: f32,
    /// Taken off cycling a reaction card in one's discard phase (the
    /// owner keeps them: 31% of the hand, 23% of the cards cycled; the
    /// network cycles them as often as it holds them).
    pub reaction: f32,
    /// Taken off a bleed for nothing (`empty_bleed`; owner, 2026-10-05:
    /// "it bleeds with Aggressive Corpse and that minion has zero bleed …
    /// doing an action with no effect should not be favored").
    pub bleed: f32,
    /// Taken off ending one's influence phase while a crypt draw is still
    /// offered (4 transfers unspent) with 5 pool or more (owner,
    /// 2026-10-05: "it has a tendency to stay idle with all in torpor when
    /// it could draw a crypt card or try to influence one more vampire";
    /// the network ends 69% of its influence phases with none made, pool
    /// 11.7 on average, the owner 25%).
    pub idle: f32,
    /// Added to a crypt draw (4 transfers) with 5 pool or more (owner,
    /// 2026-10-10: "the bot never pays 4 transfers to draw from the
    /// crypt": offered ~40 times a game, never taken — p8 gave it 6e-8 —
    /// the owner 11% of the times it is offered).
    pub draw: f32,
    /// Taken off a transfer onto a vampire that cannot be influenced out
    /// (`stuck_transfer`; owner, 2026-10-10: a Toreador bot's pool spent
    /// on a second copy of its unique vampire — the network makes it in
    /// 35% of the influence decisions offering one, the owner never).
    pub stuck: f32,
    /// Taken off moving a nightmare counter onto one's own minion
    /// (`own_nightmare`; owner, 2026-10-10: "never a good move").
    pub nightmare: f32,
}

impl Nudges {
    pub fn is_zero(&self) -> bool {
        *self == Nudges::default()
    }

    /// Each nudge by name, as a record keeps them (a new field fails to
    /// compile here until it is named).
    pub fn named(&self) -> [(&'static str, f32); 8] {
        let Nudges {
            rescue,
            pass,
            reaction,
            bleed,
            idle,
            draw,
            stuck,
            nightmare,
        } = *self;
        [
            ("rescue", rescue),
            ("pass", pass),
            ("reaction", reaction),
            ("bleed", bleed),
            ("idle", idle),
            ("draw", draw),
            ("stuck", stuck),
            ("nightmare", nightmare),
        ]
    }

    /// The nudge on option `o` of `req`. Reads only the deciding seat's
    /// legal view.
    pub fn bias(&self, e: &Engine, req: &DecisionRequest, o: &Choice) -> f32 {
        let mut b = 0.0;
        if self.rescue != 0.0 && habits::habit(e, req.seat, o) == Some(Habit::Rescue) {
            b += self.rescue;
        }
        if self.bleed != 0.0 && empty_bleed(e, o) {
            b -= self.bleed;
        }
        if self.idle != 0.0 && *o == Choice::Pass && idle_influence(e, req) {
            b -= self.idle;
        }
        if self.draw != 0.0 && *o == Choice::DrawCrypt && idle_influence(e, req) {
            b += self.draw;
        }
        if self.stuck != 0.0 && stuck_transfer(e, req.seat, o) {
            b -= self.stuck;
        }
        if self.nightmare != 0.0 && own_nightmare(e, req.seat, o) == Some(true) {
            b -= self.nightmare;
        }
        if (self.pass != 0.0 || self.reaction != 0.0) && cycling(e, req) {
            let hand = &e.state.seats[req.seat.index()].hand;
            match *o {
                Choice::Pass => b += self.pass,
                Choice::Discard(i)
                    if LIBRARY[hand[i as usize] as usize]
                        .types
                        .contains(&CardType::Reaction) =>
                {
                    b -= self.reaction
                }
                _ => {}
            }
        }
        b
    }
}

/// `o` is a rulebook bleed by a minion that bleeds for 0 before any
/// action modifier: its base bleed (an ally's printed one: Aggressive
/// Corpse) and the cards it bears. An action card's bleed is not one.
pub fn empty_bleed(e: &Engine, o: &Choice) -> bool {
    let st = &e.state;
    matches!(*o, Choice::TakeAction { minion, action: ActionKind::Bleed, .. }
        if st.base_bleed(minion) as i32 + st.bearer_mod(minion, Stat::Bleed, ActionKind::Bleed) <= 0)
}

/// `o` is a transfer onto a copy of a unique vampire `seat` already has
/// in play: it is not offered out while that copy stays (no voluntary
/// self-contest, `zvtes::influence`), the pool on it stuck.
pub fn stuck_transfer(e: &Engine, seat: SeatId, o: &Choice) -> bool {
    let Choice::Transfer { slot } = *o else {
        return false;
    };
    let card = e.state.seats[seat.index()].uncontrolled[slot as usize].card;
    card != zvtes::state::CREATED
        && zvtes::crypt::CRYPT[card as usize].name != "Anarch Convert"
        && e.state.controls_copy(seat, card)
}

/// `o` moves a nightmare counter (Week of Nightmares): onto a minion of
/// `seat`'s? `None` when it moves none.
pub fn own_nightmare(e: &Engine, seat: SeatId, o: &Choice) -> Option<bool> {
    let Choice::UseAbility {
        source: zvtes::cards::AbilitySource::Card(c),
        ability,
        target: zvtes::cards::Target::Minion(t),
        ..
    } = *o
    else {
        return None;
    };
    let def = zvtes::cards::lookup(e.state.cards[c.index()].card)?;
    def.abilities
        .get(ability as usize)?
        .effects
        .iter()
        .any(|f| matches!(f, zvtes::cards::Effect::CounterToTarget(_)))
        .then(|| e.state.minions[t.index()].owner == seat)
}

/// `req` is a seat's influence phase with a crypt draw still offered (4
/// transfers left) and 5 pool or more: passing it leaves them unused.
pub fn idle_influence(e: &Engine, req: &DecisionRequest) -> bool {
    req.window == WindowLabel::InfluenceTransfers
        && e.state.seats[req.seat.index()].pool >= 5
        && req.options.contains(&Choice::DrawCrypt)
}

/// A choice's kind: its `Choice` variant's name, as the missed-opportunity
/// map prints it (`humanset --map`, DESIGN §11.2).
pub fn choice_kind(c: &Choice) -> String {
    let debug = format!("{c:?}");
    debug
        .split(['(', ' ', '{'])
        .next()
        .unwrap_or_default()
        .to_string()
}

/// Choices masked for a network at observation version `v`: withdrawals
/// always, and `FollowPath` for pre-`V5` networks (where it was folded into
/// another kind). `None` when none is offered.
pub fn untrained(req: &DecisionRequest, v: obs::Version) -> Option<Vec<bool>> {
    let mask: Vec<bool> = req
        .options
        .iter()
        .map(|o| match o {
            Choice::WithdrawFromGame => false,
            Choice::FollowPath { .. } => v >= obs::Version::V5,
            _ => true,
        })
        .collect();
    mask.contains(&false).then_some(mask)
}

/// The options a network seat may take in a block window (owner,
/// 2026-10-15: "mask in the bot layer, train and serve"): the engine
/// offers every legal attempt (rules-qa 73.8); a network never makes an
/// unreachable one (`Engine::block_can_reach_known`), and a window of futile
/// attempts only leaves its pass. `None` when no futile attempt is
/// offered. The outermost mask, in training (`crates/py`) and on the server.
pub fn reachable_blocks(e: &Engine, req: &DecisionRequest) -> Option<Vec<bool>> {
    if req.window != WindowLabel::ActionBlock {
        return None;
    }
    let mask: Vec<bool> = req
        .options
        .iter()
        .map(|o| match *o {
            Choice::DeclareBlock { minion } => e.block_can_reach_known(req.seat, minion),
            _ => true,
        })
        .collect();
    mask.contains(&false).then_some(mask)
}

/// Two masks (`None`: no opinion) as one: the options both leave, or the
/// first's alone when they would leave none.
pub fn combine(a: Option<Vec<bool>>, b: Option<Vec<bool>>) -> Option<Vec<bool>> {
    match (a, b) {
        (Some(a), Some(b)) if a.iter().zip(&b).any(|(x, y)| *x && *y) => {
            Some(a.iter().zip(&b).map(|(x, y)| *x && *y).collect())
        }
        (Some(a), _) => Some(a),
        (None, b) => b,
    }
}

/// `req` is a seat's own discard phase with a card to cycle.
pub fn cycling(e: &Engine, req: &DecisionRequest) -> bool {
    req.window == WindowLabel::DiscardPhase
        && e.state.active == req.seat
        && req.options.iter().any(|o| matches!(o, Choice::Discard(_)))
}

/// The options a network seat may take at observation version `v` (None: all):
/// blocks it can reach, the kinds it was trained on, the default politics, and
/// the chores never declined when `chores`.
pub fn mask(
    e: &Engine,
    req: &DecisionRequest,
    chores: bool,
    v: obs::Version,
    coalition_politics: bool,
) -> Option<Vec<bool>> {
    let pol = if coalition_politics {
        politics::coalition_mask(e, req)
    } else {
        politics::mask(e, req)
    };
    combine(
        combine(reachable_blocks(e, req), untrained(req, v)),
        combine(pol, chores.then(|| chores::mask(e, req)).flatten()),
    )
}

/// The policy as a player: samples an option from the network's
/// distribution, as training does (`train/ppo.py` `act`), with the nudges
/// training plays with (`nudges`), sharpened by a temperature under 1
/// (`temperature`: the human-play bot).
#[derive(Clone)]
pub struct NetAgent {
    net: std::sync::Arc<Net>,
    rng: Rng,
    temperature: f32,
    nudges: Nudges,
    chores: bool,
    combat_search: usize,
    search_parallel: bool,
    search_dv: f32,
    /// Per-seat GRU episodic hidden state (`B3`), empty when `net.gru` is none.
    h: Vec<f32>,
}

impl NetAgent {
    pub fn new(net: std::sync::Arc<Net>, seed: u64) -> NetAgent {
        let h = vec![0.0; net.gru_dim()];
        NetAgent {
            net,
            rng: Rng::new(seed),
            temperature: 1.0,
            nudges: Nudges::default(),
            chores: true,
            combat_search: 0,
            search_parallel: true,
            search_dv: 0.0,
            h,
        }
    }

    /// Seed the per-seat GRU hidden state (e.g. for determinized rollouts).
    pub fn with_hidden(mut self, h: Vec<f32>) -> NetAgent {
        if h.len() == self.net.gru_dim() {
            self.h = h;
        }
        self
    }

    /// Determinized combat micro-search rollouts per candidate (`B5`; 0 = off).
    pub fn combat_search(mut self, rollouts: usize) -> NetAgent {
        self.combat_search = rollouts;
        self
    }

    /// Opt-in `B5` leaf scoring scale for exported public value `ΔV`
    /// (`0.0` = flat heuristic; `> 0.0` = `ΔV * scale` when the `.zvp` carries
    /// `seat_return_head` + `seat_draw_head`).
    pub fn search_dv(mut self, scale: f32) -> NetAgent {
        self.search_dv = scale;
        self
    }

    /// Run `combat_search` rollouts across worker threads (default `true`;
    /// disable inside outer multi-threaded evaluation loops).
    pub fn search_parallel(mut self, on: bool) -> NetAgent {
        self.search_parallel = on;
        self
    }

    /// The logits divided by `t` before sampling: 1 samples as training
    /// does, under 1 picks the network's favourites more often (owner,
    /// 2026-10-05: "it has a tendency to play cards for the sake of it" —
    /// a card it rates 30% is played 30% of the time).
    pub fn temperature(mut self, t: f32) -> NetAgent {
        assert!(t > 0.0, "a positive temperature");
        self.temperature = t;
        self
    }

    /// Whether the chores are never declined (`chores`; on by default, as
    /// in training).
    pub fn chores(mut self, on: bool) -> NetAgent {
        self.chores = on;
        self
    }

    /// The nudges added to the logits (before the temperature), as the
    /// training pool's do.
    pub fn nudges(mut self, n: Nudges) -> NetAgent {
        self.nudges = n;
        self
    }
}

impl Agent for NetAgent {
    fn decide(&mut self, engine: &Engine, req: &DecisionRequest) -> usize {
        // Referendum terms and votes by rule (`zvtes_env::politics`).
        let terms = if self.net.coalition_politics {
            politics::coalition_terms_choice(engine, req)
        } else {
            politics::terms_choice(engine, req)
        };
        if let Some(i) = terms {
            return i;
        }
        // Options score independently (each against the context): the
        // masked ones change nothing of the others' logits.
        let mask = mask(
            engine,
            req,
            self.chores,
            self.net.version,
            self.net.coalition_politics,
        );
        if let Some(m) = &mask {
            if let [only] = (0..m.len()).filter(|&i| m[i]).collect::<Vec<_>>()[..] {
                return only;
            }
        }
        let (mut logits, _) = self.net.forward_with_state(
            &obs::encode(engine, req, self.net.version),
            (!self.h.is_empty()).then_some(&mut self.h),
        );
        for (l, o) in logits.iter_mut().zip(&req.options) {
            *l += self.nudges.bias(engine, req, o);
        }
        if self.combat_search > 0 {
            let cfg = search::SearchCfg {
                net: &self.net,
                temperature: self.temperature,
                nudges: self.nudges,
                chores: self.chores,
                rollouts: self.combat_search,
                parallel: self.search_parallel,
                viewer_h: &self.h,
                dv_scale: self.search_dv,
            };
            search::adjust_logits(
                engine,
                req,
                mask.as_deref(),
                &mut logits,
                &cfg,
                &mut self.rng,
            );
        }
        for l in &mut logits {
            *l /= self.temperature;
        }
        let allowed = |i: usize| mask.as_ref().is_none_or(|m| m[i]);
        let max = (0..logits.len())
            .filter(|&i| allowed(i))
            .map(|i| logits[i])
            .fold(f32::MIN, f32::max);
        let weights: Vec<f64> = logits
            .iter()
            .enumerate()
            .map(|(i, &l)| {
                if allowed(i) {
                    ((l - max) as f64).exp()
                } else {
                    0.0
                }
            })
            .collect();
        let total: f64 = weights.iter().sum();
        // A uniform draw in [0, total), from 53 random bits.
        let mut u = ((self.rng.next_u64() >> 11) as f64 / (1u64 << 53) as f64) * total;
        for (i, w) in weights.iter().enumerate() {
            if u < *w {
                return i;
            }
            u -= w;
        }
        (0..weights.len())
            .rev()
            .find(|&i| weights[i] > 0.0)
            .unwrap_or(0)
    }

    fn fork(&self) -> Box<dyn Agent> {
        Box::new(self.clone())
    }
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;
    use zvtes::decks::Deck;
    use zvtes::game::Step;
    use zvtes::ids::MinionId;

    /// A network of zeros (no layer): every option scores alike, so the
    /// agent draws uniformly among those its masks leave.
    pub(crate) fn uniform_net() -> Net {
        let d = 4;
        let shapes: [(&str, &[usize]); 20] = [
            ("tok_f.weight", &[d, obs::TOK_F]),
            ("tok_f.bias", &[d]),
            ("opt_f.weight", &[d, obs::OPT_F]),
            ("opt_f.bias", &[d]),
            ("norm.weight", &[d]),
            ("norm.bias", &[d]),
            ("score.0.weight", &[d, 2 * d]),
            ("score.0.bias", &[d]),
            ("score.2.weight", &[1, d]),
            ("score.2.bias", &[1]),
            ("value.0.weight", &[d, 2 * d]),
            ("value.0.bias", &[d]),
            ("value.2.weight", &[1, d]),
            ("value.2.bias", &[1]),
            ("opt_ptr.0.weight", &[d, d]),
            ("opt_ptr.1.weight", &[d, d]),
            ("opt_ptr.2.weight", &[d, d]),
            ("tok_ptr.weight", &[d, d]),
            ("opt_kind.weight", &[1, d]),
            ("token_type.weight", &[1, d]),
        ];
        let mut header =
            format!("zvp 1\nd {d}\nlayers 0\nheads 1\nobs 1\ntensor vocab.weight 0 {d}\n");
        let mut n = 0;
        for (name, shape) in shapes {
            let dims: Vec<String> = shape.iter().map(|x| x.to_string()).collect();
            header += &format!("tensor {name} {}\n", dims.join(" "));
            n += shape.iter().product::<usize>();
        }
        let mut bytes = header.into_bytes();
        bytes.push(b'\n');
        bytes.resize(bytes.len() + 4 * n, 0);
        Net::load(&bytes).expect("a zero network")
    }

    /// Owner, 2026-10-15 ("mask in the bot layer, train and serve"): on
    /// random games of the E25 engine, which offers futile block attempts,
    /// the network agent never makes one, and a window of futile attempts
    /// only is passed.
    #[test]
    fn the_network_agent_never_attempts_a_futile_block() {
        let net = std::sync::Arc::new(uniform_net());
        let (mut offered, mut only) = (0, 0);
        for seed in 0..12u64 {
            let decks: Vec<Deck> = (0..4)
                .map(|s| Deck::precon(((seed * 3 + s * 5) % 14) as usize))
                .collect();
            let mut e = Engine::with_decks(seed, &decks);
            e.time_limit = 40;
            let mut agents: Vec<NetAgent> = (0..4)
                .map(|s| NetAgent::new(net.clone(), seed * 10 + s))
                .collect();
            while let Step::Decision(req) = e.run() {
                let i = agents[req.seat.index()].decide(&e, &req);
                let futile = |o: &Choice| matches!(*o, Choice::DeclareBlock { minion } if !e.block_can_reach_known(req.seat, minion));
                if req.options.iter().any(futile) {
                    offered += 1;
                    assert!(
                        !futile(&req.options[i]),
                        "seed {seed}: a futile attempt taken"
                    );
                }
                if e.futile_blocks(&req) {
                    only += 1;
                    assert_eq!(
                        req.options[i],
                        Choice::Pass,
                        "seed {seed}: a futile window not passed"
                    );
                }
                e.choose(i);
                if e.decisions > 20_000 {
                    break;
                }
            }
        }
        assert!(offered > 0 && only > 0, "the games met no futile attempt");
    }

    #[test]
    fn reachable_blocks_masks_unplayable_organized_resistance() {
        use zvtes::decision::ActionKind;
        use zvtes::state::{find_card, find_library};
        for baron_present in [false, true] {
            let mut e = Engine::bare(2);
            let a = e.add_minion(
                SeatId(0),
                find_card("Aaradhya, The Callous Tyrant"),
                4,
                false,
            );
            e.add_minion(SeatId(0), find_card("De Sade"), 4, false);
            let b = e.add_minion(SeatId(1), find_card("\"Coach\" Tyrone Soros"), 4, false);
            if baron_present {
                let baron = e.add_minion(SeatId(1), find_card("Benedito, a Lanterna"), 4, false);
                e.state.minions[baron.index()].locked = true;
            }
            e.state.seats[1]
                .hand
                .push(find_library("Organized Resistance"));
            e.state.seats[1].library.push(find_library("Blood Doll"));
            let hunt = Choice::TakeAction {
                minion: a,
                action: ActionKind::Hunt,
                target: None,
            };
            let req = loop {
                let Step::Decision(req) = e.run() else {
                    panic!("ended early");
                };
                if req.window == zvtes::decision::WindowLabel::ActionBlock && req.seat == SeatId(1)
                {
                    break req;
                }
                let pick = req
                    .options
                    .iter()
                    .position(|o| *o == hunt)
                    .or_else(|| req.options.iter().position(|o| *o == Choice::Pass))
                    .unwrap_or(0);
                e.choose(pick);
            };
            let bi = req
                .options
                .iter()
                .position(|o| *o == Choice::DeclareBlock { minion: b })
                .expect("DeclareBlock offered");
            let m = mask(&e, &req, true, obs::Version::V7, true);
            let allowed = m.as_ref().is_none_or(|mk| mk[bi]);
            assert_eq!(allowed, baron_present, "baron={baron_present}");
        }
    }

    #[test]
    fn reachable_blocks_masks_speculative_third_party_stealth_strip() {
        use zvtes::decision::ActionKind;
        use zvtes::state::{find_card, find_library};
        let mut e = Engine::bare(3);
        let a = e.add_minion(
            SeatId(0),
            find_card("Aaradhya, The Callous Tyrant"),
            4,
            false,
        );
        e.add_minion(SeatId(0), find_card("De Sade"), 4, false);
        let b = e.add_minion(SeatId(1), find_card("Larissa Moreira"), 4, false);
        // Third party with ready Ravnos [obf][pre] vampire and hidden card.
        e.add_minion(SeatId(2), find_card("Doc Martina"), 4, false);
        e.state.seats[2].hand.push(find_library("Blood Doll"));
        let hunt = Choice::TakeAction {
            minion: a,
            action: ActionKind::Hunt,
            target: None,
        };
        let req = loop {
            let Step::Decision(req) = e.run() else {
                panic!("ended early");
            };
            if req.window == zvtes::decision::WindowLabel::ActionBlock && req.seat == SeatId(1) {
                break req;
            }
            let pick = req
                .options
                .iter()
                .position(|o| *o == hunt)
                .or_else(|| req.options.iter().position(|o| *o == Choice::Pass))
                .unwrap_or(0);
            e.choose(pick);
        };
        let bi = req
            .options
            .iter()
            .position(|o| *o == Choice::DeclareBlock { minion: b })
            .expect("DeclareBlock offered");
        assert!(e.block_can_reach(SeatId(1), b));
        assert!(!e.block_can_reach_known(SeatId(1), b));
        let m = reachable_blocks(&e, &req).expect("speculative block masked");
        assert!(!m[bi], "speculative third-party hidden-hand block masked");
    }

    /// `rush` names the options entering combat with their target: on
    /// random games of precons with rush cards (Nosferatu, Banu Haqim,
    /// Brujah, Gangrel), each rush declared is followed, before its action
    /// ends, by a combat of the acting minion with the target or a blocker.
    #[test]
    fn a_rush_is_an_action_entering_combat_with_its_target() {
        use zvtes::combat::CombatNote;
        use zvtes::notes::Note;
        let net = std::sync::Arc::new(uniform_net());
        let next = std::sync::atomic::AtomicU64::new(0);
        let threads = std::thread::available_parallelism().map_or(4, |n| n.get());
        let parts: Vec<(u32, u32)> = std::thread::scope(|s| {
            let handles: Vec<_> = (0..threads)
                .map(|_| {
                    let net = net.clone();
                    let next = &next;
                    s.spawn(move || {
                        let (mut rushes, mut with_target) = (0u32, 0u32);
                        loop {
                            let seed = next.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
                            if seed >= 200 {
                                break;
                            }
                            let decks: Vec<Deck> = [3, 7, 8, 9].map(Deck::precon).to_vec();
                            let mut e = Engine::with_decks(seed, &decks);
                            e.time_limit = 40;
                            e.notes = Some(Vec::new());
                            let mut agents: Vec<NetAgent> = (0..4)
                                .map(|s| NetAgent::new(net.clone(), seed * 10 + s))
                                .collect();
                            // Open rush: (turn, acting), target, fought.
                            let mut open: Option<((u32, MinionId), MinionId, Option<MinionId>)> =
                                None;
                            loop {
                                let step = e.run();
                                for n in e.take_notes().unwrap_or_default() {
                                    if let (
                                        Some((k, _, seen)),
                                        Note::Combat(CombatNote::Begins { minions }),
                                    ) = (&mut open, n)
                                    {
                                        if minions.contains(&k.1) {
                                            *seen = minions.into_iter().find(|&m| m != k.1);
                                        }
                                    }
                                }
                                let Step::Decision(req) = step else { break };
                                let key = e.action().map(|a| (e.state.turn, a.acting));
                                // As-played window precedes action
                                // (rules-qa 96.4): not its end.
                                let before_action =
                                    req.window == WindowLabel::CardAsPlayed && key.is_none();
                                if !before_action && open.is_some_and(|(k, _, _)| key != Some(k)) {
                                    let (k, t, seen) = open.take().unwrap();
                                    assert!(
                                        seen.is_some(),
                                        "seed {seed}: the rush of {k:?} on {t:?} fought no one"
                                    );
                                    with_target += (seen == Some(t)) as u32;
                                }
                                let i = agents[req.seat.index()].decide(&e, &req);
                                if let Some(t) = zvtes::profile::rush(&e, req.seat, &req.options[i])
                                {
                                    let actor = match req.options[i] {
                                        Choice::Play { actor, .. }
                                        | Choice::UseAbility { actor, .. } => actor,
                                        Choice::TakeAction { minion, .. } => Some(minion),
                                        _ => None,
                                    };
                                    rushes += 1;
                                    open = Some((
                                        (e.state.turn, actor.expect("an acting minion")),
                                        t,
                                        None,
                                    ));
                                }
                                e.choose(i);
                                if e.decisions > 20_000 {
                                    break;
                                }
                            }
                        }
                        (rushes, with_target)
                    })
                })
                .collect();
            handles.into_iter().map(|h| h.join().unwrap()).collect()
        });
        let rushes: u32 = parts.iter().map(|p| p.0).sum();
        let with_target: u32 = parts.iter().map(|p| p.1).sum();
        assert!(
            rushes >= 20 && with_target > 0,
            "{rushes} rushes, {with_target} on their target"
        );
    }

    #[test]
    fn untrained_unmasks_follow_path_at_v5_only() {
        let req = DecisionRequest::new(
            SeatId(0),
            WindowLabel::InfluenceTransfers,
            vec![
                Choice::Pass,
                Choice::FollowPath {
                    minion: MinionId(0),
                    path: 0,
                },
                Choice::WithdrawFromGame,
            ],
        );
        assert_eq!(
            untrained(&req, obs::Version::V4),
            Some(vec![true, false, false])
        );
        assert_eq!(
            untrained(&req, obs::Version::V5),
            Some(vec![true, true, false])
        );
    }

    #[test]
    fn zvp_coalition_politics_header_round_trips() {
        let base = uniform_net();
        assert!(!base.coalition_politics);
        let d = 4;
        let shapes: [(&str, &[usize]); 20] = [
            ("tok_f.weight", &[d, obs::TOK_F]),
            ("tok_f.bias", &[d]),
            ("opt_f.weight", &[d, obs::OPT_F]),
            ("opt_f.bias", &[d]),
            ("norm.weight", &[d]),
            ("norm.bias", &[d]),
            ("score.0.weight", &[d, 2 * d]),
            ("score.0.bias", &[d]),
            ("score.2.weight", &[1, d]),
            ("score.2.bias", &[1]),
            ("value.0.weight", &[d, 2 * d]),
            ("value.0.bias", &[d]),
            ("value.2.weight", &[1, d]),
            ("value.2.bias", &[1]),
            ("opt_ptr.0.weight", &[d, d]),
            ("opt_ptr.1.weight", &[d, d]),
            ("opt_ptr.2.weight", &[d, d]),
            ("tok_ptr.weight", &[d, d]),
            ("opt_kind.weight", &[1, d]),
            ("token_type.weight", &[1, d]),
        ];
        let mut header = format!(
            "zvp 1\nd {d}\nlayers 0\nheads 1\nobs 5\ncoalition_politics 1\ntensor vocab.weight 0 {d}\n"
        );
        let mut n = 0;
        for (name, shape) in shapes {
            let dims: Vec<String> = shape.iter().map(|x| x.to_string()).collect();
            header += &format!("tensor {name} {}\n", dims.join(" "));
            n += shape.iter().product::<usize>();
        }
        let mut bytes = header.into_bytes();
        bytes.push(b'\n');
        bytes.resize(bytes.len() + 4 * n, 0);
        let loaded = Net::load(&bytes).expect("coalition_politics zvp");
        assert!(loaded.coalition_politics);
        assert_eq!(loaded.version, obs::Version::V5);
    }

    #[test]
    fn net_agent_passes_business_pressure_when_decided_or_one_pool() {
        use zvtes::state::{find_card, find_library};
        let mut e = Engine::bare(4);
        let modius = e.add_minion(SeatId(0), find_card("Modius"), 8, false);
        e.add_minion(SeatId(0), find_card("Aunt Linda"), 4, false);
        e.add_minion(SeatId(1), find_card("Alonso Petrodon"), 10, false);
        e.add_minion(SeatId(2), find_card("Ayse Dhanial"), 4, false);
        e.add_minion(SeatId(3), find_card("Madison"), 6, false);
        let ps = find_library("Political Stranglehold");
        let bp = find_library("Business Pressure");
        e.state.seats[0].hand.extend([ps, bp]);
        e.state.seats[0].library.extend([ps; 7]);
        let mut played_bp = false;
        let pools_before: Vec<i32> = e.state.seats.iter().map(|s| s.pool).collect();
        let net = std::sync::Arc::new(uniform_net());
        let mut agents: Vec<NetAgent> = (0..4)
            .map(|s| NetAgent::new(net.clone(), 42 + s).temperature(0.5))
            .collect();
        loop {
            let req = match e.run() {
                Step::Over(_) => break,
                Step::Decision(r) => r,
            };
            if req.window == WindowLabel::MinionPhase && req.seat == SeatId(0) {
                if let Some(p) = req.options.iter().position(|c| {
                    matches!(c, Choice::Play { card, actor: Some(m), .. }
                        if *m == modius && e.playable_card(SeatId(0), *card) == ps)
                }) {
                    e.choose(p);
                    continue;
                }
                break;
            }
            if req.window == WindowLabel::ReferendumPolling {
                if e.referendum().is_some_and(|r| r.pressure.is_some()) {
                    let pick = agents[req.seat.index()].decide(&e, &req);
                    assert_eq!(
                        req.options[pick],
                        Choice::Pass,
                        "NetAgent must pass on already-passing Business Pressure (seat {:?})",
                        req.seat
                    );
                    e.choose(pick);
                    continue;
                }
                if req.seat == SeatId(0) && !played_bp {
                    if let Some(v) = req
                        .options
                        .iter()
                        .position(|c| matches!(c, Choice::CastVotes { favor: true, .. }))
                    {
                        e.choose(v);
                        continue;
                    }
                    if let Some(p) = req.options.iter().position(|c| {
                        matches!(c, Choice::Play { card, mode: 1, .. }
                            if e.playable_card(SeatId(0), *card) == bp)
                    }) {
                        played_bp = true;
                        e.choose(p);
                        continue;
                    }
                }
            }
            let pass = req
                .options
                .iter()
                .position(|c| *c == Choice::Pass)
                .unwrap_or(0);
            e.choose(pass);
        }
        assert!(played_bp, "reached Business Pressure round");
        assert!(
            e.state.seats.iter().all(|s| !s.ousted),
            "no bot self-ousted"
        );
        // Political Stranglehold grants +3 pool per cap 8+ vampire (Modius,
        // Alonso Petrodon) and zero pool was burned during Business Pressure.
        assert_eq!(e.state.seats[0].pool, pools_before[0] + 3);
        assert_eq!(e.state.seats[1].pool, pools_before[1] + 3);
        assert_eq!(e.state.seats[2].pool, pools_before[2]);
        assert_eq!(e.state.seats[3].pool, pools_before[3]);

        // Also verify NetAgent passes at 1 pool when losing a lethal KRC in
        // Business Pressure (never self-ousts for 0 votes, LSJ 20081105).
        let mut e = Engine::bare(4);
        let modius = e.add_minion(SeatId(0), find_card("Modius"), 8, false);
        e.add_minion(SeatId(0), find_card("Aunt Linda"), 4, false);
        e.add_minion(SeatId(1), find_card("Aunt Linda"), 4, false);
        e.add_minion(SeatId(2), find_card("Ayse Dhanial"), 4, false);
        e.add_minion(SeatId(3), find_card("Madison"), 6, false);
        e.state.seats[1].pool = 1;
        let krc = find_library("Kine Resources Contested");
        e.state.seats[0].hand.extend([krc, bp]);
        e.state.seats[0].library.extend([krc; 7]);
        let mut saw_seat1_pressure = false;
        let mut played_bp = false;
        loop {
            let req = match e.run() {
                Step::Over(_) => break,
                Step::Decision(r) => r,
            };
            if req.window == WindowLabel::MinionPhase && req.seat == SeatId(0) {
                let p = req
                    .options
                    .iter()
                    .position(|c| {
                        matches!(c, Choice::Play { card, actor: Some(m), .. }
                            if *m == modius && e.playable_card(SeatId(0), *card) == krc)
                    })
                    .unwrap();
                e.choose(p);
                continue;
            }
            if req.window == WindowLabel::ReferendumTerms {
                let pick = politics::terms_choice(&e, &req).unwrap_or(0);
                e.choose(pick);
                continue;
            }
            if req.window == WindowLabel::ReferendumPolling {
                if e.referendum().is_some_and(|r| r.pressure.is_some()) {
                    if req.seat == SeatId(1) {
                        let pick = agents[1].decide(&e, &req);
                        assert_eq!(req.options[pick], Choice::Pass);
                        saw_seat1_pressure = true;
                        break;
                    }
                    e.choose(0);
                    continue;
                }
                if req.seat == SeatId(0) && !played_bp {
                    if let Some(v) = req
                        .options
                        .iter()
                        .position(|c| matches!(c, Choice::CastVotes { favor: true, .. }))
                    {
                        e.choose(v);
                        continue;
                    }
                    if let Some(p) = req.options.iter().position(|c| {
                        matches!(c, Choice::Play { card, mode: 1, .. }
                            if e.playable_card(SeatId(0), *card) == bp)
                    }) {
                        played_bp = true;
                        e.choose(p);
                        continue;
                    }
                }
            }
            let pass = req
                .options
                .iter()
                .position(|c| *c == Choice::Pass)
                .unwrap_or(0);
            e.choose(pass);
        }
        assert!(saw_seat1_pressure, "reached Seat 1 at 1 pool in pressure");
    }

    #[test]
    fn linear_batch_matches_scalar_linear() {
        for &(rows, cols, n) in &[(1, 3, 1), (7, 13, 5), (16, 28, 17), (33, 72, 35)] {
            let w: Vec<f32> = (0..rows * cols)
                .map(|i| ((i % 29) as f32 - 14.0) * 0.03)
                .collect();
            let b: Vec<f32> = (0..rows).map(|i| (i as f32 - 3.0) * 0.02).collect();
            let x: Vec<f32> = (0..n * cols)
                .map(|i| ((i % 19) as f32 - 9.0) * 0.05)
                .collect();
            let mut got = vec![0.0f32; n * rows];
            let mut want = vec![0.0f32; n * rows];
            let packed = Packed::new(&w, rows, cols);
            packed.apply_batch(Some(&b), &x, n, &mut got);
            for t in 0..n {
                linear(
                    &w,
                    Some(&b),
                    &x[t * cols..(t + 1) * cols],
                    &mut want[t * rows..(t + 1) * rows],
                );
            }
            for (g, w) in got.iter().zip(&want) {
                assert!(
                    (g - w).abs() < 1e-5,
                    "({rows},{cols},{n}): linear_batch={g} vs linear={w}"
                );
            }
        }
    }
}
