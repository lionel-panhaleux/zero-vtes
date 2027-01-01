//! Action state (`ActionCtx`, `ActionState`) and live action queries
//! (engine.md §6.5).

use super::{
    action_requires_discipline, burned_card, equip_at_target, second_target_of, terms_of, Outcome,
};
use crate::cards::{self, Effect, PlayCtx, Stat, Target};
use crate::decision::ActionKind;
use crate::explain::{StatSink, StatTerm};
use crate::ids::{MinionId, SeatId};
use crate::library::LIBRARY;
use crate::state::{CardId, TimedStat};
use crate::window::OrderedWindow;

/// Block-attempt phases after as-announced (rulebook "Resolve Any Block
/// Attempts"; spec §2.2): `Open` (A), `Attempt` (B), `Declined` (C).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum ActionState {
    #[default]
    AsAnnounced,
    Open,
    Attempt(MinionId),
    Declined,
    /// Unblocked 1+ bleed pre-resolution; after a "would be successful" card
    /// only more of that kind follow (LSJ 19980105, 20110502, 20050607).
    WouldSucceed,
    /// Blocked pre-combat ("if blocked" effects, then combat or diablerie).
    Blocked(MinionId),
    /// After resolution and queued combats (ANK 20250716; referendums:
    /// spec §3.7.5.1): unlocks, continuations, and post-action combats.
    AfterResolution,
    /// Diablerie (`.0` on `.1`) before its blood hunt (ANK 20201228).
    AfterDiablerie(MinionId, MinionId),
    /// Window before a follow-up combat (`psyche_next`; LSJ 19991025).
    QueuedCombat,
}

/// Combat queued in an action; `after_resolution` waits until action
/// resolution even if blocked (ANK 20250614).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct QueuedCombat {
    pub pair: (MinionId, MinionId),
    pub after_resolution: bool,
}

/// Follow-up combat queued at combat end with routing flags.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct PsycheNext {
    pub pair: [MinionId; 2],
    pub at_resolution: bool,
    pub after_resolution: bool,
    pub queued: bool,
    pub yawp: Option<(MinionId, CardId)>,
}

impl ActionCtx {
    /// Publicly announced action card (hiding a pending named card until
    /// played).
    pub fn public_card(&self) -> Option<PlayCtx> {
        if self.lobby.is_some() && !self.named_played {
            self.lobby
        } else {
            self.card
        }
    }

    /// Drop continuations when another combat follows; only the final combat
    /// may continue the action (ANK 20250613, RTR 20020501).
    pub(crate) fn drop_continuations(&mut self) {
        self.continuation = None;
        self.continue_free = false;
        self.continued = false;
    }

    pub(crate) fn fought(&mut self, pair: [MinionId; 2]) {
        if !self.combats.contains(&pair) {
            self.combats.push(pair);
        }
    }

    pub fn queued_opponent(&self, m: MinionId) -> Option<MinionId> {
        let (n, _) = self
            .psyche_next
            .filter(|_| self.state == ActionState::QueuedCombat)?;
        match n.pair {
            [x, y] if x == m => Some(y),
            [x, y] if y == m => Some(x),
            _ => None,
        }
    }

    /// Acting minion's current opponent (blocker, combat target, or queued).
    pub fn acting_foe(&self, st: &crate::state::GameState) -> Option<MinionId> {
        match self.state {
            ActionState::Blocked(b) => Some(b),
            ActionState::Declined if !self.failed => self.combat_target(st),
            _ => self.queued_opponent(self.acting),
        }
    }

    pub fn about_to_fight(&self, st: &crate::state::GameState, m: MinionId) -> bool {
        match self.state {
            ActionState::Declined => !self.failed && self.combat_target(st) == Some(m),
            _ => self.queued_opponent(m) == Some(self.acting),
        }
    }
}

/// Borrowed `ActionCtx` with an optional hypothetical attempting blocker,
/// avoiding `ActionCtx::clone` during block-reachability checks.
#[derive(Clone, Copy)]
pub(crate) struct ActionView<'a> {
    ctx: &'a ActionCtx,
    attempt: Option<MinionId>,
}

impl<'a> std::ops::Deref for ActionView<'a> {
    type Target = ActionCtx;

    fn deref(&self) -> &ActionCtx {
        self.ctx
    }
}

impl<'a> ActionView<'a> {
    pub(crate) fn live(ctx: &'a ActionCtx) -> Self {
        Self { ctx, attempt: None }
    }

    pub(crate) fn attempting(ctx: &'a ActionCtx, m: MinionId) -> Self {
        Self {
            ctx,
            attempt: Some(m),
        }
    }

    pub(crate) fn state(self) -> ActionState {
        self.attempt.map_or(self.ctx.state, ActionState::Attempt)
    }

    pub(crate) fn blocker(self) -> Option<MinionId> {
        self.attempt.or(self.ctx.blocker)
    }

    pub(crate) fn attempting_minion(self, m: MinionId) -> bool {
        match self.state() {
            ActionState::Attempt(x) => {
                x == m || (self.ctx.state == ActionState::Attempt(x) && self.ctx.joint == Some(m))
            }
            _ => false,
        }
    }

    pub(crate) fn intercept_of(self, st: &crate::state::GameState, m: MinionId) -> i32 {
        match self.attempt {
            Some(x) if self.ctx.state != ActionState::Attempt(x) => self.ctx.own_intercept(st, m),
            _ => self.ctx.intercept_of(st, m),
        }
    }

    pub(crate) fn attempt_intercept(self, st: &crate::state::GameState) -> i32 {
        match self.state() {
            ActionState::Attempt(m) => self.intercept_of(st, m),
            _ => 0,
        }
    }

    pub(crate) fn acting_foe(self, st: &crate::state::GameState) -> Option<MinionId> {
        match self.state() {
            ActionState::Blocked(b) => Some(b),
            ActionState::Declined if !self.ctx.failed => self.ctx.combat_target(st),
            _ => self.queued_opponent(self.ctx.acting),
        }
    }

    pub(crate) fn about_to_fight(self, st: &crate::state::GameState, m: MinionId) -> bool {
        match self.state() {
            ActionState::Declined => !self.ctx.failed && self.ctx.combat_target(st) == Some(m),
            _ => self.queued_opponent(m) == Some(self.ctx.acting),
        }
    }

    pub(crate) fn queued_opponent(self, m: MinionId) -> Option<MinionId> {
        let (n, _) = self
            .ctx
            .psyche_next
            .filter(|_| self.state() == ActionState::QueuedCombat)?;
        match n.pair {
            [x, y] if x == m => Some(y),
            [x, y] if y == m => Some(x),
            _ => None,
        }
    }

    pub(crate) fn condition_holds(
        self,
        st: &crate::state::GameState,
        seat: SeatId,
        on: MinionId,
        requires: &[cards::Requirement],
    ) -> bool {
        requires.iter().all(|&r| {
            cards::holds_for_minion_at(r, st, seat, None, Some(self.ctx.acting), on, Some(self))
        })
    }
}

/// Action-scoped bonus whose condition is evaluated live (ANK 20190416).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Conditional {
    pub stat: cards::Stat,
    pub to: MinionId,
    pub on: MinionId,
    /// Seat whose "you" the condition reads.
    pub seat: SeatId,
    pub requires: &'static [cards::Requirement],
    pub n: i8,
    /// Limited bleed bonus: counts only while active (RTR 20191031).
    pub limited: bool,
}

#[derive(Clone, Debug)]
pub struct ActionNote {
    pub action: Box<ActionCtx>,
    pub directed_seats: crate::ids::SeatSet,
    /// True if resolved (`outcome` set) or cut short (`None`).
    pub ended: bool,
    pub ousted: bool,
}

/// Combat rider with source card tags (`combat::Side::banked_from`).
pub type Rider = (MinionId, cards::BlockRider, &'static [&'static str]);

