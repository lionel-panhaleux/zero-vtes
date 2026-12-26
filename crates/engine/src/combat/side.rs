//! Per-combatant state (`Side`, `StrikeState`, `PendingDamage`, `Damage`,
//! `Held`, `Bank`, `StrikeUndo`; engine.md §6.7).

use super::{requires_any, CombatCtx};
use crate::cards::{self, PlayCtx, StrikeKind};
use crate::ids::{MinionId, SeatId};
use crate::notes::Source;
use crate::state::{CardId, GameState};

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
#[cfg_attr(feature = "export", derive(serde::Serialize, schemars::JsonSchema))]
pub enum Range {
    #[default]
    Close,
    Long,
}

/// Narrator record when `Engine::notes` is on (even if all windows elide).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CombatNote {
    /// The acting side first.
    Begins {
        minions: [MinionId; 2],
    },
    /// Resolved strike pair (`pair` 0 normal): pre-prevention `damage` (with
    /// retainers/env), `strike_damage` share, and pre-resolution `told`.
    Strikes {
        minions: [MinionId; 2],
        round: u8,
        pair: u8,
        range: Range,
        strikes: [Option<StrikeKind>; 2],
        told: [Option<StrikeHit>; 2],
        damage: [u8; 2],
        strike_damage: [u8; 2],
    },
    Ends {
        minions: [MinionId; 2],
    },
}

/// Resolved strike summary for the current pair, kept on `CombatCtx` until
/// the next pair or round begins.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ResolvedStrikes {
    pub minions: [MinionId; 2],
    pub round: u8,
    pub pair: u8,
    pub range: Range,
    pub strikes: [Option<StrikeKind>; 2],
    pub told: [Option<StrikeHit>; 2],
    pub damage: [u8; 2],
    pub strike_damage: [u8; 2],
}

impl ResolvedStrikes {
    pub(super) fn into_note(self) -> CombatNote {
        CombatNote::Strikes {
            minions: self.minions,
            round: self.round,
            pair: self.pair,
            range: self.range,
            strikes: self.strikes,
            told: self.told,
            damage: self.damage,
            strike_damage: self.strike_damage,
        }
    }

