//! Per-combatant state (`Side`, `Damage`, `Held`, `Bank`, `StrikeUndo`;
//! engine.md §6.7).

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

/// What a combat did, kept for a narrator when `Engine::notes` is
/// on: a combat whose windows all elide leaves no decision to tell it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CombatNote {
    /// The acting side first.
    Begins {
        minions: [MinionId; 2],
    },
    /// A pair of strikes resolved (`pair` 0: the normal pair): each side's
    /// strike (`None`: no strike) and what it was told to inflict as it
    /// resolved (`told`), the damage the side inflicts, before prevention
    /// (`damage`: its retainers' and environmental damage included), and
    /// its strike's share (`strike_damage`).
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

/// The damage a strike inflicts on the opposing minion if it lands,
/// before prevention (`CombatCtx::strike_hit`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct StrikeHit {
    pub n: u8,
    pub aggravated: bool,
}

/// Damage waiting for prevention, by kind.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Damage {
    pub normal: u8,
    pub aggravated: u8,
    /// Of `normal`, the points from gun strikes (Kevlar Vest); a prevention
    /// not keyed on guns takes the other points first.
    pub gun: u8,
    /// Of `aggravated`, the points from gun strikes (Dragon's Breath Rounds),
    /// alike.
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
    /// what was prevented (a partial cover is `Step::Allocate`, rules-qa 4.2).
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

    /// Prevent up to `n` aggravated points.
    pub(crate) fn prevent_aggravated(&mut self, n: u8) {
        self.aggravated -= n.min(self.aggravated);
        self.gun_aggravated = self.gun_aggravated.min(self.aggravated);
    }

    /// Prevent up to `n` points of gun-strike damage, aggravated first.
    pub(crate) fn prevent_gun(&mut self, n: u8) {
        let a = n.min(self.gun_aggravated);
        self.gun_aggravated -= a;
        self.aggravated -= a;
        let p = (n - a).min(self.gun);
        self.gun -= p;
        self.normal -= p;
    }

    /// Prevent up to `n` points from other sources, aggravated first.
    pub(super) fn prevent_non_gun(&mut self, n: u8) {
        let a = n.min(self.aggravated - self.gun_aggravated);
        self.aggravated -= a;
        let b = (n - a).min(self.normal - self.gun);
        self.normal -= b;
    }
}

/// A side's strike choice, as it opened (`pre`) and as the other side's
/// opened (`post`): a cancel reverts what changed between them and nothing
/// later (Primal Instincts; RTR 20040501).
#[derive(Clone, Debug)]
pub struct StrikeUndo {
    pub(super) pre: StrikeSnap,
    pub(super) post: Option<StrikeSnap>,
}

/// What a strike choice can change: both sides and the combat's stores a
/// strike card writes beyond them (Mummify, Grasp of the Python).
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

/// Each field of `cur` that went from `pre` to `post` and is still at
/// `post` back to `pre`; a later change is kept. The pattern is exhaustive:
/// a new `Side` field does not compile until listed.
macro_rules! revert_side {
    ($cur:expr, $pre:expr, $post:expr; $($f:ident),* $(,)?) => {{
        let (cur, pre, post): (&mut Side, &Side, &Side) = ($cur, $pre, $post);
        let Side { $($f: _),* } = post;
        $(
            if pre.$f != post.$f && cur.$f == post.$f {
                cur.$f = pre.$f.clone();
            }
        )*
    }};
}

/// The entries pushed between lengths `a` and `b` (a store only grows
/// within a strike pair).
pub(super) fn drain_span<T>(v: &mut Vec<T>, a: usize, b: usize) {
    let a = a.min(v.len());
    let b = b.clamp(a, v.len());
    v.drain(a..b);
}