#[derive(Clone, Debug, Default)]
pub struct ActionCtx {
    pub named_uses: Vec<(MinionId, u16)>,
    /// Conviction named at announcement, burned at resolution (RTR 20111202).
    pub conviction: Option<CardId>,
    /// Discipline named at announcement (rules-digest D1).
    pub named_discipline: Option<&'static str>,
    pub seat: SeatId,
    pub acting: MinionId,
    pub kind: ActionKind,
    pub card: Option<PlayCtx>,
    /// Named referendum play replacing `card`/`source`, placed at action end.
    pub lobby: Option<PlayCtx>,
    pub named_x: Option<u8>,
    pub named_played: bool,
    pub source: Option<cards::AbilitySource>,
    pub ability: Option<u8>,
    /// Announced target for granted actions (directed at controller,
    /// spec §3.1.5).
    pub target: Target,
    pub torpor_target: Option<MinionId>,
    /// Locked minions allowed to block and play Auspex reactions as unlocked.
    pub aus_unlocked: Vec<MinionId>,
    /// Acting minion or leave-torpor blocker that diablerised.
    pub diablerist: Option<MinionId>,
    /// Suspended combat during diablerie/blood hunt: `(state, was_ending)`
    /// (owner 2026-11-11; ANK 20210424).
    pub hunt_in_combat: Option<(ActionState, bool)>,
    pub blocked_env_before_range: u8,
    pub bleed_target: Option<SeatId>,
    /// Next target-changing card is canceled as played (cost still paid).
    pub redirect_shield: bool,
    pub barred_vote_sect: Option<crate::crypt::Sect>,
    /// Actor-borne effect already applied; bars masking (RTR 19980623).
    pub host_card_applied: bool,
    pub base_stealth: u8,
    pub stealth_mods: u8,
    pub action_burn_plus: u8,
    pub stealth_reduce: u8,
    pub allies_cannot_block: bool,
    pub allies_block_only: Option<crate::library::Label>,
    pub barred_for_minion: Vec<(MinionId, u16)>,
    pub joint: Option<MinionId>,
    /// Joint partner not picked as blocker, and prior unlock state
    /// (LSJ 20090309).
    pub joint_blocked: Option<(MinionId, bool)>,
    /// Joint blockers unlocked before block, held until blocker is picked.
    pub joint_unlocked: Vec<MinionId>,
    pub torpor_after: bool,
    pub modifier_intercepts: Vec<CardId>,
    pub holder: Option<MinionId>,
    pub counter_to: Option<CardId>,
    pub strength_bonus: u8,
    pub aggravated_hands: bool,
    pub hand_damage: u8,
    pub bleed_mods: u8,
    /// Cardless bleed `(minion, bleed, stealth)` bonus; not masked
    /// (LSJ 20030922).
    pub cardless_bonus: Option<(MinionId, i8, u8)>,
    /// Tracks unconditional `(limited)` bleed bonus; see `limited_used`.
    pub limited_bleed_used: bool,
    pub bled: u8,
    /// Target-side minion whose failed block lets the acting seat fail action.
    pub bond: Option<MinionId>,
    pub bond_failed: bool,
    pub bond_asked: bool,
    pub extra_hires: u8,
    pub aggravated_as_normal: Vec<MinionId>,
    pub state: ActionState,
    pub window: OrderedWindow,
    pub order: Vec<SeatId>,
    /// Seats that passed with no attempt pending; final (spec §3.3).
    pub declined: Vec<SeatId>,
    pub woken: Vec<MinionId>,
    pub defer_reaction_replacement: bool,
    pub end_on_block: bool,
    /// `(blood, unlock, untitled_blocker)` to cancel combat if blocked.
    pub cancel_combat_if_blocked: Option<(u8, bool, bool)>,
    pub failed: bool,
    pub outcome: Option<Outcome>,
    pub blocker: Option<MinionId>,
    /// `(blood, stealth)` to continue after combat; cleared by
    /// `drop_continuations`.
    pub continuation: Option<(u8, u8)>,
    /// Mandatory free continuation at after-resolution close (rules-qa 132.1).
    pub continue_free: bool,
    pub continued: bool,
    pub played: Vec<(MinionId, &'static str)>,
    pub reactions_by: Vec<(MinionId, u16, u8)>,
    /// Blocker who receives the entrant if this blocked action succeeds.
    pub entrant_to: Option<MinionId>,
    pub nra_seatwide: bool,
    pub played_modes: Vec<(u16, u8)>,
    /// Non-canceled modifiers resolved: `(actor, card, copy, mode)`.
    pub resolved_modifiers: Vec<(MinionId, u16, crate::copies::CopyId, u8)>,
    /// Pool actually lost by bleed target at resolution (LSJ 19970224).
    pub bleed_target_pool_lost: u8,
    pub corrupt_if_successful: u8,
    pub no_gear_intercept: bool,
    pub intercept_reaction_toll: u8,
    pub fail_combat: Option<MinionId>,
    pub no_reaction_powers: Vec<MinionId>,
    pub unlock_at_end_if_blocked: Vec<MinionId>,
    pub bleed_no_pool: bool,
    pub no_blood_hunt: bool,
    pub resolution_combat: Option<MinionId>,
    pub combat_rounds: u8,
    pub ended_combat_early: Vec<MinionId>,
    /// True if any reaction was played this action (canceled or not).
    pub reaction_played: bool,
    pub vampires_cannot_block: bool,
    /// `(max_vampire_cap, max_ally_pool)` barred from blocking.
    pub small_monsters_cannot_block: Option<(u8, u8)>,
    pub small_non_infernal_cannot_block: u8,
    /// Blood vampires burn to attempt block (allies attempt free).
    pub vampire_block_toll: u8,
    pub unblockable: bool,
    pub no_more_modifiers: bool,
    pub titled_cannot_block: bool,
    pub damage_after: crate::combat::Damage,
    pub burn_after_zero_bleed: u8,
    pub burn_after: u8,
    pub lasting_unlock: Option<MinionId>,
    pub bleed_resolved: bool,
    /// Minion attempting while locked (unwoken), for this attempt only
    /// (LSJ 20080605, LSJ 20030227).
    pub locked_attempt: Option<MinionId>,
    /// Torpor action: fizzles if actor leaves torpor before resolution
    /// (ANK 20220218).
    pub from_torpor: bool,
    pub pool_if_successful: u8,
    pub draws_if_passed: Vec<(SeatId, crate::notes::Source)>,
    pub unlock_on_success: bool,
    pub discard_if_successful: Vec<(SeatId, u8)>,
    pub no_unlock: bool,
    pub no_reactions: Vec<MinionId>,
    pub framed: Option<MinionId>,
    /// Temporary ally created to fight blocker (`framed` too); burned after.
    pub statue: Option<MinionId>,
    pub statue_press: bool,
    /// Replacement fighter in block combat resolves with nothing more played
    /// (LSJ 20010806-2, RTR 20040501; not slave rule, ANK 20171212).
    pub combat_at_once: bool,
    pub store_card_on: Option<MinionId>,
    pub idle_weapon: Option<CardId>,
    /// Block combat canceled; action stays blocked with no continuation
    /// (LSJ 20090322).
    pub block_combat_canceled: bool,
    /// `(minion, life)` burned as block combat begins (LSJ 20010716).
    pub burn_life_if_block_combat: Vec<(MinionId, u8)>,
    pub action_x: Option<u8>,
    /// `(held, life_bonus, locks_ally)` attached to recruited ally.
    pub put_on_recruited: Vec<(crate::combat::Held, u8, bool)>,
    pub siphoned: Vec<MinionId>,
    pub referendum_grants: Vec<crate::state::CardId>,
    pub ash_tens_bleed: u8,
    pub enslaving_bleed: Vec<MinionId>,
    pub tolled: Vec<CardId>,
    pub reaction_surcharge: u8,
    /// Blocked action ended before block resolution (no more plays or combat).
    pub ended_early: bool,
    pub canceled: bool,
    /// `(owner, title, capacity)` of minions burned out of combat.
    pub burned_owners: Vec<(SeatId, crate::crypt::Title, Option<u8>)>,
    /// Temporary vampires not entering combat, removed at action end
    /// (LSJ 19991110).
    pub remove_at_end: Vec<MinionId>,
    pub burned_contracted: bool,
    pub watch_damaged: bool,
    /// Blocker's pre-block unlock state, restored if ended early
    /// (LSJ 19980224).
    pub blocker_was_unlocked: bool,
    pub rescue_cost: u8,
    /// Whether once-off reduction was already offered at resolution
    /// (LSJ 20091021-2).
    pub once_off_asked: bool,
    /// Acting minion's share of rescue cost chosen at announcement
    /// (rules-qa 48.8).
    pub rescue_split: Option<u8>,
    pub rescue_gain: u8,
    pub referendum_passed: bool,
    /// True if referendum ran and failed (false if canceled).
    pub referendum_failed: bool,
    pub margin: u32,
    pub bleed_reduce: u8,
    pub card_returned: bool,
    pub card_entered_play: bool,
    pub cost_reduction: u8,
    pub blood_reduction: u8,
    pub counter_payments: Vec<(CardId, u8)>,
    pub named_equip_reduction: u8,
    pub named_equip_blood_reduction: u8,
    pub named_equip_counters: Vec<(CardId, u8)>,
    pub blood_payer: Option<MinionId>,
    /// Giver and announced equipment for `EquipFrom` (rulebook "Equip").
    pub giver: Option<MinionId>,
    pub taken: Vec<CardId>,
    /// In-play abilities used once this action (rules-qa 3.2, 6.6).
    pub abilities_used: Vec<(cards::AbilitySource, u8)>,
    /// Intercept granted for the rest of the action (rules-qa 6.6).
    pub intercept_given: Vec<(MinionId, i8)>,
    pub no_lock_blockers: Vec<MinionId>,
    pub no_combat_ends: Vec<MinionId>,
    /// "If this vampire blocks" riders, re-applied on each block
    /// (LSJ 20010814-2).
    pub block_riders: Vec<Rider>,
    pub barred_blockers: Vec<MinionId>,
    pub barred_seats: Vec<SeatId>,
    /// Disciplines whose lack adds 1 blood per entry to block attempt toll.
    pub veil_thins: Vec<&'static str>,
    pub block_toll_extra: u8,
    /// True if acting seat's prey lost pool during this action (spec §3.7.1).
    pub prey_burned: bool,
    /// Blood-only attempt toll (allies cannot pay).
    pub block_toll_blood: u8,
    /// Combat queued by play; lost if action ends early or fails
    /// (advanced rules 4.9.3; ANK 20250613; LSJ 20090826).
    pub queued_combat: Option<QueuedCombat>,
    /// Queued follow-up combat with `(combat, state_to_restore)`.
    pub psyche_next: Option<(PsycheNext, ActionState)>,
    /// Minion locked when queued combat starts; skipped if ended early
    /// (LSJ 20090531).
    pub lock_at_combat: Option<MinionId>,
    /// Pending end-of-action counter changes `(card, +1/-1)`.
    pub momentum: Vec<(CardId, bool)>,
    /// Queued combat entered after effects; proceeds to after-resolution
    /// (ANK 20250613).
    pub queued_at_resolution: Option<QueuedCombat>,
    pub put_if_bleed_successful: Vec<crate::combat::Held>,
    pub crypt_for_blood: Option<(MinionId, u8)>,
    pub sect_intercept: Vec<(crate::crypt::Sect, i8)>,
    /// `(minion, n)` adding `+n` to acting strike costs if that minion blocks.
    pub strike_toll_if_blocks: Vec<(MinionId, u8)>,
    /// Host of the source card before it burned to declare this action.
    pub burned_source_host: Option<MinionId>,
    /// Political action cost already paid before referendum (LSJ 20080201).
    pub cost_paid_early: bool,
    /// Blood actually paid as costs (excluding continuation burn; PIB 20150725,
    /// LSJ 20100315).
    pub blood_cost: u8,
    pub unlock_paid_by: Vec<(MinionId, u8)>,
    pub lock_failed: bool,
    pub failed_blockers: Vec<MinionId>,
    /// `(minion, attempt_print)` preventing identical retries (rules-qa 48.6).
    pub failed_attempts: Vec<(MinionId, u64)>,
    pub failed_block_fed: Vec<MinionId>,
    /// Forced-attempt library mill owed after forcing card replaces
    /// (ANK 20260317).
    pub library_toll: Vec<(SeatId, u8)>,
    pub blocked_by: Vec<MinionId>,
    /// Minions able to burn 1 blood once for +1 intercept (rules-qa 6.6, 79.1).
    pub burn_for_intercept: Vec<MinionId>,
    pub pool_for_intercept: Vec<(MinionId, SeatId)>,
    pub burn_minions_at_end: Vec<MinionId>,
    pub burn_at_end: Vec<CardId>,
    /// Cards temporarily out of play until the action ends.
    pub return_at_end: Vec<CardId>,
    pub cleaved: Vec<CardId>,
    pub ash_to_hand_on_name: bool,
    /// `(minion, prior_blocks, seat, src)` burning 1 pool if no later block
    /// (ANK 20230319).
    pub pool_if_no_block: Vec<(MinionId, usize, SeatId, crate::notes::Source)>,
    pub last_combat: Option<[MinionId; 2]>,
    /// All pairs that fought in this action (spec §2.3.3).
    pub combats: Vec<[MinionId; 2]>,
    /// Blockers burned at action end regardless of source (D33; spec §2.5.3).
    pub doomed_blockers: Vec<MinionId>,
    /// Cards played in the last combat, once per combat (LSJ 20040617).
    pub combat_played: Vec<(MinionId, u16, crate::copies::CopyId)>,
    pub action_combat_played: Vec<(MinionId, u16, crate::copies::CopyId)>,
    /// `(host, card, chosen)` snapshot from combat start (PIB 20150512).
    pub last_contracts: Vec<(MinionId, crate::state::CardId, Vec<MinionId>)>,
    pub ash_pick: Option<(SeatId, u16)>,
    pub ash_cost_adjust: i8,
    pub named_master: Option<u16>,
    /// Disciplines used by each minion to play cards, even canceled
    /// (ANK 20220411).
    pub disciplines_played: Vec<(MinionId, &'static str)>,
    pub lock_if_no_block: Vec<MinionId>,
    pub hunt_successful: bool,
    pub caller_pool_if_passed: Vec<(u8, crate::notes::Source)>,
    pub lock_if_passed: Vec<MinionId>,
    pub memory: Vec<(SeatId, MinionId)>,
    /// Cards played this action (including canceled): `(minion, card, copy)`.
    pub played_by: Vec<(MinionId, u16, crate::copies::CopyId)>,
    pub hunt_blood: u8,
    pub card_hunt: bool,
    pub mandatory: bool,
    /// Unlock acting minion of this clan after resolution, even if card left
    /// (LSJ 20090216, ANK 20250120).
    pub unlock_if_successful: Option<&'static str>,
    pub unlock_at_end: bool,
    pub animal_boost: Option<(u8, u8)>,
    /// `(vampire, superior)` immune to DOM/PRE reactions (and combat if sup).
    pub clarity: Option<(MinionId, bool)>,
    pub after_block_unlocks: Vec<(MinionId, u8)>,
    pub after_resolution_unlocks: Vec<(MinionId, u8)>,
    /// `(seat, burn_if_unused_card)` paying pool instead of prey.
    pub bleed_payer: Option<(SeatId, Option<CardId>)>,
    pub no_discipline_cards: bool,
    pub modifier_bars: Vec<&'static str>,
    pub no_modifiers: bool,
    pub combat_bars: Vec<&'static str>,
    pub no_edge: bool,
    pub pick_unlocks: (Vec<MinionId>, u8),
    pub dawn_operation: bool,
    /// Slave taking blocked combat; acting unlocks and prior combat riders die
    /// (rulebook "Slave"; advanced rules §5.7.2).
    pub slave: Option<MinionId>,
    /// Minion fighting actor instead of blocker (block still stands).
    pub blocker_stand_in: Option<MinionId>,
    pub stand_in_asked: bool,
    /// Minion fighting blocker instead of actor (actor stays locked).
    pub stand_in: Option<MinionId>,
    pub put_if_no_block: Vec<crate::combat::Held>,
    pub put_on_acting_if_blocks: Vec<crate::combat::Held>,
    /// `(minion, prior_blocks, blood, src)` burned if no later block.
    pub burn_if_no_block: Vec<(MinionId, usize, u8, crate::notes::Source)>,
    pub conditional: Vec<Conditional>,
    pub exchange: Option<(u16, u16)>,
    pub ash_named: Option<u16>,
    pub ash_names: Vec<u16>,
    pub clan_named: Option<&'static str>,
    pub ash_named_mode: Option<u8>,
    pub ash_vampire_named: Option<u16>,
    pub ash_minion_named: Option<(SeatId, u16, bool)>,
    pub card_to_library: bool,
    pub card_to_hand: bool,
    pub card_to_library_top: bool,
    /// If `Some(any)`, move all played cards (`true`) or action card to top.
    pub ash_to_top: Option<bool>,
    /// Cards played this action, canceled included (ANK 20190104).
    pub played_copies: Vec<(SeatId, u16, crate::copies::CopyId)>,
    pub combat_prevents: Vec<(MinionId, u8)>,
    pub burn_if_blocked: Vec<CardId>,
    pub no_combat_if_blocked: bool,
    /// Acting minion went to torpor during this action (ANK 20220218).
    pub actor_torpored: bool,
    pub put_on_equipped: Option<crate::combat::Held>,
    pub uncontrolled_named: Option<(u8, u16)>,
    /// `(prey_slot, own_slot)` uncontrolled `(slot, card)` re-checked at
    /// resolution.
    pub slot_pair: Option<((u8, u16), (u8, u16))>,
    pub slot_steal: Option<(u8, u16, u8)>,
    /// Combat action resolved into combat; ends to after-resolution
    /// (spec §3.7.5; rules-qa 132.1).
    pub resolved: bool,
    /// Bleed resolved for 1+ pool (rulebook "Bleed"; reduced to 0 is not,
    /// advanced rules §3.7.1.2).
    pub bleed_successful: bool,
    pub corruption_fails: u8,
    pub corruption_unlock: u8,
    pub copy_back: Option<u16>,
    pub printed_burned: Vec<MinionId>,
    pub chosen_for: Vec<(CardId, MinionId)>,
    pub class_bars: Vec<(cards::AllyBar, cards::VampireBar)>,
    pub acting_range: Option<crate::combat::Range>,
    pub lock_if_successful: Vec<MinionId>,
    pub all_bleed: i8,
    pub all_strength: i8,
    pub no_weapons: bool,
    pub acting_votes: u8,
    pub younger_blocker_toll: u8,
    pub last_combat_inflicted: Vec<MinionId>,
    pub store_card_in: Option<CardId>,
    /// Acting seat's last pool paid at resolution waits for effect
    /// (`Engine::release_held_oust`; PIB 20130627; ANK 20220210).
    pub oust_held: bool,
}

/// Rulebook or card-granted hunt (LSJ 20050720-2).
pub fn is_hunt(kind: ActionKind, card_hunt: bool) -> bool {
    kind == ActionKind::Hunt || card_hunt
}

impl ActionCtx {
    pub fn is_hunt(&self) -> bool {
        is_hunt(self.kind, self.card_hunt)
    }

    /// Rulebook or card-granted rescue (rules-qa 131.2).
    pub fn is_rescue(&self) -> bool {
        self.kind == ActionKind::Rescue || self.card_effects().contains(&Effect::RescueAction)
    }

    pub(crate) fn bearer_kind(&self) -> ActionKind {
        if self.is_rescue() {
            ActionKind::Rescue
        } else {
            self.kind
        }
    }

    pub fn zero_bleed_burn(&self) -> u8 {
        if self.bleed_resolved && self.bled == 0 {
            self.burn_after_zero_bleed
        } else {
            0
        }
    }

    pub fn hunt_base(&self) -> u8 {
        self.card_effects()
            .iter()
            .find_map(|e| match *e {
                Effect::HuntAt(n) => Some(1 + n),
                Effect::StealBloodFromTarget(n) if self.card_hunt => Some(n),
                Effect::EatAshAlly { blood, .. } => Some(blood),
                _ => None,
            })
            .unwrap_or(1)
    }

    /// Public-state hash for `m`'s block attempt (`tests/elision.rs`);
    /// identical state bars retrying a failed attempt (rules-qa 48.6).
    pub fn attempt_print(&self, st: &crate::state::GameState, m: MinionId) -> u64 {
        use std::hash::{Hash, Hasher};
        let seat = &st.seats[st.minions[m.index()].owner.index()];
        let mut h = std::collections::hash_map::DefaultHasher::new();
        (
            self.stealth(st),
            self.intercept_of(st, m),
            st.minions[m.index()].blood,
            st.minions[m.index()].locked,
            st.cards.iter().filter(|c| c.present()).count(),
            st.seats.iter().map(|s| s.hand.len()).collect::<Vec<_>>(),
            seat.library.len(),
            seat.ash.len(),
        )
            .hash(&mut h);
        h.finish()
    }

    pub fn failed_alike(&self, st: &crate::state::GameState, m: MinionId) -> bool {
        let print = self.attempt_print(st, m);
        self.failed_attempts.contains(&(m, print))
    }

    /// Live action stealth; may be negative (LSJ 20021211; spec §3.2).
    pub fn stealth(&self, st: &crate::state::GameState) -> i32 {
        self.collect_stealth(st, &mut ())
    }

    pub(crate) fn collect_stealth<S: StatSink>(
        &self,
        st: &crate::state::GameState,
        sink: &mut S,
    ) -> i32 {
        let mut total = i32::from(self.base_stealth);
        if S::COLLECTS {
            if self.base_stealth > 0 {
                let term = match (self.public_card(), self.source) {
                    (Some(p), _) => StatTerm::card(p.card, total),
                    (None, Some(cards::AbilitySource::Card(c))) => {
                        StatTerm::card(st.cards[c.index()].card, total)
                    }
                    (None, Some(cards::AbilitySource::Vampire(m))) => {
                        StatTerm::minion(st, m, total)
                    }
                    _ => StatTerm::base(total),
                };
                sink.push(term);
            } else {
                sink.push(StatTerm::base(0));
            }
        }
        let mode = match (self.card, self.source, self.ability) {
            (Some(p), _, _) => cards::lookup(p.card).and_then(|d| d.modes.get(p.mode as usize)),
            (None, Some(src), Some(ab)) => Some(src.mode(st, ab)),
            _ => None,
        };
        let for_clan: i32 = mode.map_or(0, |m| {
            m.effects
                .iter()
                .map(|e| match *e {
                    Effect::If {
                        requires,
                        then: Effect::AddStealth(n),
                        ..
                    } if self.condition_holds(st, self.seat, self.acting, requires) => *n as i32,
                    Effect::StealthForClan { clan, n }
                        if st.minions[self.acting.index()].clan() == Some(clan) =>
                    {
                        n as i32
                    }
                    Effect::StealthForSect { sect, n, except }
                        if (st.sect_of(self.acting) == Some(sect)) != except =>
                    {
                        n as i32
                    }
                    Effect::StealthForTitled(n)
                        if st.title_of(self.acting) != crate::crypt::Title::None =>
                    {
                        n as i32
                    }
                    Effect::StealthIfOwnTarget(n)
                        if match self.target {
                            Target::Card(c) => st.card_controller(c) == self.seat,
                            Target::Minion(m) => st.minions[m.index()].owner == self.seat,
                            _ => false,
                        } =>
                    {
                        n as i32
                    }
                    _ => 0,
                })
                .sum()
        });
        total += for_clan;
        if S::COLLECTS && for_clan != 0 {
            let term = match (self.card, self.source) {
                (Some(p), _) => StatTerm::card(p.card, for_clan),
                (None, Some(cards::AbilitySource::Card(c))) => {
                    StatTerm::card(st.cards[c.index()].card, for_clan)
                }
                (None, Some(cards::AbilitySource::Vampire(m))) => StatTerm::minion(st, m, for_clan),
                _ => StatTerm::signed(for_clan),
            };
            sink.push(term);
        }
        // Timed hunt stealth applies to all hunts, card-granted too
        // (LSJ 20050720-2).
        let hunts: i32 = if self.is_hunt() {
            st.seats
                .iter()
                .map(|s| s.timed.total(TimedStat::HuntStealth))
                .sum()
        } else {
            0
        };
        total += hunts;
        if S::COLLECTS {
            sink.push(StatTerm::signed(hunts));
        }
        let veil = {
            let t = &st.seats[self.seat.index()].timed;
            t.total(TimedStat::MinionActionStealth)
                + if st.minions[self.acting.index()].is_vampire() {
                    t.total(TimedStat::VampireActionStealth)
                } else {
                    0
                }
        };
        total += veil;
        if S::COLLECTS {
            sink.push(StatTerm::signed(veil));
        }
        total += self.stealth_mods as i32;
        if S::COLLECTS && self.stealth_mods > 0 {
            let mut attributed = 0;
            for &(_, card, _, mi) in &self.resolved_modifiers {
                let mod_n: i32 = cards::lookup(card).map_or(0, |d| {
                    d.modes[mi as usize]
                        .effects
                        .iter()
                        .map(|e| match e {
                            Effect::AddStealth(n) => i32::from(*n),
                            _ => 0,
                        })
                        .sum()
                });
                if mod_n != 0 {
                    attributed += mod_n;
                    sink.push(StatTerm::card(card, mod_n));
                }
            }
            sink.push(StatTerm::signed(i32::from(self.stealth_mods) - attributed));
        }
        let cardless = self
            .cardless_bonus
            .filter(|b| b.0 == self.acting)
            .map_or(0, |b| b.2 as i32);
        total += cardless;
        if S::COLLECTS {
            sink.push(StatTerm::signed(cardless));
        }
        for (card, n) in st.bearer_mods(
            self.acting,
            Stat::Stealth,
            self.bearer_kind(),
            self.card_hunt,
        ) {
            total += n;
            if S::COLLECTS {
                sink.push(StatTerm::card(card, n));
            }
        }
        let anarch = if self.requires_anarch(st) {
            st.anarch_action_stealth(self.acting)
        } else {
            0
        };
        total += anarch;
        if S::COLLECTS {
            sink.push(StatTerm::signed(anarch));
        }
        let bh = st.black_hand_stealth(self.acting);
        total += bh;
        if S::COLLECTS {
            sink.push(StatTerm::signed(bh));
        }
        let disc = st.discipline_action_stealth(self.acting, |d| self.requires_discipline(st, d));
        total += disc;
        if S::COLLECTS {
            sink.push(StatTerm::signed(disc));
        }
        let printed = st.printed_mod(self.acting, Stat::Stealth, self.printed_ctx(st, None));
        total += printed;
        if S::COLLECTS && printed != 0 {
            sink.push(StatTerm::minion(st, self.acting, printed));
        }
        let lasting = st.lasting(self.acting).0;
        total += lasting;
        if S::COLLECTS {
            sink.push(StatTerm::signed(lasting));
        }
        let bleed_stealth = self
            .bleed_target
            .filter(|_| self.kind == ActionKind::Bleed)
            .map_or(0, |t| {
                st.link_bonus(self.acting, t) + st.bleed_stealth_against(self.acting, t)
            });
        total += bleed_stealth;
        if S::COLLECTS {
            sink.push(StatTerm::signed(bleed_stealth));
        }
        let directed = if self.directed_seat(st).is_some() {
            st.directed_action_stealth(self.acting)
                + st.prey_directed_stealth(
                    self.seat,
                    self.directed_seats(st),
                    self.kind == ActionKind::Bleed,
                )
        } else {
            0
        };
        total += directed;
        if S::COLLECTS {
            sink.push(StatTerm::signed(directed));
        }
        let reduced = -(self.stealth_reduce as i32);
        total += reduced;
        if S::COLLECTS {
            sink.push(StatTerm::signed(reduced));
        }
        if let Some(cid) = st
            .vampire_making_taxed()
            .filter(|_| self.makes_vampires(st))
        {
            total -= 1;
            if S::COLLECTS {
                sink.push(StatTerm::card(st.cards[cid.index()].card, -1));
            }
        }
        if self.kind == ActionKind::Hunt {
            if let Some(cid) = st.global(cards::Modifier::NoUsualHuntStealth) {
                total -= 1;
                if S::COLLECTS {
                    sink.push(StatTerm::card(st.cards[cid.index()].card, -1));
                }
            }
        }
        total
    }

    pub fn bleed_amount(&self, st: &crate::state::GameState) -> u8 {
        self.collect_bleed(st, &mut ())
    }

    pub(crate) fn collect_bleed<S: StatSink>(
        &self,
        st: &crate::state::GameState,
        sink: &mut S,
    ) -> u8 {
        let base = st.base_bleed(self.acting) as i32;
        if S::COLLECTS {
            sink.push(StatTerm::base(base));
        }
        let mut raw = base;
        let lasting = st.lasting_bleed(self.acting);
        raw += lasting;
        if S::COLLECTS {
            sink.push(StatTerm::signed(lasting));
        }
        let against = self
            .bleed_target
            .map_or(0, |t| st.bleed_against_mod(self.acting, t));
        raw += against;
        if S::COLLECTS {
            sink.push(StatTerm::signed(against));
        }
        let ash = self
            .bleed_target
            .map_or(0, |t| st.seats[t.index()].ash.len() / 10) as i32;
        let ash_bonus = self.ash_tens_bleed as i32 * ash;
        raw += ash_bonus;
        if S::COLLECTS {
            sink.push(StatTerm::signed(ash_bonus));
        }
        let enslaving: i32 = self
            .enslaving_bleed
            .iter()
            .map(|&m| st.ready_of_clan(self.seat, st.slave_clan(m)).count() as i32)
            .sum();
        raw += enslaving;
        if S::COLLECTS {
            sink.push(StatTerm::signed(enslaving));
        }
        raw += self.bleed_mods as i32;
        if S::COLLECTS && self.bleed_mods > 0 {
            let mut attributed = 0;
            for &(_, card, _, mi) in &self.resolved_modifiers {
                let mod_n: i32 = cards::lookup(card).map_or(0, |d| {
                    d.modes[mi as usize]
                        .effects
                        .iter()
                        .map(|e| match e {
                            Effect::BleedMod { n, .. } => i32::from(*n),
                            _ => 0,
                        })
                        .sum()
                });
                if mod_n != 0 {
                    attributed += mod_n;
                    sink.push(StatTerm::card(card, mod_n));
                }
            }
            sink.push(StatTerm::signed(i32::from(self.bleed_mods) - attributed));
        }
        let cardless = self
            .cardless_bonus
            .filter(|b| b.0 == self.acting)
            .map_or(0, |b| b.1 as i32);
        raw += cardless;
        if S::COLLECTS {
            sink.push(StatTerm::signed(cardless));
        }
        let all_bleed = self.all_bleed as i32;
        raw += all_bleed;
        if S::COLLECTS {
            sink.push(StatTerm::signed(all_bleed));
        }
        let cond = self.conditional_bonus(st, cards::Stat::Bleed, None);
        raw += cond;
        if S::COLLECTS {
            sink.push(StatTerm::signed(cond));
        }
        let alone = match (self.source, self.ability) {
            (Some(src), Some(ab)) => src
                .mode(st, ab)
                .effects
                .contains(&Effect::NoOtherEquipmentBleed),
            _ => false,
        };
        for (card, n) in st.bearer_mods(self.acting, Stat::Bleed, self.kind, false) {
            let n = if alone && cards::is_equipment_in_play(card) {
                n.min(0)
            } else {
                n
            };
            raw += n;
            if S::COLLECTS {
                sink.push(StatTerm::card(card, n));
            }
        }
        let printed = st.printed_mod(self.acting, Stat::Bleed, self.printed_ctx(st, None));
        raw += printed;
        if S::COLLECTS && printed != 0 {
            sink.push(StatTerm::minion(st, self.acting, printed));
        }
        if let (Some(src), Some(ab), Some(t)) = (self.source, self.ability, self.bleed_target) {
            let granted: i32 = src
                .mode(st, ab)
                .effects
                .iter()
                .map(|e| match e {
                    Effect::BleedIfTargetHasNoReadyUnlocked(n)
                        if st.ready_unlocked(t).is_empty() =>
                    {
                        *n as i32
                    }
                    Effect::BleedMod { n, .. } => *n as i32,
                    _ => 0,
                })
                .sum();
            raw += granted;
            if S::COLLECTS && granted != 0 {
                let term = match src {
                    cards::AbilitySource::Card(c) => {
                        StatTerm::card(st.cards[c.index()].card, granted)
                    }
                    cards::AbilitySource::Vampire(m) => StatTerm::minion(st, m, granted),
                };
                sink.push(term);
            }
        }
        if let (ActionKind::Bleed, Some(p)) = (self.kind, self.card) {
            let card_bleed: i32 = cards::lookup(p.card).map_or(0, |d| {
                d.modes[p.mode as usize]
                    .effects
                    .iter()
                    .map(|e| match e {
                        Effect::BleedMod { n, .. } => *n as i32,
                        Effect::BleedModX { .. } => p.x as i32,
                        Effect::If {
                            requires,
                            then: Effect::BleedMod { n, .. },
                            ..
                        } if self.condition_holds(st, self.seat, self.acting, requires) => {
                            *n as i32
                        }
                        _ => 0,
                    })
                    .sum()
            });
            raw += card_bleed;
            if S::COLLECTS && card_bleed != 0 {
                sink.push(StatTerm::card(p.card, card_bleed));
            }
        }
        let floored = raw.max(0);
        if S::COLLECTS && floored != raw {
            sink.push(StatTerm::cap(floored - raw));
        }
        let n = (floored as u8).saturating_sub(self.bleed_reduce);
        if S::COLLECTS {
            let actual_reduce = i32::from(n) - floored;
            if actual_reduce != 0 {
                sink.push(StatTerm::reduction(actual_reduce));
            }
        }
        n
    }

    /// Live intercept for `m`'s attempt (including joint partner); not
    /// floored at 0 (spec §3.2).
    pub fn intercept_of(&self, st: &crate::state::GameState, m: MinionId) -> i32 {
        self.collect_intercept(st, m, &mut ())
    }

    pub(crate) fn collect_intercept<S: StatSink>(
        &self,
        st: &crate::state::GameState,
        m: MinionId,
        sink: &mut S,
    ) -> i32 {
        if S::COLLECTS {
            sink.push(StatTerm::base(0));
        }
        let own = self.collect_own_intercept(st, m, sink);
        let joint = match (self.state, self.joint) {
            (ActionState::Attempt(x), Some(j)) if x == m => self.collect_own_intercept(st, j, sink),
            _ => 0,
        };
        own + joint
    }

    pub fn attempting(&self, m: MinionId) -> bool {
        match self.state {
            ActionState::Attempt(x) => x == m || self.joint == Some(m),
            _ => false,
        }
    }

    fn collect_uncapped_own_intercept<S: StatSink>(
        &self,
        st: &crate::state::GameState,
        m: MinionId,
        sink: &mut S,
    ) -> i32 {
        let mut total = match st.minions[m.index()].kind {
            crate::state::MinionKind::Fury { card, .. } => {
                if S::COLLECTS {
                    sink.push(StatTerm::card(card, 2));
                }
                2
            }
            _ => 0,
        };
        total += Self::collect_intercept_mods(st, m, st.minions[self.acting.index()].owner, sink);
        total += self.collect_host_intercept(st, m, sink);
        let given = self.given_intercept(m);
        total += given;
        if S::COLLECTS {
            sink.push(StatTerm::signed(given));
        }
        let sect: i32 = self
            .sect_intercept
            .iter()
            .filter(|&&(sect, _)| st.sect_of(m) == Some(sect))
            .map(|&(_, n)| n as i32)
            .sum();
        total += sect;
        if S::COLLECTS {
            sink.push(StatTerm::signed(sect));
        }
        let cond = self.conditional_bonus(st, cards::Stat::Intercept, Some(m));
        total += cond;
        if S::COLLECTS {
            sink.push(StatTerm::signed(cond));
        }
        total
    }

    pub(crate) fn own_intercept(&self, st: &crate::state::GameState, m: MinionId) -> i32 {
        self.collect_own_intercept(st, m, &mut ())
    }

    fn collect_own_intercept<S: StatSink>(
        &self,
        st: &crate::state::GameState,
        m: MinionId,
        sink: &mut S,
    ) -> i32 {
        let total = self.collect_uncapped_own_intercept(st, m, sink);
        let cap = st.printed_mod(
            m,
            cards::Stat::InterceptCap,
            self.printed_ctx(st, Some(self.acting)),
        );
        if cap > 0 && total > cap {
            if S::COLLECTS {
                sink.push(StatTerm::cap(cap - total));
            }
            cap
        } else {
            total
        }
    }

    /// True if the per-action `(limited)` bleed increase is used
    /// (ANK 20211019-2).
    pub fn limited_used(&self, st: &crate::state::GameState) -> bool {
        self.limited_bleed_used
            || self
                .conditional
                .iter()
                .any(|c| c.limited && self.condition_holds(st, c.seat, c.on, c.requires))
    }

    pub fn condition_holds(
        &self,
        st: &crate::state::GameState,
        seat: SeatId,
        on: MinionId,
        requires: &[cards::Requirement],
    ) -> bool {
        requires
            .iter()
            .all(|&r| cards::holds_for_minion(r, st, seat, None, Some(self.acting), on, Some(self)))
    }

    pub fn conditional_bonus(
        &self,
        st: &crate::state::GameState,
        stat: cards::Stat,
        to: Option<MinionId>,
    ) -> i32 {
        self.conditional
            .iter()
            .filter(|c| c.stat == stat && to.is_none_or(|t| c.to == t))
            .filter(|c| self.condition_holds(st, c.seat, c.on, c.requires))
            .map(|c| c.n as i32)
            .sum()
    }

    pub fn given_intercept(&self, m: MinionId) -> i32 {
        self.intercept_given
            .iter()
            .filter(|(g, _)| *g == m)
            .map(|(_, n)| *n as i32)
            .sum()
    }

    pub fn host_intercept(&self, st: &crate::state::GameState, m: MinionId) -> i32 {
        self.collect_host_intercept(st, m, &mut ())
    }

    fn collect_host_intercept<S: StatSink>(
        &self,
        st: &crate::state::GameState,
        m: MinionId,
        sink: &mut S,
    ) -> i32 {
        let owner = st.minions[m.index()].owner;
        let bleed_at_owner = self.kind == ActionKind::Bleed && self.bleed_target == Some(owner);
        let at_mithraic = match self.target {
            Target::Minion(t) => st.is_mithraic(t),
            Target::Card(c) => {
                let name = crate::library::LIBRARY[st.cards[c.index()].card as usize].name;
                name == "Mithraeum, London, The" || name == "Mithraic Cultist"
            }
            _ => false,
        } && self.directed_seat(st).is_some();
        let lost = |card: u16| self.no_gear_intercept && cards::equipment_or_conviction(card);
        let mut total = 0;
        for l in st
            .borne(m)
            .filter(|l| !lost(st.cards[l.source.index()].card))
        {
            let delta = match l.modifier {
                cards::Modifier::HostInterceptOnBleedAtYou(n) if bleed_at_owner => n as i32,
                cards::Modifier::HostInterceptDirectedAtYou { n, who }
                    if self.directed_seats(st).contains(owner) && who.is(st, m) =>
                {
                    n as i32
                }
                cards::Modifier::HostInterceptVsMithraic(n) if at_mithraic => n as i32,
                cards::Modifier::HostInterceptVsActingClan { n, clan }
                    if st.minions[self.acting.index()].is_vampire()
                        && st.minions[self.acting.index()].clan() == Some(clan) =>
                {
                    n as i32
                }
                cards::Modifier::HostInterceptVsDirected(n) if self.directed_seat(st).is_some() => {
                    n as i32
                }
                cards::Modifier::HostInterceptVsVampires { n, who }
                    if st.minions[self.acting.index()].is_vampire() && who.is(st, m) =>
                {
                    n as i32
                }
                cards::Modifier::HostInterceptVsChosen(n)
                    if st.cards[l.source.index()].chosen.first() == Some(&self.acting) =>
                {
                    n as i32
                }
                // The played mode's Disciplines (rules-digest D29).
                cards::Modifier::HostInterceptOnActionsRequiring { disciplines, n }
                    if disciplines.iter().any(|d| self.requires_discipline(st, d)) =>
                {
                    n as i32
                }
                _ => 0,
            };
            if delta != 0 {
                total += delta;
                if S::COLLECTS {
                    sink.push(StatTerm::card(st.cards[l.source.index()].card, delta));
                }
            }
        }
        for l in st.borne(self.acting) {
            let delta = match l.modifier {
                // Read by the card's controller (LSJ 20090930).
                cards::Modifier::YoungerInterceptAgainstBearer { n, who }
                    if (st.minions[m.index()].is_ally()
                        || st.younger_by(m, self.acting, st.cards[l.source.index()].owner))
                        && who.is(st, self.acting) =>
                {
                    n as i32
                }
                // Only vampire equippers count (rules-digest D16).
                cards::Modifier::ByInterceptVsBearer(n)
                    if st.cards[l.source.index()].by == Some(m)
                        && st.minions[m.index()].is_vampire() =>
                {
                    n as i32
                }
                // Any Methuselah's vampires, never allies (rules-digest D16).
                cards::Modifier::VampiresInterceptVsBearer { n, who }
                    if st.minions[m.index()].is_vampire() && who.is(st, m) =>
                {
                    n as i32
                }
                cards::Modifier::SectInterceptWhileHostBleeds { sect, n }
                    if self.kind == ActionKind::Bleed
                        && st.minions[m.index()].is_vampire()
                        && st.sect_of(m) == Some(sect) =>
                {
                    n as i32
                }
                cards::Modifier::ByInterceptVsBearerBleedingYou(n)
                    if st.cards[l.source.index()].by == Some(m)
                        && st.minions[m.index()].is_vampire()
                        && self.kind == ActionKind::Bleed
                        && self.bleed_target == Some(st.card_controller(l.source)) =>
                {
                    n as i32
                }
                _ => 0,
            };
            if delta != 0 {
                total += delta;
                if S::COLLECTS {
                    sink.push(StatTerm::card(st.cards[l.source.index()].card, delta));
                }
            }
        }
        let printed = st.printed_mod(m, Stat::Intercept, self.printed_ctx(st, Some(self.acting)));
        total += printed;
        if S::COLLECTS && printed != 0 {
            sink.push(StatTerm::minion(st, m, printed));
        }
        let printed_against = st.printed_mod(
            self.acting,
            Stat::InterceptAgainst,
            crate::state::PrintedCtx {
                opponent: Some(m),
                ..self.printed_ctx(st, Some(m))
            },
        );
        total += printed_against;
        if S::COLLECTS && printed_against != 0 {
            sink.push(StatTerm::minion(st, self.acting, printed_against));
        }
        // Allies vs vampires, including Gehenna-immune vampires
        // (LSJ 20081120-2).
        let mut unmasking = 0;
        if st.minions[m.index()].is_ally() && st.minions[self.acting.index()].is_vampire() {
            for l in st.in_play_layers() {
                if let cards::Modifier::AlliesInterceptVsVampires(n) = l.modifier {
                    let delta = n as i32;
                    unmasking += delta;
                    if S::COLLECTS {
                        sink.push(StatTerm::card(st.cards[l.source.index()].card, delta));
                    }
                }
            }
        }
        total += unmasking;
        // Imbued vs monster +1, non-stacking with `AlliesInterceptVsVampires`.
        if unmasking == 0 && st.minions[m.index()].is_imbued() && st.is_monster(self.acting) {
            if let Some(l) = st
                .in_play_layers()
                .find(|l| l.modifier == cards::Modifier::ImbuedInterceptVsMonsters)
            {
                total += 1;
                if S::COLLECTS {
                    sink.push(StatTerm::card(st.cards[l.source.index()].card, 1));
                }
            }
        }
        if st.minions[m.index()].is_imbued() && st.is_monster(self.acting) {
            for l in st.in_play_layers() {
                if let cards::Modifier::ImbuedInterceptVsMonstersMod(n) = l.modifier {
                    let delta = n as i32;
                    total += delta;
                    if S::COLLECTS {
                        sink.push(StatTerm::card(st.cards[l.source.index()].card, delta));
                    }
                }
            }
        }
        for (card, n) in st
            .bearer_mods(m, Stat::Intercept, self.bearer_kind(), self.card_hunt)
            .filter(|&(card, n)| n < 0 || !lost(card))
        {
            total += n;
            if S::COLLECTS {
                sink.push(StatTerm::card(card, n));
            }
        }
        if st.minions[m.index()].is_vampire() {
            for l in st.in_play_layers() {
                if let cards::Modifier::OwnSectInterceptVsTargetingOwnSect { sect, n } = l.modifier
                {
                    if owner == st.card_controller(l.source)
                        && st.sect_of(m) == Some(sect)
                        && self.target_minions().any(|t| {
                            st.minions[t.index()].is_vampire()
                                && st.minions[t.index()].owner == owner
                                && st.sect_of(t) == Some(sect)
                        })
                    {
                        let delta = n as i32;
                        total += delta;
                        if S::COLLECTS {
                            sink.push(StatTerm::card(st.cards[l.source.index()].card, delta));
                        }
                    }
                }
            }
        }
        total
    }

    /// Action requiring/making Anarch (LSJ 20080603, LSJ 20100725,
    /// ANK 20180817, ANK 20250320; spec §3.7; rules-qa 62.21).
    pub fn requires_anarch(&self, st: &crate::state::GameState) -> bool {
        use crate::library::Label;
        if self.kind == ActionKind::BecomeAnarch {
            return true;
        }
        // Check `lobby` (the action card), not the named card (LSJ 20100725).
        if let Some(p) = self.lobby.or(self.card) {
            let labels = LIBRARY[p.card as usize].labels;
            return labels.contains(&Label::RequiresAnarch) || labels.contains(&Label::MakesAnarch);
        }
        if let (Some(src), Some(ab)) = (self.source, self.ability) {
            let mode = src.mode(st, ab);
            return mode.requires.iter().any(|r| {
                matches!(r, cards::Requirement::ActorSectIn(s) if s.contains(&crate::crypt::Sect::Anarch))
            });
        }
        false
    }

    pub fn target_minion(&self) -> Option<MinionId> {
        match (self.kind, self.target) {
            (
                ActionKind::Rescue
                | ActionKind::Diablerie
                | ActionKind::RedListHunt
                | ActionKind::BurnImbued,
                _,
            ) => self.torpor_target,
            (_, Target::Minion(m)) => Some(m),
            _ => None,
        }
    }

    /// Target card in play, or card being burned/stolen.
    pub fn target_card(&self) -> Option<CardId> {
        match (self.kind, self.target, self.source) {
            (_, Target::Card(c), _) => Some(c),
            (ActionKind::BurnCard | ActionKind::StealCard, _, Some(s)) => Some(s.card()),
            _ => None,
        }
    }

    pub fn aims_at(&self, st: &crate::state::GameState, m: MinionId) -> bool {
        let on = |c: CardId| st.cards[c.index()].host == Some(m);
        let at = |t: Target| match t {
            Target::Minion(t) => t == m,
            Target::Card(c) => on(c),
            _ => false,
        };
        self.target_minions().any(|t| t == m)
            || at(self.target)
            || self.card.is_some_and(|p| at(p.target))
            || matches!(self.kind, ActionKind::BurnCard | ActionKind::StealCard)
                && self.source.is_some_and(|s| on(s.card()))
    }

    pub fn target_minions(&self) -> impl Iterator<Item = MinionId> {
        self.target_minion().into_iter().chain(self.second_target())
    }

    /// Action directed at every other Methuselah (PIB 20150821).
    fn at_every_methuselah(&self) -> bool {
        self.card_effects().iter().any(|e| {
            matches!(
                e,
                Effect::DiscardFromAllHands
                    | Effect::ShowHandButOne { every: true }
                    | Effect::EachOtherDiscardsAtRandom(_)
                    | Effect::EachOtherLocksYoungerVampire
                    | Effect::PetraResonance
            )
        })
    }

    /// Peeking predator's and prey's hands targets them.
    fn at_neighbor_hands(&self) -> bool {
        self.card_effects().contains(&Effect::PeekNeighborHands)
    }

    pub fn resolved_modifier(&self, m: MinionId, d: &str) -> Option<(u16, crate::copies::CopyId)> {
        self.resolved_modifiers
            .iter()
            .rev()
            .find(|&&(by, card, _, mode)| by == m && cards::played_tags_require(card, mode, d))
            .map(|&(_, card, copy, _)| (card, copy))
    }

    pub fn card_in_play(&self, st: &crate::state::GameState) -> Option<crate::state::CardId> {
        let p = self.card.filter(|_| self.card_entered_play)?;
        st.cards
            .iter()
            .position(|c| c.card == p.card && *c.copy == *p.copy && c.present() && !c.effect_only)
            .map(|i| crate::state::CardId(i as u32))
    }

    pub fn requires_discipline(&self, st: &crate::state::GameState, d: &str) -> bool {
        action_requires_discipline(
            st,
            self.card.map(|p| (p.card, p.mode)),
            self.source.zip(self.ability),
            d,
        )
    }

    /// Puts a vampire/ghoul in play or counters on uncontrolled
    /// (LSJ 20060414).
    pub fn makes_vampires(&self, st: &crate::state::GameState) -> bool {
        fn adds(e: &Effect) -> bool {
            match e {
                Effect::IfBleedSuccessful(es) => es.iter().any(adds),
                Effect::CountersToUncontrolledTarget
                | Effect::CountersXToUncontrolledTarget
                | Effect::BloodToUncontrolledTarget(_)
                | Effect::UncontrolledSourceBloodToTarget(_)
                | Effect::LockHeldForUncontrolledBloodX(_)
                | Effect::PoolToUncontrolledTarget(_)
                | Effect::HostBloodToUncontrolledTarget(_)
                | Effect::MoveBloodXToUncontrolledTarget
                | Effect::BankBloodAmongUncontrolled { .. }
                | Effect::DistributeToUncontrolled { .. }
                | Effect::BloodToUncontrolledCircle
                | Effect::BloodToEachUncontrolledOfSect(..)
                | Effect::AnarchControllerMayBloodToUncontrolled(_)
                | Effect::GhoulFromLibraryTop(_)
                | Effect::SearchPutInPlayUpToX { vampire: true }
                | Effect::BecomesVampire { .. }
                | Effect::FledglingFromNamedMaster
                | Effect::HeldVampireBecomesGargoyle => true,
                _ => false,
            }
        }
        let effects = self.mode_effects(st);
        // `GreatBeastAtEleven` only on the 11th counter (LSJ 20060815).
        let beast = effects.contains(&Effect::GreatBeastAtEleven)
            && match self.source {
                Some(cards::AbilitySource::Card(c)) => st.cards[c.index()].counters + 1 >= 11,
                _ => st.capacity_of(self.acting).unwrap_or(0) >= 11,
            };
        let ghoul = matches!(self.kind, ActionKind::Employ | ActionKind::Recruit)
            && self.card.is_some_and(|p| {
                LIBRARY[p.card as usize]
                    .labels
                    .contains(&crate::library::Label::Ghoul)
            });
        beast || ghoul || effects.iter().any(adds)
    }

    pub(crate) fn mode_effects(&self, st: &crate::state::GameState) -> &'static [Effect] {
        match (&self.card, self.source, self.ability) {
            (Some(p), _, _) => {
                cards::lookup(p.card).map_or(&[][..], |d| d.modes[p.mode as usize].effects)
            }
            (None, Some(src), Some(ab)) => src.mode(st, ab).effects,
            _ => &[][..],
        }
    }

    /// Employ action (TOM 19960130), excluding requirement-ignoring plays
    /// (ANK 20180817).
    pub fn is_employ_action(&self, st: &crate::state::GameState) -> bool {
        let ignoring = self.card.is_some_and(|p| {
            cards::lookup(p.card).is_some_and(|d| {
                matches!(
                    d.modes[p.mode as usize].terms,
                    Some(cards::Terms::EmployFromHandIgnoring(_))
                )
            })
        });
        self.kind == ActionKind::Employ
            || (!ignoring && self.mode_effects(st).contains(&Effect::EmployNamed))
            || self
                .mode_effects(st)
                .iter()
                .any(|e| matches!(e, Effect::SearchEmploy { .. } | Effect::EmployFromOwnAsh(_)))
    }

    /// Action card recruiting the ally it finds (TOM 19960130).
    pub fn is_search_recruit(&self, st: &crate::state::GameState) -> bool {
        self.mode_effects(st).contains(&Effect::SearchRecruit)
    }

    /// Equip action (rules-digest §3.7; LSJ 20060222, ANK 20170326,
    /// TOM 19960130).
    pub fn is_equip_action(&self, st: &crate::state::GameState) -> bool {
        let effects = self.mode_effects(st);
        matches!(
            self.kind,
            ActionKind::Equip | ActionKind::EquipFound | ActionKind::EquipFrom
        ) || effects.iter().any(|e| {
            matches!(
                e,
                Effect::SearchEquip(_) | Effect::SearchEquipFree(_) | Effect::EquipNamed
            )
        })
    }

    /// Equipment card targeted by this equip action (direct
    /// `ActionKind::Equip`, including "as if from hand" stores per adv. §1.8.2,
    /// or an `Effect::EquipNamed` action card's named card).
    pub fn equip_card(&self, st: &crate::state::GameState) -> Option<u16> {
        if self.kind == ActionKind::Equip {
            self.card.map(|p| p.card)
        } else if self.mode_effects(st).contains(&Effect::EquipNamed) {
            self.card.and_then(|p| p.named).map(|(c, _)| c)
        } else {
            None
        }
    }

    /// Equipment card equipped from hand (or "as if from hand", adv. §1.8.2)
    /// by this action: direct `ActionKind::Equip`, or an `Effect::EquipNamed`
    /// action card once resolved.
    pub fn equipped_from_hand(&self, st: &crate::state::GameState) -> Option<u16> {
        if self.kind == ActionKind::Equip {
            self.card.map(|p| p.card)
        } else if self.is_equip_action(st) {
            st.equipped_named.map(|(c, _)| c)
        } else {
            None
        }
    }

    /// Equipment gained this action on actor, unpinned and not location
    /// (LSJ 20020211).
    pub fn gotten_equipment(&self, st: &crate::state::GameState) -> Vec<CardId> {
        st.equipment_on(self.acting)
            .into_iter()
            .filter(|&c| {
                !st.pinned(c)
                    && (st.cards[c.index()].entered_action == st.action_serial
                        || self.taken.contains(&c))
            })
            .collect()
    }

    pub fn card_effects(&self) -> &'static [Effect] {
        self.card.as_ref().map_or(&[][..], |p| {
            cards::lookup(p.card).map_or(&[][..], |d| d.modes[p.mode as usize].effects)
        })
    }

