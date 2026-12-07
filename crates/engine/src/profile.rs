//! Per-seat public play counts (`Engine::profiles`; DESIGN §5) from
//! `game::public_choice` and public outcomes.

use crate::cards::Effect;
use crate::decision::{ActionKind, Choice};
use crate::game::Engine;
use crate::ids::{MinionId, SeatId};
use crate::library::{CardType, LIBRARY};

/// What a profile counts, in `PROFILE`'s order: the observations read
/// it by position (`zvtes_env::context::names`, appended at its end: a
/// new count after the context's last group goes there, not here).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[repr(usize)]
pub enum Count {
    PlaysAction,
    PlaysModifier,
    PlaysReaction,
    PlaysCombat,
    PlaysPolitical,
    PlaysMaster,
    PlaysOther,
    Bleeds,
    Hunts,
    PoliticalActions,
    Rushes,
    Builds,
    OtherActions,
    Blocks,
    Strikes,
    BlocksLanded,
    PoolBled,
    StealthShown,
    InterceptShown,
    /// Every action declared (cards, abilities, the Red List hunt).
    Actions,
    /// Another seat's action hindered by a card this seat played: canceled,
    /// failed, ended unblocked, a bleed bounced or cut to nothing
    /// (`Engine::hinder`).
    Hindrances,
}

pub const PROFILE: [&str; 21] = [
    "plays_action",
    "plays_modifier",
    "plays_reaction",
    "plays_combat",
    "plays_political",
    "plays_master",
    "plays_other",
    "bleeds",
    "hunts",
    "political_actions",
    "rushes",
    "builds",
    "other_actions",
    "blocks",
    "strikes",
    "blocks_landed",
    "pool_bled",
    "stealth_shown",
    "intercept_shown",
    "actions",
    "hindrances",
];

const _: () = assert!(PROFILE.len() == Count::Hindrances as usize + 1 && PROFILE.len() <= 32);

#[derive(Clone, Debug, Default, PartialEq, Eq)]
#[cfg_attr(feature = "snapshot", derive(serde::Serialize, serde::Deserialize))]
#[cfg_attr(feature = "snapshot", serde(default))]
pub struct Profile {
    #[cfg_attr(feature = "snapshot", serde(with = "crate::snapshot::profile_counts"))]
    pub counts: [u16; PROFILE.len()],
    pub max_action_stealth: u8,
    pub max_block_intercept: u8,
    pub max_bleed_declared: u8,
    pub bleed_declared_sum: u32,
    pub bleed_declared_count: u16,
    pub vote_pool_burned: u16,
    pub draws_since_combat: u16,
}

impl Profile {
    pub fn add(&mut self, k: Count, n: u16) {
        let c = &mut self.counts[k as usize];
        *c = c.saturating_add(n);
    }

    pub fn get(&self, k: Count) -> u16 {
        self.counts[k as usize]
    }

    pub fn add_all(&mut self, set: Counts) {
        for (i, c) in self.counts.iter_mut().enumerate() {
            if set.0 & (1 << i) != 0 {
                *c = c.saturating_add(1);
            }
        }
    }

    pub fn record_action_stealth(&mut self, stealth: i32) {
        let s = stealth.clamp(0, u8::MAX as i32) as u8;
        self.max_action_stealth = self.max_action_stealth.max(s);
    }

    pub fn record_block_intercept(&mut self, intercept: i32) {
        let v = intercept.clamp(0, u8::MAX as i32) as u8;
        self.max_block_intercept = self.max_block_intercept.max(v);
    }

    pub fn record_bleed_declared(&mut self, amount: u8) {
        self.max_bleed_declared = self.max_bleed_declared.max(amount);
        self.bleed_declared_sum = self.bleed_declared_sum.saturating_add(u32::from(amount));
        self.bleed_declared_count = self.bleed_declared_count.saturating_add(1);
    }

    pub fn mean_bleed_declared(&self) -> f32 {
        if self.bleed_declared_count == 0 {
            0.0
        } else {
            self.bleed_declared_sum as f32 / self.bleed_declared_count as f32
        }
    }

