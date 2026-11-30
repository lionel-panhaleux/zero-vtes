//! A game as recorded: enough to replay it on the engine it ran on, and
//! to read it on a later one (each answer kept as its `ChoiceKey`).
//! Copy numbers here are the engine's (one per card, in decklist order),
//! not a viewer's.

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

use crate::ids::{DecisionNo, Seat, Window};
use crate::message::{EndReason, Error};
use crate::option::ChoiceKey;
use crate::spec::{GameSpec, Settings};

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
pub struct GameRecord {
    pub protocol: String,
    /// The engine's commit.
    pub engine: String,
    /// The spec as played: the seed always set, human seats' names
    /// replaced by "human".
    pub spec: GameSpec,
    /// Per bot seat, the profile resolved.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub bots: Vec<BotRecord>,
    /// Unix milliseconds.
    pub started: u64,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub ended: Option<u64>,
    pub entries: Vec<Entry>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub result: Option<GameResult>,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
pub struct BotRecord {
    pub seat: Seat,
    pub profile: String,
    /// "network" or a scripted style.
    pub kind: String,
    /// The weights' SHA-256, for a network.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub weights: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub temperature: Option<f32>,
    /// Its sampling seed (at most 2^53 − 1, `SEED_MAX`):
    /// replaying uses the recorded options, the seed re-simulates the bot.
    #[cfg_attr(feature = "schema", schemars(range(max = crate::SEED_MAX)))]
    pub seed: u64,
    /// A network's nudges by name, those not zero (records before 1.7.0
    /// have none).
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub nudges: BTreeMap<String, f32>,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum Entry {
    /// A decision answered (by a human, a bot, a standing order or a lone
    /// pass).
    Decision {
        decision: DecisionNo,
        seat: Seat,
        /// Milliseconds since the start, when the host received the
        /// answer (a human's think time includes the client's pacing).
        at: u64,
        option: u32,
        choice: ChoiceKey,
        by: By,
        /// Every option offered was this choice.
        #[serde(default, skip_serializing_if = "std::ops::Not::not")]
        forced: bool,
        /// The options the seat was shown, when its settings hid some.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        shown: Option<Vec<u32>>,
        /// The window it was asked in (records before 2.4.0 have none).
        #[serde(default, skip_serializing_if = "Option::is_none")]
        window: Option<Window>,
        /// The position it was taken on, 16 hex digits (§11; records
        /// before 2.4.0 have none).
        #[serde(default, skip_serializing_if = "Option::is_none")]
        digest: Option<String>,
    },
    /// The seat took back its decisions from `to` on: the game continues
    /// from `to`, decision numbers repeat from there, and a reader drops
    /// the decision entries it takes back.
    Undo { seat: Seat, at: u64, to: DecisionNo },
    Settings {
        seat: Seat,
        at: u64,
        settings: Settings,
    },
    /// A command refused.
    Refused { seat: Seat, at: u64, error: Error },
    /// The seat's `feedback`, at the decision it was sent during.
    Feedback {
        seat: Seat,
        at: u64,
        decision: DecisionNo,
        text: String,
    },
    /// Unlock-boundary engine snapshot emitted at the start of `turn` (from
    /// 2.42.0): base64-encoded gzip-compressed JSON of the engine's
    /// `TurnSnapshot`, so offline replay can resync at Turn `T+1` past a
    /// localized rules change.
    Checkpoint {
        turn: u32,
        decision: DecisionNo,
        state: String,
    },
    /// An entry of a later host this reader does not know: read past
    /// (docs/protocol.md §14). Never written.
    #[serde(other)]
    Unknown,
}

crate::ids::ids!(
    /// Who answered a decision.
    By {
        Human,
        Bot,
        /// A standing order (`vote_all`) or an allocation answered whole.
        Order,
        /// A lone pass, the seat's settings hiding the rest (or a window stop
        /// set to `auto_pass`).
        Auto,
        /// An external agent seat (`Player::ExternalAgent`).
        ExternalAgent,
    }
);

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
pub struct GameResult {
    pub vp_halves: Vec<u32>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub winner: Option<Seat>,
    pub reason: EndReason,
    /// The engine's failure, when it failed: message, location, backtrace;
    /// for a game a restart ended, why its record did not read to its end.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub failure: Option<String>,
    /// The turn the game ended on (for a game a restart ended, the turn
    /// its record reads to); absent in records before 1.7.0.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub turns: Option<u32>,
}