    pub fn combat_target(&self, st: &crate::state::GameState) -> Option<MinionId> {
        if self.kind == ActionKind::RedListHunt {
            return self.torpor_target;
        }
        let (effects, target) = match (&self.card, self.source, self.ability) {
            (Some(p), _, _) => (
                cards::lookup(p.card).map_or(&[][..], |d| d.modes[p.mode as usize].effects),
                p.target,
            ),
            (None, Some(src), Some(ab)) => (src.mode(st, ab).effects, self.target),
            _ => return None,
        };
        match target {
            Target::Minion(m) if effects.contains(&Effect::EnterCombatWithTarget) => Some(m),
            _ => None,
        }
    }

    pub fn directed_seat(&self, st: &crate::state::GameState) -> Option<SeatId> {
        // Multi-seat actions return prey here; see `directed_seats`.
        if self.at_every_methuselah() || self.at_neighbor_hands() {
            let prey = st.prey(self.seat);
            return (prey != self.seat).then_some(prey);
        }
        if self.card_effects().contains(&Effect::UndirectedAction) {
            return None;
        }
        match self.kind {
            ActionKind::Bleed => self.bleed_target,
            ActionKind::Rescue
            | ActionKind::Diablerie
            | ActionKind::RedListHunt
            | ActionKind::BurnImbued => {
                let t = self.torpor_target.expect("torpor target");
                let owner = st.minions[t.index()].owner;
                (owner != self.seat).then_some(owner)
            }
            ActionKind::BurnCard | ActionKind::StealCard => {
                let controller = st.card_controller(self.source.expect("source").card());
                (controller != self.seat).then_some(controller)
            }
            ActionKind::Employ | ActionKind::Equip => {
                if self.kind == ActionKind::Employ || equip_at_target(self.card_effects()) {
                    match self.card.map(|p| p.target) {
                        Some(Target::Minion(m)) => {
                            let controller = st.minions[m.index()].owner;
                            (controller != self.seat).then_some(controller)
                        }
                        _ => None,
                    }
                } else {
                    None
                }
            }
            ActionKind::Ability
                if self.source.zip(self.ability).is_some_and(|(s, ab)| {
                    s.mode(st, ab)
                        .effects
                        .contains(&Effect::DirectedAtSourceController)
                }) =>
            {
                let controller = st.card_controller(self.source.expect("source").card());
                (controller != self.seat).then_some(controller)
            }
            ActionKind::Card if !self.picked_seats(st).is_empty() => {
                self.picked_seats(st).first().copied()
            }
            ActionKind::Ability | ActionKind::Card => match self.target {
                Target::Minion(m) => {
                    let controller = st.minions[m.index()].owner;
                    (controller != self.seat).then_some(controller)
                }
                Target::Seat(s) => (s != self.seat).then_some(s),
                Target::Card(c) => {
                    let controller = st.card_controller(c);
                    (controller != self.seat).then_some(controller)
                }
                Target::None | Target::Uncontrolled(_) => None,
            },
            ActionKind::Hunt
            | ActionKind::LeaveTorpor
            | ActionKind::Recruit
            | ActionKind::Political
            | ActionKind::EquipFrom
            | ActionKind::EquipFound
            | ActionKind::BecomeAnarch
            | ActionKind::Power => None,
        }
    }

