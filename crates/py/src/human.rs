//! A game record (the server's, or the corpus's: `data/records`) read
//! back as samples: each
//! decision's encodings for the networks, what was offered and what was
//! chosen, and what happened in between (DESIGN §11.2, human games as
//! data; `train/assess.py` reads them).

use numpy::{PyArray1, PyArrayMethods};
use pyo3::exceptions::PyValueError;
use pyo3::prelude::*;
use pyo3::types::PyDict;
use zvtes::crypt::CRYPT;
use zvtes::decision::{Choice, DecisionRequest, WindowLabel};
use zvtes::game::Engine;
use zvtes::ids::SeatId;
use zvtes::library::LIBRARY;
use zvtes_api::record::GameRecord;
use zvtes_env::context::SEAT_CTX_LEN;
use zvtes_env::habits;
use zvtes_env::mech::MECH_DIM;
use zvtes_env::obs::{
    encode, encode_critic, encode_critic_as, Obs, ASH_IDS, OPT_F, OPT_IDS, TOK_F, TOK_IDS,
};
use zvtes_host::replay::{Read, Replayer, Step};

use crate::{all_decks, version};

/// An observation's arrays into `d` under `prefix`: `tok_ids` [T, TOK_IDS],
/// `tok_f` [T, TOK_F], `deck_ids` [D, TOK_IDS], `deck_f` [D, TOK_F] (`V3`'s
/// deck rows, none before) and, for a policy's, `opt_ids`, `opt_f`.
fn put(py: Python<'_>, d: &Bound<'_, PyDict>, prefix: &str, o: Obs, options: bool) -> PyResult<()> {
    let k = o.deck_ids.len();
    let ids: Vec<i32> = o.deck_ids.into_iter().flatten().collect();
    let f: Vec<f32> = o.deck_f.into_iter().flatten().collect();
    d.set_item(
        format!("{prefix}deck_ids"),
        PyArray1::from_vec(py, ids).reshape([k, TOK_IDS])?,
    )?;
    d.set_item(
        format!("{prefix}deck_f"),
        PyArray1::from_vec(py, f).reshape([k, TOK_F])?,
    )?;
    let t = o.tok_ids.len();
    let ids: Vec<i32> = o.tok_ids.into_iter().flatten().collect();
    let f: Vec<f32> = o.tok_f.into_iter().flatten().collect();
    d.set_item(
        format!("{prefix}tok_ids"),
        PyArray1::from_vec(py, ids).reshape([t, TOK_IDS])?,
    )?;
    d.set_item(
        format!("{prefix}tok_f"),
        PyArray1::from_vec(py, f).reshape([t, TOK_F])?,
    )?;
    let a = o.ash_ids.len();
    let ash_ids: Vec<i32> = o.ash_ids.into_iter().flatten().collect();
    d.set_item(
        format!("{prefix}ash_ids"),
        PyArray1::from_vec(py, ash_ids).reshape([a, ASH_IDS])?,
    )?;
    let s = o.seat_ctx.len();
    let sc: Vec<f32> = o.seat_ctx.into_iter().flatten().collect();
    d.set_item(
        format!("{prefix}seat_ctx"),
        PyArray1::from_vec(py, sc).reshape([s, SEAT_CTX_LEN])?,
    )?;
    let om_n = o.obs_mech.len();
    let om: Vec<f32> = o.obs_mech.into_iter().flatten().collect();
    d.set_item(
        format!("{prefix}obs_mech"),
        PyArray1::from_vec(py, om).reshape([om_n, MECH_DIM])?,
    )?;
    if options {
        let n = o.opt_ids.len();
        let ids: Vec<i32> = o.opt_ids.into_iter().flatten().collect();
        let f: Vec<f32> = o.opt_f.into_iter().flatten().collect();
        d.set_item(
            format!("{prefix}opt_ids"),
            PyArray1::from_vec(py, ids).reshape([n, OPT_IDS])?,
        )?;
        d.set_item(
            format!("{prefix}opt_f"),
            PyArray1::from_vec(py, f).reshape([n, OPT_F])?,
        )?;
    }
    Ok(())
}