    /// Merge a held-strike pass into the preceding first-strike pass.
    pub(super) fn merge(self, held: Self) -> Self {
        let now: [bool; 2] = std::array::from_fn(|i| held.strikes[i].is_some());
        let pick = |i: usize| if now[i] { 1 } else { 0 };
        Self {
            strikes: std::array::from_fn(|i| [self.strikes[i], held.strikes[i]][pick(i)]),
            told: std::array::from_fn(|i| [self.told[i], held.told[i]][pick(i)]),
            damage: std::array::from_fn(|i| self.damage[i] + held.damage[i]),
            strike_damage: std::array::from_fn(|i| self.strike_damage[i] + held.strike_damage[i]),
            ..held
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct StrikeHit {
    pub n: u8,
    pub aggravated: bool,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Damage {
    pub normal: u8,
    pub aggravated: u8,
    /// Gun-strike share of `normal`; non-gun prevention takes non-gun points
    /// first.
    pub gun: u8,
    /// Gun-strike share of `aggravated`.
    pub gun_aggravated: u8,
}

impl Damage {
    pub fn total(&self) -> u8 {
        self.normal + self.aggravated
    }

    pub(super) fn add(&mut self, n: u8, aggravated: bool) {
        if aggravated {
            self.aggravated += n;
        } else {
            self.normal += n;
        }
    }

    /// Prevent up to `n` points, aggravated first when allowed; returns
    /// what was prevented (a partial cover is `Step::Allocate`, spec §4.5.2).
    pub(super) fn prevent(&mut self, n: u8, aggravated_ok: bool) -> u8 {
        let mut left = n;
        if aggravated_ok {
            let a = left.min(self.aggravated);
            self.aggravated -= a;
            self.gun_aggravated = self.gun_aggravated.min(self.aggravated);
            left -= a;
        }
        let b = left.min(self.normal);
        self.normal -= b;
        self.gun = self.gun.min(self.normal);
        n - (left - b)
    }

    pub(crate) fn prevent_aggravated(&mut self, n: u8) {
        self.aggravated -= n.min(self.aggravated);
        self.gun_aggravated = self.gun_aggravated.min(self.aggravated);
    }

    pub(crate) fn prevent_gun(&mut self, n: u8) {
        let a = n.min(self.gun_aggravated);
        self.gun_aggravated -= a;
        self.aggravated -= a;
        let p = (n - a).min(self.gun);
        self.gun -= p;
        self.normal -= p;
    }

    pub(super) fn prevent_non_gun(&mut self, n: u8) {
        let a = n.min(self.aggravated - self.gun_aggravated);
        self.aggravated -= a;
        let b = (n - a).min(self.normal - self.gun);
        self.normal -= b;
    }
}

/// Damage staged for prevention and resolution on one combatant side.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct PendingDamage {
    pub damage: Damage,
    pub strike: Damage,
    pub unpreventable: u8,
    pub unpreventable_aggravated: u8,
    pub unpreventable_strike_hit: (u8, u8),
    pub hardened: u8,
    pub keep_normal: u8,
    pub from_retainers: u8,
}

impl std::ops::Deref for PendingDamage {
    type Target = Damage;

    fn deref(&self) -> &Damage {
        &self.damage
    }
}

impl std::ops::DerefMut for PendingDamage {
    fn deref_mut(&mut self) -> &mut Damage {
        &mut self.damage
    }
}

impl PendingDamage {
    pub(super) fn merge(&mut self, other: Self) {
        self.keep_normal =
            self.keep_normal.min(self.damage.normal) + other.keep_normal.min(other.damage.normal);
        self.damage.normal += other.damage.normal;
        self.damage.aggravated += other.damage.aggravated;
        self.damage.gun += other.damage.gun;
        self.damage.gun_aggravated += other.damage.gun_aggravated;
        self.strike.normal += other.strike.normal;
        self.strike.aggravated += other.strike.aggravated;
        self.strike.gun += other.strike.gun;
        self.strike.gun_aggravated += other.strike.gun_aggravated;
        self.unpreventable += other.unpreventable;
        self.unpreventable_aggravated += other.unpreventable_aggravated;
        self.unpreventable_strike_hit.0 += other.unpreventable_strike_hit.0;
        self.unpreventable_strike_hit.1 += other.unpreventable_strike_hit.1;
        self.hardened += other.hardened;
        self.from_retainers += other.from_retainers;
    }
}

/// Strike-scoped state on one combatant side; quarantined whole in
/// `CombatCtx::held_strike` when a first strike delays resolution.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct StrikeState {
    /// Chosen strike this pair (`None` with `chosen` = no strike).
    pub strike: Option<StrikeKind>,
    pub strike_source: Option<CardId>,
    pub strike_play: Option<(u16, u8)>,
    pub strike_copy: crate::copies::Untracked<crate::copies::CopyId>,
    /// Retainer targeted by this ranged strike at long range (rulebook
    /// "Retainers and Combat").
    pub strike_at: Option<CardId>,
    pub strike_at_second: bool,
    pub strike_weapon: Option<CardId>,
    pub fortitude_proof: bool,
    pub equipment_proof: bool,
    pub nullifies_weapons: bool,
    pub undodgeable_strike: bool,
    pub aggravated_strike: bool,
    pub retainer_strike_damage: u8,
    pub retainer_strike_aggravated: bool,
    pub retainer_strike_own: bool,
    pub never_aggravated: bool,
    pub unpreventable_if_black_hand: bool,
    /// Aim window after strike choice passed (owner 2026-10-11).
    pub aim_declined: bool,
    /// True if an aim was played on this strike, even if canceled (LSJ
    /// 20100511).
    pub aim_played: bool,
    pub first_strike: bool,
    pub steal_card_on_hit: Option<CardId>,
    pub strike_zero: bool,
    pub ends_unless_dodged: bool,
    pub redirect_rider: Option<MinionId>,
    pub unpreventable_strike: bool,
    pub bars_strikes_on_hit: bool,
    pub dodged_rider: u8,
    pub also_dodges: bool,
    pub burn_self_rider: bool,
    pub unlock_opponent_rider: bool,
    pub preventable_only_by: Option<&'static [&'static str]>,
    pub strike_harmless: bool,
    pub plus_vs_ally: u8,
    pub strike_extra_normal: u8,
    /// Close-range hand/melee damage played as ranged; not a hand strike
    /// (RTR 20010711).
    pub as_ranged: bool,
    /// `(n, close_only, aggravated)` self-damage on this round's strike.
    pub self_strike_damage: Option<(u8, bool, bool)>,
    pub held: Option<Held>,
    pub held_self: Option<Held>,
    /// Held placement enforces uniqueness per minion name (spec §1.1.3).
    pub held_only_one: bool,
    pub liquefy_rider: Option<u8>,
    pub distill_rider: Option<u8>,
    pub diablerie_rider: bool,
    pub stuns_on_hit: bool,
    pub burns_ally_on_hit: bool,
    pub burns_electronic: bool,
    pub press_damage_rider: Option<(u8, bool, bool)>,
    pub continue_rider: Option<(u8, u8)>,
    pub continue_free: bool,
    pub after_damage_rider: Option<u8>,
    pub after_damage_any: bool,
    pub after_stun_rider: bool,
    /// `(held, burn_blood, lock, close_only, only_one)` placed on hit after
    /// combat.
    pub after_put_rider: Option<(Held, u8, bool, bool, bool)>,
    pub after_burn_rider: Option<u8>,
    pub after_gain_rider: Option<(u8, Source)>,
    pub aim: u8,
    pub aim_no_press: bool,
    pub aim_hits: Vec<cards::AimHit>,
    pub strike_cap: Option<u8>,
    pub burn_ally_later: bool,
    pub torpor_at_unlock: Option<Held>,
    pub pool_if_burned: Option<(u8, Source)>,
    pub ends_combat_after: bool,
}

/// Strike choice undo bounds (`pre` to `post`); cancel reverts only changes
/// within that span (RTR 20040501).
#[derive(Clone, Debug)]
pub struct StrikeUndo {
    pub(super) pre: StrikeSnap,
    pub(super) post: Option<StrikeSnap>,
}

#[derive(Clone, Debug)]
pub(super) struct StrikeSnap {
    pub(super) side: Side,
    pub(super) opposing: Side,
    pub(super) after_combat: usize,
    pub(super) torpor_after_combat: usize,
    pub(super) next_round_range: Option<Range>,
    pub(super) next_round_hand_only: bool,
}

impl StrikeSnap {
    pub(super) fn of(c: &CombatCtx, i: usize) -> Self {
        StrikeSnap {
            side: c.sides[i].clone(),
            opposing: c.sides[1 - i].clone(),
            after_combat: c.after_combat.len(),
            torpor_after_combat: c.torpor_after_combat.len(),
            next_round_range: c.next_round_range,
            next_round_hand_only: c.next_round_hand_only,
        }
    }
}

/// Revert fields that changed `pre` -> `post` and still match `post`.
/// Exhaustive on `$ty` so new fields fail to compile until listed.
macro_rules! revert_fields {
    ($ty:ident, $cur:expr, $pre:expr, $post:expr; $($sub:ident => $fn:ident),*; $($f:ident),* $(,)?) => {{
        let (cur, pre, post): (&mut $ty, &$ty, &$ty) = ($cur, $pre, $post);
        let $ty { $($sub: _,)* $($f: _),* } = post;
        $(
            $fn(&mut cur.$sub, &pre.$sub, &post.$sub);
        )*
        $(
            if pre.$f != post.$f && cur.$f == post.$f {
                cur.$f = pre.$f.clone();
            }
        )*
    }};
}

pub(super) fn drain_span<T>(v: &mut Vec<T>, a: usize, b: usize) {
    let a = a.min(v.len());
    let b = b.clamp(a, v.len());
    v.drain(a..b);
}

fn revert_pending_damage(cur: &mut PendingDamage, pre: &PendingDamage, post: &PendingDamage) {
    revert_fields!(PendingDamage, cur, pre, post; ;
        damage,
        strike,
        unpreventable,
        unpreventable_aggravated,
        unpreventable_strike_hit,
        hardened,
        keep_normal,
        from_retainers,
    );
}

fn revert_strike_state(cur: &mut StrikeState, pre: &StrikeState, post: &StrikeState) {
    revert_fields!(StrikeState, cur, pre, post; ;
        strike,
        strike_source,
        strike_play,
        strike_copy,
        strike_at,
        strike_at_second,
        strike_weapon,
        fortitude_proof,
        equipment_proof,
        nullifies_weapons,
        undodgeable_strike,
        aggravated_strike,
        retainer_strike_damage,
        retainer_strike_aggravated,
        retainer_strike_own,
        never_aggravated,
        unpreventable_if_black_hand,
        aim_declined,
        aim_played,
        first_strike,
        steal_card_on_hit,
        strike_zero,
        ends_unless_dodged,
        redirect_rider,
        unpreventable_strike,
        bars_strikes_on_hit,
        dodged_rider,
        also_dodges,
        burn_self_rider,
        unlock_opponent_rider,
        preventable_only_by,
        strike_harmless,
        plus_vs_ally,
        strike_extra_normal,
        as_ranged,
        self_strike_damage,
        held,
        held_self,
        held_only_one,
        liquefy_rider,
        distill_rider,
        diablerie_rider,
        stuns_on_hit,
        burns_ally_on_hit,
        burns_electronic,
        press_damage_rider,
        continue_rider,
        continue_free,
        after_damage_rider,
        after_damage_any,
        after_stun_rider,
        after_put_rider,
        after_burn_rider,
        after_gain_rider,
        aim,
        aim_no_press,
        aim_hits,
        strike_cap,
        burn_ally_later,
        torpor_at_unlock,
        pool_if_burned,
        ends_combat_after,
    );
}

pub(super) fn revert_side(cur: &mut Side, pre: &Side, post: &Side) {
    revert_fields!(Side, cur, pre, post;
        strike_state => revert_strike_state,
        pending => revert_pending_damage;
        minion,
        seat,
        chosen,
        maneuvers,
        presses,
        additional,
        limited_used,
        aggravated_hands,
        aggravated_hands_combat,
        lost_to_damage,
        just_lost,
        combat_damage,
        pre_range,
        pre_range_unpreventable,
        pre_range_aggravated,
        pre_range_environmental,
        strike_shield,
        celerity_burn_prevent,
        preventing,
        torpor_offered,
        landing_offered,
        burn_instead_of_torpor,
        diablerized_instead_of_torpor,
        steals_opponent,
        persisting,
        strength_set,
        next_round_maneuvers,
        combat_maneuvers,
        once_strike_taken,
        round_prevents,
        combat_prevents,
        combat_ends_round,
        combat_ends_any,
        no_equipment,
        round_end_put,
        discipline_strike_bonus,
        resolved_with,
        resolved_inflicted,
        retainer_with,
        transfer_on_torpor,
        committed,
        committed_range_set,
        committed_ability,
        initial_with,
        prevented_watch,
        all_prevented_watch,
        preventing_with,
        strike_prevented_by,
        out_after,
        additional_with,
        additional_like,
        used_weapons,
        continue_presses,
        end_presses,
        combat_continue_presses,
        strikes_each_round,
        free_strikes_each_round,
        press_blood,
        no_strike_cards_round,
        no_strike_cards_combat,
        no_maneuver_round,
        no_initial_strike_round,
        environmental_round,
        halve_strikes,
        resolution_damage,
        more_damage_taken,
        strike_toll,
        toll_due,
        maneuver_or_press,
        round_maneuver_or_press,
        round_maneuver,
        combat_presses,
        no_combat_ends_round,
        no_dodge_round,
        burn_to_prevent,
        burn_to_prevent_asked,
        no_combat_ends_combat,
        frozen_round,
        no_strike_round,
        strength_option,
        end_option,
        mandatory_press,
        first_round_press_used,
        first_round_end_press_used,
        equip_combat_press_used,
        strength_mods,
        strength_growth,
        strength_minus,
        no_additional_strikes,
        no_fortitude_prevention,
        weapons_harmless,
        no_equipment_prevention,
        burned_blood,
        round_strike,
        round_strike_once,
        combat_strike,
        combat_strike_once,
        round_normal_prevents,
        normal_prevent_each_round,
        environmental,
        environmental_close,
        environmental_while,
        reflects_landed,
        undodgeable_round,
        cleaved_hit,
        costly_hit,
        mend_cost,
        costly_aggravated,
        healed,
        expiate,
        expiated,
        first_strike_round,
        strength_round,
        prevent_each_round,
        round_prevents_from,
        each_round_from,
        self_damage,
        strikes_prevented,
        guard,
        sent_to_torpor,
        burned_by_strike,
        reflects,
        committed_card,
        committed_card_play,
        committed_weapon,
        additional_only,
        no_close_maneuver,
        no_continue_press,
        frenzy_no_equipment,
        no_long_maneuver,
        no_end_press,
        no_equipment_round,
        no_end_press_round,
        no_frenzy_cancel,
        frenzy_strength,
        press_damage,
        press_damage_round,
        hand_struck,
        melee_struck,
        hand_landed,
        hand_landed_round,
        hand_landed_last_round,
        diablerie_round,
        no_maneuver,
        imprisoned,
        combat_card_surcharge,
        frenzy_immune,
        marble,
        damaged_round,
        damage_round,
        damage_last_round,
        close_maneuvers,
        long_maneuvers,
        close_maneuver_blood,
        maneuver_blood,
        hand_damage_bonus,
        hand_damage_round,
        aggravated_as_normal,
        aggravated_as_normal_points,
        strike_card_toll,
        library_aim,
        no_press_round,
        inflicted_round,
        inflicted_combat,
        second,
        second_strike,
        hand_strikes_each_round,
        hand_only_strikes,
        hand_only_pair,
        resolution_damage_close,
        strike_treated_normal,
        continue_press_blood,
        unlock_blood,
        restrained,
        aggravated_as_normal_combat,
        immune_to,
        weapon_bonus,
        damage_presses,
        struck_round,
        initial_first_strike,
        hand_size_next_round,
        no_additional_round,
        weapon_round,
        untouchable_round,
        mirror,
        retainer_prevents,
        hand_shield,
        first_strike_next_round,
        weapon_proof,
        struck_round_aggravated,
        agony,
        barred_disciplines,
        banked_from,
        strength_minus_round,
        torpor_at,
        strike_prevent_each_round,
        round_strike_prevents,
        prevention_only_by,
        torpor_instead_of_burn,
        hand_hit_down,
        press_env,
        initial_strength_round,
        additional_strength,
        pair_strength,
        cancels_maneuvers,
        maneuver_cancel_round,
        maneuver_cancels_used,
        end_press_each_round,
        discards_each_round,
        barred_labels,
        strike_aggravated_as_normal,
        immune_aggravated_round,
        hand_melee_first_round,
        aggravate_next_hm,
        aggravated_melee_combat,
        reflects_hand_round,
        burned_capacity,
        combat_lost,
        wave,
    );
}

/// A combat card's delayed "put this card on …" (as its strike lands, after
/// combat): taken back from the ash heap, else an effect-only card in play
/// (rules-qa 21.1, 47.1; `Engine::place_held`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Held {
    pub card: u16,
    pub copy: crate::copies::Untracked<crate::copies::CopyId>,
    pub seat: SeatId,
    pub mode: u8,
    pub counters: u8,
    pub minion: MinionId,
}