    pub fn directed_seats(&self, st: &crate::state::GameState) -> crate::ids::SeatSet {
        // Multi-seat effects target every other living seat
        // (spec §3.1.4; PIB 20121031).
        if self.at_every_methuselah() {
            return (0..st.seats.len())
                .map(|i| SeatId(i as u8))
                .filter(|&s| s != self.seat && !st.seats[s.index()].ousted)
                .fold(crate::ids::SeatSet::EMPTY, crate::ids::SeatSet::with);
        }
        let set = self
            .directed_seat(st)
            .map_or(crate::ids::SeatSet::EMPTY, crate::ids::SeatSet::single);
        if self.at_neighbor_hands() {
            let predator = st.predator(self.seat);
            return if predator == self.seat {
                set
            } else {
                set.with(predator)
            };
        }
        let set = self
            .picked_seats(st)
            .into_iter()
            .fold(set, crate::ids::SeatSet::with);
        // Also directed at target card's host controller (PIB 20110929).
        let set = match (self.source, self.ability, self.target) {
            (Some(src), Some(ab), Target::Card(c))
                if self.card.is_none()
                    && src
                        .mode(st, ab)
                        .effects
                        .iter()
                        .any(|e| matches!(e, Effect::TargetCardHostBurnsBlood(_))) =>
            {
                match st.cards[c.index()]
                    .host
                    .map(|h| st.minions[h.index()].owner)
                {
                    Some(o) if o != self.seat => set.with(o),
                    _ => set,
                }
            }
            _ => set,
        };
        match self.second_directed_seat(st) {
            Some(s) => set.with(s),
            None => set,
        }
    }

