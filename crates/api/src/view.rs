//! The table as a seat sees it: a snapshot, never the engine's state.

use serde::{Deserialize, Serialize};

use crate::ids::{
    ActionKind, ActionStep, ActiveEffectKind, ActiveEffectScope, CopyId, DecisionNo, KrcgId,
    MarkerKind, MinionKind, Phase, Range, ReferendumStep, Seat, Sect, StatSourceKind, StrikeKind,
    Trait, VoteSource,
};
use crate::option::{DisciplineLevel, Effect, Mode};

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
pub struct TableView {
    /// The viewing seat; absent: every card shown (records, tests).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub viewer: Option<Seat>,
    /// The next decision's number.
    pub decision: DecisionNo,
    /// Game turn, from 1.
    pub turn: u32,
    pub active: Seat,
    pub phase: Phase,
    pub seats: Vec<SeatView>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub action: Option<ActionView>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub combat: Option<CombatView>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub referendum: Option<ReferendumView>,
    /// The active seat's transfers left, during its influence phase.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub transfers: Option<u8>,
    /// Turns go to the right, to each seat's predator (Reversal of
    /// Fortunes); the prey is still to the left.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub turns_reversed: bool,
    /// Public active table/seat/minion/action/combat effects and restrictions.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub active_effects: Vec<ActiveEffectView>,
}

/// One signed contributor in a live stat breakdown (`bleed`, `stealth`,
/// `intercept`, or combat strike damage).
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
pub struct StatPart {
    pub n: i32,
    pub kind: StatSourceKind,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub card: Option<KrcgId>,
}

/// Public active effect, lasting ash-heap effect, timed modifier, or turn /
/// action / combat restriction visible on the table.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
pub struct ActiveEffectView {
    pub kind: ActiveEffectKind,
    pub scope: ActiveEffectScope,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub card: Option<KrcgId>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub seat: Option<Seat>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub minion: Option<CopyId>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub n: Option<i32>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub detail: Option<String>,
}

/// A physical card: its copy where the viewer may follow it, its KRCG id
/// where the viewer sees its face. A card in another seat's hand, a
/// library or a crypt has neither (a card back).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
pub struct Card {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub copy: Option<CopyId>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub id: Option<KrcgId>,
    /// A crypt card (else a library card), hidden or not.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub crypt: bool,
    /// Its label among the copies of the same card from the same deck the
    /// viewer sees (1, 2…: "Embrace #2"): the lowest number no other
    /// visible copy holds, given as it comes into sight. With `id` only.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub nth: Option<u8>,
    /// A minion's number among the minions of its name the viewer has
    /// met this game, from the second on ("War Ghoul (2)", whatever its
    /// deck), kept once given (an undo takes back those given since); none
    /// for the first, nor a ghoul token. On a minion in the view and on
    /// its entering or leaving play.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub numbered: Option<u8>,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
pub struct SeatView {
    pub seat: Seat,
    pub name: String,
    pub pool: i32,
    /// Victory points, in halves of a point (a survivor at the time limit
    /// scores 1 half).
    pub vp_halves: u32,
    /// Number of turns this seat has started so far.
    #[serde(default)]
    pub turns_taken: u32,
    /// Out of the game: ousted, or withdrawn (`withdrew`).
    pub ousted: bool,
    /// A withdrawal announced and not broken (§1).
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub withdrawing: bool,
    /// Out of the game by a withdrawal.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub withdrew: bool,
    pub edge: bool,
    /// A shattered counter: the pool burned each unlock phase (Shatter
    /// the Gate); omitted with none.
    #[serde(default, skip_serializing_if = "is_zero")]
    pub shattered: u8,
    pub prey: Seat,
    pub predator: Seat,
    /// Top last.
    pub crypt: Vec<Card>,
    /// Top last.
    pub library: Vec<Card>,
    pub hand: Vec<Card>,
    /// The research area (Research): face down, the cards seen by the
    /// seat only, backs to the others.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub research: Vec<Card>,
    pub ash_heap: Vec<Card>,
    pub removed: Vec<Card>,
    pub uncontrolled: Vec<SlotView>,
    /// Library cards in the uncontrolled region with training counters
    /// (Web of Knives Recruit), out of play: `counters` the training
    /// counters.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub training: Vec<InPlayView>,
    pub ready: Vec<MinionView>,
    pub torpor: Vec<MinionView>,
    /// Imbued that lost their last life, controlled, not ready, a life
    /// gained there keeping them in it (rulebook "Appendix: Imbued Rules"
    /// 5).
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub incapacitated: Vec<MinionView>,
    /// Cards in play the seat controls on no minion.
    pub in_play: Vec<InPlayView>,
    /// Cards the seat is playing, not resolved yet.
    pub limbo: Vec<Card>,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
pub struct SlotView {
    pub card: Card,
    pub counters: u8,
    /// A banished vampire, waiting to be influenced out again.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub banished: bool,
    /// The cards it carries there, out of play until it returns.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub cards: Vec<Card>,
}

impl SeatView {
    /// Every minion the seat controls: ready, in torpor, incapacitated.
    pub fn minions(&self) -> impl Iterator<Item = &MinionView> + Clone {
        self.ready
            .iter()
            .chain(&self.torpor)
            .chain(&self.incapacitated)
    }