pub(super) fn revert_side(cur: &mut Side, pre: &Side, post: &Side) {
    revert_side!(cur, pre, post;
        minion,
        seat,
        strike,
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
        pending,
        preventing,
        torpor_offered,
        landing_offered,
        burn_instead_of_torpor,
        diablerized_instead_of_torpor,
        taken_instead,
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
        continue_rider,
        continue_free,
        after_damage_rider,
        after_damage_any,
        after_stun_rider,
        after_put_rider,
        round_end_put,
        after_burn_rider,
        after_gain_rider,
        burn_self_rider,
        strike_source,
        strike_play,
        strike_copy,
        discipline_strike_bonus,
        resolved_with,
        resolved_inflicted,
        retainer_with,
        transfer_on_torpor,
        strike_at,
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
        self_strike_damage,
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
        first_round_press,
        strength_mods,
        strength_growth,
        strength_minus,
        no_additional_strikes,
        fortitude_proof,
        nullifies_weapons,
        no_fortitude_prevention,
        weapons_harmless,
        equipment_proof,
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
        undodgeable_strike,
        aggravated_strike,
        reflects_landed,
        retainer_strike_damage,
        retainer_strike_aggravated,
        retainer_strike_own,
        undodgeable_round,
        aim_declined,
        never_aggravated,
        unpreventable_if_black_hand,
        keep_normal,
        cleaved_hit,
        costly_hit,
        mend_cost,
        costly_aggravated,
        healed,
        expiate,
        expiated,
        first_strike,
        first_strike_round,
        held,
        held_self,
        strength_round,
        prevent_each_round,
        round_prevents_from,
        each_round_from,
        strike_damage,
        self_damage,
        unpreventable,
        strikes_prevented,
        guard,
        sent_to_torpor,
        burned_by_strike,
        burns_ally_on_hit,
        stuns_on_hit,
        burns_electronic,
        reflects,
        committed_card,
        committed_weapon,
        additional_only,
        strike_weapon,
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
        liquefy_rider,
        distill_rider,
        diablerie_round,
        diablerie_rider,
        press_damage_rider,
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
        ends_combat_after,
        close_maneuver_blood,
        maneuver_blood,
        hand_damage_bonus,
        hand_damage_round,
        aggravated_as_normal,
        aggravated_as_normal_points,
        strike_card_toll,
        aim,
        aim_played,
        library_aim,
        no_press_round,
        inflicted_round,
        inflicted_combat,
        second,
        second_strike,
        strike_at_second,
        steal_card_on_hit,
        strike_zero,
        ends_unless_dodged,
        hand_strikes_each_round,
        hand_only_strikes,
        hand_only_pair,
        resolution_damage_close,
        redirect_rider,
        pool_if_burned,
        unpreventable_strike,
        unpreventable_aggravated,
        continue_press_blood,
        unlock_blood,
        restrained,
        aggravated_as_normal_combat,
        immune_to,
        bars_strikes_on_hit,
        dodged_rider,
        weapon_bonus,
        aim_no_press,
        damage_presses,
        struck_round,
        initial_first_strike,
        hand_size_next_round,
        also_dodges,
        no_additional_round,
        held_only_one,
        weapon_round,
        hardened,
        burn_ally_later,
        torpor_at_unlock,
        untouchable_round,
        mirror,
        from_retainers,
        retainer_prevents,
        hand_shield,
        first_strike_next_round,
        aim_hits,
        weapon_proof,
        strike_cap,
        struck_round_aggravated,
        agony,
        barred_disciplines,
        banked_from,
        strength_minus_round,
        unlock_opponent_rider,
        torpor_at,
        strike_prevent_each_round,
        round_strike_prevents,
        preventable_only_by,
        prevention_only_by,
        torpor_instead_of_burn,
        hand_hit_down,
        press_env,
        strike_harmless,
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
        plus_vs_ally,
        aggravate_next_hm,
        aggravated_melee_combat,
        strike_extra_normal,
        reflects_hand_round,
        burned_capacity,
        combat_lost,
        wave,
        as_ranged,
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
    /// The card of `play`, to go on or after `minion`'s combat.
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

/// A count of banked maneuvers or presses on a `Side`.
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
    /// Kept by a new round.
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
    /// This pair's strike, once chosen; `None` with `chosen` for a side
    /// without a strike in an additional pair.
    pub strike: Option<StrikeKind>,
    pub chosen: bool,
    /// Maneuvers and presses banked for this round.
    pub maneuvers: u8,
    pub presses: u8,
    /// Additional strikes left this round; one "(limited)" source a round.
    pub additional: u8,
    pub limited_used: bool,
    pub aggravated_hands: bool,
    /// Its hand damage aggravated for the rest of the combat (Bone Spur
    /// [PRO]): each new round starts with `aggravated_hands`.
    pub aggravated_hands_combat: bool,
    /// Blood burned to damage this round (Taste of Vitae).
    pub lost_to_damage: u8,
    /// Blood or life burned to damage: 2 as the damage resolves, 1 in the
    /// window opened right after, 0 after it (Tracker's Mark; rules-qa
    /// 124.235).
    pub just_lost: u8,
    /// Damage landed on it this combat, every round (Franciscus).
    pub combat_damage: u8,
    /// Damage the opposing minion inflicts on it before range, mended as
    /// the before-range window closes (Outside the Hourglass [TEM]).
    pub pre_range: u8,
    /// Unpreventable damage from out of the combat before range (Alejandro
    /// Aguirre), mended with `pre_range`, added after the prevention.
    pub pre_range_unpreventable: u8,
    /// That damage is aggravated (`GameState::inflicts_aggravated_on`).
    pub pre_range_aggravated: bool,
    /// Environmental damage before range, preventable, mended with
    /// `pre_range`, no opponent's (Portia; ANK 20170930).
    pub pre_range_environmental: u8,
    /// Damage of the opposing strike its own strike prevents as they
    /// resolve (Stunt Cycle).
    pub strike_shield: u8,
    /// It may burn n blood to prevent the opposing strike's damage this
    /// round, if it has Celerity [cel] (Stunt Cycle's opponent); the
    /// card it pays for.
    pub celerity_burn_prevent: Option<(u8, Source)>,
    pub pending: Damage,
    /// The prevention offer is open (closes on a pass).
    pub preventing: bool,
    /// The going-to-torpor step offered to this side, this damage.
    pub torpor_offered: bool,
    /// The damage-landing step offered to this side, this damage.
    pub landing_offered: bool,
    /// Burned instead of going to torpor by this damage (Decapitate [POT]).
    pub burn_instead_of_torpor: bool,
    /// Diablerized instead of going to torpor by this damage, by the
    /// opposing vampire (Amaranth).
    pub diablerized_instead_of_torpor: bool,
    /// Taken by this Methuselah instead of leaving the ready region by this
    /// damage (Lorenzo Detuono), an ally at no life with the life given.
    pub taken_instead: Option<(SeatId, u8)>,
    /// This side's strike takes the opposing minion if it is still of
    /// capacity or cost at most n as the damage is done (Pentweret).
    pub steals_opponent: Option<u8>,
    /// Wounded, its torpor waiting for the combat's end (Undead
    /// Persistence [for]); not in a new combat (LSJ 20030214).
    pub persisting: bool,
    /// "Gets a strength of n this combat" (spec §4.4.1: replaces the base).
    pub strength_set: Option<u8>,
    pub next_round_maneuvers: u8,
    /// Optional maneuvers usable in any round of this combat (Spirit's
    /// Touch [AUS] if this vampire blocks).
    pub combat_maneuvers: u8,
    /// Its once-each-combat additional strike was taken (Black Spiral Buddy).
    pub once_strike_taken: bool,
    /// Damage this side can prevent this round, at will (Precognition
    /// [AUS] in the first round).
    pub round_prevents: u8,
    /// Damage this side can prevent at will in any round of this combat
    /// (Beast Meld [ani][pro] if this vampire is blocked).
    pub combat_prevents: u8,
    /// This side can strike: combat ends in this round (Night Terrors
    /// [OBF][PRE]: the first).
    pub combat_ends_round: Option<u8>,
    /// This side can strike: combat ends in any round, unlocking its
    /// minion before combat ends if `Some(true)` and the opposing minion is
    /// an ally or younger then (Internal Recursion [pre]).
    pub combat_ends_any: Option<bool>,
    /// This minion cannot use equipment this combat (Form of the Bat); set
    /// through `bar_equipment`, which keeps `equipment_barred` in step.
    pub no_equipment: bool,
    /// Form of Mist [PRO] rider, armed by the play, fired by the strike.
    pub continue_rider: Option<(u8, u8)>,
    /// Torrent [CEL]: "if this vampire was blocked while performing an
    /// action, the action continues as if unblocked" — mandatory, free.
    pub continue_free: bool,
    /// Catatonic Fear [PRE] rider, armed by the play, fired by the strike:
    /// n unpreventable damage on the opposing minion after combat.
    pub after_damage_rider: Option<u8>,
    /// `after_damage_rider` at any range (Arianne, The Conqueror).
    pub after_damage_any: bool,
    /// Kiss of Cathari [OBF]/[PRE]: its strike stuns the opposing minion
    /// after combat, at close range and not dodged.
    pub after_stun_rider: bool,
    /// Serpent's Numbing Kiss [PRE][SER]: its strike puts the card on the
    /// opposing minion after combat, not dodged: (card, blood, lock, at
    /// close range only, only one on a minion).
    pub after_put_rider: Option<(Held, u8, bool, bool, bool)>,
    /// Chave de Braço [POT]: its card, put on the opposing minion as the
    /// round ends if the range is close and this side inflicted more.
    pub round_end_put: Option<Held>,
    /// Oubliette [OBT]: its strike makes the opposing minion burn n blood
    /// or life after combat, at any range, not dodged.
    pub after_burn_rider: Option<u8>,
    /// Mercy for the Weak: its strike makes the opposing vampire gain n
    /// blood after combat, at any range, not dodged; its card the cause.
    pub after_gain_rider: Option<(u8, Source)>,
    /// Its strike, resolved, burns it as the combat ends (Escaped Mental
    /// Patient).
    pub burn_self_rider: bool,
    /// The card in play the chosen strike comes from (a weapon).
    pub strike_source: Option<CardId>,
    /// The card and mode played for the strike chosen, a strike card from
    /// hand (Increased Strength reads the Disciplines it required).
    pub strike_play: Option<(u16, u8)>,
    /// The copy of the strike card played (Resilient Mind's immunity).
    pub strike_copy: crate::copies::Untracked<crate::copies::CopyId>,
    /// +n damage to its damaging strikes requiring the Discipline, this
    /// combat (Increased Strength).
    pub discipline_strike_bonus: Vec<(&'static str, u8)>,
    /// The weapon whose strike resolved, kept until its damage is applied
    /// (Sword of the Archangel: "burned during this weapon's strike
    /// resolution").
    pub resolved_with: Option<CardId>,
    /// What that strike inflicted on the opposing minion: its share of the
    /// opposing `struck_round` (Wooden Stake).
    pub resolved_inflicted: u8,
    /// The weapons its retainers used this resolution and the damage each
    /// inflicted on the opposing minion, immune to it or not, until it is
    /// applied (Ghoul Retainer's Wooden Stake; LSJ 20080210 "including all
    /// side-effects").
    pub retainer_with: Vec<(CardId, u8)>,
    /// The weapon whose strike sends the opposing vampire to torpor this
    /// resolution, moving onto it (`Effect::TransfersToTorporedOpponent`).
    pub transfer_on_torpor: Option<CardId>,
    /// The opposing minion's retainer this ranged strike is aimed at, at
    /// long range (rulebook "Retainers and Combat"): announced with it.
    pub strike_at: Option<CardId>,
    /// The initial strike this round must be this card's (a weapon's
    /// maneuver used, Sniper Rifle's range set): rulebook "Choose Strike".
    pub committed: Option<CardId>,
    /// `committed` by setting the range (Sniper Rifle), not by a maneuver:
    /// Lucian's opponent may still decline it (LSJ 20071017 against LSJ
    /// 20090528-2-2).
    pub committed_range_set: bool,
    /// `committed` to this ability of the card only (Tinglestripe [MYT]'s
    /// 1R strike).
    pub committed_ability: Option<u8>,
    /// The card in play this round's initial strike came from (Joumlon's
    /// Axe: "must be or have been with this weapon").
    pub initial_with: Option<CardId>,
    /// The weapon whose strike on this side burns it if any of that damage
    /// is prevented, and the damage it dealt (Dagger).
    pub prevented_watch: Option<(CardId, u8)>,
    /// Poker: the weapon whose strike on this side burns it if all its
    /// damage was prevented by cards requiring the Discipline.
    pub all_prevented_watch: Option<(CardId, &'static str)>,
    /// The prevention under way comes from a source requiring this
    /// Discipline (`apply_combat_effect_from`'s tags).
    pub preventing_with: Option<&'static str>,
    /// Strike damage on this side prevented this resolution: (by a source
    /// requiring `all_prevented_watch`'s Discipline, by any other).
    pub strike_prevented_by: (u8, u8),
    /// The weapon this side struck with, out of play once the damage is
    /// applied (Dagger's ranged strike).
    pub out_after: Option<CardId>,
    /// The additional strike granted by this weapon is only usable to
    /// strike with it, and may be declined (AK-47).
    pub additional_with: Option<CardId>,
    /// The additional strike granted by this printed stat is only usable
    /// for a strike card its requirements take, and may be declined
    /// (Valerius Maior, `Stat::StrikeGrantsLikeStrike`).
    pub additional_like: Option<cards::Stat>,
    /// The weapons it used this round: struck with, dodged or not, or any
    /// ability of theirs (Bundi's prevention) (Jack Dawson's "a weapon he
    /// used this round"; owner, rules-qa 124.122).
    pub used_weapons: Vec<CardId>,
    /// Optional presses only usable to continue combat (Righteous Blade).
    pub continue_presses: u8,
    /// Presses this round only usable to end combat (Cold Aura [NEC]).
    pub end_presses: u8,
    /// Optional presses only usable to continue, in any round of this
    /// combat (Harass).
    pub combat_continue_presses: u8,
    /// Additional strikes (limited) it gets each round of the combat
    /// (Octopod).
    pub strikes_each_round: u8,
    /// Mandatory additional strikes outside the limit each round of the
    /// combat (Battle Frenzy).
    pub free_strikes_each_round: u8,
    /// Blood it burns as each press step of the combat begins (Battle
    /// Frenzy).
    pub press_blood: u8,
    /// The round it cannot play strike cards (Coordinate Attacks).
    pub no_strike_cards_round: Option<u8>,
    /// No strike card this combat (Thoughts Betrayed [DOM]).
    pub no_strike_cards_combat: bool,
    /// The round it cannot maneuver in (Lapse [tem]).
    pub no_maneuver_round: Option<u8>,
    /// The round its initial strike is barred in (Lapse [TEM]).
    pub no_initial_strike_round: Option<u8>,
    /// (n, round): environmental damage the opposing minion takes that
    /// round (Thoughts Betrayed [dom]).
    pub environmental_round: Option<(u8, u8)>,
    /// Each opposing strike landing on it is half prevented, rounded up,
    /// the rest of the combat (Rockheart [VIS]).
    pub halve_strikes: bool,
    /// (n, round): unpreventable damage the opposing minion takes in that
    /// round's normal strike resolution (Gianna di Canneto).
    pub resolution_damage: Option<(u8, u8)>,
    /// +n to each damaging strike or effect against it, this combat (Dam
    /// the Heart's River: a frenzy effect on it).
    pub more_damage_taken: u8,
    /// Blood or life each strike of its not from a card costs it, this
    /// combat (Dam the Heart's River [QUI]), and `toll_due` its strike
    /// chosen and unpaid; it may then choose not to strike.
    pub strike_toll: u8,
    pub toll_due: bool,
    /// "This striking vampire also takes n aggravated damage", environmental,
    /// at close range only if set (Breath of the Dragon; Burst of Sunlight):
    /// this round's strike.
    pub self_strike_damage: Option<(u8, bool, bool)>,
    /// One optional maneuver or press for the combat, either (Mind Tricks
    /// [DEM]); `round_maneuver_or_press` for this round only (Hanna
    /// Redmonds's older opponent, the first).
    pub maneuver_or_press: u8,
    pub round_maneuver_or_press: u8,
    /// Leo Washington's older opponent's optional maneuver, the first round
    /// only, offered while it is still older (`round_maneuver`).
    pub round_maneuver: u8,
    /// Optional presses usable in any round of this combat (Hunter's
    /// Mark).
    pub combat_presses: u8,
    /// This side cannot strike: combat ends in this round (Hunter's Mark
    /// [CEL][THA] on the opposing minion: the first).
    pub no_combat_ends_round: Option<u8>,
    /// This side cannot strike: dodge in this round (Sanguine Entrapment).
    pub no_dodge_round: Option<u8>,
    /// From the round after this one, each round of the combat, it may
    /// burn n blood to prevent the opposing initial strike's damage
    /// (Superior Mettle [FOR]), paid for that card; `burn_to_prevent_asked`:
    /// the round offered.
    pub burn_to_prevent: Option<(u8, u8, Source)>,
    pub burn_to_prevent_asked: Option<u8>,
    /// Barred from "strike: combat ends" this combat (Mind of the Wilds;
    /// set again in a later combat of the action).
    pub no_combat_ends_combat: bool,
    /// No maneuver nor strike this round (Ossian's Auspex-playing foe).
    pub frozen_round: Option<u8>,
    /// No strike this round, nor a strike's maneuver (The Status
    /// Perfectus: the acting minion, the first round; LSJ 20001126).
    pub no_strike_round: Option<u8>,
    /// Strength this side can gain for the combat before range is
    /// determined in the first round (Show of Force): `Choice::GainStrength`.
    pub strength_option: u8,
    /// The action card this side's minion takes if it ends the combat
    /// before range in the first round (Monomancy): `Choice::EndCombat`.
    pub end_option: Option<Held>,
    /// A mandatory press, only usable to continue combat (Adrino
    /// Manauara): its controller cannot pass the press step while it can be
    /// used (rules-qa 14.1).
    pub mandatory_press: u8,
    /// As `mandatory_press`, only in the first round (Talbot's Chainsaw).
    pub first_round_press: u8,
    /// "+n strength that combat" (Kasim Bayar), kept each round.
    pub strength_mods: u8,
    /// Added to `strength_mods` each new round (Fire in the Blood [POT]).
    pub strength_growth: u8,
    /// "-n strength this combat" from the opposing side (Blight).
    pub strength_minus: u8,
    /// This combat, no additional strikes and no press to continue (Blight
    /// [NEC]): additional-strike cards not offered, none used.
    pub no_additional_strikes: bool,
    /// Riders of the chosen strike (Blood Rage, Soul Burn), fired as it
    /// lands: `Effect::FortitudeProofStrike`, `NullifyOpposingWeapons`.
    pub fortitude_proof: bool,
    pub nullifies_weapons: bool,
    /// This round, this minion cannot play prevention cards requiring
    /// Fortitude (a Fortitude-proof strike landed on it).
    pub no_fortitude_prevention: bool,
    /// This round, this vampire's weapon strikes inflict no damage.
    pub weapons_harmless: bool,
    /// Strike rider of the chosen strike, fired as it lands: no equipment
    /// prevention for the opposing minion this round (Personal Scourge).
    pub equipment_proof: bool,
    /// This round, no equipment of this minion prevents damage (an
    /// `equipment_proof` strike landed on it).
    pub no_equipment_prevention: bool,
    /// This vampire burned this round, a combatant: the blood on it as it
    /// burned, a diablerized one's before it was taken (Ritual of the Bitter
    /// Rose; LSJ 19970410, LSJ 20020411).
    pub burned_blood: Option<u8>,
    /// A strike this minion can choose this round (Hunger of Marduk).
    pub round_strike: Option<StrikeKind>,
    /// `round_strike` is good for one strike this round (Mythic Form).
    pub round_strike_once: bool,
    /// A strike it can use once each round of this combat (Mythic Form
    /// [PRO]): each round's `round_strike`, once.
    pub combat_strike: Option<StrikeKind>,
    /// A strike it can use once in any round of this combat, until used
    /// (Veiled Sight [CHI]): each round's `round_strike` while unused.
    pub combat_strike_once: Option<StrikeKind>,
    /// Non-aggravated damage it can prevent this round, at will (Mythic
    /// Form), and each round of the combat.
    pub round_normal_prevents: u8,
    pub normal_prevent_each_round: u8,
    /// Environmental damage the opposing minion takes each round, this
    /// combat (Carrion Crows); `environmental_close` at close range only
    /// (Dark Steel).
    pub environmental: u8,
    pub environmental_close: u8,
    /// Environmental damage the opposing minion takes each round of this
    /// combat while the card is in play (Bestial Vengeance's retainer).
    pub environmental_while: Vec<(CardId, u8)>,
    /// Riders of the chosen strike: undodgeable (Dust Up [ani]),
    /// aggravated (Sculpt the Flesh [pro]), its card put on the opposing
    /// minion as it lands (`held`).
    pub undodgeable_strike: bool,
    pub aggravated_strike: bool,
    /// This round, the opposing minion takes, as each strike resolution's
    /// damage lands, environmental damage as much as its strikes
    /// successfully inflict on it, aggravated if set (Blood of Acid).
    pub reflects_landed: Option<bool>,
    /// Damage its landing damage strike does to each retainer on the
    /// opposing minion (Hálito Negro), aggravated, and on its own retainers
    /// too (Body of Sun).
    pub retainer_strike_damage: u8,
    pub retainer_strike_aggravated: bool,
    pub retainer_strike_own: bool,
    /// Its strikes this round cannot be dodged (Sanguinary Wind).
    pub undodgeable_round: bool,
    /// The aim decision after this side's strike was chosen was passed
    /// (an aim is played on top of the chosen strike, owner 2026-10-11).
    pub aim_declined: bool,
    /// "Any effect which would make damage from this strike aggravated
    /// leaves the damage normal instead" (Psychic Assault).
    pub never_aggravated: bool,
    /// "If this striking vampire is Black Hand, the damage from this strike
    /// is unpreventable" (Psychic Assault), read as the strike resolves.
    pub unpreventable_if_black_hand: bool,
    /// Of `pending`, normal damage no effect may make aggravated (Psychic
    /// Assault's, against Dawn Operation).
    pub keep_normal: u8,
    /// Of `pending`, normal damage from a cleaved weapon, inflicted past an
    /// immunity to it (Cleave).
    pub cleaved_hit: u8,
    /// Of `pending`, normal damage mended for `mend_cost` blood a point
    /// (Sword of Nuln).
    pub costly_hit: u8,
    pub mend_cost: u8,
    /// Of `pending`, aggravated damage from such a weapon: healed, at
    /// `mend_cost` times the rate (Repair the Undead Flesh; LSJ 20031219).
    pub costly_aggravated: u8,
    /// Aggravated damage this round healed for blood, out of `pending` but
    /// landed (Repair the Undead Flesh).
    pub healed: u8,
    /// Expiate on this imbued, copies (kept across rounds), and whether
    /// it burned the combatants.
    pub expiate: u8,
    pub expiated: bool,
    /// The chosen strike is done with first strike (Donnybrook [obf]).
    pub first_strike: bool,
    /// Its strikes this round are with first strike (Christopher
    /// Houghton).
    pub first_strike_round: bool,
    pub held: Option<Held>,
    /// The card going on this side's minion as its strike resolves, landed
    /// or not (Molotov Cocktail).
    pub held_self: Option<Held>,
    /// +n strength this round (Bear's Skin [ani][pro]).
    pub strength_round: u8,
    /// Damage this side can prevent each round of the combat (Bear's Skin
    /// [ANI][PRO]), added to `round_prevents` as each round begins.
    pub prevent_each_round: u8,
    /// The Discipline tags of the card that granted each unit of
    /// `round_prevents` / `prevent_each_round` granted by one, read by
    /// Death of the Drum and a Fortitude-proof strike (rules-qa 122.3).
    pub round_prevents_from: Vec<&'static [&'static str]>,
    pub each_round_from: Vec<&'static [&'static str]>,
    /// Of `pending`, the damage from the opposing minion's strikes.
    pub strike_damage: Damage,
    /// This pair's damage the side inflicts on itself as it strikes
    /// (Breath of the Dragon, Zip Gun, Improvised Flamethrower): in its own
    /// `pending`, never the opponent's doing.
    pub self_damage: u8,
    /// Unpreventable damage from the opposing strike (Enhanced Coagulant):
    /// out of `pending`, so no prevention reaches it; added as the damage
    /// resolves.
    pub unpreventable: u8,
    /// This round, the opposing minion's strikes deal this side no damage
    /// (Rolling with the Punches [FOR]).
    pub strikes_prevented: bool,
    /// Damage prevented from the opposing minion's next hand or melee
    /// weapon strike this round (Nightstick).
    pub guard: u8,
    /// Sent to torpor (or burned, an ally) by the opposing strike as the
    /// damage applies (Touch of Oblivion [OBL]).
    pub sent_to_torpor: bool,
    /// Burned directly by the opposing strike (Invoke Poison Glands,
    /// Entombment [obt]); burns even an imbued rather than incapacitating it
    /// (rules-qa 87.12).
    pub burned_by_strike: bool,
    /// Its strike, landing, burns the opposing minion if an ally
    /// (Entombment [obt]); nothing on a vampire.
    pub burns_ally_on_hit: bool,
    /// Its strike, landing, stuns the opposing minion (Father Anthony).
    pub stuns_on_hit: bool,
    /// Smite: the electronic equipment on both combatants burns as its
    /// strike resolves, dodged or not.
    pub burns_electronic: bool,
    /// Inflict: for the rest of the combat, the damage this minion takes
    /// from hand and melee weapon strikes and from retainers is inflicted
    /// on the striker or the retainer too, as normal damage, prevented or
    /// not.
    pub reflects: bool,
    /// The round's initial strike, committed by a card played at the
    /// maneuver (Slam [POT]).
    pub committed_card: Option<StrikeKind>,
    /// The weapon and bonus of a weapon strike committed at the maneuver
    /// (Lam Into [for]): its strike, from that card, once chosen.
    pub committed_weapon: Option<(CardId, u8)>,
    /// The next additional strike is only usable as this strike (Voracious
    /// Vermin [ANI]).
    pub additional_only: Option<StrikeKind>,
    /// The opposing weapon a "burn weapon" strike is aimed at.
    pub strike_weapon: Option<CardId>,
    /// Frenzy effects on this minion this combat (Terror Frenzy): it cannot
    /// maneuver to close range, press to continue or use equipment, and
    /// its combat cards cost this much more blood. Tranquility Shield
    /// cancels them and bars more (`frenzy_immune`).
    pub no_close_maneuver: bool,
    pub no_continue_press: bool,
    /// Set through `bar_equipment`, as `no_equipment`.
    pub frenzy_no_equipment: bool,
    /// Drawing Out the Beast on this vampire: no maneuver to long range, no
    /// press to end combat, +n strength, and n unpreventable environmental
    /// damage in each round's press step ([ANI]) — frenzy effects.
    pub no_long_maneuver: bool,
    pub no_end_press: bool,
    /// This round only, no equipment and no press to end combat (Frenzy).
    pub no_equipment_round: bool,
    pub no_end_press_round: bool,
    /// This combat, it cannot cancel frenzy cards (Taming the Beast).
    pub no_frenzy_cancel: bool,
    pub frenzy_strength: u8,
    pub press_damage: u8,
    /// Necrosis [THN] landed: that much more, this round's press step only.
    pub press_damage_round: u8,
    /// Its last strike was a hand strike (Shoulder Drop).
    pub hand_struck: bool,
    /// Its last strike was with a melee weapon (Blade Clot).
    pub melee_struck: bool,
    /// That strike inflicted damage (Shoulder Drop).
    pub hand_landed: bool,
    /// A hand strike of its inflicted damage this round, and in the
    /// previous one (Smallpox Griet).
    pub hand_landed_round: bool,
    pub hand_landed_last_round: bool,
    /// The blood Liquefy the Mortal Coil [vic] burns as its strike lands.
    pub liquefy_rider: Option<u8>,
    /// Elixir of Distillation's strike is on.
    pub distill_rider: Option<u8>,
    /// The round its initial strike may diablerize (Liquefy [VIC]).
    pub diablerie_round: Option<u8>,
    /// That strike is on.
    pub diablerie_rider: bool,
    /// Necrosis [THN]'s, Dagon's Call's, until its strike resolves: (n,
    /// each round, on a vampire only).
    pub press_damage_rider: Option<(u8, bool, bool)>,
    /// This minion cannot maneuver this combat (Ni Dieu ni Maître [ani]).
    pub no_maneuver: bool,
    /// Imprison, copies: for the rest of the combat, no maneuver, no press
    /// to continue, and 1 more blood or life a copy for each strike but
    /// "combat ends", the copies adding up as Archon's tolls (no frenzy:
    /// Tranquility Shield leaves it).
    pub imprisoned: u8,
    pub combat_card_surcharge: u8,
    pub frenzy_immune: bool,
    /// Flesh of Marble this combat: `Some(aggravated too)`.
    pub marble: Option<bool>,
    /// Damage was successfully inflicted on this minion this round.
    pub damaged_round: bool,
    /// How much this round, and in the previous one (Ecstatic Agony).
    pub damage_round: u8,
    pub damage_last_round: u8,
    /// Optional maneuvers this round, only usable to get to close range
    /// (Angel's Gift).
    pub close_maneuvers: u8,
    /// Optional maneuvers this combat, only usable to get to long range
    /// (Repulsion [pre]).
    pub long_maneuvers: u8,
    /// Combat ends once this side's strike has resolved (Anesthetic Touch
    /// [obe]).
    pub ends_combat_after: bool,
    /// Dance with the Devil [OBF]/[THA]: a maneuver to close range for
    /// this blood, once this round (0: none).
    pub close_maneuver_blood: u8,
    /// Quick Meld [PRO]: a maneuver, either way, for this blood, once this
    /// round (0: none).
    pub maneuver_blood: u8,
    /// Rage of Apedemak: +n damage on this minion's hand strikes this
    /// combat.
    pub hand_damage_bonus: u8,
    /// +n to this round's hand strike (Invoke Poison Glands [ABO]: its
    /// Orun).
    pub hand_damage_round: u8,
    /// This round, aggravated damage to it treated as normal (Jua Vema).
    pub aggravated_as_normal: bool,
    /// This round, as many aggravated points treated as normal (Death
    /// Pact's, one each).
    pub aggravated_as_normal_points: u8,
    /// Ensnare a Beast [ANI]/[CEL]: this minion's strike cards cost +n
    /// blood or life this combat.
    pub strike_card_toll: u8,
    /// An aim on this minion's coming strike (Target Vitals): +n damage if
    /// it lands (0: none).
    pub aim: u8,
    /// An aim played or used on the chosen strike, canceled or not: one
    /// each strike (Target Vitals; LSJ 20100511).
    pub aim_played: bool,
    /// The aim card found in the library, due to be played as if from hand
    /// (Mikael Birkholm: `state::LIBRARY_PLAY`).
    pub library_aim: Option<u16>,
    /// Hit by an aimed strike: no press this round (Target Vitals).
    pub no_press_round: bool,
    /// Damage from this minion's strikes successfully inflicted on the
    /// opposing one this round: neither dodged, prevented nor ignored
    /// through an immunity (Disarm; rules-qa 116.138).
    pub inflicted_round: u8,
    /// `inflicted_round` summed over the combat (Transfusion [THN]).
    pub inflicted_combat: u8,
    /// A minion out of the combat striking beside this one each round
    /// (Winged Second).
    pub second: Option<MinionId>,
    /// The second's own side as it chose its strike this round, its
    /// `strike` none if it chose not to strike (`Engine::second_turn`).
    pub second_strike: Option<Box<Side>>,
    /// This strike is aimed at the opposing side's second, as at a
    /// retainer (Winged Second: "may be the target of effects that inflict
    /// damage or steal blood as a retainer could be").
    pub strike_at_second: bool,
    /// The card named with the strike, taken as it lands (Absorb the Mind
    /// [MYT]).
    pub steal_card_on_hit: Option<CardId>,
    /// The strike's damage reduced to zero (Autonomic Mastery [DOM]).
    pub strike_zero: bool,
    /// `ends_combat_after` lapses if the strike is dodged (Autonomic
    /// Mastery [DOM]).
    pub ends_unless_dodged: bool,
    /// Additional hand strikes (limited) granted after each normal pair of
    /// the combat (Fractura [str]); `hand_only_strikes` those left this
    /// round, `hand_only_pair` this pair's strike one of them.
    pub hand_strikes_each_round: u8,
    pub hand_only_strikes: u8,
    pub hand_only_pair: bool,
    /// Unpreventable environmental damage the opposing minion takes in each
    /// round's normal strike resolution at close range (Blissful Agony
    /// [val]).
    pub resolution_damage_close: u8,
    /// The minion the opposing vampire enters combat with if this side's
    /// combat ends strike resolves undodged (Blissful Agony [VAL]).
    pub redirect_rider: Option<MinionId>,
    /// Pool its controller gains if the striker is burned by this strike's
    /// resolution (Eye of Unforgiving Heaven), and its card, the cause.
    pub pool_if_burned: Option<(u8, Source)>,
    /// This strike's damage is unpreventable (Hexe [STR]); of the
    /// unpreventable damage on this side, the aggravated part.
    pub unpreventable_strike: bool,
    pub unpreventable_aggravated: u8,
    /// Blood it may burn once this round for a press only usable to
    /// continue (Lead Fist [vis]; 0: none).
    pub continue_press_blood: u8,
    /// Blood it may burn to unlock until the combat ends (Loving Agony
    /// [VAL]; 0: none).
    pub unlock_blood: u8,
    /// No maneuver to close range nor press to continue this combat, not a
    /// frenzy effect (Olid Loa).
    pub restrained: bool,
    /// `aggravated_as_normal` each round of the combat (Penitent Resilience
    /// [for][obe]).
    pub aggravated_as_normal_combat: bool,
    /// Card names with no effect on this minion, this combat or only the
    /// round given (Penitent Resilience: Flash Grenade).
    pub immune_to: Vec<(&'static str, Option<u8>)>,
    /// Riders of the chosen strike: landing, the opposing minion strikes no
    /// more this round; dodged, n damage to the striker and an optional
    /// press to the opposing minion (Pounce).
    pub bars_strikes_on_hit: bool,
    pub dodged_rider: u8,
    /// Melee weapons dealing +n damage (aggravated if set) in its strikes,
    /// this combat (Sword of the Righteous).
    pub weapon_bonus: Vec<(CardId, u8, bool)>,
    /// Its aim also bars the opposing press if it lands (Target Vitals).
    pub aim_no_press: bool,
    /// Optional presses this round settled by the round's strike damage as
    /// the press step opens (Backstep, Haymaker).
    pub damage_presses: Vec<cards::DamagePress>,
    /// Strike damage the opposing strikes inflicted on it this round, a
    /// dodged strike none, prevented or not, immune to it or not
    /// (Haymaker's "inflicts", rules-qa 116.44; Improvised Flamethrower's).
    pub struck_round: u8,
    /// Its initial strike this round is with first strike (Haymaker's
    /// opponent).
    pub initial_first_strike: bool,
    /// Hand size its controller gets for the rest of the combat if another
    /// round starts (Relentless Pursuit [POT]).
    pub hand_size_next_round: u8,
    /// Its chosen strike is also a dodge (Stutter-Step [CEL]).
    pub also_dodges: bool,
    /// No additional strike for it this round (Stutter-Step [CEL]).
    pub no_additional_round: bool,
    /// `held` goes on only a minion with none of its name (Scorpion's
    /// Touch; rules-qa 99.2).
    pub held_only_one: bool,
    /// This round's melee weapon riders on its strikes: (weapon, +n,
    /// aggravated, hardened) (Baal's Bloody Talons, Strike at the True
    /// Flesh).
    pub weapon_round: Vec<(CardId, u8, bool, bool)>,
    /// Of `pending.normal`, the damage only equipment or strikes may
    /// prevent (Strike at the True Flesh).
    pub hardened: u8,
    /// Its strike's riders on damage successfully inflicted (Cobra Fangs):
    /// the opposing ally burned later; the card whose stand-in sends the
    /// opposing vampire to torpor at its unlock.
    pub burn_ally_later: bool,
    pub torpor_at_unlock: Option<Held>,
    /// Opposing strikes at it have no effect on it, nor on its
    /// non-retainer cards, and retainers' damage none, this round (Eyes of
    /// Blades [AUS][CEL]).
    pub untouchable_round: bool,
    /// Opposing strikes at it have no effect on it on a tails, a heads
    /// ending it, this combat (Gemini's Mirror [OBF]).
    pub mirror: bool,
    /// Damage from the opposing retainers on it this round, and what it may
    /// prevent of it (Eyes of Blades [aus][cel]).
    pub from_retainers: u8,
    pub retainer_prevents: u8,
    /// Damage of the opposing minion's next hand strike this round it
    /// prevents (Forearm Block).
    pub hand_shield: u8,
    /// Its initial strike next round has first strike (Forearm Block).
    pub first_strike_next_round: bool,
    /// The chosen strike's aim clauses, applied as its damage is
    /// successfully inflicted (Target Hand, Head, Leg).
    pub aim_hits: Vec<cards::AimHit>,
    /// The opposing minion's weapons inflict no damage on it this combat
    /// (Mayaparisatya [chi]).
    pub weapon_proof: bool,
    /// The chosen strike inflicts at most this much (Quick Jab).
    pub strike_cap: Option<u8>,
    /// Of `struck_round`, the aggravated damage (Revelation of Wrath).
    pub struck_round_aggravated: u8,
    /// Sympathetic Agony this combat: `Some(additional strikes barred too)`.
    pub agony: Option<bool>,
    /// It cannot play cards requiring these Disciplines this combat, every
    /// bar's (Pseudo-Blindness [CHI], Powder of Rigidity).
    pub barred_disciplines: Vec<&'static str>,
    /// The tags of the card each banked maneuver or press came from, a card
    /// requiring none unlisted: usable under Target Leg (rules-qa 121.161).
    /// `bank` and `spend` keep each bank's entries within its count.
    pub banked_from: Vec<(Bank, &'static [&'static str])>,
    /// "-n strength this round" from the opposing side (Song of Serenity
    /// [ani]).
    pub strength_minus_round: u8,
    /// Its combat ends strike unlocks the opposing minion, not dodging,
    /// as it resolves (Meld with the Land [vic]).
    pub unlock_opponent_rider: bool,
    /// (n, its `combat_damage` then): sent to torpor once it has taken n
    /// more this combat (Kraken's Kiss; LSJ 20010610).
    pub torpor_at: Option<(u8, u8)>,
    /// Strike damage it may prevent each round, and what is left this
    /// round (Armor of Caine's Fury [val]).
    pub strike_prevent_each_round: u8,
    pub round_strike_prevents: u8,
    /// Its landed strike's rider: the opposing prevention this round only
    /// by cards requiring one of these (Death of the Drum).
    pub preventable_only_by: Option<&'static [&'static str]>,
    /// This round, prevention only by cards requiring one of these.
    pub prevention_only_by: Option<&'static [&'static str]>,
    /// Going down this combat, sent to torpor instead of burned (Ashes to
    /// Ashes [for]).
    pub torpor_instead_of_burn: bool,
    /// (round, blood): its hand strikes' damage that round sends the
    /// opposing vampire to torpor, burning that blood, or burns the ally
    /// (Basilisk's Touch).
    pub hand_hit_down: Option<(u8, u8)>,
    /// Preventable damage on the opposing minion as each press step
    /// begins (Crawling Chamber [VIS]).
    pub press_env: u8,
    /// Its chosen weapon strike inflicts no damage (Darkling Trickery
    /// [MYT]).
    pub strike_harmless: bool,
    /// +n strength on its initial strike this round (Swoop).
    pub initial_strength_round: u8,
    /// +n strength on its next additional strike this round, and on the
    /// current pair's once it took it (Shadow of the Wolf; LSJ 19970331).
    pub additional_strength: u8,
    pub pair_strength: u8,
    /// Once each round of this combat per copy, it may cancel an opposing
    /// maneuver (Rigor Mortis [THN]; D7): the copies, the round it last
    /// did and how many it used that round.
    pub cancels_maneuvers: u8,
    pub maneuver_cancel_round: Option<u8>,
    pub maneuver_cancels_used: u8,
    /// The tags of each card giving it a press only usable to end combat
    /// each round of the combat (Fear of the Void Below [dai]).
    pub end_press_each_round: Vec<&'static [&'static str]>,
    /// Cards the opposing minion's controller discards at random in each
    /// round's normal strike resolution (Fear of the Void Below [DAI]).
    pub discards_each_round: u8,
    /// Card labels this minion cannot play this combat (Immense Size).
    pub barred_labels: Vec<crate::library::Label>,
    /// This pair, the opposing strike's aggravated damage is treated as
    /// normal as it resolves (Ignore the Searing Flames [ser]).
    pub strike_aggravated_as_normal: bool,
    /// Immune to aggravated damage this round (Ignore the Searing Flames
    /// [DAI]).
    pub immune_aggravated_round: bool,
    /// First strike with its hand and melee weapon strikes this round
    /// (Silence of Death).
    pub hand_melee_first_round: bool,
    /// The chosen strike's +n against an opposing ally (Coagulate Blood).
    pub plus_vs_ally: u8,
    /// Its next hand or melee weapon strike this combat is aggravated
    /// (Blood Agony [qui]); its melee weapon strikes all combat ([QUI]).
    pub aggravate_next_hm: bool,
    pub aggravated_melee_combat: bool,
    /// The chosen strike's X more normal damage (Eruption of Vitae [QUI]).
    pub strike_extra_normal: u8,
    /// This round, the opposing hand strikes' damage dealt back, once per
    /// copy (King of the Mountain [FOR]; copies add, rules-qa 126.41).
    pub reflects_hand_round: u8,
    /// The capacity of this vampire burned this round, as it burned (Soul
    /// Stealing), beside `burned_blood`.
    pub burned_capacity: Option<u8>,
    /// Blood or life burned to damage this combat (Imposing Phantasm).
    pub combat_lost: u8,
    /// This round its maneuver and press cards cost 1 more blood, and its
    /// strike cards if set (Wave of Lethargy).
    pub wave: Option<bool>,
    /// Strike played through Blood of the Cobra [QUI]: its hand or melee
    /// weapon damage at close range only, not a hand strike (RTR 20010711).
    pub as_ranged: bool,
}

