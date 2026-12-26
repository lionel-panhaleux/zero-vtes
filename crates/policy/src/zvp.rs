//! `.zvp` binary policy checkpoint loader and vocabulary re-keying.

use std::collections::HashMap;

use zvtes_env::context::SEAT_CTX_LEN;
use zvtes_env::mech::{self, MECH_DIM};
use zvtes_env::obs;

use crate::gemm::{linear, Packed};
use crate::net::{Head, Layer, Net, OptAttn, PublicValue};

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
        let version = match get("obs")? {
            7 => obs::Version::V7,
            8 => obs::Version::V8,
            v => return Err(format!("unsupported obs version {v} (supported: 7, 8)")),
        };
        // `served-p23.zvp` carries `nudges 0`; non-zero nudges are retired.
        if meta.get("nudges").copied().unwrap_or(0) != 0 {
            return Err("non-zero nudges header is retired".into());
        }
        let seat_ctx_saved = tensors.remove("seat_ctx.weight");
        let obs_mech_saved = tensors.remove("obs_mech.weight");
        let opt_ctx_saved = tensors.remove("opt_ctx.weight");
        let mech_saved = tensors.remove("mech_proj.weight");
        let deck_mech_saved = tensors.remove("deck_mech.weight");
        let tok_f_saved = tensors.remove("tok_f.weight");
        let opt_f_saved = tensors.remove("opt_f.weight");
        let has_opt_attn = tensors.contains_key("opt_q.weight");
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
        let (vocab_raw, mode_proj) = if let Some((s, v)) = mech_saved {
            if s.len() != 2 || s[0] != d || s[1] > MECH_DIM {
                return Err(format!(
                    "mech_proj.weight: shape {s:?}, expected [{d}, ≤{MECH_DIM}]"
                ));
            }
            let m = s[1];
            let mut proj = vec![0.0; d];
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
            (None, None)
        };
        let deck_mech = match deck_mech_saved {
            Some((s, v)) => {
                if s.len() != 2 || s[0] != d || s[1] % 2 != 0 || s[1] / 2 > MECH_DIM {
                    return Err(format!(
                        "deck_mech.weight: shape {s:?}, expected [{d}, ≤{}]",
                        2 * MECH_DIM
                    ));
                }
                let half = s[1] / 2;
                let full = 2 * MECH_DIM;
                let mut w = vec![0.0; d * full];
                for r in 0..d {
                    w[r * full..r * full + half].copy_from_slice(&v[r * s[1]..r * s[1] + half]);
                    w[r * full + MECH_DIM..r * full + MECH_DIM + half]
                        .copy_from_slice(&v[r * s[1] + half..(r + 1) * s[1]]);
                }
                Some(w)
            }
            None => None,
        };
        let token_type = take("token_type.weight", &[])?;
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
            seat_ctx,
            obs_mech,
            deck_mech,
            opt_attn,
            public_value,
            logit_cap,
            coalition_politics,
        })
    }
}