/// Read `record` (a game record's JSON: the server's, or the corpus's):
/// one dict per decision, in order — `decision`, `seat`, `turn`,
/// `window` (its id), `options` (told), `cards` (the KRCG id each option
/// names, else None), `chosen` (None for the decision the record ends on),
/// `choice` (its text), `entry` (with `chosen`: the index in the record's
/// `entries` of the decision entry it took), `combat` (with `chosen`: the
/// choice enters a combat, `combat_entry`), `before` (what happened since
/// the previous decision), the deciding seat's policy encoding (`tok_ids`,
/// `tok_f`, `opt_ids`, `opt_f`, `deck_ids`, `deck_f`, `ash_ids`, `seat_ctx`,
/// `obs_mech`), optional `bot_mask` (`zvtes_policy::filter_decision` bool array
/// or None), critic encoding (`critic_*`), both in observation version `obs`,
/// and `position` (`position_names`' features for the deciding seat). The dict
/// `over` (`vps`, `before`) ends a finished game; `stopped` (why) a game whose
/// record stops reading (a rule change since: the decisions up to it, the
/// last unanswered). Also `names` (seats') and `humans` (the seats a human
/// played).
/// When `winner_only` is true, replays silently (no narration, no `OptionView`
/// construction, no critic/position encoding) and emits policy encodings only
/// for non-imputed chosen decisions of the human winner seat, while still
/// running full replay/resync and reporting `stopped` / `over` identically.
/// When `critic_viewer_seed` is set (and `winner_only` is false), encodes
/// `critic_*` from a deterministically sampled live seat (`critic_seat`)
/// via `encode_critic_as`.
#[pyfunction]
#[pyo3(signature = (record, obs=8, winner_only=false, coalition_politics=false, chores=true, critic_viewer_seed=None))]
pub fn replay_decisions<'py>(
    py: Python<'py>,
    record: &str,
    obs: u8,
    winner_only: bool,
    coalition_politics: bool,
    chores: bool,
    critic_viewer_seed: Option<u64>,
) -> PyResult<Bound<'py, PyDict>> {
    let v = version(obs)?;
    let record: GameRecord =
        serde_json::from_str(record).map_err(|e| PyValueError::new_err(format!("record: {e}")))?;
    let mut r = if winner_only {
        Replayer::new_silent(&record)
    } else {
        Replayer::new(&record)
    }
    .map_err(PyValueError::new_err)?;
    let target_seat = if winner_only {
        record
            .result
            .as_ref()
            .and_then(|res| res.winner)
            .filter(|w| r.humans().contains(w))
    } else {
        None
    };
    let mut samples: Vec<Bound<'py, PyDict>> = Vec::new();
    let mut resyncs: Vec<Bound<'py, PyDict>> = Vec::new();
    let out = PyDict::new(py);
    let read = |py: Python<'py>, r: &Replayer, d: &Read| -> PyResult<Bound<'py, PyDict>> {
        let x = PyDict::new(py);
        x.set_item("decision", d.decision)?;
        x.set_item("seat", d.seat)?;
        x.set_item("turn", d.turn)?;
        let window = serde_json::to_value(d.window).expect("ids serialize");
        x.set_item("window", window.as_str().unwrap_or("unknown"))?;
        x.set_item("imputed", d.imputed)?;
        let req = r.request().expect("a decision is pending");
        let policy = encode(r.engine(), req, v);
        put(py, &x, "", policy, true)?;
        let bot_mask = zvtes_policy::filter_decision(
            r.engine(),
            req,
            zvtes_policy::FilterConfig {
                politics: true,
                coalition_politics,
                chores,
                habits: None,
            },
        )
        .into_mask(req.options.len());
        match bot_mask {
            Some(mask) => x.set_item("bot_mask", PyArray1::from_vec(py, mask))?,
            None => x.set_item("bot_mask", py.None())?,
        }
        if !winner_only {
            x.set_item("before", d.before.clone())?;
            x.set_item("options", d.options.clone())?;
            x.set_item("cards", d.cards.clone())?;
            if let Some(seed) = critic_viewer_seed {
                let st = &r.engine().state;
                let live: Vec<usize> = (0..st.seats.len())
                    .filter(|&s| !st.seats[s].ousted)
                    .collect();
                let mut h = seed ^ d.decision.wrapping_mul(0x9e37_79b9_7f4a_7c15);
                h ^= h >> 30;
                h = h.wrapping_mul(0xbf58_476d_1ce4_e5b9);
                h ^= h >> 27;
                let c_viewer = if live.is_empty() {
                    req.seat
                } else {
                    SeatId(live[(h as usize) % live.len()] as u8)
                };
                x.set_item("critic_seat", c_viewer.index())?;
                put(
                    py,
                    &x,
                    "critic_",
                    encode_critic_as(r.engine(), req, c_viewer, v),
                    false,
                )?;
            } else {
                put(py, &x, "critic_", encode_critic(r.engine(), req, v), false)?;
            }
            x.set_item(
                "position",
                zvtes_env::position::features(&r.engine().state, req.seat),
            )?;
        }
        Ok(x)
    };
    loop {
        match r.step() {
            Step::Decision(d) => match d.chosen {
                None => {
                    if !winner_only {
                        let x = read(py, &r, &d)?;
                        x.set_item("chosen", py.None())?;
                        samples.push(x);
                    }
                    break;
                }
                Some(i) => {
                    if !winner_only || (!d.imputed && Some(d.seat) == target_seat) {
                        let x = read(py, &r, &d)?;
                        x.set_item("chosen", i)?;
                        x.set_item("entry", d.entry)?;
                        if !winner_only {
                            x.set_item("choice", d.options.get(i).cloned())?;
                        }
                        let req = r.request().expect("a decision is pending");
                        x.set_item("combat", combat_entry(r.engine(), req, i))?;
                        x.set_item("rare", habits::is_rare_action(r.engine(), req, i))?;
                        samples.push(x);
                    }
                    r.take();
                }
            },
            // The engine changed what the game asks: try to resync at the next
            // Turn T+1 Unlock-boundary checkpoint before giving up.
            Step::Stopped { why, last } => {
                if let Some(resync) = r.resync() {
                    let item = PyDict::new(py);
                    item.set_item("turn", resync.turn)?;
                    item.set_item("decision", resync.decision)?;
                    item.set_item("why", why)?;
                    resyncs.push(item);
                    continue;
                }
                if !winner_only {
                    let x = read(py, &r, &last)?;
                    x.set_item("chosen", py.None())?;
                    samples.push(x);
                }
                out.set_item("stopped", why)?;
                break;
            }
            Step::Over { vp_halves, before } => {
                let o = PyDict::new(py);
                o.set_item(
                    "vps",
                    vp_halves
                        .iter()
                        .map(|&h| h as f32 / 2.0)
                        .collect::<Vec<_>>(),
                )?;
                o.set_item("before", before)?;
                out.set_item("over", o)?;
                break;
            }
        }
    }
    out.set_item("decisions", samples)?;
    out.set_item("resyncs", resyncs)?;
    out.set_item("names", r.names().to_vec())?;
    out.set_item(
        "humans",
        r.humans().iter().map(|&s| s as usize).collect::<Vec<_>>(),
    )?;
    Ok(out)
}