impl Held {
    pub fn from_play(play: &PlayCtx, minion: MinionId, counters: u8) -> Self {
        Held {
            card: play.card,
            copy: play.copy,
            seat: play.seat,
            mode: play.mode,
            counters,
            minion,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Bank {
    Maneuvers,
    CombatManeuvers,
    CloseManeuvers,
    LongManeuvers,
    ManeuverOrPress,
    Presses,
    CombatPresses,
    ContinuePresses,
    CombatContinuePresses,
    EndPresses,
}

impl Bank {
    fn combat_long(self) -> bool {
        matches!(
            self,
            Bank::CombatManeuvers
                | Bank::LongManeuvers
                | Bank::ManeuverOrPress
                | Bank::CombatPresses
                | Bank::CombatContinuePresses
        )
    }
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Side {
    pub minion: MinionId,
    pub seat: SeatId,
    pub strike_state: StrikeState,
    pub chosen: bool,
    pub maneuvers: u8,
    pub presses: u8,
    pub additional: u8,
    pub limited_used: bool,
    pub aggravated_hands: bool,
    pub aggravated_hands_combat: bool,
    pub lost_to_damage: u8,
    /// Blood/life lost to damage: 2 at resolution, 1 in the immediate window,
    /// 0 after (rules-qa 124.235).
    pub just_lost: u8,
    pub combat_damage: u8,
    pub pre_range: u8,
    pub pre_range_unpreventable: u8,
    pub pre_range_aggravated: bool,
    /// Preventable environmental damage before range (ANK 20170930).
    pub pre_range_environmental: u8,
    pub strike_shield: u8,
    pub celerity_burn_prevent: Option<(u8, Source)>,
    pub pending: PendingDamage,
    pub preventing: bool,
    pub torpor_offered: bool,
    pub landing_offered: bool,
    pub burn_instead_of_torpor: bool,
    pub diablerized_instead_of_torpor: bool,
    pub steals_opponent: Option<u8>,
    /// Wounded with torpor deferred to combat end; lapses on a new combat
    /// (LSJ 20030214).
    pub persisting: bool,
    /// "Gets a strength of n this combat" (spec §4.4.1: replaces the base).
    pub strength_set: Option<u8>,
    pub next_round_maneuvers: u8,
    pub combat_maneuvers: u8,
    pub once_strike_taken: bool,
    pub round_prevents: u8,
    pub combat_prevents: u8,
    pub combat_ends_round: Option<u8>,
    pub combat_ends_any: Option<bool>,
    /// Must be set via `bar_equipment` to keep `equipment_barred` in sync.
    pub no_equipment: bool,
    pub round_end_put: Option<Held>,
    pub discipline_strike_bonus: Vec<(&'static str, u8)>,
    pub resolved_with: Option<CardId>,
    pub resolved_inflicted: u8,
    /// `(weapon, damage)` from retainer weapon uses this resolution, including
    /// immune targets (LSJ 20080210).
    pub retainer_with: Vec<(CardId, u8)>,
    pub transfer_on_torpor: Option<CardId>,
    /// Card this round's initial strike is committed to (rulebook "Choose
    /// Strike").
    pub committed: Option<CardId>,
    /// Committed via range-setting rather than maneuver; may still decline if
    /// tolled (LSJ 20071017 vs LSJ 20090528-2-2).
    pub committed_range_set: bool,
    pub committed_ability: Option<u8>,
    pub initial_with: Option<CardId>,
    pub prevented_watch: Option<(CardId, u8)>,
    pub all_prevented_watch: Option<(CardId, &'static str)>,
    pub preventing_with: Option<&'static str>,
    /// `(watched_disc_prevented, other_prevented)` this resolution.
    pub strike_prevented_by: (u8, u8),
    pub out_after: Option<CardId>,
    pub additional_with: Option<CardId>,
    pub additional_like: Option<cards::Stat>,
    /// Weapons used this round via strike or ability, even if dodged (owner,
    /// rules-qa 124.122).
    pub used_weapons: Vec<CardId>,
    pub continue_presses: u8,
    pub end_presses: u8,
    pub combat_continue_presses: u8,
    pub strikes_each_round: u8,
    pub free_strikes_each_round: u8,
    pub press_blood: u8,
    pub no_strike_cards_round: Option<u8>,
    pub no_strike_cards_combat: bool,
    pub no_maneuver_round: Option<u8>,
    pub no_initial_strike_round: Option<u8>,
    pub environmental_round: Option<(u8, u8)>,
    pub halve_strikes: bool,
    pub resolution_damage: Option<(u8, u8)>,
    pub more_damage_taken: u8,
    /// Blood/life toll per non-card strike; `toll_due` tracks unpaid choice.
    pub strike_toll: u8,
    pub toll_due: bool,
    pub maneuver_or_press: u8,
    pub round_maneuver_or_press: u8,
    pub round_maneuver: u8,
    pub combat_presses: u8,
    pub no_combat_ends_round: Option<u8>,
    pub no_dodge_round: Option<u8>,
    pub burn_to_prevent: Option<(u8, u8, Source)>,
    pub burn_to_prevent_asked: Option<u8>,
    pub no_combat_ends_combat: bool,
    pub frozen_round: Option<u8>,
    /// Round in which side cannot strike or use strike maneuvers (LSJ
    /// 20001126).
    pub no_strike_round: Option<u8>,
    pub strength_option: u8,
    pub end_option: Option<Held>,
    /// Mandatory press to continue; controller cannot pass press while usable
    /// (spec §4.8).
    pub mandatory_press: u8,
    pub first_round_press_used: u8,
    pub first_round_end_press_used: u8,
    pub equip_combat_press_used: u8,
    pub strength_mods: u8,
    pub strength_growth: u8,
    pub strength_minus: u8,
    pub no_additional_strikes: bool,
    pub no_fortitude_prevention: bool,
    pub weapons_harmless: bool,
    pub no_equipment_prevention: bool,
    /// Blood on this vampire when burned this round, before diablerie drain
    /// (LSJ 19970410, LSJ 20020411).
    pub burned_blood: Option<u8>,
    pub round_strike: Option<StrikeKind>,
    pub round_strike_once: bool,
    pub combat_strike: Option<StrikeKind>,
    pub combat_strike_once: Option<StrikeKind>,
    pub round_normal_prevents: u8,
    pub normal_prevent_each_round: u8,
    pub environmental: u8,
    pub environmental_close: u8,
    pub environmental_while: Vec<(CardId, u8)>,
    pub reflects_landed: Option<bool>,
    pub undodgeable_round: bool,
    pub cleaved_hit: u8,
    pub costly_hit: u8,
    pub mend_cost: u8,
    /// Costly-mending weapon's aggravated damage, healed at `mend_cost` rate
    /// (LSJ 20031219).
    pub costly_aggravated: u8,
    pub healed: u8,
    pub expiate: u8,
    pub expiated: bool,
    pub first_strike_round: bool,
    pub strength_round: u8,
    pub prevent_each_round: u8,
    /// Discipline tags per source of `round_prevents` for prevention
    /// restrictions (LSJ 20040812-2).
    pub round_prevents_from: Vec<&'static [&'static str]>,
    pub each_round_from: Vec<&'static [&'static str]>,
    pub self_damage: u8,
    pub strikes_prevented: bool,
    pub guard: u8,
    pub sent_to_torpor: bool,
    /// Burned directly by opposing strike; burns imbued rather than
    /// incapacitating (spec §5.7.5).
    pub burned_by_strike: bool,
    pub reflects: bool,
    pub committed_card: Option<StrikeKind>,
    pub committed_card_play: Option<(u16, u8)>,
    pub committed_weapon: Option<(CardId, u8)>,
    pub additional_only: Option<StrikeKind>,
    pub no_close_maneuver: bool,
    pub no_continue_press: bool,
    /// Set through `bar_equipment`, as `no_equipment`.
    pub frenzy_no_equipment: bool,
    pub no_long_maneuver: bool,
    pub no_end_press: bool,
    pub no_equipment_round: bool,
    pub no_end_press_round: bool,
    pub no_frenzy_cancel: bool,
    pub frenzy_strength: u8,
    pub press_damage: u8,
    pub press_damage_round: u8,
    pub hand_struck: bool,
    pub melee_struck: bool,
    pub hand_landed: bool,
    pub hand_landed_round: bool,
    pub hand_landed_last_round: bool,
    pub diablerie_round: Option<u8>,
    pub no_maneuver: bool,
    pub imprisoned: u8,
    pub combat_card_surcharge: u8,
    pub frenzy_immune: bool,
    /// `Some(aggravated_too)` damage cap this combat.
    pub marble: Option<bool>,
    pub damaged_round: bool,
    pub damage_round: u8,
    pub damage_last_round: u8,
    pub close_maneuvers: u8,
    pub long_maneuvers: u8,
    pub close_maneuver_blood: u8,
    pub maneuver_blood: u8,
    pub hand_damage_bonus: u8,
    pub hand_damage_round: u8,
    pub aggravated_as_normal: bool,
    pub aggravated_as_normal_points: u8,
    pub strike_card_toll: u8,
    pub library_aim: Option<u16>,
    pub no_press_round: bool,
    /// Strike damage landed on opposing minion this round, after dodge,
    /// prevention, and immunity (rules-qa 116.138).
    pub inflicted_round: u8,
    pub inflicted_combat: u8,
    pub second: Option<MinionId>,
    pub second_strike: Option<Box<Side>>,
    pub hand_strikes_each_round: u8,
    pub hand_only_strikes: u8,
    pub hand_only_pair: bool,
    pub resolution_damage_close: u8,
    /// Aggravated strike points treated as normal (damage type unchanged, RTR
    /// 20111202, LSJ 20100527).
    pub strike_treated_normal: u8,
    pub continue_press_blood: u8,
    pub unlock_blood: u8,
    pub restrained: bool,
    pub aggravated_as_normal_combat: bool,
    pub immune_to: Vec<(&'static str, Option<u8>)>,
    pub weapon_bonus: Vec<(CardId, u8, bool)>,
    pub damage_presses: Vec<cards::DamagePress>,
    /// Opposing strike damage inflicted this round (undodged, before
    /// prevention/immunity; rules-qa 116.44).
    pub struck_round: u8,
    pub initial_first_strike: bool,
    pub hand_size_next_round: u8,
    pub no_additional_round: bool,
    /// `(weapon, +n, aggravated, hardened)` bonuses for this round.
    pub weapon_round: Vec<(CardId, u8, bool, bool)>,
    pub untouchable_round: bool,
    pub mirror: bool,
    pub retainer_prevents: u8,
    pub hand_shield: u8,
    pub first_strike_next_round: bool,
    pub weapon_proof: bool,
    pub struck_round_aggravated: u8,
    /// `Some(additional_strikes_barred_too)` damage rider this combat.
    pub agony: Option<bool>,
    pub barred_disciplines: Vec<&'static str>,
    /// Source tags per banked maneuver/press (`bank`/`spend` maintain sync;
    /// rules-qa 121.161).
    pub banked_from: Vec<(Bank, &'static [&'static str])>,
    pub strength_minus_round: u8,
    /// `(threshold, baseline_combat_damage)`: torpored at threshold (LSJ
    /// 20010610).
    pub torpor_at: Option<(u8, u8)>,
    pub strike_prevent_each_round: u8,
    pub round_strike_prevents: u8,
    pub prevention_only_by: Option<&'static [&'static str]>,
    pub torpor_instead_of_burn: bool,
    pub hand_hit_down: Option<(u8, u8)>,
    pub press_env: u8,
    pub initial_strength_round: u8,
    /// Strength bonus on next additional strike (`pair_strength` once taken;
    /// LSJ 19970331).
    pub additional_strength: u8,
    pub pair_strength: u8,
    /// Maneuver cancels per round (`(copies, last_round, used_that_round)`;
    /// D7).
    pub cancels_maneuvers: u8,
    pub maneuver_cancel_round: Option<u8>,
    pub maneuver_cancels_used: u8,
    pub end_press_each_round: Vec<&'static [&'static str]>,
    pub discards_each_round: u8,
    pub barred_labels: Vec<crate::library::Label>,
    pub strike_aggravated_as_normal: bool,
    pub immune_aggravated_round: bool,
    pub hand_melee_first_round: bool,
    pub aggravate_next_hm: bool,
    pub aggravated_melee_combat: bool,
    /// Copies reflecting opposing hand-strike damage this round
    /// (LSJ 19980225).
    pub reflects_hand_round: u8,
    pub burned_capacity: Option<u8>,
    pub combat_lost: u8,
    /// `Some(strike_cards_too)` surcharge this round.
    pub wave: Option<bool>,
}

impl std::ops::Deref for Side {
    type Target = StrikeState;

    fn deref(&self) -> &StrikeState {
        &self.strike_state
    }
}

impl std::ops::DerefMut for Side {
    fn deref_mut(&mut self) -> &mut StrikeState {
        &mut self.strike_state
    }
}

impl Side {
    /// Usable `round_prevents` slot (`Some(None)` untagged, `Some(Some(k))`
    /// tagged), respecting prevention Discipline bans.
    pub(super) fn usable_round_prevent(&self) -> Option<Option<usize>> {
        if self.round_prevents == 0 {
            return None;
        }
        let plain = self.round_prevents as usize > self.round_prevents_from.len();
        if self.prevention_only_by.is_none() && plain {
            return Some(None);
        }
        self.round_prevents_from
            .iter()
            .position(|&tags| {
                self.prevention_only_by
                    .is_none_or(|only| requires_any(tags, only))
                    && !(self.no_fortitude_prevention && requires_any(tags, &["for"]))
            })
            .map(Some)
    }

    pub(crate) fn used_weapon(&self, st: &GameState) -> Option<CardId> {
        self.used_weapons.iter().rev().copied().find(|w| {
            st.cards[w.index()].present() && st.cards[w.index()].host == Some(self.minion)
        })
    }

    pub(super) fn count(&mut self, b: Bank) -> &mut u8 {
        match b {
            Bank::Maneuvers => &mut self.maneuvers,
            Bank::CombatManeuvers => &mut self.combat_maneuvers,
            Bank::CloseManeuvers => &mut self.close_maneuvers,
            Bank::LongManeuvers => &mut self.long_maneuvers,
            Bank::ManeuverOrPress => &mut self.maneuver_or_press,
            Bank::Presses => &mut self.presses,
            Bank::CombatPresses => &mut self.combat_presses,
            Bank::ContinuePresses => &mut self.continue_presses,
            Bank::CombatContinuePresses => &mut self.combat_continue_presses,
            Bank::EndPresses => &mut self.end_presses,
        }
    }

    pub(crate) fn bank(&mut self, b: Bank, tags: &'static [&'static str]) {
        *self.count(b) += 1;
        if !tags.is_empty() {
            self.banked_from.push((b, tags));
        }
    }

    pub(super) fn spend(&mut self, b: Bank, only: Option<&'static [&'static str]>) {
        *self.count(b) -= 1;
        let left = *self.count(b) as usize;
        let at = match only {
            Some(only) => self
                .banked_from
                .iter()
                .position(|&(x, t)| x == b && requires_any(t, only)),
            None => (self.banked_from.iter().filter(|e| e.0 == b).count() > left)
                .then(|| self.banked_from.iter().rposition(|e| e.0 == b))
                .flatten(),
        };
        if let Some(at) = at {
            self.banked_from.remove(at);
        }
    }

