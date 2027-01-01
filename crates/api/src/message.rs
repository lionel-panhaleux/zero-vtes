//! What a seat receives.

use serde::{Deserialize, Serialize};

use crate::event::Event;
use crate::ids::{
    CopyId, DecisionNo, DueKind, ExpectedWindow, KrcgId, Purpose, Seat, SeatKind,
    UnplayableCondition, UnplayableReason, Window,
};
use crate::option::{Allocation, CardRef, Mode, OptionView, SlotRef, VoteTotals};
use crate::spec::Settings;
use crate::view::{TableView, Target};

/// A message as sent: numbered per seat from 1, so a client rejoining
/// `after` the last it received gets the rest.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
pub struct Out {
    pub seq: u64,
    /// The client id of the command it answers (an `error`).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub reply_to: Option<u64>,
    #[serde(flatten)]
    pub message: Message,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum Message {
    Joined(Joined),
    /// What one step of the game did, in order: a decision taken (its
    /// first event: `decided`, `auto_passed` or `undone`) and what
    /// followed until the next decision; or, once, the deal. With the
    /// table after it when the seat's settings ask views on every step.
    Events {
        events: Vec<Event>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        view: Option<TableView>,
    },
    /// The seat must decide; sent again on `join` and after a settings
    /// change while pending.
    Decision(Decision),
    Over(Over),
    /// A command refused; the game is unchanged.
    Error(Error),
    /// The seat's `feedback`, recorded at this decision.
    Noted {
        decision: DecisionNo,
        /// Per-report 128-bit hex receipt token for polling
        /// `POST /feedback/replies` anonymously; absent in offline hosts.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        receipt: Option<String>,
    },
    /// An interactive seat connected or disconnected (docs/protocol.md §5).
    Presence {
        seat: Seat,
        connected: bool,
    },
    /// Sent first (unnumbered) when a seat joins `after` 0 and the host holds
    /// every message: those up to `through` are the game so far, told again;
    /// the ones after it are live (docs/protocol.md §2).
    Replay {
        through: u64,
    },
}

/// The answer to `join`.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
pub struct Joined {
    /// `PROTOCOL_VERSION` of the host.
    pub protocol: String,
    /// The engine's version: its commit.
    pub engine: String,
    pub game: String,
    /// The seat taken (`None` for a public spectator).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub seat: Option<Seat>,
    /// True when joined with the spectator token (read-only public view).
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub spectator: bool,
    pub seats: Vec<SeatInfo>,
    pub settings: Settings,
    /// Seconds without a command before the game pauses (`idle_timeout`).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub idle_timeout: Option<u32>,
    pub view: TableView,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
pub struct SeatInfo {
    pub name: String,
    pub kind: SeatKind,
    /// The bot profile; absent for a human or external agent.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub bot: Option<String>,
    /// Whether an interactive seat is currently connected; absent for a bot.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub connected: Option<bool>,
}

/// One interactive seat's one-time claim code (`POST /games`).
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
pub struct SeatClaim {
    pub seat: Seat,
    /// One-time claim code exchanged at `POST /games/{game}/claim` for a
    /// private seat token.
    pub claim: String,
}

/// Response to `POST /games`: game id, per-seat one-time claim codes, public
/// spectator token, and any bot decks dealt by the server.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
pub struct CreatedGame {
    pub game: String,
    pub seats: Vec<SeatClaim>,
    pub spectator_token: String,
    /// Each seat's deck the server dealt, by its catalog name (`null`: sent).
    pub dealt: Vec<Option<String>>,
}

/// Request body for `POST /games/{game}/claim`.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
pub struct ClaimRequest {
    pub claim: String,
}

/// Response to `POST /games/{game}/claim`: private seat token for `join`.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
pub struct ClaimResponse {
    pub game: String,
    pub seat: Seat,
    pub token: String,
}

/// Request body for `POST /feedback/replies`: per-report receipt tokens from
/// `noted` (sent in the request body so tokens stay out of access logs).
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
pub struct FeedbackRepliesRequest {
    pub receipts: Vec<String>,
}

/// One operator reply returned by `POST /feedback/replies`.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
pub struct FeedbackReply {
    /// Matching per-report `receipt` token from the request.
    pub receipt: String,
    /// Operator reply text.
    pub reply: String,
    /// When the reply was posted (Unix ms).
    pub replied_at: u64,
    /// Decision number the original feedback report was recorded at.
    pub decision: DecisionNo,
}

/// Response to `POST /feedback/replies`: operator replies matching any
/// submitted receipts (unknown or unreplied receipts are omitted).
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
pub struct FeedbackRepliesResponse {
    pub replies: Vec<FeedbackReply>,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
pub struct Decision {
    pub decision: DecisionNo,
    pub seat: Seat,
    pub window: Window,
    /// The card (or minion, by its card) whose terms or effect this
    /// decision chooses, when it is one: the options' `effects` say what
    /// each choice gets.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub source: Option<CardRef>,
    /// What an effect asks the choice for, when one does.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub purpose: Option<Purpose>,
    /// The particulars of the choice a prompt names, beyond its purpose,
    /// source and options: how many, whose, which minion or card.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub about: Option<About>,
    /// The in-flight card play being responded to (`window == card_as_played`):
    /// its player, acting minion, mode, target, and announced terms.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub play: Option<Box<PlayView>>,
    /// Why a minion phase offers no `pass`: what it must do before it ends
    /// (other minions' actions may wait too). Empty otherwise.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub due: Vec<Due>,
    /// The options shown (the seat's settings may hide some: indices keep
    /// the engine's numbering).
    pub options: Vec<OptionView>,
    /// `Command::Undo` would take back the seat's previous decision.
    pub undo: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub allocation: Option<Allocation>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub votes: Option<VoteTotals>,
    /// English prompt (`text` setting).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub prompt: Option<String>,
    /// Public/viewer-known reasons why unplayable hand cards are not offered
    /// in this decision (`docs/protocol.md` §8).
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub unplayable: Vec<UnplayableCard>,
    /// Per-actor reasons why a hand card offered for another minion cannot be
    /// played by a specific staged candidate minion (`docs/protocol.md` §8).
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub unplayable_by_actor: Vec<UnplayableActorCard>,
    /// Public/viewer-known reasons why an own in-play card or minion with an
    /// active ability in this window cannot use it right now
    /// (`docs/protocol.md` §8).
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub unplayable_in_play: Vec<UnplayableInPlay>,
    pub view: TableView,
}

/// Public reason why a card currently in the deciding seat's hand cannot be
/// played in this decision.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
pub struct UnplayableCard {
    pub id: KrcgId,
    pub reason: UnplayableReason,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub expected: Option<ExpectedWindow>,
    /// Specific condition, requirement, term, or target failure refining
    /// `reason`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub condition: Option<UnplayableCondition>,
    /// Public source card causing a restriction (`reason == barred`, or an
    /// already-present copy/host restriction).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub source: Option<KrcgId>,
    /// Structured tag when relevant (Discipline `dom`/`OBL`, sect, titles,
    /// clan, path, or card/target subtype).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub detail: Option<String>,
    /// Numeric parameter when relevant (minimum Methuselahs, capacity, blood,
    /// counters, Gehenna count, etc.).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub n: Option<u8>,
}

/// Public reason why a hand card offered for another minion cannot be played
/// by `minion` in this decision (`Decision::unplayable_by_actor`).
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
pub struct UnplayableActorCard {
    pub minion: CopyId,
    pub id: KrcgId,
    pub reason: UnplayableReason,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub condition: Option<UnplayableCondition>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub source: Option<KrcgId>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub detail: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub n: Option<u8>,
}

/// Public reason why an own in-play card or minion with an active ability in
/// this window cannot use it right now (`Decision::unplayable_in_play`).
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
pub struct UnplayableInPlay {
    pub copy: CopyId,
    pub reason: UnplayableReason,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub condition: Option<UnplayableCondition>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub source: Option<KrcgId>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub detail: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub n: Option<u8>,
}

/// What a minion phase waits for (`Decision::due`): the minion that must
/// hunt or take its mandatory action, the card taking control of its host.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
pub struct Due {
    pub kind: DueKind,
    pub copy: CopyId,
}

/// What a choice is about (`Decision::about`): each field given where
/// the purpose (or the terms) has it (docs/protocol.md §5).
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
pub struct About {
    /// How many: still to pay, at most, to discard, damage, blood…
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub n: Option<u8>,
    /// A second amount (the most a Methuselah burns, the damage blood
    /// avoids).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub m: Option<u8>,
    /// A capacity it depends on (the young vampires Neonate Breach spares).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub cap: Option<u8>,
    /// The Methuselah it concerns: whose minions, ash heap, hand,
    /// uncontrolled region.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub seat: Option<Seat>,
    /// The minion it concerns: the one blood moves from, a block
    /// attempt's, the one entering play.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub minion: Option<CopyId>,
    /// A second minion: the one blood moves to.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub to: Option<CopyId>,
    /// A card it names: in play (`copy`) or by name (`id`).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub card: Option<CardRef>,
    /// A clan, a circle (snake_case ids).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub clan: Option<String>,
    /// What sets it apart within its purpose, a snake_case id
    /// (`minion_of`: `lock`, `lock_vampires`, `corrupt`…).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub detail: Option<String>,
}

/// The in-flight card play being responded to in a `card_as_played`
/// decision (docs/protocol.md §5): who played it, in which mode, at whom,
/// and with what announced terms.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
pub struct PlayView {
    /// The Methuselah playing the card.
    pub seat: Seat,
    /// The minion playing the card, when a minion plays it.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub actor: Option<CopyId>,
    /// Its mode (Disciplines, level, card type).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub mode: Option<Mode>,
    /// The target: a Methuselah, minion, card in play, or viewer-visible
    /// uncontrolled vampire.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub target: Option<Target>,
    /// Targeted uncontrolled vampire by place (`target` names its copy only
    /// to a viewer who sees it).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub slot: Option<SlotRef>,
    /// Announced numeric term (e.g. *Villein*'s X blood, *Life Boon*'s pool).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub x: Option<u8>,
    /// Semantic role/unit of the announced terms (`blood_range`,
    /// `black_hand_vampire`, `second_unblockable_non_bleed`, …).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub detail: Option<String>,
    /// Minions announced as terms (e.g. *Hand Contract*'s chosen Black Hand
    /// vampire, *Toreador Grand Ball*'s second vampire).
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub minions: Vec<CopyId>,
    /// Per-minion points allocated alongside `minions`.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub points: Vec<u8>,
    /// Uncontrolled vampires announced as terms, by place.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub slots: Vec<SlotRef>,
    /// Cards announced as terms: in play (`copy`) or named (`id`).
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub cards: Vec<CardRef>,
    /// Methuselah whose ash heap or uncontrolled region an announced term
    /// names, when distinct from `slots`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub term_seat: Option<Seat>,
    /// Discipline announced as a term (lowercase KRCG abbreviation).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub discipline: Option<String>,
    /// Clan announced as a term (snake_case id).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub clan: Option<String>,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
pub struct Over {
    /// Per seat, in halves of a victory point.
    pub vp_halves: Vec<u32>,
    /// The game's winner: the most victory points, at least 2 of them,
    /// alone.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub winner: Option<Seat>,
    pub reason: EndReason,
    /// `Command::Undo` would take back the seat's previous decision from this
    /// game-over state (solo games ended naturally while live in memory).
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub undo: bool,
    /// Decision reference to send with `Command::Undo` when `undo` is true.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub decision: Option<DecisionNo>,
    pub view: TableView,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum EndReason {
    /// One Methuselah left (or none).
    LastStanding,
    TimeLimit,
    /// The last human seat was ousted: the bots do not play on (victory
    /// points as they stand).
    HumansOusted,
    /// A seat left (`Command::Leave`).
    Abandoned {
        seat: Seat,
    },
    /// The game went idle too long: evicted from memory, resumable on
    /// reconnect with a seat token (docs/protocol.md §2).
    IdleTimeout,
    /// The engine failed (or ran out of steps); the game is recorded with
    /// the failure.
    EngineError,
    /// The server restarted with the game going: recorded only (no client
    /// is told), victory points as its record reads on the restarted
    /// server's engine.
    ServerRestart,
    /// A reason a later host gives that this reader does not know (§14).
    /// Never sent.
    #[serde(other)]
    Unknown,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[serde(tag = "error", rename_all = "snake_case")]
pub enum Error {
    /// Not the pending decision (answered already, or a stale client).
    Stale {
        expected: DecisionNo,
    },
    /// The pending decision is another seat's, or none is pending.
    NotYourTurn,
    /// No option with that index.
    Option {
        index: u32,
    },
    /// A `name_card` answer without a library card of the host's (`GET
    /// /cards`), or a card sent with another option.
    Card {
        #[serde(default, skip_serializing_if = "Option::is_none")]
        id: Option<KrcgId>,
    },
    /// Nothing to take back.
    NoUndo,
    /// No allocation under way, or amounts it does not allow.
    Allocation {
        reason: AllocationError,
    },
    /// No vote to cast that way.
    NoVotes,
    Over,
    /// `join` first, with a valid token.
    NotJoined,
    /// Not valid JSON, or not a command.
    Malformed {
        reason: String,
    },
    /// Too many commands: slow down.
    RateLimited,
    /// The seat was joined on another connection, which plays it now;
    /// this one is closed (unnumbered). Do not join again from here.
    SeatTaken,
    /// An error a later host sends that this reader does not know (§14).
    /// Never sent.
    #[serde(other)]
    Unknown,
}

crate::ids::ids!(
    /// Why an allocation is refused.
    AllocationError {
        /// No allocation under way.
        None,
        /// Not one amount per recipient.
        Length,
        /// The amounts do not add up to the points.
        Total,
        /// A recipient over its cap.
        Cap,
        /// Fewer recipients given points than required.
        MinNonzero,
    }
);

/// Why a game spec is refused (`POST /games`).
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[serde(tag = "error", rename_all = "snake_case")]
pub enum SpecError {
    Seats {
        n: u8,
    },
    /// Cards outside the engine's pool, as the decklist names them (a
    /// KRCG id, a name, or a vampire's name several carry without its
    /// suffix).
    Unsupported {
        seat: Seat,
        cards: Vec<String>,
    },
    /// A deck too small to deal (a crypt under 4 cards, a library under
    /// 7), or a card counted past 255.
    DeckSize {
        seat: Seat,
        crypt: u32,
        library: u32,
    },
    /// A two-player game's deck outside VEKN's variant (§1): its cards
    /// off the variant's list of allowed cards (KRCG ids), or a library
    /// outside 40 to 60 cards.
    TwoPlayerDeck {
        seat: Seat,
        cards: Vec<String>,
        library: u32,
    },
    /// Never sent: a card outside the pool, a card id that is no card
    /// among them, is `unsupported`.
    UnknownCard {
        seat: Seat,
        id: String,
    },
    /// A bot profile the host does not offer.
    Profile {
        seat: Seat,
        profile: String,
    },
    /// No human or external agent seat in the spec (the server hosts no
    /// bot-only games).
    Humans {
        n: u8,
    },
    /// A time limit over the host's.
    TimeLimit {
        max: u32,
    },
    /// Not a valid 128-bit hex seed (1 to 32 hex digits).
    Seed,
}
