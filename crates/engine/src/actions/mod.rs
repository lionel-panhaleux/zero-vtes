//! Actions: context and live queries (`ctx`), declaration and costs
//! (`declare`), the block loop and reachability (`blocking`), action effects
//! (`effects`), resolution and completion (`resolve`), specialized outcomes
//! and entry/search flows (`outcomes`), and minion-phase options/dues
//! (`options`; engine.md §6.5–6.6).

use crate::cards::{self, Effect, PlayCtx, Target};
use crate::decision::ActionKind;
use crate::ids::{MinionId, SeatId};
use crate::library::LIBRARY;
use crate::state::CardId;

mod blocking;
mod ctx;
mod declare;
mod effects;
mod options;
mod outcomes;
mod resolve;

pub use ctx::{
    is_hunt, ActionCtx, ActionNote, ActionState, Conditional, PsycheNext, QueuedCombat, Rider,
};

/// What a minion phase waits for before it may end (`Engine::dues`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Due {
    /// A vampire that must hunt first (rules-qa 17.2).
    Hunt(MinionId),
    /// A minion's mandatory action, printed (Elen Kamjian) or a card's on
    /// it (Lunatic Eruption).
    Action(MinionId),
    /// A card taking control of its host this phase (Puppet Master).
    TakeControl(CardId),
    /// A vampire that must bleed (Chain of Command).
    Bleed(MinionId),
}

/// Does the card's first mode carry requirement `r`?
pub(super) fn lib_requires(card: u16, r: cards::Requirement) -> bool {
    cards::lookup(card).is_some_and(|d| d.modes.first().is_some_and(|m| m.requires.contains(&r)))
}

/// An equipment card the engine can put in play (it has a definition).
pub(super) fn is_equipment(card: u16) -> bool {
    LIBRARY[card as usize]
        .types
        .contains(&crate::library::CardType::Equipment)
        && cards::lookup(card).is_some()
}

/// The play context of an equipment found in the library and equipped on
/// `acting` (its only mode).
pub(crate) fn found_play(
    seat: SeatId,
    acting: MinionId,
    card: u16,
    copy: crate::copies::CopyId,
) -> PlayCtx {
    PlayCtx {
        copy: crate::copies::Untracked(copy),
        ..PlayCtx::new(seat, card, 0, Some(acting), Target::Minion(acting), 0)
    }
}

/// What a cost reduction takes off (`Engine::discount_kind`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Off {
    /// Blood or pool: the pool if the cost has any (`plays::reduce`).
    Either,
    Blood,
    /// Its counters, as the cost is paid (`Engine::reduced`).
    Counters,
}

/// What becomes of a reduction's card as the cost is paid.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Taken {
    Lock,
    Burned,
    Kept,
    /// The ally that is the card locks (Eccentric Billionaire).
    LockBody,
}

/// How an action ended (owner, 2026-09-04): *fizzled* is successful but
/// without effect, its cost unpayable at resolution; failed: Archon
/// Investigation's "not successful".
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Outcome {
    Blocked,
    Failed,
    Successful,
    Fizzled,
}

/// The stealth an action card, a granted action or an equipment prints ("+1
/// stealth action"); the rulebook's +1 applies to political action cards and
/// the undirected rulebook actions (rules-qa 6.2).
pub(crate) fn printed_stealth(effects: &[Effect]) -> u8 {
    effects
        .iter()
        .map(|e| match e {
            Effect::AddStealth(n) => *n,
            _ => 0,
        })
        .sum()
}

/// Does an action require Discipline `d`, at any level: its card's mode
/// played, or the ability declaring it (`cards::ability_disciplines`)?
pub(crate) fn action_requires_discipline(
    st: &crate::state::GameState,
    card: Option<(u16, u8)>,
    ability: Option<(cards::AbilitySource, u8)>,
    d: &str,
) -> bool {
    card.is_some_and(|(c, mode)| {
        LIBRARY[c as usize].modes[cards::library_mode(c, mode as usize)]
            .tags
            .iter()
            .any(|t| t.eq_ignore_ascii_case(d))
    }) || ability.is_some_and(|(src, ab)| {
        cards::ability_disciplines(src.mode(st, ab)).any(|t| t.eq_ignore_ascii_case(d))
    })
}

/// Taunt the Caged Beast [ANI]'s second target: the predator's vampire its
/// terms picked (`Terms::TauntPair`).
/// The card in play an action burns, read off its card's or granted
/// ability's effects: its target card (Arson, Themistocles), or the card
/// granting a burn-this-card action (Maabara).
pub(super) fn burned_card(
    effects: &[Effect],
    target: Target,
    source: Option<cards::AbilitySource>,
) -> Option<CardId> {
    if effects.contains(&Effect::BurnTargetCard) {
        match target {
            Target::Card(c) => Some(c),
            _ => None,
        }
    } else if effects.contains(&Effect::DeclareAction(ActionKind::BurnCard)) {
        match source {
            Some(cards::AbilitySource::Card(c)) => Some(c),
            _ => None,
        }
    } else {
        None
    }
}

pub(super) fn second_target_of(card: Option<&PlayCtx>) -> Option<MinionId> {
    let p = card?;
    let terms = cards::lookup(p.card)?.modes.get(p.mode as usize)?.terms;
    matches!(
        terms,
        Some(
            cards::Terms::TauntPair
                | cards::Terms::OptionalSecondTarget { .. }
                | cards::Terms::SecondTarget { .. }
        )
    )
    .then_some(p.picks[0])
    .flatten()
}

pub(super) fn terms_of(p: &PlayCtx) -> Option<cards::Terms> {
    cards::lookup(p.card).and_then(|d| d.modes[p.mode as usize].terms)
}

/// Bujo's play: a referendum named in another's ash heap
/// (`Terms::OthersAshReferendum`).
pub(crate) fn names_ash_referendum(p: &PlayCtx) -> bool {
    terms_of(p) == Some(cards::Terms::OthersAshReferendum)
}

/// Charming Lobby's play: a referendum named with it
/// (`Terms::NamedReferendum`).
pub(super) fn names_referendum(p: &PlayCtx) -> bool {
    terms_of(p) == Some(cards::Terms::NamedReferendum)
}

/// An equip directed at its target minion's controller: one putting the
/// card on it (Bloodstone) or choosing it (Incriminating Videotape: "the
/// target", owner 2026-11-19; rules-digest §3.4).
pub(super) fn equip_at_target(effects: &[Effect]) -> bool {
    effects.contains(&Effect::EquipOntoTarget) || effects.contains(&Effect::ChooseTarget)
}