    pub fn record_vote_pool_burned(&mut self, burned: u16) {
        self.vote_pool_burned = self.vote_pool_burned.saturating_add(burned);
    }

    pub fn record_draw(&mut self) {
        self.draws_since_combat = self.draws_since_combat.saturating_add(1);
    }

    pub fn reset_draws_since_combat(&mut self) {
        self.draws_since_combat = 0;
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Counts(u32);

impl Counts {
    pub fn push(&mut self, k: Count) {
        self.0 |= 1 << k as usize;
    }
}

/// Counts for public `choice` by `seat` (evaluated before it applies so
/// hand indices still resolve).
pub fn counts(e: &Engine, seat: SeatId, choice: &Choice) -> Counts {
    let mut out = Counts::default();
    if rush(e, seat, choice).is_some() {
        out.push(Count::Rushes);
    }
    match *choice {
        Choice::Play { card, mode, .. } => {
            let id = e.playable_card(seat, card);
            out.push(match LIBRARY[id as usize].types.first() {
                Some(CardType::Action) => Count::PlaysAction,
                Some(CardType::ActionModifier) => Count::PlaysModifier,
                Some(CardType::Reaction) => Count::PlaysReaction,
                Some(CardType::Combat) => Count::PlaysCombat,
                Some(CardType::PoliticalAction) => Count::PlaysPolitical,
                Some(CardType::Master) => Count::PlaysMaster,
                _ => Count::PlaysOther,
            });
            let effects = crate::cards::lookup(id)
                .and_then(|d| d.modes.get(mode as usize))
                .map_or(&[][..], |m| m.effects);
            if effects.iter().any(|f| {
                matches!(
                    f,
                    Effect::AddStealth(_)
                        | Effect::StealthForNextActions
                        | Effect::StealthPerPick
                        | Effect::HuntStealthUntilUnlock(_)
                )
            }) {
                out.push(Count::StealthShown);
            }
            if effects.iter().any(|f| {
                matches!(
                    f,
                    Effect::AddIntercept(_)
                        | Effect::AttemptingIntercept(_)
                        | Effect::AttemptingVampireIntercept(_)
                        | Effect::AddInterceptX
                        | Effect::CircleIntercept { .. }
                )
            }) {
                out.push(Count::InterceptShown);
            }
        }
        Choice::TakeAction { action, .. } => out.push(match action {
            ActionKind::Bleed => Count::Bleeds,
            ActionKind::Hunt => Count::Hunts,
            ActionKind::Political => Count::PoliticalActions,
            ActionKind::RedListHunt => return out,
            ActionKind::Employ | ActionKind::Recruit | ActionKind::Equip => Count::Builds,
            _ => Count::OtherActions,
        }),
        Choice::DeclareBlock { .. } => out.push(Count::Blocks),
        Choice::HandStrike
        | Choice::RoundStrike { .. }
        | Choice::CommittedStrike
        | Choice::BurnWeaponStrike { .. } => out.push(Count::Strikes),
        _ => {}
    }
    out
}

/// Target minion if `o` declares a rush (`Effect::EnterCombatWithTarget`
/// or Red List hunt; excludes reaction or other queued combats).
pub fn rush(e: &Engine, seat: SeatId, o: &Choice) -> Option<MinionId> {
    use crate::cards::Target;
    let (effects, target): (&[Effect], Target) = match *o {
        Choice::TakeAction {
            action: ActionKind::RedListHunt,
            target,
            ..
        } => return target,
        Choice::Play {
            card, mode, target, ..
        } => (
            crate::cards::lookup(e.playable_card(seat, card))
                .and_then(|d| d.modes.get(mode as usize))
                .map_or(&[], |m| m.effects),
            target,
        ),
        Choice::UseAbility {
            source,
            ability,
            target,
            ..
        } => (
            source
                .abilities(&e.state)
                .get(ability as usize)
                .map_or(&[], |m| m.effects),
            target,
        ),
        _ => return None,
    };
    match target {
        Target::Minion(m) if effects.contains(&Effect::EnterCombatWithTarget) => Some(m),
        _ => None,
    }
}