    /// Other seats reached by picks, live and clockwise (RTR 20081119,
    /// ANK 20180917, LSJ 20080809-1; rules-digest D12, D19).
    fn picked_seats(&self, st: &crate::state::GameState) -> Vec<SeatId> {
        let Some(play) = self.card.as_ref() else {
            return Vec::new();
        };
        if self.card_effects().contains(&Effect::LockAllAllies) {
            return st
                .clockwise_from(self.seat)
                .into_iter()
                .filter(|&s| {
                    s != self.seat && st.minions_of(s).any(|m| st.minions[m.index()].is_ally())
                })
                .collect();
        }
        if let Some(label) = self.card_effects().iter().find_map(|e| match *e {
            Effect::BurnOthersInPlayLabeled(label) => Some(label),
            _ => None,
        }) {
            return st
                .clockwise_from(self.seat)
                .into_iter()
                .filter(|&s| {
                    s != self.seat
                        && st.cards.iter().enumerate().any(|(i, c)| {
                            c.present()
                                && !c.effect_only
                                && LIBRARY[c.card as usize].labels.contains(&label)
                                && st.card_controller(CardId(i as u32)) == s
                        })
                })
                .collect();
        }
        if matches!(
            terms_of(play),
            Some(cards::Terms::UncontrolledSourceAny | cards::Terms::PreySlot)
        ) {
            return play
                .ash
                .map(|(s, _)| s)
                .filter(|&s| s != self.seat)
                .into_iter()
                .collect();
        }
        // Controllers of cards requiring `d` (RBK who-may-attempt-to-block).
        if let Some(d) = self.card_effects().iter().find_map(|e| match *e {
            Effect::TakeControlOfAllRequiring(d) => Some(d),
            _ => None,
        }) {
            let filter = cards::CardFilter::Discipline(d);
            return st
                .clockwise_from(self.seat)
                .into_iter()
                .filter(|&s| {
                    s != self.seat
                        && st.cards.iter().enumerate().any(|(i, c)| {
                            c.present()
                                && !c.effect_only
                                && filter.matches(c.card)
                                && st.card_controller(CardId(i as u32)) == s
                        })
                })
                .collect();
        }
        let terms = cards::lookup(play.card).and_then(|d| d.modes[play.mode as usize].terms);
        let minions: Vec<MinionId> = match terms {
            Some(cards::Terms::XMinionPicks { .. } | cards::Terms::MinionPicks { .. }) => play
                .picks
                .iter()
                .flatten()
                .copied()
                .filter(|m| st.minions[m.index()].present())
                .collect(),
            Some(cards::Terms::ChooseYoungerClan) => play
                .clan
                .map(|k| st.younger_of_clan(k, self.acting, self.seat))
                .unwrap_or_default(),
            // Card destination seat (rules-digest D12).
            Some(cards::Terms::CardDestination(_)) => play
                .chosen
                .into_iter()
                .filter(|m| st.minions[m.index()].present())
                .collect(),
            _ => return Vec::new(),
        };
        st.clockwise_from(self.seat)
            .into_iter()
            .filter(|&s| s != self.seat && minions.iter().any(|m| st.minions[m.index()].owner == s))
            .collect()
    }