/// Option `i` of `req` enters a combat: a rush declared in the acting
/// seat's minion phase (`zvtes::profile::rush`, as `waste` counts one), or
/// a block declared (the p19 plan: the human winners' combat entries
/// weighted up in imitation, DESIGN §11.2).
fn combat_entry(e: &Engine, req: &DecisionRequest, i: usize) -> bool {
    let o = &req.options[i];
    matches!(o, Choice::DeclareBlock { .. })
        || (e.state.active == req.seat
            && req.window == WindowLabel::MinionPhase
            && zvtes::profile::rush(e, req.seat, o).is_some())
}

/// Deck `d`'s cards (`deck_names` order), crypt then library: (KRCG id,
/// copies) — what a network trained on that deck has seen, or a seat's
/// deck in a replay's spec.
#[pyfunction]
pub fn deck_cards(d: usize) -> PyResult<Vec<(u32, u8)>> {
    let deck = all_decks()
        .get(d)
        .ok_or_else(|| PyValueError::new_err(format!("no deck {d}")))?;
    let crypt = deck.crypt.iter().map(|&(i, n)| (CRYPT[i as usize].id, n));
    let library = deck
        .library
        .iter()
        .map(|&(i, n)| (LIBRARY[i as usize].id, n));
    Ok(crypt.chain(library).collect())
}
