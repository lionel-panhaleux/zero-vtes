//! Shared NumPy batch packing and reusable `PyNet` policy inference wrapper.

use numpy::{PyArray1, PyArrayMethods};
use pyo3::exceptions::PyValueError;
use pyo3::prelude::*;
use pyo3::types::PyDict;
use zvtes_env::context::{SEAT_CTX_LEN, SLOTS};
use zvtes_env::mech::MECH_DIM;
use zvtes_env::obs::{Obs, Version, ASH_IDS, OPT_F, OPT_IDS, TOK_F, TOK_IDS};

/// Token rows of each observation (`rows`: ids and features), padded to
/// the longest: `{name}_ids` [B, T, 4] i32, `{name}_f` [B, T, F] f32,
/// `{name}_n` [B].
#[allow(clippy::type_complexity)]
pub(crate) fn padded(
    py: Python<'_>,
    d: &Bound<'_, PyDict>,
    name: &str,
    obs: &[&Obs],
    rows: fn(&Obs) -> (&Vec<[i32; TOK_IDS]>, &Vec<[f32; TOK_F]>),
) -> PyResult<()> {
    let b = obs.len();
    let t = obs.iter().map(|o| rows(o).0.len()).max().unwrap_or(0);
    let mut ids = vec![0i32; b * t * TOK_IDS];
    let mut f = vec![0f32; b * t * TOK_F];
    let mut n = Vec::with_capacity(b);
    for (i, o) in obs.iter().enumerate() {
        let (oi, of) = rows(o);
        for (k, row) in oi.iter().enumerate() {
            let at = (i * t + k) * TOK_IDS;
            ids[at..at + TOK_IDS].copy_from_slice(row);
        }
        for (k, row) in of.iter().enumerate() {
            let at = (i * t + k) * TOK_F;
            f[at..at + TOK_F].copy_from_slice(row);
        }
        n.push(oi.len() as i32);
    }
    d.set_item(
        format!("{name}_ids"),
        PyArray1::from_vec(py, ids).reshape([b, t, TOK_IDS])?,
    )?;
    d.set_item(
        format!("{name}_f"),
        PyArray1::from_vec(py, f).reshape([b, t, TOK_F])?,
    )?;
    d.set_item(format!("{name}_n"), PyArray1::from_vec(py, n))?;
    Ok(())
}

/// Pack `ash_ids` (`[B, A, 3]`, `{prefix}ash_n` `[B]`), `seat_ctx`
/// (`[B, SLOTS, SEAT_CTX_LEN]`), and `obs_mech` (`[B, SLOTS, MECH_DIM]`).
pub(crate) fn pack_seats(
    py: Python<'_>,
    d: &Bound<'_, PyDict>,
    prefix: &str,
    obs: &[&Obs],
) -> PyResult<()> {
    let b = obs.len();
    let a = obs.iter().map(|o| o.ash_ids.len()).max().unwrap_or(0);
    let mut ash_ids = vec![0i32; b * a * ASH_IDS];
    let mut ash_n = Vec::with_capacity(b);
    for (i, o) in obs.iter().enumerate() {
        for (k, row) in o.ash_ids.iter().enumerate() {
            let at = (i * a + k) * ASH_IDS;
            ash_ids[at..at + ASH_IDS].copy_from_slice(row);
        }
        ash_n.push(o.ash_ids.len() as i32);
    }
    d.set_item(
        format!("{prefix}ash_ids"),
        PyArray1::from_vec(py, ash_ids).reshape([b, a, ASH_IDS])?,
    )?;
    d.set_item(format!("{prefix}ash_n"), PyArray1::from_vec(py, ash_n))?;

    let mut sc = vec![0f32; b * SLOTS * SEAT_CTX_LEN];
    let mut om = vec![0f32; b * SLOTS * MECH_DIM];
    for (i, o) in obs.iter().enumerate() {
        for (k, row) in o.seat_ctx.iter().enumerate().take(SLOTS) {
            let at = (i * SLOTS + k) * SEAT_CTX_LEN;
            sc[at..at + SEAT_CTX_LEN].copy_from_slice(row);
        }
        for (k, row) in o.obs_mech.iter().enumerate().take(SLOTS) {
            let at = (i * SLOTS + k) * MECH_DIM;
            om[at..at + MECH_DIM].copy_from_slice(row);
        }
    }
    d.set_item(
        format!("{prefix}seat_ctx"),
        PyArray1::from_vec(py, sc).reshape([b, SLOTS, SEAT_CTX_LEN])?,
    )?;
    d.set_item(
        format!("{prefix}obs_mech"),
        PyArray1::from_vec(py, om).reshape([b, SLOTS, MECH_DIM])?,
    )?;
    Ok(())
}