    /// Second target (action is directed at both; spec §3.1.4).
    pub fn second_target(&self) -> Option<MinionId> {
        second_target_of(self.card.as_ref())
    }

    pub fn second_directed_seat(&self, st: &crate::state::GameState) -> Option<SeatId> {
        self.second_target()
            .map(|m| st.minions[m.index()].owner)
            .filter(|&s| s != self.seat)
    }

    pub fn printed_burn_open(&self, st: &crate::state::GameState, m: MinionId) -> bool {
        !self.printed_burned.contains(&m)
            && st.printed_in_play(cards::Stat::AttemptingBurnsForIntercept)
            && st.printed_mod(
                self.acting,
                cards::Stat::AttemptingBurnsForIntercept,
                self.printed_ctx(st, Some(m)),
            ) > 0
    }

    pub fn printed_ctx(
        &self,
        st: &crate::state::GameState,
        opponent: Option<MinionId>,
    ) -> crate::state::PrintedCtx {
        crate::state::PrintedCtx {
            kind: Some(self.kind),
            card_hunt: self.card_hunt,
            directed: Some(self.directed_seat(st).is_some()),
            opponent,
            card: None,
            target: self.directed_seat(st),
            targets: self.directed_seats(st),
            reacting: false,
            round: 0,
            own_printed: self.source == Some(cards::AbilitySource::Vampire(self.acting)),
            equip_weapon: self.equip_card(st).is_some_and(|c| {
                crate::library::LIBRARY[c as usize]
                    .labels
                    .contains(&crate::library::Label::Weapon)
            }),
            equip_action: self.is_equip_action(st),
            employ_action: self.is_employ_action(st),
            recruit_action: self.is_search_recruit(st),
            enters_combat: self.combat_target(st).is_some(),
            puts_vampire_in_play: cards::puts_vampire_in_play(self.mode_effects(st)),
            target_card: match self.target {
                Target::Card(c) => Some(st.cards[c.index()].card),
                _ => None,
            },
            burned_card: burned_card(self.mode_effects(st), self.target, self.source),
            calling: None,
            referendum_title: None,
            target_minions: [self.target_minion(), self.second_target()],
            master_phase_of: None,
            action_card: self.card.map(|p| (p.card, p.mode)),
            action_ability: self.source.zip(self.ability),
            entrant: &[],
        }
    }

