//! Actions: context (`ctx`), declaration (`declare`), blocking (`blocking`),
//! effects (`effects`), resolution (`resolve`), outcomes (`outcomes`), and
//! minion-phase options/dues (`options`; engine.md §6.5–6.6).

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

pub(crate) use ctx::ActionView;
pub use ctx::{
    is_hunt, ActionCtx, ActionNote, ActionState, Conditional, PsycheNext, QueuedCombat, Rider,
};

/// What a minion phase waits for before it may end (`Engine::dues`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Due {
    /// A vampire that must hunt first (spec §3.1.4).
    Hunt(MinionId),
    Action(MinionId),
    TakeControl(CardId),
    Bleed(MinionId),
}

pub(super) fn lib_requires(card: u16, r: cards::Requirement) -> bool {
    cards::lookup(card).is_some_and(|d| d.modes.first().is_some_and(|m| m.requires.contains(&r)))
}

pub(super) fn is_equipment(card: u16) -> bool {
    LIBRARY[card as usize]
        .types
        .contains(&crate::library::CardType::Equipment)
        && cards::lookup(card).is_some()
}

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
    /// The ally itself locks (when the reduction card is an ally).
    LockBody,
}

/// Action outcome (owner, 2026-09-04): `Fizzled` is successful without
/// effect (cost unpayable at resolution); `Failed` is "not successful".
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Outcome {
    Blocked,
    Failed,
    Successful,
    Fizzled,
}

/// Printed stealth on a card, granted action, or equipment; rulebook +1
/// applies to political cards and undirected actions (spec §3.8.2).
pub(crate) fn printed_stealth(effects: &[Effect]) -> u8 {
    effects
        .iter()
        .map(|e| match e {
            Effect::AddStealth(n) => *n,
            _ => 0,
        })
        .sum()
}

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

pub(crate) fn names_ash_referendum(p: &PlayCtx) -> bool {
    terms_of(p) == Some(cards::Terms::OthersAshReferendum)
}

pub(super) fn names_referendum(p: &PlayCtx) -> bool {
    terms_of(p) == Some(cards::Terms::NamedReferendum)
}

/// Equip directed at the target minion's controller ("the target",
/// rules-digest §3.4; owner 2026-11-19).
pub(super) fn equip_at_target(effects: &[Effect]) -> bool {
    effects.contains(&Effect::EquipOntoTarget) || effects.contains(&Effect::ChooseTarget)
}