    pub(super) fn spared(&self, banks: &[Bank], only: &'static [&'static str]) -> Option<Bank> {
        banks.iter().copied().find(|&b| {
            self.banked_from
                .iter()
                .any(|&(x, t)| x == b && requires_any(t, only))
        })
    }

    pub(crate) fn no_additional(&self, st: &GameState) -> bool {
        self.no_additional_strikes
            || self.no_additional_round
            || st.hosts(self.minion, cards::Modifier::HostNoAdditionalStrikes)
    }

    pub fn toll_for(&self, kind: Option<StrikeKind>) -> u8 {
        self.strike_toll + self.imprisoned_toll(kind)
    }

    pub fn imprisoned_toll(&self, kind: Option<StrikeKind>) -> u8 {
        match kind {
            Some(StrikeKind::CombatEnds { .. }) => 0,
            _ => self.imprisoned,
        }
    }

    pub fn tolled(&self) -> bool {
        self.strike_toll > 0 || self.imprisoned > 0
    }

    pub(super) fn new(minion: MinionId, seat: SeatId) -> Self {
        Self {
            minion,
            seat,
            ..Default::default()
        }
    }

    pub(super) fn aimed_aside(&self) -> bool {
        self.strike_at.is_some() || self.strike_at_second
    }

    pub(super) fn strike_prevented(&mut self, a: u8, n: u8) {
        let cut = a.min(self.pending.strike.aggravated) + n.min(self.pending.strike.normal);
        let watched = self.all_prevented_watch.map(|(_, d)| d);
        if watched.is_some() && self.preventing_with == watched {
            self.strike_prevented_by.0 += cut;
        } else {
            self.strike_prevented_by.1 += cut;
        }
        let d = &mut self.pending.strike;
        d.aggravated -= a.min(d.aggravated);
        d.normal -= n.min(d.normal);
        d.gun = d.gun.min(d.normal);
        d.gun_aggravated = d.gun_aggravated.min(d.aggravated);
    }

    pub(super) fn strike_pending(&self) -> u8 {
        let (s, p) = (self.pending.strike, self.pending.damage);
        s.normal.min(p.normal) + s.aggravated.min(p.aggravated)
    }

    pub(crate) fn prevent_strike(&mut self, n: u8, aggravated: bool) {
        let (s, p) = (self.pending.strike, self.pending.damage);
        let before = Damage {
            normal: s.normal.min(p.normal),
            aggravated: s.aggravated.min(p.aggravated),
            gun: s.gun.min(p.gun),
            gun_aggravated: s.gun_aggravated.min(p.gun_aggravated),
        };
        let mut d = before;
        d.prevent(n, aggravated);
        let (pa, pn) = (before.aggravated - d.aggravated, before.normal - d.normal);
        let p = &mut self.pending.damage;
        p.aggravated -= pa;
        p.normal -= pn;
        p.gun = p.gun.saturating_sub(before.gun - d.gun).min(p.normal);
        p.gun_aggravated = p
            .gun_aggravated
            .saturating_sub(before.gun_aggravated - d.gun_aggravated)
            .min(p.aggravated);
        self.strike_prevented(pa, pn);
    }

    /// Bar equipment this combat (`frenzy` is liftable) and register in
    /// `equipment_barred` so equipment benefit layers lapse (RTR 20010711).
    pub(crate) fn bar_equipment(&mut self, st: &mut GameState, frenzy: bool) {
        if frenzy {
            self.frenzy_no_equipment = true;
        } else {
            self.no_equipment = true;
        }
        if !st.equipment_barred.contains(&self.minion) {
            st.equipment_barred.push(self.minion);
        }
    }

    pub(super) fn immune_hit(&mut self, n: u8) {
        self.struck_round = self.struck_round.saturating_add(n + self.more_damage_taken);
    }

    pub(super) fn strike_hit(&mut self, n: u8, aggravated: bool, gun: bool) {
        // Extra-damage-taken applies only on >0 damage strikes (RTR 19960221).
        let n = if n > 0 { n + self.more_damage_taken } else { 0 };
        self.struck_round = self.struck_round.saturating_add(n);
        if aggravated {
            self.struck_round_aggravated = self.struck_round_aggravated.saturating_add(n);
        }
        if self.strikes_prevented {
            return;
        }
        self.pending.damage.add(n, aggravated);
        self.pending.strike.add(n, aggravated);
        match (gun, aggravated) {
            (true, false) => {
                self.pending.damage.gun += n;
                self.pending.strike.gun += n;
            }
            (true, true) => {
                self.pending.damage.gun_aggravated += n;
                self.pending.strike.gun_aggravated += n;
            }
            (false, _) => {}
        }
        if self.halve_strikes {
            self.prevent_strike(n.div_ceil(2), true);
        }
    }

    /// A hand or melee weapon strike of `n` landed: the guard, if any,
    /// prevents what it can and is spent, its surplus lost (ANK
    /// 20200318); a strike dealing none leaves it waiting.
    pub(super) fn guard_hit(&mut self, n: u8) {
        if n > 0 && self.guard > 0 {
            let g = std::mem::take(&mut self.guard);
            self.prevent_strike(g, true);
        }
    }

    pub(crate) fn raise_strike(&mut self, n: u8) {
        self.strike = match self.strike {
            Some(StrikeKind::Melee { bonus, aggravated }) => Some(StrikeKind::Melee {
                bonus: bonus + n,
                aggravated,
            }),
            // Hand strike from a weapon (LSJ 20090114).
            Some(StrikeKind::Hand { bonus }) => Some(StrikeKind::Hand { bonus: bonus + n }),
            Some(StrikeKind::Damage {
                n: d,
                ranged,
                aggravated,
            }) => Some(StrikeKind::Damage {
                n: d + n,
                ranged,
                aggravated,
            }),
            Some(StrikeKind::RangedStrength { bonus }) => {
                Some(StrikeKind::RangedStrength { bonus: bonus + n })
            }
            Some(StrikeKind::ChosenWeaponDamage { plus }) => {
                Some(StrikeKind::ChosenWeaponDamage { plus: plus + n })
            }
            k => k,
        };
        if let Some(d) = self.after_damage_rider.as_mut() {
            *d += n;
        }
    }

    pub(super) fn set_strike(&mut self, k: Option<StrikeKind>) {
        self.strike_state = StrikeState {
            strike: k,
            ..Default::default()
        };
    }

    /// Clear resolved strike fields while retaining post-resolution riders
    /// consumed during prevention and damage landing.
    pub(super) fn clear_resolved_strike(&mut self) {
        let s = &mut self.strike_state;
        *s = StrikeState {
            aim: s.aim,
            aim_no_press: s.aim_no_press,
            aim_hits: std::mem::take(&mut s.aim_hits),
            strike_cap: s.strike_cap,
            burn_ally_later: s.burn_ally_later,
            torpor_at_unlock: s.torpor_at_unlock,
            pool_if_burned: s.pool_if_burned,
            ends_combat_after: s.ends_combat_after,
            ..Default::default()
        };
    }

    pub(super) fn new_round(&mut self) {
        let maneuvers = self.next_round_maneuvers;
        *self = Self {
            strength_set: self.strength_set,
            strength_mods: self.strength_mods + self.strength_growth,
            strength_growth: self.strength_growth,
            strength_minus: self.strength_minus,
            no_additional_strikes: self.no_additional_strikes,
            combat_damage: self.combat_damage,
            combat_lost: self.combat_lost,
            damage_last_round: self.damage_round,
            hand_landed_last_round: self.hand_landed_round,
            combat_maneuvers: self.combat_maneuvers,
            once_strike_taken: self.once_strike_taken,
            combat_presses: self.combat_presses,
            equip_combat_press_used: self.equip_combat_press_used,
            persisting: self.persisting,
            maneuver_or_press: self.maneuver_or_press,
            diablerie_round: self.diablerie_round,
            long_maneuvers: self.long_maneuvers,
            combat_continue_presses: self.combat_continue_presses,
            no_combat_ends_round: self.no_combat_ends_round,
            no_dodge_round: self.no_dodge_round,
            burn_to_prevent: self.burn_to_prevent,
            burn_to_prevent_asked: self.burn_to_prevent_asked,
            no_combat_ends_combat: self.no_combat_ends_combat,
            frozen_round: self.frozen_round,
            no_strike_round: self.no_strike_round,
            no_equipment: self.no_equipment,
            no_close_maneuver: self.no_close_maneuver,
            no_continue_press: self.no_continue_press,
            frenzy_no_equipment: self.frenzy_no_equipment,
            no_long_maneuver: self.no_long_maneuver,
            no_end_press: self.no_end_press,
            no_frenzy_cancel: self.no_frenzy_cancel,
            frenzy_strength: self.frenzy_strength,
            press_damage: self.press_damage,
            no_maneuver: self.no_maneuver,
            imprisoned: self.imprisoned,
            expiate: self.expiate,
            expiated: self.expiated,
            reflects: self.reflects,
            combat_card_surcharge: self.combat_card_surcharge,
            hand_damage_bonus: self.hand_damage_bonus,
            strike_card_toll: self.strike_card_toll,
            frenzy_immune: self.frenzy_immune,
            marble: self.marble,
            combat_ends_round: self.combat_ends_round,
            combat_ends_any: self.combat_ends_any,
            environmental: self.environmental,
            environmental_close: self.environmental_close,
            environmental_while: std::mem::take(&mut self.environmental_while),
            aggravated_hands: self.aggravated_hands_combat,
            aggravated_hands_combat: self.aggravated_hands_combat,
            aggravate_next_hm: self.aggravate_next_hm,
            aggravated_melee_combat: self.aggravated_melee_combat,
            prevent_each_round: self.prevent_each_round,
            strikes_each_round: self.strikes_each_round,
            free_strikes_each_round: self.free_strikes_each_round,
            press_blood: self.press_blood,
            hand_strikes_each_round: self.hand_strikes_each_round,
            resolution_damage_close: self.resolution_damage_close,
            unlock_blood: self.unlock_blood,
            restrained: self.restrained,
            aggravated_as_normal: self.aggravated_as_normal_combat,
            aggravated_as_normal_combat: self.aggravated_as_normal_combat,
            immune_to: self.immune_to.clone(),
            weapon_bonus: self.weapon_bonus.clone(),
            combat_strike: self.combat_strike,
            combat_strike_once: self.combat_strike_once,
            round_strike: self.combat_strike.or(self.combat_strike_once),
            round_strike_once: self.combat_strike.or(self.combat_strike_once).is_some(),
            normal_prevent_each_round: self.normal_prevent_each_round,
            round_normal_prevents: self.normal_prevent_each_round,
            no_strike_cards_round: self.no_strike_cards_round,
            no_strike_cards_combat: self.no_strike_cards_combat,
            discipline_strike_bonus: self.discipline_strike_bonus.clone(),
            no_maneuver_round: self.no_maneuver_round,
            no_initial_strike_round: self.no_initial_strike_round,
            environmental_round: self.environmental_round,
            halve_strikes: self.halve_strikes,
            resolution_damage: self.resolution_damage,
            more_damage_taken: self.more_damage_taken,
            strike_toll: self.strike_toll,
            combat_prevents: self.combat_prevents,
            round_prevents: self.prevent_each_round,
            maneuvers,
            mirror: self.mirror,
            weapon_proof: self.weapon_proof,
            agony: self.agony,
            barred_disciplines: self.barred_disciplines.clone(),
            initial_first_strike: self.first_strike_next_round,
            torpor_at: self.torpor_at,
            strike_prevent_each_round: self.strike_prevent_each_round,
            round_strike_prevents: self.strike_prevent_each_round,
            torpor_instead_of_burn: self.torpor_instead_of_burn,
            cancels_maneuvers: self.cancels_maneuvers,
            maneuver_cancel_round: self.maneuver_cancel_round,
            maneuver_cancels_used: self.maneuver_cancels_used,
            round_prevents_from: self.each_round_from.clone(),
            each_round_from: self.each_round_from.clone(),
            hand_hit_down: self.hand_hit_down,
            press_env: self.press_env,
            end_press_each_round: std::mem::take(&mut self.end_press_each_round),
            discards_each_round: self.discards_each_round,
            barred_labels: std::mem::take(&mut self.barred_labels),
            banked_from: self
                .banked_from
                .iter()
                .copied()
                .filter(|e| e.0.combat_long())
                .collect(),
            ..Self::new(self.minion, self.seat)
        };
        for tags in self.end_press_each_round.clone() {
            self.bank(Bank::EndPresses, tags);
        }
    }

    pub(crate) fn landing(&self, st: &GameState, mut d: Damage) -> Damage {
        if self.immune_aggravated_round {
            d.aggravated = 0;
            d.gun_aggravated = 0;
        }
        let k = if self.aggravated_as_normal
            || st.printed_mod(
                self.minion,
                cards::Stat::AggravatedAsNormal,
                Default::default(),
            ) > 0
            || st.bearer_always(self.minion, cards::Stat::AggravatedAsNormal) > 0
            || st.bearer_always(self.minion, cards::Stat::AggravatedAsNormalInCombat) > 0
        {
            d.aggravated
        } else if self.strike_aggravated_as_normal {
            self.pending.strike.aggravated.min(d.aggravated)
        } else {
            0
        };
        let k = k.max(self.aggravated_as_normal_points.min(d.aggravated));
        d.aggravated -= k;
        d.normal += k;
        d.gun_aggravated = d.gun_aggravated.min(d.aggravated);
        d
    }

    /// Rulebook "Hand Strike": the minion's strength (`base`: a vampire's
    /// default 1, an ally's printed strength) unless set by an effect.
    pub fn strength(&self, base: u8) -> u8 {
        self.strength_set.unwrap_or(base)
    }
}