impl Side {
    /// A unit of `round_prevents` usable now: `Some(None)` one no
    /// Discipline card granted, `Some(Some(k))` the one granted by
    /// `round_prevents_from[k]`'s card; under Death of the Drum only one of
    /// its Disciplines, under a Fortitude-proof strike none of Fortitude.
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

    /// The newest weapon it used this round that it still bears.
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

    /// One more in bank `b`, from a card requiring `tags`.
    pub(crate) fn bank(&mut self, b: Bank, tags: &'static [&'static str]) {
        *self.count(b) += 1;
        if !tags.is_empty() {
            self.banked_from.push((b, tags));
        }
    }

    /// One of bank `b` spent: hobbled to `only`, one banked from a card
    /// requiring one of them; else one from no card first.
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

    /// The first of `banks` holding one banked from a card requiring one
    /// of `only`.
    pub(super) fn spared(&self, banks: &[Bank], only: &'static [&'static str]) -> Option<Bank> {
        banks.iter().copied().find(|&b| {
            self.banked_from
                .iter()
                .any(|&(x, t)| x == b && requires_any(t, only))
        })
    }

    /// No additional strike for this side: Blight's, this round's
    /// (Stutter-Step [CEL]), or a card on it (Decompose), read live.
    pub(crate) fn no_additional(&self, st: &GameState) -> bool {
        self.no_additional_strikes
            || self.no_additional_round
            || st.hosts(self.minion, cards::Modifier::HostNoAdditionalStrikes)
    }

    /// What a strike of `kind` costs this minion (Dam the Heart's River
    /// [QUI], Imprison but for "combat ends").
    pub fn toll_for(&self, kind: Option<StrikeKind>) -> u8 {
        self.strike_toll + self.imprisoned_toll(kind)
    }

    /// Imprison's toll on a strike of `kind`: none on "combat ends".
    pub fn imprisoned_toll(&self, kind: Option<StrikeKind>) -> u8 {
        match kind {
            Some(StrikeKind::CombatEnds { .. }) => 0,
            _ => self.imprisoned,
        }
    }

    /// Any toll on its strikes: it may choose not to strike.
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

    /// Its strike is aimed at a retainer or at the opposing second, not at
    /// the opposing minion.
    pub(super) fn aimed_aside(&self) -> bool {
        self.strike_at.is_some() || self.strike_at_second
    }

    /// Of the points prevented, `a` aggravated and `n` normal were from the
    /// opposing strikes.
    pub(super) fn strike_prevented(&mut self, a: u8, n: u8) {
        let cut = a.min(self.strike_damage.aggravated) + n.min(self.strike_damage.normal);
        let watched = self.all_prevented_watch.map(|(_, d)| d);
        if watched.is_some() && self.preventing_with == watched {
            self.strike_prevented_by.0 += cut;
        } else {
            self.strike_prevented_by.1 += cut;
        }
        let d = &mut self.strike_damage;
        d.aggravated -= a.min(d.aggravated);
        d.normal -= n.min(d.normal);
        d.gun = d.gun.min(d.normal);
        d.gun_aggravated = d.gun_aggravated.min(d.aggravated);
    }

    /// The opposing strikes' damage still pending on it.
    pub(super) fn strike_pending(&self) -> u8 {
        let (s, p) = (self.strike_damage, self.pending);
        s.normal.min(p.normal) + s.aggravated.min(p.aggravated)
    }

    /// Prevent up to `n` of the pending damage from the opposing strike,
    /// aggravated first when `aggravated` (none otherwise).
    pub(crate) fn prevent_strike(&mut self, n: u8, aggravated: bool) {
        let (s, p) = (self.strike_damage, self.pending);
        let before = Damage {
            normal: s.normal.min(p.normal),
            aggravated: s.aggravated.min(p.aggravated),
            gun: s.gun.min(p.gun),
            gun_aggravated: s.gun_aggravated.min(p.gun_aggravated),
        };
        let mut d = before;
        d.prevent(n, aggravated);
        let (pa, pn) = (before.aggravated - d.aggravated, before.normal - d.normal);
        let p = &mut self.pending;
        p.aggravated -= pa;
        p.normal -= pn;
        p.gun = p.gun.saturating_sub(before.gun - d.gun).min(p.normal);
        p.gun_aggravated = p
            .gun_aggravated
            .saturating_sub(before.gun_aggravated - d.gun_aggravated)
            .min(p.aggravated);
        self.strike_prevented(pa, pn);
    }

    /// This minion cannot use equipment this combat (Form of the Bat, a
    /// frenzy card).
    pub fn equipment_barred(&self) -> bool {
        self.no_equipment || self.frenzy_no_equipment || self.no_equipment_round
    }

    /// Bar this side from equipment this combat (`frenzy`: a frenzy card's,
    /// Tranquility Shield lifts it), its minion listed in
    /// `GameState::equipment_barred` too: its equipment's Disciplines are
    /// not its own meanwhile (rules-qa 76.16).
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

    /// Damage from the opposing minion's strike it is immune to: none
    /// lands, `struck_round` counts it (`CombatCtx::immune_hit`).
    pub(super) fn immune_hit(&mut self, n: u8) {
        self.struck_round = self.struck_round.saturating_add(n + self.more_damage_taken);
    }

    /// Damage from the opposing minion's strike, unless those are prevented
    /// this round (Rolling with the Punches [FOR]); `gun`: from a gun.
    pub(super) fn strike_hit(&mut self, n: u8, aggravated: bool, gun: bool) {
        // Dam the Heart's River: a damaging strike only (RTR 19960221).
        let n = if n > 0 { n + self.more_damage_taken } else { 0 };
        self.struck_round = self.struck_round.saturating_add(n);
        if aggravated {
            self.struck_round_aggravated = self.struck_round_aggravated.saturating_add(n);
        }
        if self.strikes_prevented {
            return;
        }
        self.pending.add(n, aggravated);
        self.strike_damage.add(n, aggravated);
        match (gun, aggravated) {
            (true, false) => {
                self.pending.gun += n;
                self.strike_damage.gun += n;
            }
            (true, true) => {
                self.pending.gun_aggravated += n;
                self.strike_damage.gun_aggravated += n;
            }
            (false, _) => {}
        }
        // Rockheart [VIS]: half of each later strike, rounded up.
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

    /// The strike chosen at +n damage (Strike with Conviction's weapon
    /// strike).
    pub(crate) fn raise_strike(&mut self, n: u8) {
        self.strike = match self.strike {
            Some(StrikeKind::Melee { bonus, aggravated }) => Some(StrikeKind::Melee {
                bonus: bonus + n,
                aggravated,
            }),
            // Bundi's hand strike (LSJ 20090114).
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
            k => k,
        };
    }

    /// A new strike chosen: the old one's riders are gone.
    pub(super) fn set_strike(&mut self, k: Option<StrikeKind>) {
        self.strike = k;
        self.strike_at_second = false;
        self.strike_source = None;
        self.strike_play = None;
        self.strike_copy = Default::default();
        self.fortitude_proof = false;
        self.equipment_proof = false;
        self.nullifies_weapons = false;
        self.undodgeable_strike = false;
        self.aggravated_strike = false;
        self.retainer_strike_damage = 0;
        self.retainer_strike_aggravated = false;
        self.retainer_strike_own = false;
        self.never_aggravated = false;
        self.unpreventable_if_black_hand = false;
        self.aim_declined = false;
        self.aim_played = false;
        self.first_strike = false;
        self.strike_weapon = None;
        self.steal_card_on_hit = None;
        self.strike_zero = false;
        self.ends_unless_dodged = false;
        self.redirect_rider = None;
        self.unpreventable_strike = false;
        self.bars_strikes_on_hit = false;
        self.dodged_rider = 0;
        self.also_dodges = false;
        self.strike_cap = None;
        self.burn_self_rider = false;
        self.unlock_opponent_rider = false;
        self.preventable_only_by = None;
        self.strike_harmless = false;
        self.plus_vs_ally = 0;
        self.strike_extra_normal = 0;
        self.as_ranged = false;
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
            continue_rider: None,
            continue_free: false,
            after_damage_rider: None,
            after_stun_rider: false,
            after_burn_rider: None,
            after_gain_rider: None,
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

    /// The damage `d` pending on it as it would land: no aggravated point it
    /// is immune to (Ignore the Searing Flames [DAI]), those it treats as
    /// normal moved (Jua Vema, Gotsdam, Ignore the Searing Flames [ser]).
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
            self.strike_damage.aggravated.min(d.aggravated)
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