    /// As `minions`, mutably.
    pub fn minions_mut(&mut self) -> impl Iterator<Item = &mut MinionView> {
        self.ready
            .iter_mut()
            .chain(&mut self.torpor)
            .chain(&mut self.incapacitated)
    }
}

/// A minion: named by its card's copy everywhere (options, events).
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
pub struct MinionView {
    pub card: Card,
    pub kind: MinionKind,
    pub name: String,
    /// Blood (a vampire) or life (an ally).
    pub blood: u8,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub capacity: Option<u8>,
    pub locked: bool,
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub contested: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub title: Option<Title>,
    /// Its live sect (printed, overridden, or considered), absent for
    /// non-vampires or while contested.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub sect: Option<Sect>,
    /// The Methuselah whose ash heap it goes to, when not its controller.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub owner: Option<Seat>,
    pub cards: Vec<InPlayView>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub markers: Vec<Marker>,
    /// Its traits as they stand (Black Hand gained included).
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub traits: Vec<Trait>,
    /// Its live effective Disciplines and virtues (printed, gained, granted,
    /// or lent), absent while contested.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub disciplines: Vec<DisciplineLevel>,
    /// Cards stored on it face down (Hukros), hidden to others, top last.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub stored: Vec<Card>,
    /// Live base strength when differing from printed (superior ally version,
    /// base-strength overrides, or life-scaled strength), absent while
    /// contested.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub strength: Option<u8>,
    /// Live base bleed when differing from printed (superior ally version or
    /// life-scaled bleed), absent while contested.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub bleed: Option<u8>,
    /// Recruited version of a multi-mode ally card (`None` for single-mode
    /// cards, non-allies, or while contested).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub mode: Option<Mode>,
}

/// A vampire's title.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
pub struct Title {
    /// `primogen`, `prince`, `baron`, `justicar`, `inner_circle`,
    /// `archbishop`, `bishop`, `cardinal`, `priscus`, `regent`, `magaji`,
    /// `independent`, `laibon` or `camarilla` (a unique title named in
    /// `of`), `votes` (a title by its votes only).
    pub id: String,
    /// The city (a prince, a baron, an archbishop), the clan (a justicar,
    /// the Inner Circle) or an independent, Laibon or Camarilla title's
    /// name.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub of: Option<String>,
    /// Its votes, when the title says them (`independent`, `laibon`,
    /// `camarilla`, `votes`).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub votes: Option<u8>,
}

/// Public state on a minion beyond blood and cards: counters, marks,
/// effects lasting a while.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
pub struct Marker {
    pub kind: MarkerKind,
    /// The Methuselah it belongs to (corruption counters).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub seat: Option<Seat>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub n: Option<u8>,
    /// The card it comes from.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub card: Option<KrcgId>,
    /// English, when the seat's settings ask for text.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub text: Option<String>,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
pub struct InPlayView {
    pub card: Card,
    pub controller: Seat,
    pub locked: bool,
    #[serde(default, skip_serializing_if = "is_zero")]
    pub counters: u8,
    /// Vandal counters (Dominique), apart from its own.
    #[serde(default, skip_serializing_if = "is_zero")]
    pub vandal: u8,
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub contested: bool,
    /// Cards stored on it (face down ones hidden to others), top last.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub stored: Vec<Card>,
    /// Mode in which this multi-mode card entered play (e.g., superior vs
    /// inferior retainer), absent for single-mode cards or while contested.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub mode: Option<Mode>,
}

fn is_zero(n: &u8) -> bool {
    *n == 0
}

fn is_zero_u32(n: &u32) -> bool {
    *n == 0
}

/// What an action or an option is aimed at: a Methuselah, or a card on
/// the table (a minion, an uncontrolled vampire, a card in play).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum Target {
    Seat { seat: Seat },
    Card { copy: CopyId },
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
pub struct ActionView {
    pub seat: Seat,
    pub acting: CopyId,
    pub kind: ActionKind,
    pub step: ActionStep,
    /// The action card, for a card action.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub card: Option<Card>,
    /// Its mode (Disciplines, level) and X.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub mode: Option<Mode>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub x: Option<u8>,
    /// The card in play granting the action (a location's, an equipment's).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub source: Option<CopyId>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub target: Option<Target>,
    /// The Methuselah bled, for a bleed.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub bleed_target: Option<Seat>,
    /// Methuselahs this action is directed at (`[]` for undirected actions).
    #[serde(default)]
    pub directed_seats: Vec<Seat>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub bleed: Option<u8>,
    pub stealth: i32,
    /// The minion attempting the block, or that blocked, and its intercept.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub blocker: Option<CopyId>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub intercept: Option<i32>,
    /// The second vampire of a joint block attempt (Coterie Tactics), or of
    /// a joint block the one not picked as the blocker.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub joint_blocker: Option<CopyId>,
    /// The Methuselahs who declined to block.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub declined: Vec<Seat>,
    /// The attempt under way is short of the stealth and its Methuselah
    /// passed: blocks are not declined yet, and it declines unless the
    /// table helps the attempt before the round ends.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub declining: bool,
    /// Public source-attributed breakdown summing to `bleed`.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub bleed_breakdown: Vec<StatPart>,
    /// Public source-attributed breakdown summing to `stealth`.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub stealth_breakdown: Vec<StatPart>,
    /// Public source-attributed breakdown summing to `intercept`.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub intercept_breakdown: Vec<StatPart>,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
pub struct CombatView {
    /// The acting minion first.
    pub minions: [CopyId; 2],
    pub round: u8,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub range: Option<Range>,
    /// Each side, the acting minion's first.
    pub sides: Vec<CombatSide>,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
pub struct CombatSide {
    pub minion: CopyId,
    /// Its strike once declared (the blocker chooses knowing the acting
    /// minion's), kept shown once resolved until the next pair.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub strike: Option<Strike>,
    pub maneuvers: u8,
    pub presses: u8,
    /// A minion out of the combat striking beside this one (Winged
    /// Second).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub second: Option<CopyId>,
    /// The second's strike this round, once declared.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub second_strike: Option<Strike>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
pub struct Strike {
    pub kind: StrikeKind,
    /// Damage or blood stolen; in a combat, a damage strike's: what it
    /// inflicts now if it lands, before prevention.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub n: Option<u8>,
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub ranged: bool,
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub aggravated: bool,
    /// The card it comes from (a weapon, a strike card).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub card: Option<KrcgId>,
    /// Resolved this pair: its damage, before prevention.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub resolved: Option<u8>,
    /// English, when the seat's settings ask for text.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub text: Option<String>,
    /// Public source-attributed breakdown summing to `n` for damage strikes.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub breakdown: Vec<StatPart>,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
pub struct ReferendumView {
    pub caller: Seat,
    pub step: ReferendumStep,
    /// The calling minion, if any (a blood hunt's has none).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub calling: Option<CopyId>,
    /// The political card (or what calls it).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub card: Option<KrcgId>,
    /// Standing votes in favor (including the 3-vote prisci block, live
    /// multipliers, and coalition withdrawals).
    pub votes_for: u32,
    /// Standing votes against (including the 3-vote prisci block, live
    /// multipliers, and coalition withdrawals).
    pub votes_against: u32,
    /// Standing prisci sub-referendum ballots in favor (strict majority adds
    /// the 3-vote prisci block to `votes_for`).
    #[serde(default, skip_serializing_if = "is_zero_u32")]
    pub ballots_for: u32,
    /// Standing prisci sub-referendum ballots against (strict majority adds
    /// the 3-vote prisci block to `votes_against`).
    #[serde(default, skip_serializing_if = "is_zero_u32")]
    pub ballots_against: u32,
    pub terms: Terms,
    /// Every vote cast so far, in order.
    pub votes: Vec<Vote>,
}

/// A referendum's terms chosen so far.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
pub struct Terms {
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub seats: Vec<Seat>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub cards: Vec<CopyId>,
    /// Snake_case clan id.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub clan: Option<String>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub allocated: Vec<Allocated>,
    /// The Methuselahs points are still to be allocated to, in order: the
    /// first is allocated to now, the last gets the rest.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub pending: Vec<Seat>,
    /// What the chosen `seats` or `cards` get if the referendum passes.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub effects: Vec<Effect>,
}

/// Points allocated to a Methuselah or a card in play.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
pub struct Allocated {
    pub to: Target,
    pub points: u8,
    /// What each allocated point does to `to` (e.g. `pool` `n` −1 burns
    /// pool, `pool` `n` +1 gains pool, `burn` burns the card).
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub effects: Vec<Effect>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
pub struct Vote {
    pub seat: Seat,
    pub source: VoteSource,
    /// The minion or card in play casting it.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub copy: Option<CopyId>,
    pub favor: bool,
    pub n: u8,
    /// Prisci sub-referendum ballots cast alongside `n`.
    #[serde(default, skip_serializing_if = "is_zero")]
    pub ballots: u8,
    /// An abstention: not tallied.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub canceled: bool,
}
