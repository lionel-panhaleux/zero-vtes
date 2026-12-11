//! What a seat may do at a decision.

use serde::{Deserialize, Serialize};

use crate::ids::{ActionKind, CopyId, KrcgId, OptionKind, Range, Role, Seat, Zone};
use crate::view::{Strike, Target};

/// An option offered: its index (what an answer names), what it is, and
/// what it does.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
pub struct OptionView {
    /// The engine's index: stable while the decision is pending, even when
    /// the seat's settings hide other options.
    pub index: u32,
    #[serde(flatten)]
    pub key: ChoiceKey,
    /// What taking it does when its key does not say: a cost, what a
    /// chosen Methuselah or minion gets, an ability's effects, what a
    /// pass lets happen.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub effects: Vec<Effect>,
    /// An ability's: how many its source has (`key.ability` says which).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub abilities: Option<u8>,
    /// An ability's: what sets it apart from its source's other abilities,
    /// offered or not (its effects not all of them have, alike on every
    /// option of the ability, whatever its actor or target). Empty for a
    /// lone ability, or one its effects do not tell apart: then its number.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub apart: Vec<Effect>,
    /// An ability's: who uses it, a minion or the Methuselah with none.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub user: Option<User>,
    /// True when the engine classifies this offered option as cycle/no-effect
    /// noise (`OptionRelevance::Noise(_)`), e.g. out-of-moment wakes or
    /// unneeded denials.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub low_impact: bool,
    /// Copies of this card in the searched pool represented by a deduplicated
    /// `find_card` option when > 1 (offered `Decision.options` only).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub count: Option<u8>,
    /// The option in English, when the seat's settings ask for text.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub text: Option<String>,
}

/// Who uses an ability: a minion (the option's `actor` when it has one,
/// else the minion the card is on, the ally it is, the vampire whose text
/// it is), or a Methuselah with none (a master's, a location's, a
/// vampire's text its controller's prey uses).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum User {
    Methuselah { seat: Seat },
    Minion { copy: CopyId },
}

/// What identifies an option: two options of one decision never share a
/// key (copies alike in hand are one option). A record keeps each answer
/// by its key, with the engine's copy numbers: a later engine finds the
/// same option whatever its index or however it describes it.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
pub struct ChoiceKey {
    pub kind: OptionKind,
    /// The card played, used, taken, discarded or named.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub card: Option<CardRef>,
    /// The minion playing the card, using the ability, taking the action.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub actor: Option<CopyId>,
    /// The minion the option is about otherwise (blocker, voter, payer,
    /// the vampire an ability is on).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub minion: Option<CopyId>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub target: Option<Target>,
    /// The action a minion takes (`take_action`).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub action: Option<ActionKind>,
    /// The mode a card is played in (`play`).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub mode: Option<Mode>,
    /// An amount: blood, pool, votes, X, points.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub amount: Option<u8>,
    /// For or against a referendum.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub favor: Option<bool>,
    /// The blood an ability moves onto (+) or off (−) the vampire it is on.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub blood: Option<i8>,
    /// Where a card chosen by name comes from (a search).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub zone: Option<ZoneRef>,
    /// A clan, a Discipline, a circle chosen: its snake_case id.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub value: Option<String>,
    /// Which of a card's abilities, when it has several.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub ability: Option<u8>,
    /// An uncontrolled vampire the option names, by its place (its card
    /// face down to the others: `target` names its copy only to who
    /// sees it).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub slot: Option<SlotRef>,
}

/// A vampire of `seat`'s uncontrolled region, by its position in the
/// view's `uncontrolled`.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
pub struct SlotRef {
    pub seat: Seat,
    pub slot: u8,
}

/// One thing an option does, to whom (docs/protocol.md §7): a curated
/// vocabulary — a kind, an amount, whom it applies to — not the engine's
/// own effects.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
pub struct Effect {
    pub kind: EffectKind,
    /// Signed: gained (+) or lost, spent (−); with `x`, per X.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub n: Option<i32>,
    /// The amount is the X chosen (times `n` when given).
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub x: bool,
    /// Whom it applies to, as the option sees it: its target, the card's
    /// minion, the acting minion…; the seat's own when absent.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub on: Option<On>,
    /// The Methuselah it applies to (a pool, a hand), when known.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub seat: Option<Seat>,
    /// The minion or card in play it applies to, when known.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub copy: Option<CopyId>,
    /// A cost paid to take the option, not what it does.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub cost: bool,
    /// Only if this comes to pass.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub when: Option<When>,
    /// A card named (to hand, discarded, fetched, put on the target).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub card: Option<KrcgId>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub to: Option<Zone>,
    /// An action declared (`action`).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub action: Option<ActionKind>,
    /// Votes for (true) or against.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub favor: Option<bool>,
    /// A strike (`strike`).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub strike: Option<Strike>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub range: Option<Range>,
    /// What a chosen minion or Methuselah becomes (`role`).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub role: Option<Role>,
    /// Of this clan (a snake_case clan id: the chosen Toreador; on an
    /// `on: target` effect, the clan its target must be).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub clan: Option<String>,
    /// What sets it apart within its kind, a snake_case id: `this_round`,
    /// `guns`, `per_counter`, `then_bottom`… (docs/protocol.md §7).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub detail: Option<String>,
}