    /// Sum of action intercept layers (`by` reads "younger").
    pub fn intercept_mods(st: &crate::state::GameState, m: MinionId, by: SeatId) -> i32 {
        Self::collect_intercept_mods(st, m, by, &mut ())
    }

    fn collect_intercept_mods<S: StatSink>(
        st: &crate::state::GameState,
        m: MinionId,
        by: SeatId,
        sink: &mut S,
    ) -> i32 {
        let mut total = 0;
        for l in st.layers.iter().filter(|l| st.layer_active(l)) {
            let delta = match l.modifier {
                cards::Modifier::InterceptMod { younger_than, n }
                    if st.ally_or_younger(m, younger_than, by) =>
                {
                    n as i32
                }
                // An ally actor has no capacity: allies only.
                cards::Modifier::InterceptModYoungerThan { than, n }
                    if st.ally_or_younger(m, st.capacity_by(than, by).unwrap_or(0), by) =>
                {
                    n as i32
                }
                cards::Modifier::InterceptModWithout { without, n }
                    if !without.iter().any(|d| st.has_discipline(m, d)) =>
                {
                    n as i32
                }
                cards::Modifier::InterceptModFor {
                    disciplines,
                    subtypes,
                    n,
                } if (st.minions[m.index()].is_vampire()
                    && disciplines.iter().any(|d| st.has_discipline(m, d)))
                    || st.ally_of(m, subtypes) =>
                {
                    n as i32
                }
                cards::Modifier::CorruptedInterceptMod(n)
                    if !st.minions[m.index()].corruption.is_empty() =>
                {
                    n as i32
                }
                cards::Modifier::MonsterInterceptMod(n) if st.is_monster(m) => n as i32,
                cards::Modifier::InterceptModVampiresBelow { capacity, n }
                    if st.minions[m.index()].is_vampire()
                        && st.capacity_by(m, by).is_some_and(|c| c < capacity) =>
                {
                    n as i32
                }
                _ => 0,
            };
            if delta != 0 {
                total += delta;
                if S::COLLECTS {
                    match st.cards.get(l.source.index()).map(|c| c.card) {
                        Some(card) => sink.push(StatTerm::card(card, delta)),
                        None => sink.push(StatTerm::signed(delta)),
                    }
                }
            }
        }
        total
    }

