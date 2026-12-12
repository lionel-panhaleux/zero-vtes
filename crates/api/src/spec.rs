//! What a game is made of: seats, decks, players, settings.

use std::collections::BTreeMap;

use serde::{Deserialize, Deserializer, Serialize};

use crate::ids::{SeatKind, Window};

/// A deck: card → copies, a card by KRCG id (as a string, JSON object
/// keys) or by name as `GET /cards` gives it (any case; from 2.12.0). A
/// game records it by KRCG ids.
pub type DeckList = BTreeMap<String, u32>;

/// Format a 128-bit deal seed as its canonical 32-character lowercase hex
/// string.
pub fn format_seed(seed: u128) -> String {
    format!("{seed:032x}")
}

/// Parse a 128-bit hex deal seed (1 to 32 ASCII hex digits).
pub fn parse_seed(s: &str) -> Option<u128> {
    if s.is_empty() || s.len() > 32 || !s.bytes().all(|b| b.is_ascii_hexdigit()) {
        return None;
    }
    u128::from_str_radix(s, 16).ok()
}

/// Accepts a 128-bit hex string on the 3.0.0 wire, or a legacy 1.x/2.x JSON
/// unsigned integer (converted to its 32-char lowercase hex form) so
/// historical `GameRecord`s keep reading.
fn deserialize_seed<'de, D: Deserializer<'de>>(d: D) -> Result<Option<String>, D::Error> {
    struct Visitor;
    impl<'de> serde::de::Visitor<'de> for Visitor {
        type Value = Option<String>;
        fn expecting(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
            f.write_str("a 128-bit hex seed string, a legacy integer seed, or null")
        }
        fn visit_none<E>(self) -> Result<Self::Value, E> {
            Ok(None)
        }
        fn visit_unit<E>(self) -> Result<Self::Value, E> {
            Ok(None)
        }
        fn visit_some<D2: Deserializer<'de>>(self, d: D2) -> Result<Self::Value, D2::Error> {
            d.deserialize_any(self)
        }
        fn visit_str<E>(self, v: &str) -> Result<Self::Value, E> {
            Ok(Some(v.to_string()))
        }
        fn visit_string<E>(self, v: String) -> Result<Self::Value, E> {
            Ok(Some(v))
        }
        fn visit_u64<E>(self, v: u64) -> Result<Self::Value, E> {
            Ok(Some(format_seed(u128::from(v))))
        }
    }
    d.deserialize_option(Visitor)
}

/// Pool the server draws from when dealing bot seats sent with no deck
/// (`docs/protocol.md` §10 `POST /games`).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[serde(rename_all = "snake_case")]
pub enum BotPool {
    /// Precons plus well-played recent TWDA decks (`vp_share >= 0.15`),
    /// drawn uniformly.
    #[default]
    Mix,
    /// Well-played recent TWDA decks (`vp_share >= 0.15`) only, sublinearly
    /// weighted toward the most widespread 18-month TWDA archetypes.
    Meta,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
pub struct GameSpec {
    /// The deal's 128-bit hex seed (32 lowercase hex digits); the host picks
    /// one from OS CSPRNG when absent (and records it). The server always draws
    /// its own unless the request carries the admin token (a fixed deal for a
    /// playtest). Historical 1.x/2.x integer seeds also deserialize for replay.
    #[serde(
        default,
        skip_serializing_if = "Option::is_none",
        deserialize_with = "deserialize_seed"
    )]
    #[cfg_attr(feature = "schema", schemars(regex(pattern = "^[0-9a-fA-F]{1,32}$")))]
    pub seed: Option<String>,
    /// In player turns; the engine's default when absent.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub time_limit: Option<u32>,
    /// In seating order: 2 to 5.
    pub seats: Vec<SeatSpec>,
    /// Optional broadcast delay in seconds for spectator connections (absent or
    /// 0: live public spectators with zero delay).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub spectator_delay: Option<u32>,
    /// The client's self-description ("succubus-club 1.4"), recorded.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub client: Option<String>,
    /// Pool for auto-dealt bot seats (`mix` or `meta`; default `mix`).
    /// Ignored at 2 seats (VEKN two-player lists).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub bot_pool: Option<BotPool>,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