/// Pack a batch of policy observations (`tok_*`, `opt_*`, `deck_*`, `ash_*`,
/// `seat_ctx`, `obs_mech`) into `d`, shared by `observe` and `observe_teacher`.
pub(crate) fn pack_obs_batch(py: Python<'_>, d: &Bound<'_, PyDict>, obs: &[&Obs]) -> PyResult<()> {
    let b = obs.len();
    let n = obs.iter().map(|o| o.opt_ids.len()).max().unwrap_or(0);
    let mut opt_ids = vec![0i32; b * n * OPT_IDS];
    let mut opt_f = vec![0f32; b * n * OPT_F];
    let mut opt_n = Vec::with_capacity(b);
    for (i, o) in obs.iter().enumerate() {
        for (k, row) in o.opt_ids.iter().enumerate() {
            let at = (i * n + k) * OPT_IDS;
            opt_ids[at..at + OPT_IDS].copy_from_slice(row);
        }
        for (k, row) in o.opt_f.iter().enumerate() {
            let at = (i * n + k) * OPT_F;
            opt_f[at..at + OPT_F].copy_from_slice(row);
        }
        opt_n.push(o.opt_ids.len() as i32);
    }
    padded(py, d, "tok", obs, |o| (&o.tok_ids, &o.tok_f))?;
    d.set_item(
        "opt_ids",
        PyArray1::from_vec(py, opt_ids).reshape([b, n, OPT_IDS])?,
    )?;
    d.set_item(
        "opt_f",
        PyArray1::from_vec(py, opt_f).reshape([b, n, OPT_F])?,
    )?;
    d.set_item("opt_n", PyArray1::from_vec(py, opt_n))?;
    padded(py, d, "deck", obs, |o| (&o.deck_ids, &o.deck_f))?;
    pack_seats(py, d, "", obs)?;
    Ok(())
}

#[allow(clippy::too_many_arguments)]
fn obs_from_args(
    tok_ids: Vec<[i32; TOK_IDS]>,
    tok_f: Vec<[f32; TOK_F]>,
    opt_ids: Vec<[i32; OPT_IDS]>,
    opt_f: Vec<[f32; OPT_F]>,
    deck_ids: Vec<[i32; TOK_IDS]>,
    deck_f: Vec<[f32; TOK_F]>,
    ash_ids: Option<Vec<[i32; ASH_IDS]>>,
    seat_ctx: Option<Vec<[f32; SEAT_CTX_LEN]>>,
    obs_mech: Option<Vec<[f32; MECH_DIM]>>,
) -> Obs {
    Obs {
        tok_ids,
        tok_f,
        opt_ids,
        opt_f,
        deck_ids,
        deck_f,
        ash_ids: ash_ids.unwrap_or_default(),
        seat_ctx: seat_ctx.unwrap_or_default(),
        obs_mech: obs_mech.unwrap_or_default(),
    }
}

/// Reusable Rust `.zvp` policy network holding a persistent `Workspace` so
/// repeated CPU forward passes from Python avoid re-loading weights and
/// per-decision scratch allocations.
#[pyclass(module = "zvtes_py")]
pub(crate) struct PyNet {
    net: zvtes_policy::Net,
    ws: zvtes_policy::Workspace,
}

#[pymethods]
impl PyNet {
    #[new]
    fn new(weights: &[u8]) -> PyResult<Self> {
        let net = zvtes_policy::Net::load(weights).map_err(PyValueError::new_err)?;
        Ok(Self {
            net,
            ws: zvtes_policy::Workspace::new(),
        })
    }

    #[getter]
    fn version(&self) -> u8 {
        match self.net.version {
            Version::V7 => 7,
            Version::V8 => 8,
        }
    }

    #[getter]
    fn coalition_politics(&self) -> bool {
        self.net.coalition_politics
    }

    #[getter]
    fn has_public_value(&self) -> bool {
        self.net.has_public_value()
    }