    pub fn attempt_intercept(&self, st: &crate::state::GameState) -> i32 {
        match self.state {
            ActionState::Attempt(m) => self.intercept_of(st, m),
            _ => 0,
        }
    }

    /// Target minion (torpor or direct); targeting a card on a minion does
    /// not target its host (rulebook "Target").
    pub fn directed_minion(&self) -> Option<MinionId> {
        match (self.torpor_target, self.target) {
            (Some(t), _) | (None, Target::Minion(t)) => Some(t),
            _ => None,
        }
    }

    /// Begin `m`'s block attempt, failing any replaced one
    /// (rules-qa 48.3, 48.6).
    pub(super) fn attempt(&mut self, st: &crate::state::GameState, m: MinionId) {
        if let ActionState::Attempt(x) = self.state {
            self.record_failed_with_joint(st, x, false);
        }
        self.joint = None;
        self.state = ActionState::Attempt(m);
    }

    pub(super) fn record_failed_with_joint(
        &mut self,
        st: &crate::state::GameState,
        m: MinionId,
        barred: bool,
    ) {
        self.record_failed(st, m, barred);
        if let Some(j) = self.joint.take() {
            self.record_failed(st, j, barred);
        }
    }

    /// Record failed attempt (rules-qa 48.6); `barred` prevents further
    /// attempts.
    pub(super) fn record_failed(
        &mut self,
        st: &crate::state::GameState,
        m: MinionId,
        barred: bool,
    ) {
        if self.bond == Some(m) {
            self.bond_failed = true;
        }
        if barred {
            self.barred_blockers.push(m);
        }
        let print = self.attempt_print(st, m);
        self.failed_attempts.push((m, print));
        if self.lock_failed {
            self.failed_blockers.push(m);
        }
    }

    /// Fail current attempt by effect/lock, returning impulse to actor
    /// (spec §2.1.1).
    pub(super) fn attempt_failed(&mut self, st: &crate::state::GameState, barred: bool) {
        let ActionState::Attempt(m) = self.state else {
            return;
        };
        self.record_failed_with_joint(st, m, barred);
        self.state = ActionState::Open;
        self.fresh_window();
    }

    pub(crate) fn blocks_locked(&self, st: &crate::state::GameState, m: MinionId) -> bool {
        st.minions[self.acting.index()].is_vampire()
            && st.borne(m).any(|l| {
                matches!(l.modifier, cards::Modifier::HostBlocksVampiresLocked(who) if who.is(st, m))
            })
    }

    pub(crate) fn fail_attempt(&mut self, st: &crate::state::GameState) {
        self.attempt_failed(st, false);
    }

    pub(crate) fn fresh_window(&mut self) {
        self.window = OrderedWindow::new(self.order.clone());
    }

    /// True if current attempt is short and its owner passed (rules-qa 82.1).
    pub fn declining(&self, st: &crate::state::GameState) -> bool {
        let ActionState::Attempt(m) = self.state else {
            return false;
        };
        self.intercept_of(st, m) < self.stealth(st)
            && self.window.passed(st.minions[m.index()].owner)
    }
}