pub struct SeatSpec {
    /// Shown to the table; a human seat's is not recorded (records say
    /// "human").
    pub name: String,
    /// Left out (or empty) on a bot seat, the server deals one (at two seats a
    /// two-player list): no vampire shared with another seat but Anarch Convert
    /// and one other at 1–2 copies (protocol §10 `POST /games`).
    #[serde(default, skip_serializing_if = "DeckList::is_empty")]
    pub deck: DeckList,
    pub player: Player,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum Player {
    Human {
        #[serde(default)]
        settings: Settings,
    },
    /// A bot, by profile name: one the host offers (`/version` lists them):
    /// `network`, or a scripted style (`aggro_bleed`, `wall`, `random`).
    Bot { profile: String },
    /// An external agent playing over the same WebSocket protocol with its own
    /// one-time claim code and seat token, recorded as `external_agent`.
    ExternalAgent {
        #[serde(default)]
        settings: Settings,
    },
}

impl Player {
    pub fn is_bot(&self) -> bool {
        matches!(self, Player::Bot { .. })
    }

    pub fn is_interactive(&self) -> bool {
        !self.is_bot()
    }

    pub fn kind(&self) -> SeatKind {
        match self {
            Player::Human { .. } => SeatKind::Human,
            Player::Bot { .. } => SeatKind::Bot,
            Player::ExternalAgent { .. } => SeatKind::ExternalAgent,
        }
    }

    pub fn settings(&self) -> Option<&Settings> {
        match self {
            Player::Human { settings } | Player::ExternalAgent { settings } => Some(settings),
            Player::Bot { .. } => None,
        }
    }
}

crate::ids::ids!(
    /// Per-window stop / auto-pass override (`Settings::stops`,
    /// docs/protocol.md §8).
    StopMode {
        /// Always pause on this window whenever the seat has a legal decision
        /// (bypassing `prompt_mode: "smart"` filtering).
        Stop,
        /// Automatically pass whenever `Pass` is a legal option in this window
        /// (mandatory windows without `Pass` still prompt).
        AutoPass,
    }
);

/// Interactive prompting policy for a seat (`Settings::prompt_mode`,
/// docs/protocol.md §8).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[serde(rename_all = "snake_case")]
pub enum PromptMode {
    /// Ask about every legal decision and every legal option.
    #[default]
    All,
    /// Hide out-of-moment noise and auto-resolve zero-effect triggers while
    /// keeping legitimate cycling opportunities once in their natural window;
    /// a decision left with `pass` alone auto-passes.
    Smart,
}

/// A seat's preferences (fields left out take their default); changed during
/// the game by `Command::Settings` (docs/protocol.md §8).
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[serde(default)]
pub struct Settings {
    /// Interactive prompting policy (`all` or `smart`, default `all`).
    pub prompt_mode: PromptMode,
    /// Table views sent on every step (bots' included: a client animating each
    /// move) or only with the seat's decisions and the game's end.
    pub views: Views,
    /// English renderings beside the data (`text` on options, events, markers,
    /// strikes; a decision's `prompt`): for a client that does not compose its
    /// own.
    pub text: bool,
    /// Per-window stop / auto-pass overrides: absent windows follow
    /// `prompt_mode`.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub stops: BTreeMap<Window, StopMode>,
}

impl Default for Settings {
    fn default() -> Self {
        Settings {
            prompt_mode: PromptMode::All,
            views: Views::Decisions,
            text: false,
            stops: BTreeMap::new(),
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[serde(rename_all = "snake_case")]
pub enum Views {
    Decisions,
    Steps,
}

/// Some settings to change; the others stay. In `stops`, a `null` value clears
/// that window's override back to `prompt_mode`.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
pub struct SettingsPatch {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub prompt_mode: Option<PromptMode>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub views: Option<Views>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub text: Option<bool>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub stops: Option<BTreeMap<Window, Option<StopMode>>>,
}

impl Settings {
    pub fn apply(&mut self, p: SettingsPatch) {
        if let Some(m) = p.prompt_mode {
            self.prompt_mode = m;
        }
        if let Some(v) = p.views {
            self.views = v;
        }
        if let Some(t) = p.text {
            self.text = t;
        }
        if let Some(stops) = p.stops {
            for (window, mode) in stops {
                match mode {
                    Some(m) => {
                        self.stops.insert(window, m);
                    }
                    None => {
                        self.stops.remove(&window);
                    }
                }
            }
        }
    }
}
