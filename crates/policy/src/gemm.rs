//! Zero-dependency CPU GEMM, norms, and activations for `Net` inference.

/// Row-major `[rows, cols]` weight matrix packed at load time into contiguous
/// 8-row panels `[ceil(rows / 8), cols, 8]` for cache-tiled outer-product GEMM.
pub(crate) struct Packed {
    data: Vec<[f32; 8]>,
    rows: usize,
    cols: usize,
}

impl Packed {
    pub(crate) fn new(w: &[f32], rows: usize, cols: usize) -> Self {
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
    /// tiled across 4 tokens × 8 output rows, reusing caller scratch `xt`.
    pub(crate) fn apply_batch(
        &self,
        b: Option<&[f32]>,
        x: &[f32],
        n: usize,
        out: &mut [f32],
        xt: &mut Vec<[f32; 4]>,
    ) {
        let (rows, cols) = (self.rows, self.cols);
        if n == 0 || rows == 0 {
            return;
        }
        let panels = rows.div_ceil(8);
        const TB: usize = 32;
        let xt_need = (n.min(TB) / 4) * cols;
        if xt.len() < xt_need {
            xt.resize(xt_need, [0f32; 4]);
        }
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

/// `out = W · x (+ b)`, `W` row-major with `x.len()` columns.
pub(crate) fn linear(w: &[f32], b: Option<&[f32]>, x: &[f32], out: &mut [f32]) {
    let cols = x.len();
    for (r, o) in out.iter_mut().enumerate() {
        *o = dot(&w[r * cols..(r + 1) * cols], x) + b.map_or(0.0, |b| b[r]);
    }
}

/// Eight accumulators: the compiler vectorizes them.
pub(crate) fn dot(a: &[f32], b: &[f32]) -> f32 {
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

pub(crate) fn layer_norm(p: &(Vec<f32>, Vec<f32>), x: &[f32], out: &mut [f32]) {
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

pub(crate) fn gelu(x: f32) -> f32 {
    0.5 * x * (1.0 + erf(x * std::f32::consts::FRAC_1_SQRT_2))
}

pub(crate) fn sigmoid(x: f32) -> f32 {
    1.0 / (1.0 + (-x).exp())
}
