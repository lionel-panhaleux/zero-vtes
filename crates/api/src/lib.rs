//! The contract between a game and its clients (`docs/protocol.md`).
//!
//! A client sends [`Command`]s for its seat and receives [`Message`]s
//! addressed to it; the game runs the bots in between. Everything is
//! structured data: stable snake_case ids (an enum here, or a documented
//! open set: clans, titles, Disciplines), seats, card ids and copies,
//! amounts. The client composes what it displays; an English rendering
//! (`text`) comes only when the seat's settings ask for it. Copy numbers
//! are per viewer (§ "Copies" of the doc).
//!
//! JSON: externally visible names are snake_case; enums with data are
//! tagged by `type` (messages, commands, record entries), `kind` (events,
//! targets) or `error`.

pub mod catalog;
pub mod command;
pub mod event;
pub mod ids;
pub mod message;
#[cfg(feature = "schema")]
pub mod openapi;
pub mod option;
pub mod record;
pub mod spec;
pub mod taught;
pub mod view;

pub use catalog::{CatalogDeck, DeckKind};
pub use command::{Command, In};
pub use event::{Event, EventKind};
pub use ids::*;
pub use message::{
    ClaimRequest, ClaimResponse, CreatedGame, Decision, EndReason, Error, FeedbackRepliesRequest,
    FeedbackRepliesResponse, FeedbackReply, Joined, Message, Out, Over, PlayView, SeatClaim,
    SeatInfo, SpecError, UnplayableActorCard, UnplayableCard, UnplayableInPlay,
};
pub use option::{ChoiceKey, OptionView};
pub use record::GameRecord;
pub use spec::{
    format_seed, parse_seed, BotPool, DeckList, GameSpec, Player, PromptMode, SeatSpec, Settings,
    SettingsPatch, StopMode,
};
pub use taught::{DeckMeasure, DecksMeasure, TaughtDeck, TaughtDecks};
pub use view::{ActiveEffectView, StatPart, TableView};

/// The protocol's version (semver): a client checks the major in
/// [`Joined::protocol`].
pub const PROTOCOL_VERSION: &str = "3.22.0";

/// Major URL path prefix derived from [`PROTOCOL_VERSION`] (e.g. `"/v3"`).
pub fn protocol_prefix() -> String {
    let major = PROTOCOL_VERSION
        .split('.')
        .next()
        .expect("semver major in PROTOCOL_VERSION");
    format!("/v{major}")
}

/// The largest 53-bit bot sampling seed, 2^53 − 1: the most a JSON number
/// holds exactly (`BotRecord::seed`).
pub const SEED_MAX: u64 = (1 << 53) - 1;

/// The contract as one JSON Schema document: commands, messages, the
/// game spec and the game record.
#[cfg(feature = "schema")]
pub mod schema {
    use schemars::{json_schema, schema_for, Schema};

    /// Pretty JSON, stable across runs.
    pub fn json() -> String {
        let mut root: Schema = json_schema!({
            "$schema": "https://json-schema.org/draft/2020-12/schema",
            "title": "zvtes protocol",
            "version": crate::PROTOCOL_VERSION,
        });
        root.insert("$defs".into(), serde_json::Value::Object(defs()));
        serde_json::to_string_pretty(&root).unwrap()
    }

    /// Every type a client meets, by name: commands, messages, the game
    /// spec, the game record, what each catalog deck is, the decks the bot
    /// plays worst and what they hold.
    pub fn defs() -> serde_json::Map<String, serde_json::Value> {
        let parts = [
            ("In", schema_for!(crate::In)),
            ("Out", schema_for!(crate::Out)),
            ("GameSpec", schema_for!(crate::GameSpec)),
            ("CreatedGame", schema_for!(crate::CreatedGame)),
            ("ClaimRequest", schema_for!(crate::ClaimRequest)),
            ("ClaimResponse", schema_for!(crate::ClaimResponse)),
            (
                "FeedbackRepliesRequest",
                schema_for!(crate::FeedbackRepliesRequest),
            ),
            (
                "FeedbackRepliesResponse",
                schema_for!(crate::FeedbackRepliesResponse),
            ),
            ("SpecError", schema_for!(crate::SpecError)),
            ("GameRecord", schema_for!(crate::GameRecord)),
            ("CatalogDeck", schema_for!(crate::CatalogDeck)),
            ("TaughtDecks", schema_for!(crate::TaughtDecks)),
        ];
        let mut defs = serde_json::Map::new();
        for (name, s) in parts {
            let mut v = s.to_value();
            if let Some(d) = v.as_object_mut().and_then(|o| o.remove("$defs")) {
                for (k, x) in d.as_object().cloned().unwrap_or_default() {
                    defs.insert(k, x);
                }
            }
            if let Some(o) = v.as_object_mut() {
                o.remove("$schema");
            }
            defs.insert(name.into(), v);
        }
        defs
    }
}