impl Effect {
    pub fn new(kind: EffectKind) -> Effect {
        Effect {
            kind,
            n: None,
            x: false,
            on: None,
            seat: None,
            copy: None,
            cost: false,
            when: None,
            card: None,
            to: None,
            action: None,
            favor: None,
            strike: None,
            range: None,
            role: None,
            clan: None,
            detail: None,
        }
    }
}

crate::ids::ids!(EffectKind {
    Pool,
    Blood,
    /// An ally's life.
    Life,
    Counters,
    Transfers,
    Damage,
    Strike,
    Strength,
    Stealth,
    Intercept,
    Bleed,
    Prevent,
    Press,
    Maneuver,
    Range,
    EndCombat,
    EnterCombat,
    /// Immune to damage (`detail`: from a strike, from effects).
    Immune,
    Burn,
    Lock,
    Unlock,
    /// A card moved to a zone (`to`), or a minion (`detail`).
    Move,
    Steal,
    Draw,
    Discard,
    Search,
    Votes,
    Referendum,
    /// The action or the referendum fails (`detail`).
    Fails,
    Cancel,
    /// An action declared (`action`), or one granted (`detail`).
    Action,
    /// The action is a hunt.
    Hunt,
    HandSize,
    /// A cost reduced.
    Cost,
    Corruption,
    /// The card or minion stays (a cost paid to keep it).
    Keep,
    /// What a chosen minion or Methuselah becomes for the card (`role`).
    Role,
    /// A pass ends the phase (`detail`: `master`, `minion`, `influence`,
    /// `discard`).
    EndPhase,
    /// A pass in the block window: declines to block (`detail: declines`),
    /// or lets the seat's attempt by `copy` stand (with `declines`: short
    /// of the stealth, the decline); a block attempt resigned (`detail:
    /// resigned`).
    Block,
});

crate::ids::ids!(
    /// Whom an effect applies to, from the option.
    On {
        /// The option's target.
        Target,
        /// The minion the card or ability is on.
        Host,
        /// The minion playing the card or using the ability.
        Actor,
        /// The acting minion of the action under way.
        Acting,
        /// The minion the card chose.
        Chosen,
        /// The card itself.
        Card,
        /// The target uncontrolled vampire.
        Uncontrolled,
        /// The seat's prey.
        Prey,
    }
);

crate::ids::ids!(
    /// What an effect waits on.
    When {
        /// The action succeeds.
        Successful,
        /// The bleed succeeds.
        BleedSuccessful,
    }
);

/// A card an option names: its KRCG id when the viewer may know it, its
/// copy when it is one physical card (on the table; not a card in hand,
/// where copies alike are one option).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
pub struct CardRef {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub id: Option<KrcgId>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub copy: Option<CopyId>,
    /// Played from cards stored on this card in play (or minion: Hukros),
    /// not from the hand.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub from: Option<CopyId>,
}

/// A card's mode: the printed line it is played from, at which
/// Disciplines and levels, as which card type.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
pub struct Mode {
    pub index: u8,
    /// The printed line (one line may split into several modes, told
    /// apart by the option's `effects`).
    pub line: u8,
    /// Empty for a card without Discipline requirement.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub disciplines: Vec<DisciplineLevel>,
    /// The card type it is played as, for a card of several types:
    /// `action`, `action_modifier`, `reaction`, `combat`, `reflex`…
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub card_type: Option<String>,
    /// What sets it apart from the other modes its printed line splits
    /// into (the card's own, offered or not): its effects not all of them
    /// have. Empty for a line not split.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub apart: Vec<Effect>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
pub struct DisciplineLevel {
    /// The KRCG abbreviation, lowercase: `dom`, `aus`…
    pub discipline: String,
    pub superior: bool,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
pub struct ZoneRef {
    pub seat: Seat,
    pub zone: Zone,
}

/// An allocation of points under way, answered whole with
/// `Command::Allocate`: all `points` given, at most `cap` to a recipient,
/// at least `min_nonzero` recipients given some.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
pub struct Allocation {
    pub points: u8,
    /// In the order `amounts` lists them.
    pub recipients: Vec<Recipient>,
    pub min_nonzero: u8,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
pub struct Recipient {
    pub to: Target,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub cap: Option<u8>,
    /// What one point does to it ("burns 1 pool": `pool`, `n` −1).
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub effects: Vec<Effect>,
}

/// The votes and prisci ballots the seat can cast now each way, all at once
/// with `Command::VoteAll` (its vampires', its calling card's, and any card-
/// granted votes).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
pub struct VoteTotals {
    pub favor: u8,
    pub against: u8,
    /// Prisci sub-referendum ballots castable in favor.
    #[serde(default, skip_serializing_if = "is_zero")]
    pub ballots_favor: u8,
    /// Prisci sub-referendum ballots castable against.
    #[serde(default, skip_serializing_if = "is_zero")]
    pub ballots_against: u8,
}

fn is_zero(n: &u8) -> bool {
    *n == 0
}