    #[pyo3(signature = (tok_ids, tok_f, opt_ids, opt_f, deck_ids, deck_f, ash_ids=None, seat_ctx=None, obs_mech=None))]
    #[allow(clippy::too_many_arguments)]
    fn forward(
        &mut self,
        tok_ids: Vec<[i32; TOK_IDS]>,
        tok_f: Vec<[f32; TOK_F]>,
        opt_ids: Vec<[i32; OPT_IDS]>,
        opt_f: Vec<[f32; OPT_F]>,
        deck_ids: Vec<[i32; TOK_IDS]>,
        deck_f: Vec<[f32; TOK_F]>,
        ash_ids: Option<Vec<[i32; ASH_IDS]>>,
        seat_ctx: Option<Vec<[f32; SEAT_CTX_LEN]>>,
        obs_mech: Option<Vec<[f32; MECH_DIM]>>,
    ) -> (Vec<f32>, f32) {
        let obs = obs_from_args(
            tok_ids, tok_f, opt_ids, opt_f, deck_ids, deck_f, ash_ids, seat_ctx, obs_mech,
        );
        self.net.forward_with(&obs, &mut self.ws)
    }

    #[pyo3(signature = (tok_ids, tok_f, opt_ids, opt_f, deck_ids, deck_f, ash_ids=None, seat_ctx=None, obs_mech=None))]
    #[allow(clippy::too_many_arguments)]
    fn public_value(
        &mut self,
        tok_ids: Vec<[i32; TOK_IDS]>,
        tok_f: Vec<[f32; TOK_F]>,
        opt_ids: Vec<[i32; OPT_IDS]>,
        opt_f: Vec<[f32; OPT_F]>,
        deck_ids: Vec<[i32; TOK_IDS]>,
        deck_f: Vec<[f32; TOK_F]>,
        ash_ids: Option<Vec<[i32; ASH_IDS]>>,
        seat_ctx: Option<Vec<[f32; SEAT_CTX_LEN]>>,
        obs_mech: Option<Vec<[f32; MECH_DIM]>>,
    ) -> Option<(f32, f32, f32)> {
        let obs = obs_from_args(
            tok_ids, tok_f, opt_ids, opt_f, deck_ids, deck_f, ash_ids, seat_ctx, obs_mech,
        );
        self.net.public_value_detail_with(&obs, &mut self.ws)
    }
}

/// One-shot `.zvp` forward pass on one observation (`PyNet` avoids reloading
/// weights across repeated calls).
#[pyfunction]
#[pyo3(signature = (weights, tok_ids, tok_f, opt_ids, opt_f, deck_ids, deck_f, ash_ids=None, seat_ctx=None, obs_mech=None))]
#[allow(clippy::too_many_arguments)]
pub(crate) fn policy_forward(
    weights: &[u8],
    tok_ids: Vec<[i32; TOK_IDS]>,
    tok_f: Vec<[f32; TOK_F]>,
    opt_ids: Vec<[i32; OPT_IDS]>,
    opt_f: Vec<[f32; OPT_F]>,
    deck_ids: Vec<[i32; TOK_IDS]>,
    deck_f: Vec<[f32; TOK_F]>,
    ash_ids: Option<Vec<[i32; ASH_IDS]>>,
    seat_ctx: Option<Vec<[f32; SEAT_CTX_LEN]>>,
    obs_mech: Option<Vec<[f32; MECH_DIM]>>,
) -> PyResult<(Vec<f32>, f32)> {
    let mut net = PyNet::new(weights)?;
    Ok(net.forward(
        tok_ids, tok_f, opt_ids, opt_f, deck_ids, deck_f, ash_ids, seat_ctx, obs_mech,
    ))
}

/// One-shot `.zvp` public distributional value `(v0, p_gw0, evp0)` or `None`.
#[pyfunction]
#[pyo3(signature = (weights, tok_ids, tok_f, opt_ids, opt_f, deck_ids, deck_f, ash_ids=None, seat_ctx=None, obs_mech=None))]
#[allow(clippy::too_many_arguments)]
pub(crate) fn policy_public_value(
    weights: &[u8],
    tok_ids: Vec<[i32; TOK_IDS]>,
    tok_f: Vec<[f32; TOK_F]>,
    opt_ids: Vec<[i32; OPT_IDS]>,
    opt_f: Vec<[f32; OPT_F]>,
    deck_ids: Vec<[i32; TOK_IDS]>,
    deck_f: Vec<[f32; TOK_F]>,
    ash_ids: Option<Vec<[i32; ASH_IDS]>>,
    seat_ctx: Option<Vec<[f32; SEAT_CTX_LEN]>>,
    obs_mech: Option<Vec<[f32; MECH_DIM]>>,
) -> PyResult<Option<(f32, f32, f32)>> {
    let mut net = PyNet::new(weights)?;
    Ok(net.public_value(
        tok_ids, tok_f, opt_ids, opt_f, deck_ids, deck_f, ash_ids, seat_ctx, obs_mech,
    ))
}
