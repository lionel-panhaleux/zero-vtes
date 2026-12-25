//! zero-vtes engine (DESIGN.md, docs/engine.md): a decision-request state
//! machine enforcing the VTES rules on the V5 card pool. Replay = (seed,
//! decision log).

/// The sum of the `n` of every `$v(n)` modifier among the layers `$layers`
/// (the others count 0).
macro_rules! sum_n {
    ($layers:expr, $v:path) => {
        $layers
            .map(|l| match l.modifier {
                $v(n) => n,
                _ => 0,
            })
            .sum()
    };
}

/// Transparent static aliases so `serde_derive` does not infer `'de: 'static`
/// borrow bounds on fields deserialized via `crate::snapshot`.
pub(crate) type StaticStr = &'static str;
pub(crate) type StaticSlice<T> = &'static [T];
pub(crate) type StaticRef<T> = &'static T;

pub mod actions;
pub mod agent;
pub mod cards;
pub mod combat;
pub mod contests;
pub mod control;
pub mod copies;
pub mod crypt;
pub mod decision;
pub mod decks;
pub mod draws;
pub mod explain;
#[cfg(feature = "export")]
pub mod export;
pub mod game;
pub mod ids;
pub mod influence;
pub mod library;
pub mod notes;
pub mod ousting;
pub mod plays;
pub mod profile;
pub mod referendum;
pub mod relevance;
pub mod rng;
#[cfg(feature = "snapshot")]
pub mod snapshot;
pub mod state;
pub mod twda;
pub mod window;
