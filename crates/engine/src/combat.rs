//! Combat (rulebook "Combat"; spec §4): `CombatCtx`, its round steps and
//! damage. A combat is part of its action (spec §4.1.2); each step is a
//! window over the combatants, the acting side first (rules-qa 1.2).

use crate::actions::{ActionState, PsycheNext};
use crate::cards::{self, Effect, PlayCtx, StrikeKind, Window};
use crate::decision::{Choice, DecisionRequest, WindowLabel};
use crate::game::{Engine, Flow};
use crate::ids::{MinionId, SeatId};
use crate::library::{Label, LIBRARY};
use crate::notes::{Cause, Rule, Source};
use crate::plays::ModeLayers;
use crate::state::{CardId, Expiry, GameState, Release, TimedStat};
use crate::window::OrderedWindow;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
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

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Step {
    #[default]
    BeforeRange,
    DetermineRange,
    BeforeStrikes,
    /// Side `i` chooses its strike.
    ChooseStrike(usize),
    /// The first strike chosen, before the second
    /// (`Window::CombatStrikeAnnounced`; rules-qa 44.8).
    BetweenStrikes,
    /// Both strikes chosen, before they resolve.
    BeforeResolution,
    /// Side `i` prevents the damage pending on it.
    Prevent(usize),
    /// A prevention of `n` covering part of mixed damage on `side`: `by`
    /// picks the aggravated points it covers (spec §4.5.2; owner
    /// 2026-09-04), then `back` to that side's prevention, None the others';
    /// `with` as for `AllocateSource`.
    Allocate {
        side: usize,
        n: u8,
        by: SeatId,
        back: Option<usize>,
        with: Option<&'static str>,
    },
    /// Points just prevented on `side`: `by` picks how many were strike
    /// damage, in `lo_a..=hi_a` / `lo_n..=hi_n` (Disarm reads it; rules-qa
    /// 29.3). Then `back`, as for `Allocate`.
    AllocateSource {
        side: usize,
        lo_a: u8,
        hi_a: u8,
        lo_n: u8,
        hi_n: u8,
        by: SeatId,
        back: Option<usize>,
        /// Poker's watched Discipline, when the prevention required it
        /// (`Side::preventing_with`, kept for the pick).
        with: Option<&'static str>,
    },
    /// Prevention by minions out of the combat, each Methuselah from the
    /// acting one (Martyr's Resilience; ANK 20181101).
    OthersPrevent,
    /// The damage about to land sends side `1 - i`'s vampire to torpor:
    /// side `i` may replace it (Decapitate [POT]).
    GoingToTorpor(usize),
    AdditionalStrikes,
    Press,
    EndOfRound,
    /// After the preventions, side `i`'s hand or melee weapon strike damage
    /// about to land: its striker's moment (Twisting the Knife).
    DamageLanding(usize),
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

    fn add(&mut self, n: u8, aggravated: bool) {
        if aggravated {
            self.aggravated += n;
        } else {
            self.normal += n;
        }
    }

    /// Prevent up to `n` points, aggravated first when allowed; returns
    /// what was prevented (a partial cover is `Step::Allocate`, rules-qa 4.2).
    fn prevent(&mut self, n: u8, aggravated_ok: bool) -> u8 {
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
    fn prevent_non_gun(&mut self, n: u8) {
        let a = n.min(self.aggravated - self.gun_aggravated);
        self.aggravated -= a;
        let b = (n - a).min(self.normal - self.gun);
        self.normal -= b;
    }
}

/// The copies of Cleave on the strike's weapon this action.
fn cleaves(action: Option<&crate::actions::ActionCtx>, source: Option<CardId>) -> u8 {
    action.map_or(0, |a| {
        a.cleaved.iter().filter(|&&w| Some(w) == source).count() as u8
    })
}

/// Whether a damaging strike of kind `k` reaches the opposing minion, dodges
/// and immunities aside: a hand strike at close range, a melee or damage
/// strike at its range unless made harmless, Earthshock at any range,
/// Fractured Armament's damage at close range. The immune share (rules-qa
/// 116.138) and the strike's own arm both read it.
fn strike_reaches(k: StrikeKind, close: bool, harmless: bool) -> bool {
    match k {
        StrikeKind::Hand { .. } => close,
        StrikeKind::Melee { .. } => close && !harmless,
        StrikeKind::Damage { .. }
        | StrikeKind::CapacityGap { .. }
        | StrikeKind::ChosenWeaponDamage { .. }
        | StrikeKind::ChosenWeaponPoolCost => (k.ranged() || close) && !harmless,
        StrikeKind::RangedStrength { .. } => !harmless,
        StrikeKind::BurnEquipment { damage } => damage > 0 && close,
        _ => false,
    }
}

/// Side `i`'s first-round maneuver left, while its opponent still grants it
/// (Leo Washington's "older" read live: rules-qa 111.46, D13).
fn round_maneuver(st: &GameState, c: &CombatCtx, i: usize) -> u8 {
    let live = st.printed_mod(
        c.sides[i].minion,
        crate::cards::Stat::FirstRoundManeuver,
        crate::state::PrintedCtx {
            opponent: Some(c.sides[1 - i].minion),
            ..Default::default()
        },
    );
    c.sides[i].round_maneuver.min(live.max(0) as u8)
}

/// Side `s`'s printed damage added to a damage-dealing strike: on every
/// strike (Harry Reese), on a weapon's (Janni, a melee weapon's hand strike
/// too: Bundi's reading, LSJ 20071020).
fn strike_plus(st: &GameState, s: &Side, ctx: crate::state::PrintedCtx) -> u8 {
    // The strike card played: its Disciplines (Reverend Blackwood).
    let ctx = crate::state::PrintedCtx {
        card: s.strike_play,
        ..ctx
    };
    let weapon = s
        .strike_source
        .is_some_and(|w| cards::is_weapon(st.cards[w.index()].card));
    // Mass Reality: its controller's minions, copies stacking (LSJ
    // 20020904).
    let owner = st.minions[s.minion.index()].owner;
    let mass: i32 = st
        .in_play_layers()
        .map(|l| match l.modifier {
            cards::Modifier::ControllersWeaponStrikeDamage(k)
                if st.card_controller(l.source) == owner =>
            {
                k as i32
            }
            _ => 0,
        })
        .sum();
    let n = st.printed_mod(s.minion, cards::Stat::StrikeDamage, ctx)
        + if weapon {
            st.printed_mod(s.minion, cards::Stat::WeaponStrikeDamage, ctx) + mass
        } else {
            0
        };
    n.max(0) as u8
}

/// Side `i`'s printed bonus to a ranged strike, at either range
/// (Noluthando's damage, The Dracon's steal).
fn ranged_bonus(st: &GameState, c: &CombatCtx, i: usize, ranged: bool, stat: cards::Stat) -> i32 {
    if !ranged {
        return 0;
    }
    let ctx = crate::state::PrintedCtx {
        opponent: Some(c.sides[1 - i].minion),
        ..Default::default()
    };
    st.printed_mod(c.sides[i].minion, stat, ctx)
}

/// Darkness Within: 1 blood or life from `foe` to its `card`, if any left.
fn drain_one(st: &mut GameState, card: CardId, foe: MinionId) {
    if st.minions[foe.index()].blood > 0 {
        st.lose_blood(foe, 1);
        st.cards[card.index()].counters += 1;
    }
}

/// Does the weapon a strike came from carry rider `e` on its strike?
/// The weapons side `i`'s retainers use this round, still in play on its
/// minion: (retainer, weapon, strength) (Ghoul Retainer).
fn retainer_uses_now(
    st: &crate::state::GameState,
    c: &CombatCtx,
    i: usize,
) -> Vec<(CardId, CardId, u8)> {
    let m = c.sides[i].minion;
    let on = |id: CardId| st.cards[id.index()].present() && st.cards[id.index()].host == Some(m);
    c.retainer_uses
        .iter()
        .filter(|&&(r, w, round, _)| round == c.round && on(r) && on(w))
        .map(|&(r, w, _, s)| (r, w, s))
        .collect()
}

/// The strike a weapon's strike ability makes (its first `Strike`).
fn weapon_strike_kind(st: &crate::state::GameState, w: CardId) -> Option<StrikeKind> {
    cards::lookup(st.cards[w.index()].card)?
        .abilities
        .iter()
        .filter(|m| m.windows.contains(&cards::Window::CombatStrikeDeclaration))
        .flat_map(|m| m.effects)
        .find_map(|e| match e {
            Effect::Strike(k) => Some(*k),
            _ => None,
        })
}

/// What a retainer's weapon uses leave to apply after the strikes.
#[derive(Default)]
struct RetainerSpent {
    burned: Vec<CardId>,
    counters: Vec<(CardId, u8)>,
}

/// Side `i`'s retainer uses weapon `w` in the normal strike resolution: no
/// strike, its damage the retainer's environmental damage (dodge or not;
/// `immune`: Carolina Vález, Mictlantecuhtli, none lands), at `strength`,
/// the weapon's riders as its strike's, its bearer the employer (Ghoul
/// Retainer; LSJ 20080210, ANK 20171003, TOM 19951114).
fn retainer_weapon_use(
    st: &crate::state::GameState,
    c: &mut CombatCtx,
    i: usize,
    w: CardId,
    strength: u8,
    immune: bool,
    spent: &mut RetainerSpent,
) {
    let (j, close) = (1 - i, c.range == Range::Close);
    let opp = c.sides[j].minion;
    let card = st.cards[w.index()].card;
    let rider = |e: Effect| source_rider(st, Some(w), e);
    let ammo = |close_long: bool| {
        c.ammo.iter().find_map(|&(g, a)| match a {
            cards::Ammo::DamageByRange { close, long } if g == w => {
                Some(if close_long { close } else { long } as i32)
            }
            _ => None,
        })
    };
    let (n, aggravated) = match weapon_strike_kind(st, w) {
        Some(StrikeKind::Damage {
            n,
            ranged,
            aggravated,
        }) if ranged || close => {
            let n = (n as i32 + ammo(close).unwrap_or(0)).max(0) as u8;
            (n, aggravated)
        }
        Some(StrikeKind::Melee { bonus, aggravated }) if close => (strength + bonus, aggravated),
        Some(StrikeKind::Hand { bonus }) if close => (strength + bonus, false),
        Some(StrikeKind::Torpor { .. }) if close && st.minions[opp.index()].is_vampire() => {
            c.sides[j].sent_to_torpor = true;
            if rider(Effect::TransfersToTorporedOpponent) {
                c.sides[i].transfer_on_torpor = Some(w);
            }
            (0, false)
        }
        _ => (0, false),
    };
    let clan = st.minions[opp.index()].clan();
    let against = cards::lookup(card).is_some_and(|d| {
        d.abilities
            .iter()
            .flat_map(|m| m.effects)
            .any(|e| matches!(e, Effect::AggravatedAgainstClan(k) if clan == Some(*k)))
    });
    if n > 0 && !immune {
        c.sides[j]
            .pending
            .add(n + c.sides[j].more_damage_taken, aggravated || against);
    }
    // Inflicted on an immune target too (rules-qa 116.138).
    if n > 0 && rider(Effect::CountersPerDamage) {
        spent.counters.push((w, n));
    }
    if n > 0 {
        c.sides[i]
            .retainer_with
            .push((w, n + c.sides[j].more_damage_taken));
    }
    if let Some(k) = cards::lookup(card).and_then(|d| {
        d.abilities
            .iter()
            .flat_map(|m| m.effects)
            .find_map(|e| match e {
                Effect::BearerDamageOncePerCombat(k) => Some(*k),
                _ => None,
            })
    }) {
        if !c.bearer_damaged.contains(&w) {
            c.sides[i].pending.add(k, false);
            c.sides[i].self_damage += k;
            c.bearer_damaged.push(w);
        }
    }
    if rider(Effect::BurnAfterStrike) {
        spent.burned.push(w);
    }
}

/// The Discipline whose cards preventing all of weapon `w`'s strike burn it
/// (Poker).
fn all_prevented_rider(st: &crate::state::GameState, w: CardId) -> Option<&'static str> {
    cards::lookup(st.cards[w.index()].card)?
        .abilities
        .iter()
        .flat_map(|m| m.effects.iter())
        .find_map(|e| match e {
            Effect::BurnIfAllPreventedByCardsRequiring(d) => Some(*d),
            _ => None,
        })
}

fn source_rider(st: &crate::state::GameState, source: Option<CardId>, e: Effect) -> bool {
    source.is_some_and(|w| {
        cards::lookup(st.cards[w.index()].card)
            .is_some_and(|d| d.abilities.iter().any(|m| m.effects.contains(&e)))
    })
}

/// Does the weapon's ability striking `k` carry rider `e` (Dagger: its
/// ranged strike's only)?
fn strike_rider(st: &crate::state::GameState, w: CardId, k: StrikeKind, e: Effect) -> bool {
    cards::lookup(st.cards[w.index()].card).is_some_and(|d| {
        d.abilities.iter().any(|m| {
            m.effects.contains(&e)
                && m.effects.iter().any(|x| {
                    matches!(x, Effect::Strike(s) if std::mem::discriminant(s) == std::mem::discriminant(&k))
                })
        })
    })
}

/// A side's strike choice, as it opened (`pre`) and as the other side's
/// opened (`post`): a cancel reverts what changed between them and nothing
/// later (Primal Instincts; RTR 20040501).
#[derive(Clone, Debug)]
pub struct StrikeUndo {
    pre: StrikeSnap,
    post: Option<StrikeSnap>,
}

/// What a strike choice can change: both sides and the combat's stores a
/// strike card writes beyond them (Mummify, Grasp of the Python).
#[derive(Clone, Debug)]
struct StrikeSnap {
    side: Side,
    opposing: Side,
    after_combat: usize,
    torpor_after_combat: usize,
    next_round_range: Option<Range>,
    next_round_hand_only: bool,
}

impl StrikeSnap {
    fn of(c: &CombatCtx, i: usize) -> Self {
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
fn drain_span<T>(v: &mut Vec<T>, a: usize, b: usize) {
    let a = a.min(v.len());
    let b = b.clamp(a, v.len());
    v.drain(a..b);
}

fn revert_side(cur: &mut Side, pre: &Side, post: &Side) {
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
        as_ranged_due,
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
    /// A non-ranged strike card requiring this Discipline due from the hand,
    /// to be used as if ranged (Blood of the Cobra [QUI]); `as_ranged` the
    /// strike so played: its hand or melee weapon damage at close range
    /// only, not a hand strike (RTR 20010711).
    pub as_ranged_due: Option<&'static str>,
    pub as_ranged: bool,
}

impl Side {
    /// A unit of `round_prevents` usable now: `Some(None)` one no
    /// Discipline card granted, `Some(Some(k))` the one granted by
    /// `round_prevents_from[k]`'s card; under Death of the Drum only one of
    /// its Disciplines, under a Fortitude-proof strike none of Fortitude.
    fn usable_round_prevent(&self) -> Option<Option<usize>> {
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

    fn count(&mut self, b: Bank) -> &mut u8 {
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
    fn spend(&mut self, b: Bank, only: Option<&'static [&'static str]>) {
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
    fn spared(&self, banks: &[Bank], only: &'static [&'static str]) -> Option<Bank> {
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

    fn new(minion: MinionId, seat: SeatId) -> Self {
        Self {
            minion,
            seat,
            ..Default::default()
        }
    }

    /// Its strike is aimed at a retainer or at the opposing second, not at
    /// the opposing minion.
    fn aimed_aside(&self) -> bool {
        self.strike_at.is_some() || self.strike_at_second
    }

    /// Of the points prevented, `a` aggravated and `n` normal were from the
    /// opposing strikes.
    fn strike_prevented(&mut self, a: u8, n: u8) {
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
    fn strike_pending(&self) -> u8 {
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
    fn immune_hit(&mut self, n: u8) {
        self.struck_round = self.struck_round.saturating_add(n + self.more_damage_taken);
    }

    /// Damage from the opposing minion's strike, unless those are prevented
    /// this round (Rolling with the Punches [FOR]); `gun`: from a gun.
    fn strike_hit(&mut self, n: u8, aggravated: bool, gun: bool) {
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
    fn guard_hit(&mut self, n: u8) {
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
    fn set_strike(&mut self, k: Option<StrikeKind>) {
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

    fn new_round(&mut self) {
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

/// What a strike's damage successfully inflicted on side `i` owes, settled
/// as the damage lands (`Engine::settle_hit_due`).
#[derive(Clone, Copy, Debug)]
enum HitDue {
    /// An aim's clause (Target Hand, Head, Leg).
    Aim(cards::AimHit),
    /// The struck ally burns later (Cobra Fangs).
    BurnLater,
    /// The struck vampire's torpor at its unlock, the card's stand-in on
    /// it (Cobra Fangs [SER]).
    TorporAtUnlock(Held),
}

/// Each side's damage set aside (pending, strike damage, unpreventable
/// normal and aggravated), the retainers' (`CombatCtx::damage_shelf`).
pub type DamageShelf = ([(Damage, Damage, u8, u8); 2], Vec<(CardId, u8)>);

/// A strike effect landed (`CombatCtx::landed`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Landed {
    /// Liquefy the Mortal Coil [vic]: that blood from that vampire.
    Liquefy(MinionId, u8),
    /// Elixir of Distillation: that vampire and blood, if it landed, that
    /// weapon.
    Distill(Option<(MinionId, u8)>, CardId),
    /// Father Anthony: that minion stunned.
    Stun(MinionId),
}

#[derive(Clone, Debug, Default)]
pub struct CombatCtx {
    /// `sides[0]` is the acting minion's, `sides[1]` the opponent's.
    pub sides: [Side; 2],
    /// The Methuselahs in the game clockwise from the acting one, as the
    /// combat began (an ousted one dropped): every one is polled
    /// (`poll`), Martyr's Resilience's prevention in this order (rules-qa
    /// 29.1).
    pub ring: Vec<SeatId>,
    /// The combatants as the combat began, acting first, before Nar-Sheptha
    /// (`GameState::combat_order`; `Engine::reorder_combat`).
    pub natural: [MinionId; 2],
    /// Weapons whose strike resolution burned the opposing vampire (Sword
    /// of the Archangel).
    pub burned_by: Vec<CardId>,
    /// Duma Rafiki's choices this round: the weapon to burn, or its damage.
    pub retainer_picks: Vec<(CardId, Option<CardId>)>,
    /// Weapons whose bearer took their once-each-combat damage for
    /// striking with them (Zip Gun).
    pub bearer_damaged: Vec<CardId>,
    /// Damage each weapon inflicted on each opposing vampire this combat,
    /// not dodged, prevented or immune to it counting (Wooden Stake,
    /// `Effect::TorporAtWeaponDamage`).
    pub weapon_damage: Vec<(CardId, MinionId, u8)>,
    /// Minions burned in this combat: (the minion burning them, their
    /// controller) — Predator's Transformation [ABO].
    pub burned_minions: Vec<(MinionId, SeatId)>,
    /// The titles of the vampires burned in this combat, by the minion
    /// burning them, read as they burned (Monty Coven).
    pub burned_titles: Vec<(MinionId, crate::crypt::Title)>,
    /// The minions that burned a vampire with a contract on it in this
    /// combat, read as it burned (Husamettin).
    pub burned_contracted: Vec<MinionId>,
    /// Each combatant's blood as last seen (Anathema: "reduced to 0 in
    /// combat" — a loss, not entering at 0; `Engine::settle_anathema`).
    pub anathema_seen: [u8; 2],
    pub round: u8,
    /// Strike pair within the round; 0 is the normal pair.
    pub pair: u8,
    pub range: Range,
    /// The range was set by an effect: skip the determine range step.
    pub range_set: bool,
    /// FBI Special Affairs Division: damage due to the acting vampire as
    /// the combat ends (an ally burned in it).
    pub fbi_damage: u8,
    /// The card inflicting it.
    pub fbi_card: Option<CardId>,
    /// Every round's range, the step skipped (Storm Sewers, Gang Tactics).
    pub each_round_range: Option<Range>,
    /// The acting minion's range each round of its action's combats, after
    /// the block's riders and before any other setter (Neutral Guard [obe]);
    /// whether this round's range is still that default, a block rider
    /// setting it first (PIB 20120214).
    pub default_range: Option<Range>,
    pub range_by_default: bool,
    pub only_hand_strikes: bool,
    /// "Neither combatant can strike" this round (One With the Land
    /// [PRO]: the first round).
    pub no_strikes_round: Option<u8>,
    pub step: Step,
    pub window: OrderedWindow,
    pub last_maneuver: Option<usize>,
    pub last_press: Option<usize>,
    /// An uncanceled press to continue stands.
    pub press_continue: bool,
    /// Frenzy: this round has a press, only to continue, no minion's,
    /// before any other (LSJ 20040521, ANK 20200525-1).
    pub round_press: bool,
    /// The side that just pressed to continue, its opponent's printed toll
    /// to pay (Petra; `Engine::pay_press_toll`).
    pub press_toll: Option<usize>,
    /// The round ended early (a combat ends strike, a combatant no longer
    /// ready): straight to the end-of-round window.
    pub round_over: bool,
    /// Damage dealt in the end-of-round window awaits prevention (Pulled
    /// Fangs): the window resumes after it.
    pub end_of_round_damage: bool,
    /// Pre-range damage awaits prevention (Outside the Hourglass): the
    /// before-range step then closes.
    pub pre_range_damage: bool,
    /// A would-end replacement started a new round.
    pub continued: bool,
    /// Card names played per minion, for `Limit::PerRound` / `PerCombat`.
    pub played_round: Vec<(MinionId, &'static str)>,
    /// For `Limit::PerExchange`, cleared as each pair resolves (Twisting
    /// the Knife).
    pub played_exchange: Vec<(MinionId, &'static str)>,
    /// `played_round` of the previous round (`Limit::NotAfterLastRound`).
    pub played_last_round: Vec<(MinionId, &'static str)>,
    /// Cards a minion cannot play again this combat, outside an action
    /// (Shape Mastery; `ActionCtx::barred_for_minion` in one).
    pub barred_for_minion: Vec<(MinionId, u16)>,
    pub played_combat: Vec<(MinionId, &'static str)>,
    /// Card modes played per minion, for `Limit::PerCombatThisMode`.
    pub played_combat_modes: Vec<(MinionId, u16, u8)>,
    /// The cards each combatant played, canceled ones too, by copy (Marthe
    /// Dizier).
    pub played_cards: Vec<(MinionId, u16, crate::copies::CopyId)>,
    /// Weather Control this combat: the round it was played and whether
    /// its damage grows each subsequent round.
    pub weather: Vec<(u8, bool)>,
    /// The round Weather Control's damage was dealt or staged, and the
    /// amount staged with the pre-range damage (one window, rules-qa
    /// 78.32): applied after prevention, unpreventable.
    pub weather_round: u8,
    /// The previous round was at close range (Expiate).
    pub prev_close: bool,
    pub weather_staged: u8,
    /// "All damage inflicted on vampires during the resulting combat is
    /// aggravated" (Dawn Operation).
    pub all_aggravated: bool,
    /// Rötschreck played on this vampire: locked and sent to torpor as the
    /// combat ends, not if it continues.
    pub rotschreck: Option<MinionId>,
    /// A card was played this round, by anyone (Undead Persistence).
    pub card_played_round: bool,
    /// Rounds in a row with no card played since a combatant persists,
    /// and how many end the combat (Undead Persistence).
    pub quiet_rounds: u8,
    pub quiet_limit: Option<u8>,
    /// Hunting the Beast [AUS]: the acting vampire, and the uncontrolled
    /// clan vampire and blood its Methuselah adds at the end of the combat
    /// if it is ready and the opposing vampire is not.
    pub won_uncontrolled_blood: Option<(MinionId, &'static str, u8)>,
    /// Each use of a weapon by its combatant bearer this combat, a strike
    /// with it or an ability of it (Glaser Rounds; rules-qa 124.122).
    pub weapon_uses: Vec<CardId>,
    /// A diablerie of this combat under way (`combat_diablerie`).
    pub diablerizing: bool,
    /// Damage an effect of a burn in that diablerie deals once its blood
    /// hunt is over: (minion, n, aggravated, the burned vampire dealing
    /// it) (Nakova; LSJ 20020411).
    pub after_hunt_damage: Vec<(MinionId, u8, bool, MinionId)>,
    /// Games of Instinct: at the end, the only ready combatant gains blood
    /// equal to the opposing vampire's capacity.
    pub lone_ready_gains_capacity: Option<Source>,
    /// Damage aimed at retainers in this strike pair, waiting for
    /// prevention like the combatants' (Martyr's Resilience).
    pub retainer_pending: Vec<(CardId, u8)>,
    /// The others' prevention window of this pair has run.
    pub others_prevented: bool,
    /// The strikes just resolved: Blood of Acid's reflection is staged once
    /// their preventions are done.
    pub reflect_due: bool,
    /// Each side's strike choice this pair: a strike canceled and chosen
    /// anew reverts what it changed (Primal Instincts; `StrikeUndo`).
    pub strike_undo: [Option<Box<StrikeUndo>>; 2],
    /// Weapons whose strike landed this round, a counter on each as it
    /// ends (The Crimson Sentinel).
    pub round_end_counters: Vec<CardId>,
    /// A prevention of its own under way (Blood of Acid, Twisting the
    /// Knife): the damage pending set aside meanwhile (ANK 20200517-2, LSJ
    /// 20070930).
    pub damage_shelf: Option<DamageShelf>,
    /// Potio Martyrium's damage just dealt, awaiting its prevention before
    /// the combat goes on (LSJ 20100205).
    pub martyrdom: bool,
    /// Byzar's burn replaced in an Amaranth's diablerie: his torpor goes
    /// through the going-to-torpor step again (ANK 20210424).
    pub back_to_torpor: bool,
    /// The strike waiting on a first strike (a vampire striking "with first
    /// strike", Elimelech): its side as chosen, resolved once the first
    /// strike's damage is applied, if that minion is still ready.
    pub held_strike: Option<(usize, Side)>,
    /// A second choosing its strike: its side's own `Side` held aside
    /// while the second's stands in `sides`, and the range, read as close
    /// meanwhile (Winged Second: "as if at close range").
    pub second_swap: Option<(usize, Box<Side>, Range)>,
    /// The held strike is resolving: the pair's retainer and environmental
    /// damage are already in.
    pub held_pass: bool,
    /// In-play abilities used this combat, by copy ("each combat").
    pub abilities_used: Vec<(cards::AbilitySource, u8)>,
    /// Abilities used this round ("each round", Rowena).
    pub abilities_used_round: Vec<(cards::AbilitySource, u8)>,
    /// Abilities used this strike exchange, cleared as each pair resolves
    /// (Bundi, `Limit::PerExchange`).
    pub abilities_used_exchange: Vec<(cards::AbilitySource, u8)>,
    /// Weapons a retainer uses in a round's normal strike resolution: the
    /// retainer, the weapon, the round, its strength (Ghoul Retainer).
    pub retainer_uses: Vec<(CardId, CardId, u8, u8)>,
    /// Gun-strike prevention left this combat, by copy (Kevlar Vest).
    pub gun_prevention_left: Vec<(CardId, u8)>,
    /// The equipment on the blocker when it blocked (Sniper Rifle); empty
    /// unless this is the blocked minion's own combat (cleared after a new
    /// combat, Coordinate Attacks, a slave's swap).
    pub held_at_block: Vec<CardId>,
    /// The contracts on its minions as it began: (host, card, chosen).
    pub contracts: Vec<(MinionId, CardId, Vec<MinionId>)>,
    /// Begun by a successful action's resolution (entering combat as a Ⓓ
    /// action), not by a block: part of the action (spec §4.1.2), its
    /// after-combat window leading to after resolution (rules-qa 17.3).
    pub at_resolution: bool,
    /// Begun by an ability used after the action's resolution (The
    /// Guardian): over, it returns to the after-resolution window.
    pub after_resolution: bool,
    /// Cards to put on their minion after combat ends (Pass Through Shadow
    /// [OBL]), from the ash heap; not if the combat continues.
    pub after_combat: Vec<Held>,
    /// Damage inflicted after combat ends, by a combatant on the other
    /// (Catatonic Fear [PRE]): unpreventable; not if the combat continues.
    pub after_combat_damage: Vec<(MinionId, u8, MinionId)>,
    /// Damage after combat ends on each retainer a combatant then has, and
    /// its source (Mariel, Lady Thunder); not if the combat continues.
    pub after_combat_retainer_damage: Vec<(MinionId, u8, MinionId)>,
    /// Meat Hook: the copies whose press on a hit was had this combat.
    pub hit_presses_had: Vec<CardId>,
    /// The ammo used on each gun this combat (Caseless Rounds,
    /// Scattershot): one a gun, its effect for the rest of the combat.
    pub ammo: Vec<(CardId, cards::Ammo)>,
    /// Kiss of Cathari [OBF]/[PRE]: the minions stunned after combat ends.
    pub after_combat_stun: Vec<MinionId>,
    /// Serpent's Numbing Kiss [PRE][SER], Morphean Blow [val]: the cards put
    /// on these minions after combat ends, their strikers burning that
    /// blood, the minion locked if set.
    pub after_combat_put: Vec<(Held, MinionId, u8, bool, bool)>,
    /// Oubliette [OBT]: blood or life burned after combat ends, not damage
    /// (LSJ 20080226).
    pub after_combat_burn: Vec<(MinionId, u8, MinionId)>,
    /// Mercy for the Weak: blood gained after combat, lost if the combat
    /// continues or another begins (RTR 20020501).
    pub after_combat_blood: Vec<(MinionId, u8, Source)>,
    /// Mummify: its striker to torpor after combat, lost alike.
    pub torpor_after_combat: Vec<MinionId>,
    /// Blood or life gained after combat by a minion still ready: n, or
    /// what it lost to damage past the baseline n (Save Face; Imposing
    /// Phantasm: `Side::combat_lost`); kept through a continued round, lost
    /// to a new combat (rules-qa 65.1); its card the cause.
    pub after_combat_gain: Vec<(MinionId, u8, bool, Source)>,
    /// Horrid Reality's weapons, burned (or shuffled back) as this combat
    /// ends, a new one queued or not (LSJ 20020313).
    pub end_fate: Vec<(CardId, bool)>,
    /// Illusions of the Kindred: (its player, its side, full blood), the
    /// illusion's combat begun as this one ends.
    pub illusion: Option<(SeatId, usize, bool)>,
    /// Minions removed from the game as this combat ends (Illusions of the
    /// Kindred's vampire; PIB 20110810: burned, it stays burned).
    pub remove_at_end: Vec<MinionId>,
    /// (victim, striker): -1 capacity as this combat ends, once a combat
    /// (Violet Tremain; LSJ 20020915).
    pub shrink_at_end: Vec<(MinionId, MinionId)>,
    /// Burned as the combat ends, still in it, its strike resolved (Escaped
    /// Mental Patient; LSJ 20001127-2, LSJ 20100527).
    pub burn_self_at_end: Vec<MinionId>,
    /// A combat the action queued (Hedonism): the action's step resumes
    /// after it.
    pub queued: bool,
    /// Psyche! [CEL]: a combat with the same minions queued as this one
    /// ends.
    pub psyche: bool,
    /// Coordinate Attacks, Follow the Alpha: the minion who locks and
    /// enters combat with the opposing minion as this one ends, in place
    /// of side `.1`'s minion, with an optional maneuver the first round if
    /// `.2`, the opposing minion barred `.3` that round.
    pub coordinate: Option<(MinionId, usize, bool, crate::cards::FirstRoundBar)>,
    /// Legacy of Power: the combatants still ready and vampires go to
    /// torpor after this combat, unless it continues or another begins.
    pub torpor_after: bool,
    /// The vampire taking that place is Marie-Pierre's, no strike barred.
    pub joined: bool,
    /// Marie-Pierre's offer made: the combat's end resumes past it.
    pub join_asked: bool,
    /// Haven Hunting's offers made, by side.
    pub again_asked: [bool; 2],
    /// Stand-ins that last the combat (Liquefy [VIC]).
    pub stand_ins: Vec<CardId>,
    /// Strike effects landed, applied once the strikes have resolved.
    pub landed: Vec<Landed>,
    /// Liquefy [VIC]'s strike landed: its diablerie, made as the damage
    /// applies.
    pub diablerie: Option<(MinionId, MinionId)>,
    /// A diablerie made in the combat (Amaranth's, Liquefy [VIC]'s): its
    /// blood hunt next, the combat suspended (rules-qa 113.10).
    pub diablerized: Option<(MinionId, MinionId)>,
    /// Abuse of Power: at the end of the combat, if only one combatant is
    /// ready, the controller of the other burns n pool.
    pub one_ready_burn: Option<(u8, Source)>,
    /// Taunt the Caged Beast [ANI]: at the end of the combat, if only one
    /// combatant is ready, it gains n blood; its card the cause.
    pub one_ready_gains: Option<(u8, Source)>,
    /// Pillars Fall: the card put on the acting vampire at the end of the
    /// combat if the opposing vampire is not ready.
    pub put_if_opposing_down: Option<Held>,
    /// Yawp Court: the Sabbat vampire in combat with the acting vampire
    /// before the referendum, and the location.
    pub yawp: Option<(MinionId, CardId)>,
    /// Hunting the Quarry [cel]/[tha] played as the combat is about to
    /// end: no "would end" effect after it (ANK 20191219).
    pub end_fixed: bool,
    /// The minions sent to torpor during this combat.
    pub torpored: Vec<MinionId>,
    /// Morbidity: (the card in play holding the blood, the vampire it came
    /// from) — moved back as the combat ends and the card burns.
    pub morbidity: Vec<(CardId, MinionId)>,
    /// Trap and Conquer the Beast in play: the card, and for Conquer its
    /// vampire's side and whether its press is optional.
    pub traps: Vec<(CardId, Option<(usize, bool)>)>,
    /// Cards put on a combatant for this combat, burned as it ends (Inner
    /// Essence: "once this combat").
    pub burn_at_end: Vec<CardId>,
    /// Out of play until the combat ends, no action under way (Dagger).
    pub return_at_end: Vec<CardId>,
    /// Cards put in play this round ("not usable the round it is put in
    /// play", Molotov Cocktail).
    pub placed_this_round: Vec<CardId>,
    /// Equipment stolen this round: its new bearer may not use it until the
    /// next round (rulebook "Steal Equipment"; LSJ 19980206).
    pub stolen_this_round: Vec<CardId>,
    /// Blissful Agony [VAL]: the chosen minion the opposing vampire enters
    /// combat with as this one ends, and the striker's side; lost if the
    /// combat continues (RTR 20020501).
    pub redirect: Option<(MinionId, usize)>,
    /// Blissful Agony [VAL] by both: the side whose resolves first.
    pub redirect_first: Option<usize>,
    /// Darkness Within: (the card in play the blood moves to, its vampire),
    /// each round of this combat.
    pub drains: Vec<(CardId, MinionId)>,
    /// Darkness Within beside a steal strike: whether the drain goes first,
    /// as the acting Methuselah ordered it for this resolution.
    pub drain_first: Option<bool>,
    /// Weapons burned as this round ends, if still in play (Baal's Bloody
    /// Talons; LSJ 20100211-2).
    pub burn_at_round_end: Vec<CardId>,
    /// The next round's range, set by the first effect setting it (Target
    /// Head; PIB 20120214).
    pub next_round_range: Option<Range>,
    /// Allies whose burn waits for the combat's end, no action under way
    /// (Cobra Fangs).
    pub burn_allies_at_end: Vec<MinionId>,
    /// The blocker of the action, this combat begun by its block (not a
    /// queued or Psyche! one): Collapse the Arches (rules-qa 122.74).
    pub blocker: Option<MinionId>,
    /// Crawling Chamber [VIS]'s damage under prevention: the press step
    /// opens once it is applied.
    pub press_step_prevention: bool,
    /// Free Fight: (its player, the Blood Brothers it locked, the round its
    /// before-range swap was last asked).
    pub free_fight: Vec<(SeatId, Vec<MinionId>, u8)>,
    /// Free Fight's swap asked as a combatant left the ready region.
    pub free_fight_ending: bool,
    /// That swap asked mid-round, as the damage left it out of the ready
    /// region: the newcomer goes on from the press step (rules-qa 124.89).
    pub free_fight_mid: bool,
    /// Tracker's Mark's own window, its moment right after a damage
    /// resolution whose next window is no untimed one (the press step's
    /// damage): `window` polls for it first (owner, rules-qa 124.235).
    pub marking: bool,
    /// Free Fight [SAN]: each Brother's optional press, the round it was
    /// given, kept for the one swapped in (`Engine::become_combatant`).
    pub free_fight_presses: Vec<(MinionId, u8)>,
    /// The last maneuver's undo: (its side, `last_maneuver` before it, its
    /// side's banked presses before it); `maneuver_cancel_due`: the
    /// opposing side may cancel it (Rigor Mortis [THN]).
    pub maneuver_undo: Option<(usize, Option<usize>, u8)>,
    pub maneuver_cancel_due: bool,
    /// Each round of this combat defaults to long range (Fear of the Void
    /// Below [dai]).
    pub long_by_default: bool,
    /// The next round allows only hand strikes (Grasp of the Python
    /// [SER]).
    pub next_round_hand_only: bool,
    /// This pair, the opposing side chooses its strike first (Rapid
    /// Thought [CEL]).
    pub strike_order_swapped: bool,
    /// Random discards due from this resolution: (seat, n).
    pub discards_due: Vec<(SeatId, u8)>,
}

/// A combat window's order: the acting Methuselah, the defending one,
/// then the others clockwise (rulebook "Combat": the impulse goes on to
/// every Methuselah; rules-qa 87.28).
fn poll(sides: &[Side; 2], ring: &[SeatId]) -> Vec<SeatId> {
    let mut order = vec![sides[0].seat];
    for &s in std::iter::once(&sides[1].seat).chain(ring) {
        if !order.contains(&s) {
            order.push(s);
        }
    }
    order
}

/// The tags of the card mode `play` played.
pub(crate) fn played_tags(play: &PlayCtx) -> &'static [&'static str] {
    match play.card {
        u16::MAX => &[],
        card => LIBRARY[card as usize]
            .modes
            .get(cards::library_mode(card, play.mode as usize))
            .map_or(&[], |m| m.tags),
    }
}

/// A card requiring `tags` requires one of `only` (Target Leg).
pub(crate) fn requires_any(tags: &[&str], only: &[&str]) -> bool {
    tags.iter()
        .any(|t| only.iter().any(|o| o.eq_ignore_ascii_case(t)))
}

impl CombatCtx {
    /// The damage pending set aside on `damage_shelf` (`DamageShelf`).
    fn shelve_damage(&mut self) {
        let sides = self.sides.each_mut().map(|s| {
            (
                std::mem::take(&mut s.pending),
                std::mem::take(&mut s.strike_damage),
                std::mem::take(&mut s.unpreventable),
                std::mem::take(&mut s.unpreventable_aggravated),
            )
        });
        let retainers = std::mem::take(&mut self.retainer_pending);
        self.damage_shelf = Some((sides, retainers));
    }

    /// The combat continues or another follows it: what it would do after
    /// combat is lost (RTR 20020501; ANK 20250613), the gains kept through a
    /// continued round, lost to a `new_combat` (rules-qa 65.1).
    fn lose_after_combat_effects(&mut self, new_combat: bool) {
        self.after_combat.clear();
        self.after_combat_damage.clear();
        self.after_combat_retainer_damage.clear();
        self.after_combat_stun.clear();
        self.after_combat_put.clear();
        self.after_combat_burn.clear();
        self.after_combat_blood.clear();
        self.torpor_after_combat.clear();
        self.torpor_after = false;
        if new_combat {
            self.after_combat_gain.clear();
        }
    }

    /// Side `i` hobbled to `only` (Target Leg): the bank its next maneuver
    /// (or press) comes from, one banked from a card requiring one of
    /// them, in the order they are spent (rules-qa 121.161).
    fn spared_bank(&self, i: usize, maneuver: bool, only: &'static [&'static str]) -> Option<Bank> {
        let banks: &[Bank] = match (maneuver, self.range, self.press_continue) {
            (true, Range::Long, _) => &[
                Bank::CloseManeuvers,
                Bank::Maneuvers,
                Bank::CombatManeuvers,
                Bank::ManeuverOrPress,
            ],
            (true, Range::Close, _) => &[
                Bank::LongManeuvers,
                Bank::Maneuvers,
                Bank::CombatManeuvers,
                Bank::ManeuverOrPress,
            ],
            (false, _, true) => &[
                Bank::EndPresses,
                Bank::Presses,
                Bank::CombatPresses,
                Bank::ManeuverOrPress,
            ],
            (false, _, false) => &[
                Bank::ContinuePresses,
                Bank::CombatContinuePresses,
                Bank::Presses,
                Bank::CombatPresses,
                Bank::ManeuverOrPress,
            ],
        };
        self.sides[i].spared(banks, only)
    }

    /// "The acting vampire" of this combat for the action `a`: the one
    /// considered acting (side 0: Deep Song's target, Nar-Sheptha's
    /// opponent) in a combat of its acting minion, else that minion
    /// (Coordinate Attacks' Blood Brother's combat; rules-qa 106.11).
    pub fn acting_in(&self, a: &crate::actions::ActionCtx) -> MinionId {
        if self.natural.contains(&a.acting) {
            self.sides[0].minion
        } else {
            a.acting
        }
    }

    /// Side `i` as it stands in the combat: while its Winged Second
    /// chooses its strike, the side held aside (`second_swap`).
    pub fn combatant_side(&self, i: usize) -> &Side {
        match &self.second_swap {
            Some((j, held, _)) if *j == i => held,
            _ => &self.sides[i],
        }
    }

    /// Side `i`'s Winged Second's side for this round's normal pair: the
    /// one choosing now, or the one chosen.
    pub fn second_side(&self, i: usize) -> Option<&Side> {
        match &self.second_swap {
            Some((j, ..)) if *j == i => Some(&self.sides[i]),
            _ => self.sides[i].second_strike.as_deref(),
        }
    }

    /// The side choosing its strike first this pair (Rapid Thought [CEL]
    /// swaps it).
    pub fn first_chooser(&self) -> usize {
        usize::from(self.strike_order_swapped)
    }

    /// Side `i` would choose its strike first, now, none chosen yet and
    /// the order not swapped (Rapid Thought [CEL]).
    pub fn chooses_first(&self, i: usize) -> bool {
        self.step == Step::ChooseStrike(i)
            && i == 0
            && !self.strike_order_swapped
            && !self.sides[i].chosen
            && self.second_swap.is_none()
    }

    /// The combat's range, not the close range a second chooses at.
    pub fn combat_range(&self) -> Range {
        self.second_swap.as_ref().map_or(self.range, |&(.., r)| r)
    }

    pub fn side_of(&self, seat: SeatId) -> Option<usize> {
        self.sides.iter().position(|s| s.seat == seat)
    }

    pub fn side_of_minion(&self, m: MinionId) -> Option<usize> {
        self.sides.iter().position(|s| s.minion == m)
    }

    /// Side `i`'s strikes successfully inflicted more damage than the
    /// opposing ones this round (`Side::inflicted_round`), retainers' and
    /// environmental damage not counted (Pulled Fangs: LSJ 20010812).
    pub fn inflicted_more(&self, i: usize) -> bool {
        self.sides[i].inflicted_round > self.sides[1 - i].inflicted_round
    }

    /// Darkness Within's drains this round: (its card still in play, the
    /// minion opposing its vampire).
    fn live_drains(&self, st: &GameState) -> Vec<(CardId, MinionId)> {
        self.drains
            .iter()
            .filter(|&&(card, _)| st.cards[card.index()].present())
            .filter_map(|&(card, v)| {
                self.side_of_minion(v)
                    .map(|k| (card, self.sides[1 - k].minion))
            })
            .collect()
    }

    /// The minion in combat with `m`, if `m` is in this combat.
    pub fn opponent_of(&self, m: MinionId) -> Option<MinionId> {
        self.side_of_minion(m).map(|i| self.sides[1 - i].minion)
    }

    pub fn both_ready(&self, st: &GameState) -> bool {
        self.sides
            .iter()
            .all(|s| st.minions[s.minion.index()].ready())
    }

    /// Does side `1 - i`'s chosen strike attempt to inflict aggravated
    /// damage on side `i`'s minion at the current range (Rötschreck)? A
    /// strike aimed at a retainer or a Winged Second does not.
    pub fn aggravated_strike_on(
        &self,
        st: &GameState,
        action: Option<&crate::actions::ActionCtx>,
        i: usize,
    ) -> bool {
        let s = &self.sides[1 - i];
        if s.aimed_aside() {
            return false;
        }
        let close = self.range == Range::Close;
        let in_range = match s.strike {
            Some(StrikeKind::Hand { .. } | StrikeKind::Melee { .. }) => close,
            Some(StrikeKind::Damage { ranged, .. }) => ranged || close,
            Some(StrikeKind::RangedStrength { .. }) => true,
            _ => false,
        };
        // Dragon's Breath Rounds loaded on the striking gun.
        let breath = s.strike_source.is_some_and(|w| {
            self.ammo
                .iter()
                .any(|&(g, a)| g == w && matches!(a, cards::Ammo::AggravatedDamage { .. }))
        });
        in_range
            && s.strike
                .and_then(|k| self.strike_told(st, action, 1 - i, k))
                .is_some_and(|h| h.aggravated || breath && h.n > 0)
    }

    /// Side `i`'s strength this round: printed strength (Massimiliano;
    /// Kevin Jackson's, on him and on a Brujah opposing him) added to the
    /// strength of 1 or to a set strength (spec §4.4.1).
    pub(crate) fn strength_now(
        &self,
        st: &GameState,
        action: Option<&crate::actions::ActionCtx>,
        i: usize,
    ) -> u8 {
        let s = &self.sides[i];
        let ctx = crate::state::PrintedCtx {
            opponent: Some(self.sides[1 - i].minion),
            round: self.round,
            ..Default::default()
        };
        // The acting minion's strength this action (Invigorate).
        let action_bonus = match action {
            Some(a) if a.acting == s.minion => a.strength_bonus as i32,
            _ => 0,
        } + action.map_or(0, |a| a.all_strength as i32);
        // Strength from cards in play on the minion (Saulot's Avenging
        // Fist).
        let bearer = action.map_or(0, |a| {
            st.bearer_mod_in(s.minion, cards::Stat::Strength, a.kind, a.card_hunt)
        });
        // Ecstatic Agony: the damage it took last round.
        let agony = st
            .borne(s.minion)
            .filter(|l| l.modifier == cards::Modifier::HostStrengthPerLastRoundDamage)
            .count() as i32
            * s.damage_last_round as i32;
        (s.strength(st.base_strength(s.minion)) as i32 + action_bonus + s.strength_mods as i32
            - s.strength_minus as i32
            - s.strength_minus_round as i32
            + s.frenzy_strength as i32
            + bearer
            + agony
            + st.strength_against(s.minion, self.sides[1 - i].minion)
            + st.lasting(s.minion).1
            + st.printed_mod(s.minion, cards::Stat::Strength, ctx))
        .max(0) as u8
            + s.strength_round
    }

    /// Side `i`'s strength for the strike of this pair: `strength_now`,
    /// and the initial strike's own bonus (Swoop).
    fn strike_strength(
        &self,
        st: &GameState,
        action: Option<&crate::actions::ActionCtx>,
        i: usize,
    ) -> u8 {
        let initial = if self.pair == 0 {
            self.sides[i].initial_strength_round
        } else {
            0
        };
        self.strength_now(st, action, i) + initial + self.sides[i].pair_strength
    }

    /// What strike `k` by side `i` inflicts on the opposing minion if it
    /// lands, before prevention, as the strike resolution reads it (`None`:
    /// not a damage strike). `strength`: side `i`'s, from `strength_now`.
    fn strike_hit(
        &self,
        st: &GameState,
        action: Option<&crate::actions::ActionCtx>,
        i: usize,
        k: StrikeKind,
        strength: u8,
    ) -> Option<StrikeHit> {
        self.strike_hit_past(st, action, i, k, strength, false)
    }

    /// What side `i`'s strike `k` inflicts on an opposing minion immune to
    /// it (a weapon's on Mictlantecuhtli, an ally's on Carolina Vález): none
    /// lands, but it is inflicted (rules-qa 116.138), counted by an
    /// "inflicts" (Haymaker, Weighted Walking Stick, Improvised
    /// Flamethrower); 0 on no such immunity. Tye Cooper's is applied after
    /// the strikes, `struck_round` counting it already.
    fn immune_hit(
        &self,
        st: &GameState,
        action: Option<&crate::actions::ActionCtx>,
        i: usize,
        k: StrikeKind,
        strength: u8,
    ) -> u8 {
        let (s, opp) = (&self.sides[i], self.sides[1 - i].minion);
        let weapon = s
            .strike_source
            .map(|w| st.cards[w.index()].card)
            .filter(|&w| cards::is_weapon(w));
        if !(weapon.is_some() && st.weapon_damage_immune(opp, weapon)
            || st.damage_immune(opp, s.minion)
            || st.immune_to.0.contains(&(*s.strike_copy, opp)))
        {
            return 0;
        }
        self.strike_hit_past(st, action, i, k, strength, true)
            .map_or(0, |h| h.n)
    }

    /// `strike_hit`, `past_immunity`: as if the opposing minion were not
    /// immune to it (`immune_hit`).
    fn strike_hit_past(
        &self,
        st: &GameState,
        action: Option<&crate::actions::ActionCtx>,
        i: usize,
        k: StrikeKind,
        strength: u8,
        past_immunity: bool,
    ) -> Option<StrikeHit> {
        let (s, opp) = (&self.sides[i], self.sides[1 - i].minion);
        // "Damage inflicted on a Kiasyd by this weapon is aggravated"
        // (Banshee Ironwail; Dagger's both strikes).
        let against_clan = || {
            let against = st.minions[opp.index()].clan();
            s.strike_source.is_some_and(|w| {
                cards::lookup(st.cards[w.index()].card).is_some_and(|d| {
                    d.abilities.iter().any(|m| {
                        m.effects.iter().any(|e| {
                            matches!(e, Effect::AggravatedAgainstClan(k) if against == Some(*k))
                        })
                    })
                })
            })
        };
        // "Each strike … made by the opposing minion against Nephandus …
        // inflicts 1 less damage": before prevention, unpreventable damage
        // included (LSJ 20100519); Mateusz's at long range, the strike's
        // amount (LSJ 20040518).
        let at_long = if self.range == Range::Long {
            st.printed_mod(
                s.minion,
                cards::Stat::StrikeDamageLessAtLong,
                Default::default(),
            )
            .max(0) as u8
        } else {
            0
        };
        let less = st.damage_reduced(opp, s.minion) + at_long;
        // Immune: none of it, every bonus included (Carolina Vález).
        let immune = !past_immunity
            && (st.damage_immune(opp, s.minion) || st.immune_to.0.contains(&(*s.strike_copy, opp)));
        // "Damage Petra inflicts on Baali is aggravated": her strikes'; True
        // Faith's bearer's on an infernal.
        let ctx = crate::state::PrintedCtx {
            opponent: Some(opp),
            ..Default::default()
        };
        let printed = st.inflicts_aggravated_on(s.minion, opp, true);
        // Harry Reese: +n on every damage-dealing strike, read on the
        // opponent; Janni on a weapon's; none on a strike dealing none (RTR
        // 19960221).
        let plus = strike_plus(st, s, ctx);
        let with = |n: u8| if n > 0 { n + plus } else { n };
        // Bundi: a melee weapon's hand strike takes the melee weapon bonuses
        // too (LSJ 20071020, LSJ 20090114).
        let weapon_hand = s
            .strike_source
            .filter(|&w| st.melee_weapon(w))
            .map_or(0, |w| {
                (st.printed_mod(s.minion, cards::Stat::MeleeDamage, ctx)
                    + st.bearer_always(s.minion, cards::Stat::MeleeDamage))
                .max(0) as u8
                    + st.melee_damage_bonus(s.minion, Some(w))
            });
        // A melee weapon's damage past `base`: the printed and borne melee
        // damage and the cleave, then the layered bonuses and the Sword of
        // the Righteous' on a strike dealing some (Blessing of the Name,
        // Blood Tempering: RTR 19960221).
        let melee_weapon_damage = |base: u8| -> (u8, bool) {
            let pre = (st.printed_mod(s.minion, cards::Stat::MeleeDamage, ctx)
                + st.bearer_always(s.minion, cards::Stat::MeleeDamage))
            .max(0) as u8
                + cleaves(action, s.strike_source);
            let (sword, sword_aggravated) = s
                .weapon_bonus
                .iter()
                .filter(|&&(w, ..)| s.strike_source == Some(w))
                .fold((0, false), |(n, a), &(_, k, g)| (n + k, a || g));
            let layered = if base + pre > 0 {
                st.melee_damage_bonus(s.minion, s.strike_source) + sword
            } else {
                0
            };
            (pre + layered, sword_aggravated)
        };
        let mut hit = match k {
            StrikeKind::Hand { bonus } => StrikeHit {
                n: with(
                    strength
                        + bonus
                        + weapon_hand
                        + s.hand_damage_bonus
                        + s.hand_damage_round
                        + action
                            .filter(|a| a.acting == s.minion)
                            .map_or(0, |a| a.hand_damage),
                )
                .saturating_sub(less),
                aggravated: s.aggravated_hands
                    || s.aggravate_next_hm
                    || printed
                    || st.printed_mod(s.minion, cards::Stat::AggravatedHandStrikes, ctx) > 0
                    || s.aggravated_strike
                    || st.minions[s.minion.index()]
                        .timed
                        .iter()
                        .any(|&(l, ..)| l == cards::Lasting::AggravatedHands)
                    || action.is_some_and(|a| a.aggravated_hands && a.acting == s.minion)
                    || st.bears(s.minion, cards::Modifier::BearerAggravatedHands),
            },
            StrikeKind::Melee { bonus, aggravated } => {
                let clan = against_clan();
                // Living Wood Staff: +X for an imbued.
                let x = s.strike_source.map_or(0, |w| {
                    let c = &st.cards[w.index()];
                    let marked = cards::lookup(c.card).is_some_and(|d| {
                        d.abilities
                            .iter()
                            .any(|m| m.effects.contains(&Effect::ImbuedStrikesPlusX))
                    });
                    if marked && st.minions[s.minion.index()].is_imbued() {
                        c.fixed_x
                    } else {
                        0
                    }
                }) + s
                    .strike_source
                    .filter(|&w| source_rider(st, Some(w), Effect::StrikePlusSourceCounters))
                    .map_or(0, |w| st.cards[w.index()].counters);
                let (more, sword_aggravated) = melee_weapon_damage(strength + bonus + x);
                StrikeHit {
                    n: with(strength + bonus + x + more).saturating_sub(less),
                    aggravated: aggravated
                        || printed
                        || clan
                        || sword_aggravated
                        || s.aggravate_next_hm
                        || s.aggravated_melee_combat,
                }
            }
            StrikeKind::RangedStrength { bonus } => {
                let more = ranged_bonus(st, self, i, true, cards::Stat::RangedStrikeDamage);
                let n = ((strength + bonus) as i32 + more).max(0) as u8;
                // A melee weapon's ranged strike takes its melee bonuses
                // (Kerrie, Dagger; LSJ 20051220).
                let (melee, sword_aggravated) =
                    if s.strike_source.is_some_and(|w| st.melee_weapon(w)) {
                        melee_weapon_damage(n)
                    } else {
                        (0, false)
                    };
                StrikeHit {
                    n: with(n + melee).saturating_sub(less),
                    aggravated: (printed
                        || s.aggravated_strike
                        || against_clan()
                        || sword_aggravated)
                        && !s.never_aggravated,
                }
            }
            StrikeKind::Damage {
                n,
                ranged,
                aggravated,
            } => {
                // "+1 damage with ranged strikes (even at close range)"
                // (Noluthando): part of the strike's damage.
                let more = ranged_bonus(st, self, i, ranged, cards::Stat::RangedStrikeDamage);
                let n = (n as i32 + more).max(0) as u8;
                // A printed "melee weapon"'s fixed damage takes the melee
                // weapon bonuses (Gas-Powered Chainsaw).
                let melee_source = !ranged && s.strike_source.is_some_and(|w| st.melee_weapon(w));
                let (melee, sword_aggravated) = if melee_source {
                    melee_weapon_damage(n)
                } else {
                    (0, false)
                };
                // Blood Agony: a melee weapon strike's.
                let sword_aggravated = sword_aggravated
                    || melee_source && (s.aggravate_next_hm || s.aggravated_melee_combat);
                let n = with(n + melee);
                let gun = s
                    .strike_source
                    .is_some_and(|w| cards::is_gun(st.cards[w.index()].card));
                let by_range = s.strike_source.and_then(|w| {
                    self.ammo.iter().find_map(|&(g, a)| match a {
                        cards::Ammo::DamageByRange { close, long } if g == w => Some((close, long)),
                        _ => None,
                    })
                });
                let n = match (by_range, self.range) {
                    (Some((close, _)), Range::Close) => n.saturating_add_signed(close),
                    (Some((_, long)), _) => n.saturating_add_signed(long),
                    _ => n,
                };
                // Joaquin Murietta: his guns at long range.
                let n = if gun && self.range != Range::Close {
                    let more = st.printed_mod(
                        s.minion,
                        cards::Stat::GunDamageAtLong,
                        crate::state::PrintedCtx::default(),
                    );
                    (n as i32 + more).max(0) as u8
                } else {
                    n
                };
                // The reductions off the whole strike, its ammo and gun
                // bonuses in (LSJ 20100519, LSJ 20040518).
                StrikeHit {
                    n: n.saturating_sub(less),
                    aggravated: (aggravated || printed || sword_aggravated) && !s.never_aggravated,
                }
            }
            // Eye of Unforgiving Heaven: an opposing ally only if a demon.
            StrikeKind::Area { n, .. } => {
                if st.minions[opp.index()].is_ally()
                    && !st.ally_of(opp, &[crate::library::Label::Demon])
                {
                    return Some(StrikeHit {
                        n: 0,
                        aggravated: true,
                    });
                }
                let mut n = self.area_damage(st, i, n).saturating_sub(less);
                if let Some(cap) = st.damage_cap(opp) {
                    n = n.min(cap);
                }
                if immune {
                    n = 0;
                }
                return Some(StrikeHit {
                    n,
                    aggravated: !s.never_aggravated,
                });
            }
            // Fractured Armament [POT]: its damage a damaging strike's
            // (LSJ 19970225).
            StrikeKind::BurnEquipment { damage } if damage > 0 => {
                let damage = StrikeKind::Damage {
                    n: damage,
                    ranged: false,
                    aggravated: false,
                };
                return self.strike_hit_past(st, action, i, damage, strength, past_immunity);
            }
            // Scourge of Alecto: read as it resolves; the excess over the
            // cap ignored, Dam the Heart's River's +n on the recipient
            // counted in (rules-qa 113.135).
            StrikeKind::CapacityGap { minus, cap } => {
                let seat = st.minions[s.minion.index()].owner;
                let mine = st.capacity_by(s.minion, seat).unwrap_or(0);
                let theirs = st.capacity_or_cost_by(opp, seat).unwrap_or(0);
                let damage = StrikeKind::Damage {
                    n: mine.saturating_sub(theirs).saturating_sub(minus),
                    ranged: true,
                    aggravated: false,
                };
                let mut hit =
                    self.strike_hit_past(st, action, i, damage, strength, past_immunity)?;
                let taken = self.sides[1 - i].more_damage_taken;
                hit.n = hit.n.min(cap.saturating_sub(taken).max(1));
                return Some(hit);
            }
            // Machine Blitz, Up Yours!: the named weapon's definition, read
            // gone or not, never aggravated (LSJ 20010806-1).
            StrikeKind::ChosenWeaponDamage { .. } | StrikeKind::ChosenWeaponPoolCost => {
                let card = s.strike_weapon.map(|w| st.cards[w.index()].card);
                let n = match k {
                    StrikeKind::ChosenWeaponDamage { plus } => {
                        card.and_then(cards::regular_strike_damage)
                            .map_or(0, |(n, _)| n)
                            + plus
                    }
                    _ => card.map_or(0, |c| match crate::library::LIBRARY[c as usize].pool_cost {
                        crate::library::Cost::Fixed(n) => n,
                        _ => 0,
                    }),
                };
                let damage = StrikeKind::Damage {
                    n,
                    ranged: k.ranged(),
                    aggravated: false,
                };
                return self.strike_hit_past(st, action, i, damage, strength, past_immunity);
            }
            _ => return None,
        };
        // Coagulate Blood: an opposing ally as it resolves, on a strike
        // dealing some (TOM 19960225).
        if hit.n > 0 && st.minions[opp.index()].is_ally() {
            hit.n += s.plus_vs_ally;
        }
        // Increased Strength: its strikes requiring the Discipline.
        let tags = self.strike_tags(st, i);
        hit.n += s
            .discipline_strike_bonus
            .iter()
            .filter(|(d, _)| tags.iter().any(|t| t.eq_ignore_ascii_case(d)))
            .map(|&(_, n)| n)
            .sum::<u8>();
        // Baal's Bloody Talons, Strike at the True Flesh: this weapon's
        // strikes this round, none added to a strike dealing none (RTR
        // 19960221).
        if let Some(w) = s.strike_source {
            for &(x, n, aggravated, _) in &s.weapon_round {
                if x == w {
                    if hit.n > 0 {
                        hit.n += n;
                    }
                    hit.aggravated |= aggravated;
                }
            }
        }
        // Remnant of the Endless Storm: the excess ignored.
        if let Some(cap) = st.damage_cap(self.sides[1 - i].minion) {
            hit.n = hit.n.min(cap);
        }
        // Quick Jab: "if more than 1 damage is inflicted with this strike,
        // ignore the excess" (LSJ 20071117).
        if let Some(cap) = s.strike_cap {
            hit.n = hit.n.min(cap);
        }
        // Autonomic Mastery [DOM]: reduced to zero, every bonus included.
        if s.strike_zero || immune {
            hit.n = 0;
        }
        Some(hit)
    }

    /// Side `i`'s area strike of `n` as its own bonuses raise it, the same
    /// on each of its recipients (Eye of Unforgiving Heaven, rules-qa
    /// 113.87); the opposing minion's own reductions are `strike_hit`'s.
    fn area_damage(&self, st: &GameState, i: usize, n: u8) -> u8 {
        let s = &self.sides[i];
        let ctx = crate::state::PrintedCtx {
            opponent: Some(self.sides[1 - i].minion),
            ..Default::default()
        };
        // Harry Reese, Janni: none on a strike dealing none (RTR 19960221).
        let plus = strike_plus(st, s, ctx) as i32;
        let more = ranged_bonus(st, self, i, true, cards::Stat::RangedStrikeDamage);
        let tags = self.strike_tags(st, i);
        let disc: u8 = s
            .discipline_strike_bonus
            .iter()
            .filter(|(d, _)| tags.iter().any(|t| t.eq_ignore_ascii_case(d)))
            .map(|&(_, n)| n)
            .sum();
        let n = (n as i32 + more).max(0);
        let n = if n > 0 { n + plus } else { 0 };
        (n as u8).saturating_add(disc)
    }

    /// The Disciplines side `i`'s strike required: its in-play source's, as
    /// that card was played (Heroic Might, LSJ 20081120-2), else the strike
    /// card's mode played (rules-qa 38.4).
    pub(crate) fn strike_tags(&self, st: &GameState, i: usize) -> &'static [&'static str] {
        let s = &self.sides[i];
        if let Some(w) = s.strike_source {
            let c = &st.cards[w.index()];
            return LIBRARY[c.card as usize]
                .modes
                .get(cards::library_mode(c.card, c.mode as usize))
                .map_or(&[], |m| m.tags);
        }
        match s.strike_play {
            Some((card, mode))
                if cards::lookup(card).is_some_and(|d| {
                    d.modes
                        .get(mode as usize)
                        .is_some_and(|m| m.effects.iter().any(|e| matches!(e, Effect::Strike(_))))
                }) =>
            {
                LIBRARY[card as usize]
                    .modes
                    .get(cards::library_mode(card, mode as usize))
                    .map_or(&[], |m| m.tags)
            }
            _ => &[],
        }
    }

    /// `strike_hit` as a player is told it: the side's strength now, a
    /// weapon strike made harmless (Blood Rage) or on a minion immune to
    /// weapons (Mictlantecuhtli) at no damage, and Dawn Operation's
    /// aggravated damage on vampires (`aggravate_vampires` applies it after
    /// the strikes; Psychic Assault's stays normal).
    pub fn strike_told(
        &self,
        st: &GameState,
        action: Option<&crate::actions::ActionCtx>,
        i: usize,
        k: StrikeKind,
    ) -> Option<StrikeHit> {
        let strength = self.strike_strength(st, action, i);
        let mut h = self.strike_hit(st, action, i, k, strength)?;
        let s = &self.sides[i];
        if (s.weapons_harmless
            || s.strike_harmless
            || st.weapon_damage_immune(
                self.sides[1 - i].minion,
                s.strike_source.map(|w| st.cards[w.index()].card),
            )
            || self.sides[1 - i].weapon_proof)
            && s.strike_source
                .is_some_and(|w| cards::is_weapon(st.cards[w.index()].card))
        {
            h.n = 0;
        }
        let damage_strike = matches!(k, StrikeKind::Damage { .. });
        if self.all_aggravated
            && st.minions[self.sides[1 - i].minion.index()].is_vampire()
            && !(damage_strike && self.sides[i].never_aggravated)
        {
            h.aggravated = true;
        }
        Some(h)
    }

    /// The end-of-round window, combat about to end (spec §4.9.1).
    pub fn would_end(&self) -> bool {
        self.step == Step::EndOfRound && !self.press_continue && !self.continued
    }

    fn order(&self) -> Vec<SeatId> {
        poll(&self.sides, &self.ring)
    }

    fn fresh_window(&mut self, step: Step) {
        let lost = self.sides.iter().any(|s| s.just_lost == 2);
        // Primal Instincts: a chosen side's strike as the other side's
        // choice or the resolution opens (`post`); each side's as its own
        // opens (`pre`), a maneuver's commitment kept (LSJ 20000914).
        for j in 0..2 {
            let after = step == Step::ChooseStrike(1 - j) || step == Step::BeforeResolution;
            if after
                && self.sides[j].chosen
                && self.strike_undo[j]
                    .as_ref()
                    .is_some_and(|u| u.post.is_none())
            {
                let snap = StrikeSnap::of(self, j);
                if let Some(u) = self.strike_undo[j].as_mut() {
                    u.post = Some(snap);
                }
            }
        }
        if let Step::ChooseStrike(i) = step {
            if !self.sides[i].chosen && self.second_swap.is_none() {
                self.strike_undo[i] = Some(Box::new(StrikeUndo {
                    pre: StrikeSnap::of(self, i),
                    post: None,
                }));
            }
        }
        self.step = step;
        self.window = OrderedWindow::new(self.order());
        for s in &mut self.sides {
            s.just_lost = s.just_lost.saturating_sub(1);
        }
        self.marking = lost && !self.windows().contains(&Window::CombatUntimed);
    }

    /// Play windows open at the current step: untimed cards before the
    /// resolution they affect (rules-qa 2.2); additional strikes after each
    /// pair, both combatants ready (rules-qa 47.2, 48.2).
    fn windows(&self) -> Vec<Window> {
        match self.step {
            Step::BeforeRange => vec![Window::CombatBeforeRange, Window::CombatUntimed],
            Step::DetermineRange => vec![Window::CombatDetermineRange, Window::CombatUntimed],
            Step::BeforeStrikes => vec![Window::CombatBeforeStrikes, Window::CombatUntimed],
            Step::ChooseStrike(_) => vec![Window::CombatStrikeDeclaration],
            Step::BetweenStrikes => vec![Window::CombatStrikeAnnounced],
            Step::BeforeResolution => vec![Window::CombatUntimed, Window::CombatBeforeResolution],
            Step::Prevent(_)
            | Step::Allocate { .. }
            | Step::AllocateSource { .. }
            | Step::OthersPrevent => {
                vec![Window::CombatDamagePrevention]
            }
            Step::GoingToTorpor(_) => vec![Window::CombatGoingToTorpor],
            Step::DamageLanding(_) => vec![Window::CombatDamageLanding],
            Step::AdditionalStrikes => vec![Window::CombatAdditionalStrike, Window::CombatUntimed],
            Step::Press => vec![Window::CombatPress],
            Step::EndOfRound => {
                let mut w = vec![Window::CombatEndOfRound];
                if self.would_end() {
                    w.push(Window::CombatWouldEnd);
                }
                w
            }
        }
    }

    fn label(&self) -> WindowLabel {
        match self.step {
            Step::BeforeRange => WindowLabel::CombatBeforeRange,
            Step::DetermineRange => WindowLabel::CombatDetermineRange,
            Step::BeforeStrikes => WindowLabel::CombatBeforeStrikes,
            Step::ChooseStrike(_) => WindowLabel::CombatStrike,
            Step::BetweenStrikes | Step::BeforeResolution => WindowLabel::CombatBeforeResolution,
            Step::Prevent(_)
            | Step::OthersPrevent
            | Step::GoingToTorpor(_)
            | Step::DamageLanding(_) => WindowLabel::CombatPrevention,
            Step::Allocate { .. } | Step::AllocateSource { .. } => {
                WindowLabel::CombatPreventionAllocation
            }
            Step::AdditionalStrikes => WindowLabel::CombatAdditionalStrikes,
            Step::Press => WindowLabel::CombatPress,
            Step::EndOfRound => WindowLabel::CombatEndOfRound,
        }
    }

    /// Damage is pending on a retainer of side `i`'s minion.
    pub(crate) fn retainer_damage_on(&self, st: &GameState, i: usize) -> bool {
        self.retainer_pending
            .iter()
            .any(|&(r, n)| n > 0 && st.cards[r.index()].host == Some(self.sides[i].minion))
    }

    /// A maneuver now: none to close range under a frenzy (Terror Frenzy
    /// [ani]), Olid Loa, against Ysador the Foul or an imbued or True Faith
    /// bearer of The Crusader Sword, read live.
    pub(crate) fn may_maneuver(&self, st: &GameState, side: usize) -> bool {
        let s = &self.sides[side];
        let opponent = self.sides[1 - side].minion;
        let sworded = st.minions[s.minion.index()].is_vampire()
            && st.borne(opponent).any(|l| match l.modifier {
                cards::Modifier::OpposingVampiresNoCloseManeuver { or_holding } => {
                    st.minions[opponent.index()].is_imbued() || st.holds_a(opponent, or_holding)
                }
                _ => false,
            });
        // Sword of Troile's bearer, Pedro Cortez, read live: every
        // maneuver source, a card's too.
        let held_close = st.bears(s.minion, cards::Modifier::BearerNoManeuverToLong)
            || st.printed_mod(
                s.minion,
                cards::Stat::NoManeuverToLong,
                crate::state::PrintedCtx::default(),
            ) > 0;
        // Ysador the Foul: its requirements read on the maneuvering minion.
        let kept_long = st.printed_mod(
            opponent,
            cards::Stat::OpponentsNoManeuverToClose,
            crate::state::PrintedCtx {
                opponent: Some(s.minion),
                ..Default::default()
            },
        ) > 0;
        !((s.no_close_maneuver || s.restrained || sworded || kept_long)
            && self.range == Range::Long)
            && !((s.no_long_maneuver || held_close) && self.range == Range::Close)
            && !s.no_maneuver
            && !st.bears(s.minion, cards::Modifier::BearerNoManeuver)
            && s.imprisoned == 0
            && s.no_maneuver_round != Some(self.round)
            && !self.frozen(side)
    }

    /// Side `side` can use no maneuver nor strike this round (Ossian).
    pub(crate) fn frozen(&self, side: usize) -> bool {
        self.sides[side].frozen_round == Some(self.round)
    }

    /// Side `side` cannot strike this round: neither combatant (One With the
    /// Land [PRO]), this side (The Status Perfectus), or not against its
    /// opponent (True Faith).
    pub(crate) fn strikes_barred(&self, st: &GameState, side: usize) -> bool {
        self.no_strikes_round == Some(self.round)
            || self.sides[side].no_strike_round == Some(self.round)
            || (self.pair == 0 && self.sides[side].no_initial_strike_round == Some(self.round))
            || st.cannot_strike_against(self.sides[side].minion, self.sides[1 - side].minion)
    }

    /// The side's minion cannot press at all (Condemnation: Languid), or a
    /// press now would end the combat and it cannot press to end it (Don
    /// Michael Antonio Giovanni), or continue it and it cannot press to
    /// continue (Mukhtar Bey; others' presses for him still count, LSJ
    /// 20040521).
    pub(crate) fn end_press_barred(&self, st: &GameState, side: usize) -> bool {
        // Condemnation: Languid [DAI]: no press at all.
        if st.bears(self.sides[side].minion, cards::Modifier::HostCannotPress) {
            return true;
        }
        let stat = if self.press_continue {
            cards::Stat::NoPressToEnd
        } else {
            cards::Stat::NoPressToContinue
        };
        // Or its opponent's text bars it (Sayshila).
        st.printed_mod(
            self.sides[side].minion,
            stat,
            crate::state::PrintedCtx {
                opponent: Some(self.sides[1 - side].minion),
                ..Default::default()
            },
        ) > 0
    }

    /// Whether the next round's range is still to set: no earlier setter,
    /// and no range for every round (Storm Sewers, Neutral Guard [obe])
    /// overriding it at the new round (PIB 20120214).
    pub(crate) fn next_range_open(&self) -> bool {
        self.next_round_range.is_none()
            && self.each_round_range.is_none()
            && self.default_range.is_none()
    }

    /// The side's first-round mandatory presses left, none past round 1
    /// (Talbot's Chainsaw).
    pub(crate) fn first_round_press(&self, side: usize) -> u8 {
        if self.round == 1 {
            self.sides[side].first_round_press
        } else {
            0
        }
    }

    /// A press now: none to continue under a frenzy (Terror Frenzy [ani]),
    /// Blight [NEC] (no frenzy: Tranquility Shield leaves it) or Olid Loa.
    pub(crate) fn may_press(&self, side: usize) -> bool {
        !((self.sides[side].no_continue_press
            || self.sides[side].no_additional_strikes
            || self.sides[side].restrained
            || self.sides[side].imprisoned > 0)
            && !self.press_continue)
            && !((self.sides[side].no_end_press || self.sides[side].no_end_press_round)
                && self.press_continue)
            && !self.sides[side].no_press_round
    }

    /// Only hand strikes for side `i` now: a grapple's (Immortal Grapple)
    /// or this additional strike's (Fractura).
    pub(crate) fn hand_only(&self, i: usize) -> bool {
        self.only_hand_strikes || self.pair > 0 && self.sides[i].hand_only_pair
    }

    /// Cards named as `card` have no effect on side `i`'s minion now
    /// (Penitent Resilience: Flash Grenade).
    pub(crate) fn immune_to(&self, i: usize, card: u16) -> bool {
        let name = LIBRARY[card as usize].name;
        self.sides[i]
            .immune_to
            .iter()
            .any(|&(n, r)| n == name && r.is_none_or(|r| r == self.round))
    }

    /// Can `mode` be played by `side` at this step (no two maneuvers or
    /// presses in a row, one limited additional strike, hand strikes under
    /// a grapple, one strike commitment a round: rulebook "Determine
    /// Range")?
    pub(crate) fn allows(&self, st: &GameState, mode: &cards::ModeDef, side: usize) -> bool {
        self.allows_from(st, mode, side, None)
    }

    /// `allows`, for an ability of card `from`: the strike already committed
    /// to that card commits again (Deer Rifle's second maneuver).
    pub(crate) fn allows_from(
        &self,
        st: &GameState,
        mode: &cards::ModeDef,
        side: usize,
        from: Option<CardId>,
    ) -> bool {
        // "Minions in combat with the employer cannot strike: combat ends"
        // (Dog Pack; Faruq Abd al-Qadir for minions with his Methuselah's
        // corruption counters).
        let no_ends = st.combat_ends_barred(self.sides[side].minion, self.sides[1 - side].minion)
            || self.sides[side].no_combat_ends_round == Some(self.round)
            || self.sides[side].no_combat_ends_combat;
        // Ghoul Retainer: a weapon its retainer uses this round, not its
        // bearer's (LSJ 20080210).
        if from.is_some_and(|w| {
            self.retainer_uses
                .iter()
                .any(|&(_, x, r, _)| x == w && r == self.round)
        }) && mode.effects.iter().any(|e| {
            matches!(
                e,
                Effect::Strike(_) | Effect::CommitStrike | Effect::CommitStrikeOf(_)
            )
        }) {
            return false;
        }
        let frozen = self.frozen(side);
        let only_evade =
            st.strikes_only_dodge_or_ends(self.sides[side].minion, self.sides[1 - side].minion);
        let no_ranged = || {
            st.hosts(
                self.sides[side].minion,
                cards::Modifier::HostNoRangedStrikes,
            )
        };
        mode.effects.iter().all(|e| match e {
            // Shadowed Eyes: no strike usable at long range, nor a gun's
            // maneuver committing to its strike (LSJ 20001126).
            Effect::Strike(k) | Effect::CommittedStrike(k) if k.ranged() && no_ranged() => false,
            Effect::CommitStrike | Effect::CommitStrikeOf(_)
                if no_ranged()
                    && from.is_some_and(|c| {
                        cards::lookup(st.cards[c.index()].card).is_some_and(|d| {
                            d.abilities
                                .iter()
                                .flat_map(|a| a.effects)
                                .any(|e| matches!(e, Effect::Strike(k) if k.ranged()))
                        })
                    }) =>
            {
                false
            }
            Effect::Strike(_)
            | Effect::Maneuver
            | Effect::CommitStrike
            | Effect::CommitStrikeOf(_)
            | Effect::CommittedStrike(_)
            | Effect::WeaponStrikePlus(_)
            | Effect::CommittedWeaponStrikePlus(_)
                if frozen =>
            {
                false
            }
            Effect::Strike(StrikeKind::CombatEnds { .. }) if no_ends => false,
            // Tanginé against a Salubri: a dodge or a combat ends only.
            Effect::Strike(k) | Effect::CommittedStrike(k)
                if only_evade
                    && !matches!(k, StrikeKind::Dodge | StrikeKind::CombatEnds { .. }) =>
            {
                false
            }
            Effect::CommitStrike
            | Effect::CommitStrikeOf(_)
            | Effect::WeaponStrikePlus(_)
            | Effect::CommittedWeaponStrikePlus(_)
                if only_evade =>
            {
                false
            }
            Effect::Strike(StrikeKind::Dodge)
                if self.sides[side].no_dodge_round == Some(self.round) =>
            {
                false
            }
            // Gabi: no dodge against her the first round.
            Effect::Strike(StrikeKind::Dodge)
                if self.round == 1
                    && st.printed_mod(
                        self.sides[1 - side].minion,
                        cards::Stat::OpposingNoDodgeFirstRound,
                        crate::state::PrintedCtx::default(),
                    ) > 0 =>
            {
                false
            }
            // "Cannot maneuver to close range" (Terror Frenzy [ani]).
            Effect::Maneuver if self.step == Step::DetermineRange => {
                self.last_maneuver != Some(side) && self.may_maneuver(st, side)
            }
            // Nor the maneuver of a strike that cannot be used (LSJ
            // 20001126).
            Effect::CommitStrike | Effect::CommitStrikeOf(_) => {
                let committed = self.sides[side].committed;
                (committed.is_none() || committed == from && from.is_some())
                    && !self.strikes_barred(st, side)
            }
            Effect::SetRange(_) => !self.range_set,
            // A strike card played at the maneuver: a maneuver in turn, one
            // commitment a round, a strike that can be used (LSJ 20021028).
            Effect::CommittedStrike(k) if self.step == Step::DetermineRange => {
                self.last_maneuver != Some(side)
                    && self.may_maneuver(st, side)
                    && self.sides[side].committed.is_none()
                    && self.sides[side].committed_card.is_none()
                    && !self.strikes_barred(st, side)
                    && (!self.hand_only(side) || matches!(k, StrikeKind::Hand { .. }))
            }
            // The weapon's strike is not a hand strike (rules-qa 55.8).
            Effect::CommittedWeaponStrikePlus(_) if self.step == Step::DetermineRange => {
                self.last_maneuver != Some(side)
                    && self.may_maneuver(st, side)
                    && self.sides[side].committed.is_none()
                    && self.sides[side].committed_card.is_none()
                    && !self.strikes_barred(st, side)
                    && !self.hand_only(side)
            }
            // A weapon's own hand strike stays one (Bundi under Immortal
            // Grapple; LSJ 20090114): its target filter runs that strike's
            // gate.
            Effect::WeaponStrikePlus(_) if mode.target.is_some() => true,
            Effect::WeaponStrikePlus(_) | Effect::CommittedWeaponStrikePlus(_) => {
                !self.hand_only(side)
            }
            Effect::Press if self.step == Step::Press => {
                self.last_press != Some(side)
                    && self.may_press(side)
                    && !self.end_press_barred(st, side)
            }
            // One additional-strike card at a time: a combatant with an
            // additional strike still to make gains no other before that
            // pair resolves (rules-qa 48.2: Quickness after Pursuit's pair).
            Effect::AdditionalStrikes { limited: true, .. }
            | Effect::AdditionalStrikeWithStrength { limited: true, .. }
            | Effect::AdditionalStrikeWithUsedWeapon
            | Effect::AdditionalStrikesX { limited: true }
            | Effect::AdditionalStrikeOnly { limited: true, .. }
            | Effect::AdditionalHandStrikesEachRoundX => {
                !self.sides[side].limited_used
                    && self.sides[side].additional == 0
                    && !self.sides[side].no_additional(st)
            }
            Effect::AdditionalStrikes { .. }
            | Effect::AdditionalStrikesX { .. }
            | Effect::AdditionalStrikeOnly { .. } => {
                self.sides[side].additional == 0 && !self.sides[side].no_additional(st)
            }
            Effect::Strike(k) if self.hand_only(side) => matches!(k, StrikeKind::Hand { .. }),
            // Both a hand strike and a dodge: neither "only hand strikes"
            // nor a dodge barred (LSJ 20010919).
            Effect::StrikeAlsoDodges => {
                !self.hand_only(side)
                    && self.sides[side].no_dodge_round != Some(self.round)
                    && !(self.round == 1
                        && st.printed_mod(
                            self.sides[1 - side].minion,
                            cards::Stat::OpposingNoDodgeFirstRound,
                            crate::state::PrintedCtx::default(),
                        ) > 0)
            }
            // One strike commitment a round (rulebook "Determine Range").
            Effect::CommitInitialStrike(_) => {
                self.sides[side].committed.is_none() && self.sides[side].committed_card.is_none()
            }
            _ => true,
        })
    }
}

/// Outcome of damage resolution on one minion (rulebook "Damage
/// Resolution").
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct Resolved {
    pub blood_burned: u8,
    pub wounded: bool,
    pub burned: bool,
}

/// Side `i`'s vampire, by the damage pending on it as it stands, would go
/// to torpor, not be burned (Decapitate [POT]: "going into torpor"); the
/// victim of Liquefy [VIC]'s landed diablerie is being diablerized, not
/// going to torpor (rules-qa 113.155).
pub(crate) fn going_to_torpor(st: &crate::state::GameState, c: &CombatCtx, i: usize) -> bool {
    let s = &c.sides[i];
    let m = &st.minions[s.minion.index()];
    // Averted by the first card played (RTR 20010711).
    if m.is_ally()
        || m.in_torpor
        || s.persisting
        || s.burn_instead_of_torpor
        || s.diablerized_instead_of_torpor
        || s.taken_instead.is_some()
        || c.diablerie.is_some_and(|(_, v)| v == s.minion)
    {
        return false;
    }
    let mut d = s.pending;
    d.normal += s.unpreventable;
    d.aggravated += s.unpreventable_aggravated;
    let d = s.landing(st, d);
    let r = resolve_damage_healing(m.blood, d, false, st.heal_per_blood(s.minion));
    // Ashes to Ashes [for]: a burn becomes torpor.
    (r.wounded || s.sent_to_torpor || basilisk_sends(c, i))
        && (!r.burned || s.torpor_instead_of_burn)
}

/// Basilisk's Touch [myt]: the opposing hand strike's damage pending on side
/// `i` this round sends it down as it lands, so its going-to-torpor step
/// opens (owner, rules-qa 124.26).
fn basilisk_sends(c: &CombatCtx, i: usize) -> bool {
    let (s, o) = (&c.sides[i], &c.sides[1 - i]);
    o.hand_struck
        && o.hand_hit_down.is_some_and(|(r, _)| r == c.round)
        && s.strike_damage.total().min(s.pending.total())
            + s.unpreventable
            + s.unpreventable_aggravated
            > 0
}

/// Side `i`'s minion, by the damage pending on it, is being burned or going
/// to torpor (Decapitate [POT]: "not usable by a vampire being burned or
/// going into torpor"); the victim of Liquefy [VIC]'s landed diablerie is
/// being burned (rules-qa 113.155).
pub(crate) fn going_down(st: &crate::state::GameState, c: &CombatCtx, i: usize) -> bool {
    let s = &c.sides[i];
    if c.diablerie.is_some_and(|(_, v)| v == s.minion) {
        return true;
    }
    let m = &st.minions[s.minion.index()];
    let mut d = s.pending;
    d.normal += s.unpreventable;
    d.aggravated += s.unpreventable_aggravated;
    let d = s.landing(st, d);
    let r = if m.is_ally() {
        resolve_life_damage(m.blood, d)
    } else {
        resolve_damage_healing(m.blood, d, m.in_torpor, st.heal_per_blood(s.minion))
    };
    r.wounded || r.burned || s.sent_to_torpor || basilisk_sends(c, i)
}

/// Side `i`'s vampire has an aggravated point pending that would destroy
/// it: one on a vampire already wounded (in torpor, or normal damage its
/// blood cannot mend), else a second (rulebook "Aggravated damage";
/// Brother's Blood).
pub(crate) fn destruction_pending(st: &crate::state::GameState, c: &CombatCtx, i: usize) -> bool {
    let s = &c.sides[i];
    let m = &st.minions[s.minion.index()];
    let mut d = s.pending;
    d.normal += s.unpreventable;
    d.aggravated += s.unpreventable_aggravated;
    let Damage {
        normal, aggravated, ..
    } = s.landing(st, d);
    let mended = u16::from(m.blood) * u16::from(st.heal_per_blood(s.minion));
    let wounded = m.in_torpor || u16::from(normal) > mended;
    aggravated >= if wounded { 1 } else { 2 }
}

/// `resolve_damage_healing` at 1 point a blood.
#[cfg(test)]
pub(crate) fn resolve_damage(blood: u8, d: Damage, in_torpor: bool) -> Resolved {
    resolve_damage_costly(blood, d, in_torpor, 0, 1, 1)
}

/// Normal damage first: 1 blood mends `heal` points (1 but for Regenerative
/// Blood), unmended points wound. Then aggravated: no mending, the first
/// point wounds; each further point on a wounded vampire burns 1 blood or
/// the vampire (rulebook examples Nassir, Tamoszius, Ryan). A vampire in
/// torpor is already wounded (rulebook "Wounded"): `in_torpor` makes every
/// aggravated point burn, and `Resolved::wounded` reports only a vampire
/// newly wounded.
pub(crate) fn resolve_damage_healing(blood: u8, d: Damage, in_torpor: bool, heal: u8) -> Resolved {
    resolve_damage_costly(blood, d, in_torpor, 0, 1, heal)
}

/// As `resolve_damage_healing`, `costly` of the normal points mended for `cost`
/// blood each (Sword of Nuln): short, the blood left is paid, the point
/// unmended (LSJ 20090901); the others `heal` points a blood.
pub(crate) fn resolve_damage_costly(
    blood: u8,
    d: Damage,
    in_torpor: bool,
    costly: u8,
    cost: u8,
    heal: u8,
) -> Resolved {
    let mut blood = blood;
    let mut burned_blood = 0;
    let costly = costly.min(d.normal);
    let plain = d.normal - costly;
    let heal = heal.max(1);
    let mend = blood.min(plain.div_ceil(heal));
    blood -= mend;
    burned_blood += mend;
    let mut short = (mend as u16 * heal as u16) < plain as u16;
    for _ in 0..costly {
        let paid = blood.min(cost);
        blood -= paid;
        burned_blood += paid;
        short |= paid < cost;
    }
    let mut wounded = in_torpor || short;
    let mut burned = false;
    for _ in 0..d.aggravated {
        if !wounded {
            wounded = true;
        } else if blood > 0 {
            blood -= 1;
            burned_blood += 1;
        } else {
            burned = true;
            break;
        }
    }
    Resolved {
        blood_burned: burned_blood,
        wounded: wounded && !in_torpor,
        burned,
    }
}

/// An ally (or retainer) treats aggravated damage as normal: 1 life burned
/// per point, burned with its last life (rulebook "Damage Resolution",
/// advanced rules box) — never wounded, allies have no torpor (advanced
/// rules 5.3.3). Life stolen to 0 burns it too.
pub(crate) fn resolve_life_damage(life: u8, d: Damage) -> Resolved {
    let lost = life.min(d.total());
    Resolved {
        blood_burned: lost,
        wounded: false,
        burned: life == lost,
    }
}

/// A combatant's side as it enters combat: what it brings in (the printed
/// and borne bonuses for each combat, its action's; the first round's only
/// when `first_round`).
fn init_side(
    st: &crate::state::GameState,
    action: Option<&crate::actions::ActionCtx>,
    s: &mut Side,
    opponent: MinionId,
    first_round: bool,
) {
    // Persisting through the combat just ended: its torpor due now,
    // the protection gone (LSJ 20030214).
    s.sent_to_torpor = st.minions[s.minion.index()].torpor_after_combat;
    s.mandatory_press = st
        .printed_mod(
            s.minion,
            crate::cards::Stat::MandatoryContinuePress,
            crate::state::PrintedCtx::default(),
        )
        .max(0) as u8;
    // "Brujah get 1 optional maneuver each combat" (Brujah Debate).
    s.combat_maneuvers += st.clan_combat_maneuvers(s.minion);
    // "1 optional press each combat" (Serhat Gunde; Dread Mastiff
    // [ANI] on its employer).
    s.combat_presses += st.combat_presses_of(s.minion, opponent);
    s.combat_continue_presses += st.continue_presses_vs(opponent);
    s.environmental_close += st
        .printed_mod(
            s.minion,
            crate::cards::Stat::EnvironmentalClose,
            crate::state::PrintedCtx::default(),
        )
        .max(0) as u8;
    // Divine Image: each combat of its action.
    s.combat_prevents += action.map_or(0, |a| {
        a.combat_prevents
            .iter()
            .filter(|&&(m, _)| m == s.minion)
            .map(|&(_, n)| n)
            .sum()
    });
    // Barred from combat ends for the action (Mind of the Wilds).
    s.no_combat_ends_combat = action.is_some_and(|a| a.no_combat_ends.contains(&s.minion));
    if !first_round {
        return;
    }
    s.first_round_press = st.first_round_presses_of(s.minion);
    // Highway Haven: RV: 1 optional press to end combat, the first
    // round.
    s.end_presses += st
        .borne(s.minion)
        .filter(|l| l.modifier == crate::cards::Modifier::BearerFirstRoundEndPress)
        .count() as u8;
    s.presses += st
        .printed_mod(
            s.minion,
            crate::cards::Stat::FirstRoundPress,
            crate::state::PrintedCtx::default(),
        )
        .max(0) as u8;
    (s.round_maneuver, s.round_maneuver_or_press) = first_round_vs(st, s.minion, opponent);
}

/// Leo Washington's and Hanna Redmonds' older opponent: `m`'s first-round
/// maneuver and maneuver-or-press against `opponent`, banked for the first
/// round.
fn first_round_vs(st: &crate::state::GameState, m: MinionId, opponent: MinionId) -> (u8, u8) {
    let vs = |stat| {
        let ctx = crate::state::PrintedCtx {
            opponent: Some(opponent),
            ..Default::default()
        };
        st.printed_mod(m, stat, ctx).max(0) as u8
    };
    (
        vs(crate::cards::Stat::FirstRoundManeuver),
        vs(crate::cards::Stat::FirstRoundManeuverOrPress),
    )
}

impl Engine {
    /// Block resolution produced a combat: `acting` is the acting minion,
    /// `opposing` the blocker (rules-qa 1.2: the opponent is a "blocker"
    /// only if it actually blocked).
    pub(crate) fn start_combat(&mut self, acting: MinionId, opposing: MinionId) {
        self.begin_combat(acting, opposing, false);
        let blocked = self.action.as_ref().is_some_and(|a| {
            a.state == crate::actions::ActionState::Blocked(opposing) && a.blocker == Some(opposing)
        });
        if let Some(c) = self.combat.as_mut().filter(|_| blocked) {
            c.blocker = Some(opposing);
        }
        // Kamiri wa Itherero: triggered as the combat occurs, kept though
        // he leaves play in it (D33, rules-qa 74.2).
        if blocked
            && self.state.minions[opposing.index()].is_ally()
            && self.state.printed_mod(
                acting,
                crate::cards::Stat::AllyBlockerBurnsAtActionEnd,
                crate::state::PrintedCtx::default(),
            ) > 0
        {
            if let Some(a) = self.action.as_mut() {
                if !a.doomed_blockers.contains(&opposing) {
                    a.doomed_blockers.push(opposing);
                }
            }
        }
        if blocked
            && self
                .state
                .bears(opposing, crate::cards::Modifier::BlockerPlaysSuperiorCombat)
        {
            self.state.block_combatant.0 = Some(opposing);
        }
    }

    /// After the action's resolution, a minion enters combat with the
    /// acting minion, which acts first (The Guardian, ANK 20221102).
    pub(crate) fn start_combat_after_resolution(&mut self, acting: MinionId, opposing: MinionId) {
        self.begin_combat(acting, opposing, false);
        self.combat.as_mut().expect("combat").after_resolution = true;
    }

    /// A successful action enters combat with its target (Theo Bell):
    /// false when the oust its last pool held comes first, no combat
    /// (`release_held_oust`).
    pub(crate) fn start_combat_at_resolution(
        &mut self,
        acting: MinionId,
        opposing: MinionId,
    ) -> bool {
        if self.release_held_oust() {
            return false;
        }
        self.begin_combat(acting, opposing, true);
        true
    }

    fn begin_combat(&mut self, acting: MinionId, opposing: MinionId, at_resolution: bool) {
        let natural = [acting, opposing];
        let [first, second] = self.state.combat_order(acting, opposing);
        // "None of your minions enter combat" (rulebook "Withdrawing from
        // the Game").
        for m in [acting, opposing] {
            let owner = self.state.minions[m.index()].owner;
            self.state.seats[owner.index()].withdrawal.r#break();
        }
        // Ohoyo Hopoksia: the minion she may replace enters only once she
        // is declined.
        let stand_in = self.rush_stand_in(acting, opposing, at_resolution);
        let entering: Vec<MinionId> = [acting, opposing]
            .into_iter()
            .filter(|&m| stand_in.is_none_or(|(_, _, _, replaced)| m != replaced))
            .collect();
        for &m in &entering {
            self.printed_entry_riders(m);
        }
        // Consignment to Duat: the card its acting minion played burns.
        for &m in &entering {
            let on = |c: &crate::state::CardInPlay| c.by == Some(m);
            for (id, r) in
                self.fired_riders(cards::Hook::ByEntersCombat, &crate::plays::HookAt::on(&on))
            {
                for &e in r.effects {
                    self.apply_rider_effect(id, e, cards::Hook::ByEntersCombat);
                }
            }
        }
        // The cards on a combatant: Blithe Acceptance, Fantasy World; each
        // new combat again (ANK 20230527).
        // Left for Dead: its ally burned as it enters, the combat then
        // ended.
        let mut burn_entering = Vec::new();
        for &m in &entering {
            if self.card_entry_riders(m) {
                burn_entering.push(m);
            }
        }
        // Set before the sides read their cards (Count Germaine's weapon bar).
        self.state.combatants = Some([first, second]);
        let st = &self.state;
        let mut sides = [
            Side::new(first, st.minions[first.index()].owner),
            Side::new(second, st.minions[second.index()].owner),
        ];
        for (i, s) in sides.iter_mut().enumerate() {
            let opponent = if i == 0 { second } else { first };
            init_side(st, self.action.as_ref(), s, opponent, true);
            // Portia: her blocked hunt's combat, its first round.
            if !at_resolution && s.minion == acting {
                if let Some(a) = self
                    .action
                    .as_mut()
                    .filter(|a| a.acting == acting && a.blocker == Some(opposing))
                {
                    s.pre_range_environmental = std::mem::take(&mut a.blocked_env_before_range);
                }
            }
        }
        // NSA Trio: the turn's first combat of an acting vampire and the
        // vampire that blocked it, counted whether the event is in play or
        // not (LSJ 20050215).
        let block_combat = !at_resolution
            && self
                .action
                .as_ref()
                .is_some_and(|a| a.acting == acting && a.blocker == Some(opposing))
            && st.minions[acting.index()].is_vampire()
            && st.minions[opposing.index()].is_vampire();
        if block_combat && st.vampire_block_combat_turn != Some(st.turn) {
            if st
                .global(crate::cards::Modifier::NoCombatEndsFirstBlockCombat)
                .is_some()
            {
                for s in &mut sides {
                    s.no_combat_ends_round = Some(1);
                }
            }
            self.state.vampire_block_combat_turn = Some(self.state.turn);
        }
        // The Wildebeest: no equipment used, the combat's bar too.
        for s in &mut sides {
            if self
                .state
                .bears(s.minion, crate::cards::Modifier::BearerCannotUseEquipment)
            {
                s.bar_equipment(&mut self.state, false);
            }
        }
        let ring = self.state.clockwise_from(sides[0].seat);
        let order = poll(&sides, &ring);
        self.state.combatants = Some([first, second]);
        let st = &self.state;
        let held_at_block = if at_resolution {
            Vec::new()
        } else {
            st.equipment_on(opposing)
        };
        let anathema_seen = [
            self.state.minions[first.index()].blood,
            self.state.minions[second.index()].blood,
        ];
        let contracts = (0..st.cards.len())
            .map(|k| CardId(k as u32))
            .filter_map(|id| {
                let c = &st.cards[id.index()];
                let host = c.host.filter(|&h| h == acting || h == opposing)?;
                (c.present() && LIBRARY[c.card as usize].labels.contains(&Label::Contract))
                    .then(|| (host, id, c.chosen.clone()))
            })
            .collect();
        self.combat = Some(CombatCtx {
            sides,
            ring,
            natural,
            anathema_seen,
            round: 1,
            step: Step::BeforeRange,
            window: OrderedWindow::new(order),
            held_at_block,
            at_resolution,
            contracts,
            ..Default::default()
        });
        // Neutral Guard [obe]: a combat of the action's acting minion.
        if let Some(r) = self
            .action
            .as_ref()
            .filter(|a| a.acting == acting || a.acting == opposing)
            .and_then(|a| a.acting_range)
        {
            let c = self.combat.as_mut().expect("combat");
            c.default_range = Some(r);
            c.range = r;
            c.range_set = true;
            c.range_by_default = true;
        }
        self.flow = Flow::Combat;
        self.note(CombatNote::Begins {
            minions: [acting, opposing],
        });
        self.freeze_auspex_foes();
        self.bar_small_foes_first_round();
        if stand_in.is_none() {
            self.turnips_move([acting, opposing]);
        }
        if !burn_entering.is_empty() {
            self.lost_together(|e| {
                for &m in &burn_entering {
                    if e.state.minions[m.index()].present() {
                        e.burn_minion(m);
                    }
                }
            });
            if self.combat.is_some() {
                self.end_combat_now();
            }
        }
        if let Some((seat, card, acting, replaced)) = stand_in.filter(|_| self.combat.is_some()) {
            self.interrupts
                .push(crate::draws::Interrupt::CombatStandIn {
                    seat,
                    card,
                    acting,
                    replaced,
                });
        }
    }

    /// "When Michael enters combat, you may draw 1 card" (Michael Luther).
    fn printed_entry_riders(&mut self, m: MinionId) {
        let owner = self.state.minions[m.index()].owner;
        for r in self.printed_riders(m, crate::cards::Hook::HostEntersCombat, None) {
            // Padraic Conroy: the combat of his block of an older vampire.
            if r.requires.contains(&crate::cards::Requirement::BlocksOlder)
                && !self
                    .action
                    .as_ref()
                    .is_some_and(|a| a.blocker == Some(m) && self.state.younger_than(m, a.acting))
            {
                continue;
            }
            for e in r.effects {
                match *e {
                    crate::cards::Effect::DiscardAtRandom(n) => {
                        let k = (n as usize).min(self.state.seats[owner.index()].hand.len());
                        self.discard_at_random(owner, k);
                        self.replace(owner, k, None);
                    }
                    crate::cards::Effect::DrawThenDiscardDown(n) => {
                        for _ in 0..n {
                            let seat = &mut self.state.seats[owner.index()];
                            if let Some((c, copy)) = seat.library.take_top() {
                                seat.hand.put(c, copy);
                                self.offer_redraw(owner, c);
                            }
                        }
                    }
                    other => unreachable!("not an enters-combat effect: {other:?}"),
                }
            }
        }
    }

    /// The cards on `m` as it enters combat (Blithe Acceptance, Fantasy
    /// World; each new combat again, ANK 20230527); true when one burns it
    /// as it enters (Left for Dead).
    fn card_entry_riders(&mut self, m: MinionId) -> bool {
        let on = |c: &crate::state::CardInPlay| c.host == Some(m);
        let fired = self.fired_riders(
            crate::cards::Hook::HostEntersCombat,
            &crate::plays::HookAt::on(&on),
        );
        let mut burns = false;
        for (id, r) in fired {
            for &e in r.effects {
                if e == crate::cards::Effect::BurnHostMinion {
                    burns = true;
                    continue;
                }
                self.apply_rider_effect(id, e, crate::cards::Hook::HostEntersCombat);
            }
        }
        burns
    }

    /// Ohoyo Hopoksia: a combat of the action's acting minion (not the
    /// block's, asked as it resolves) whose other minion's controller may
    /// lock her instead: (seat, her card, the acting minion, the replaced).
    fn rush_stand_in(
        &self,
        acting: MinionId,
        opposing: MinionId,
        at_resolution: bool,
    ) -> Option<(SeatId, CardId, MinionId, MinionId)> {
        let a = self.action.as_ref()?;
        // A block's stand-in is asked before its combat begins
        // (`action_advance`): the blocker's riders lapse, the acting side's
        // carry (rules-qa 124.154); a swap inside the begun combat would
        // keep the blocker's.
        if !at_resolution && a.blocker == Some(opposing) {
            return None;
        }
        let replaced = if a.acting == acting {
            opposing
        } else if a.acting == opposing {
            acting
        } else {
            return None;
        };
        let card = self.combat_stand_in(replaced)?;
        Some((
            self.state.minions[replaced.index()].owner,
            card,
            a.acting,
            replaced,
        ))
    }

    /// `m` is a combatant of the combat under way.
    pub(crate) fn in_combat(&self, m: MinionId) -> bool {
        self.combat
            .as_ref()
            .is_some_and(|c| c.side_of_minion(m).is_some())
    }

    /// `m` takes side `i`'s place in the combat under way (Ohoyo
    /// Hopoksia, Free Fight): a fresh side with its own per-combat bonuses
    /// (`init_side`, the first round's only in round 1), its contracts and
    /// blood as last seen, the natural order re-keyed.
    fn swap_combatant(&mut self, i: usize, m: MinionId) {
        let c = self.combat.as_mut().expect("combat context");
        let old = c.sides[i].minion;
        let opponent = c.sides[1 - i].minion;
        let mut side = Side::new(m, c.sides[i].seat);
        init_side(
            &self.state,
            self.action.as_ref(),
            &mut side,
            opponent,
            c.round == 1,
        );
        c.sides[i] = side;
        // The side staying reads its opponent-dependent bonuses against the
        // newcomer (Redline's press, Leo Washington's maneuver) while none
        // can be spent yet, before the first round's range; later, those
        // banked against the first opponent stay (rules-qa 124.88).
        if c.round == 1 && c.step == Step::BeforeRange {
            let stay = &mut c.sides[1 - i];
            let st = &self.state;
            stay.combat_presses = stay
                .combat_presses
                .saturating_sub(st.combat_presses_of(stay.minion, old))
                + st.combat_presses_of(stay.minion, m);
            (stay.round_maneuver, stay.round_maneuver_or_press) =
                first_round_vs(st, stay.minion, m);
        }
        c.anathema_seen[i] = self.state.minions[m.index()].blood;
        for n in &mut c.natural {
            if *n == old {
                *n = m;
            }
        }
        c.contracts.retain(|&(host, _, _)| host != old);
        let st = &self.state;
        c.contracts.extend((0..st.cards.len()).filter_map(|k| {
            let id = CardId(k as u32);
            let card = &st.cards[id.index()];
            (card.host == Some(m)
                && card.present()
                && LIBRARY[card.card as usize]
                    .labels
                    .contains(&Label::Contract))
            .then(|| (m, id, card.chosen.clone()))
        }));
        self.state.combatants = Some([c.sides[0].minion, c.sides[1].minion]);
        self.reorder_combat();
    }

    /// Ohoyo Hopoksia's answer in a combat just begun: `by` (locked, or
    /// none if declined) enters it in `replaced`'s place, then the minion
    /// entering meets what entering combat does.
    pub(crate) fn settle_rush_stand_in(&mut self, replaced: MinionId, by: Option<MinionId>) {
        let Some(c) = self.combat.as_mut() else {
            return;
        };
        let Some(i) = c.side_of_minion(replaced) else {
            return;
        };
        let entering = by.unwrap_or(replaced);
        if let Some(o) = by {
            self.swap_combatant(i, o);
        }
        self.printed_entry_riders(entering);
        let burns = self.card_entry_riders(entering);
        let pair = self
            .combat
            .as_ref()
            .map(|c| [c.sides[0].minion, c.sides[1].minion]);
        self.freeze_auspex_foes();
        self.bar_small_foes_first_round();
        if let Some(pair) = pair {
            self.turnips_move(pair);
        }
        if burns {
            self.lost_together(|e| {
                if e.state.minions[entering.index()].present() {
                    e.burn_minion(entering);
                }
            });
            if self.combat.is_some() {
                self.end_combat_now();
            }
        }
    }

    /// Blood Turnip: each moves with 1 blood or life, converted to the
    /// opposing minion's (LSJ 20080704); an Anarch gets the blood and moves
    /// the card, which must move (LSJ 20080704).
    fn turnips_move(&mut self, pair: [MinionId; 2]) {
        // Read for both first: one moved is not moved back.
        let turnips: Vec<(MinionId, MinionId, CardId)> = (0..2)
            .flat_map(|i| {
                let (from, to) = (pair[i], pair[1 - i]);
                self.state
                    .borne(from)
                    .filter(|l| l.modifier == cards::Modifier::MovesAsCombatBegins)
                    .map(move |l| (from, to, l.source))
                    .collect::<Vec<_>>()
            })
            .collect();
        for (from, to, card) in turnips {
            if self.state.minions[from.index()].blood > 0 {
                let moved = Cause::Effect(Source::Card(card));
                let last = self.caused(moved, |e| {
                    let last = e.state.burn_blood_or_life(from, 1);
                    let b = e.state.minions[to.index()].blood + 1;
                    e.state.set_blood(to, b);
                    last
                });
                if last {
                    self.lifeless(from);
                }
            }
            if self.state.sect_of(to) == Some(crate::crypt::Sect::Anarch) {
                let seat = self.state.minions[to.index()].owner;
                self.interrupts.push(crate::draws::Interrupt::MinionOf {
                    seat,
                    of: seat,
                    purpose: crate::draws::MinionPurpose::MoveOntoAny(card, to),
                });
            } else {
                self.state.set_host(card, to);
            }
        }
    }

    /// Ossian: in the first round, a vampire opposing him that played a
    /// card requiring Auspex during this action can use no maneuver nor
    /// strike — read at the combat's start and as each card is played.
    pub(crate) fn freeze_auspex_foes(&mut self) {
        let (Some(c), Some(a)) = (self.combat.as_mut(), self.action.as_ref()) else {
            return;
        };
        if c.round != 1 {
            return;
        }
        for i in 0..2 {
            let (m, foe) = (c.sides[i].minion, c.sides[1 - i].minion);
            if self.state.minions[m.index()].is_vampire()
                && a.disciplines_played.contains(&(m, "aus"))
                && self
                    .state
                    .borne(foe)
                    .any(|l| l.modifier == cards::Modifier::FreezesAuspexFoeFirstRound)
            {
                c.sides[i].frozen_round = Some(1);
            }
        }
    }

    /// Rock Cat: an opposing vampire of capacity n or less cannot strike in
    /// the first round, read at the combat's start and as each card is
    /// played (LSJ 20001126: nor its strikes' maneuvers).
    pub(crate) fn bar_small_foes_first_round(&mut self) {
        let Some(c) = self.combat.as_mut() else {
            return;
        };
        if c.round != 1 {
            return;
        }
        for i in 0..2 {
            let (m, foe) = (c.sides[i].minion, c.sides[1 - i].minion);
            let foe_owner = self.state.minions[foe.index()].owner;
            let small = |n: u8| {
                self.state
                    .capacity_by(m, foe_owner)
                    .is_some_and(|cap| cap <= n)
            };
            if self.state.minions[m.index()].is_vampire()
                && self.state.borne(foe).any(|l| {
                    matches!(l.modifier,
                        cards::Modifier::FoesUpToCapacityNoStrikeFirstRound(n) if small(n))
                })
            {
                c.sides[i].no_strike_round = Some(1);
            }
        }
    }

    pub(crate) fn note(&mut self, n: CombatNote) {
        // A pair's note still waiting for a held strike: out before the end.
        let waiting = matches!(n, CombatNote::Ends { .. })
            .then(|| self.held_note.take())
            .flatten();
        for n in waiting.into_iter().chain([n]) {
            self.push_note(crate::notes::Note::Combat(n));
        }
    }

    /// `n` noted at `at`, before the notes since, if none was drained
    /// since (a decision between a first strike's two passes).
    fn insert_note(&mut self, at: Option<(usize, u64)>, n: CombatNote) {
        let drained = self.notes_drained;
        match (self.notes.as_mut(), at) {
            (Some(notes), Some((at, d))) if d == drained && at <= notes.len() => {
                notes.insert(at, crate::notes::Note::Combat(n))
            }
            _ => self.note(n),
        }
    }

    /// Where the next note goes, while the notes are not drained.
    fn note_at(&self) -> Option<(usize, u64)> {
        self.notes.as_ref().map(|n| (n.len(), self.notes_drained))
    }

    /// Tracker's Mark's moment: the cards played as the opposing minion
    /// burns to damage, then what any impulse plays, the window open only
    /// if a combatant has one of those cards (rules-qa 124.235).
    fn marking_request(&self, c: &CombatCtx) -> Option<DecisionRequest> {
        let seat = c.window.current()?;
        let marks = |seat| {
            let hand = self.virtual_hand(seat);
            self.play_options(seat, &[Window::CombatUntimed], None)
                .into_iter()
                .filter(|o| match *o {
                    Choice::Play { card, mode, .. } => {
                        hand.get(card as usize).is_some_and(|&(lib, _)| {
                            cards::lookup(lib).is_some_and(|d| {
                                d.modes[mode as usize]
                                    .requires
                                    .contains(&cards::Requirement::OpponentJustLostToDamage)
                            })
                        })
                    }
                    _ => false,
                })
                .collect::<Vec<_>>()
        };
        let mut options = vec![Choice::Pass];
        if c.sides.iter().any(|s| !marks(s.seat).is_empty()) {
            options.extend(marks(seat));
            options.extend(self.any_impulse_options(seat));
        }
        Some(DecisionRequest::new(seat, c.label(), options))
    }

    /// The aims `seat` may play on the strike its minion just chose (Target
    /// Vitals), a strike committed at the maneuver included (LSJ 20080409;
    /// rules-qa 55.8).
    fn aim_options(&self, seat: SeatId, windows: &[Window]) -> Vec<Choice> {
        let hand = self.virtual_hand(seat);
        self.play_options(seat, windows, None)
            .into_iter()
            .filter(|o| match *o {
                // Or Spiritual Guidance or Reality Mirror, offered here only
                // with an aim to play from the ash heap (rules-qa 122.215).
                Choice::Play { card, mode, .. } => {
                    hand.get(card as usize).is_some_and(|&(lib, _)| {
                        LIBRARY[lib as usize].labels.contains(&Label::Aim)
                            || cards::lookup(lib).is_some_and(|d| {
                                d.modes[mode as usize].effects.iter().any(|e| {
                                    matches!(
                                        e,
                                        Effect::PlayCombatFromAsh
                                            | Effect::PlayCombatFromOpposingAsh
                                    )
                                })
                            })
                    })
                }
                _ => false,
            })
            // An ability aiming the chosen strike (Mikael Birkholm).
            .chain(
                self.ability_options(seat, Window::CombatStrikeDeclaration)
                    .into_iter()
                    .filter(|o| match *o {
                        Choice::UseAbility {
                            source, ability, ..
                        } => source
                            .mode(&self.state, ability)
                            .requires
                            .contains(&cards::Requirement::NoAimYet),
                        _ => false,
                    }),
            )
            .collect()
    }

    /// The aim card found in the library (Mikael Birkholm), due as its
    /// seat's next play: its plays, none if its requirements are not met.
    pub(crate) fn library_play_due(&self) -> Option<(SeatId, Vec<Choice>)> {
        let c = self.combat.as_ref()?;
        let side = c.sides.iter().find(|s| s.library_aim.is_some())?;
        let hand = self.virtual_hand(side.seat);
        let options: Vec<Choice> = self
            .play_options(side.seat, &c.windows(), None)
            .into_iter()
            .filter(|o| {
                matches!(*o, Choice::Play { card, actor, .. }
                    if actor == Some(side.minion)
                        && hand.get(card as usize).map(|&(_, f)| f)
                            == Some(Some(crate::state::LIBRARY_PLAY)))
            })
            .collect();
        (!options.is_empty()).then_some((side.seat, options))
    }

    /// Blood of the Cobra [QUI] resolved: its side's plays of a non-ranged
    /// strike card from the hand requiring the Discipline, due at once.
    pub(crate) fn as_ranged_play_due(&self) -> Option<(SeatId, Vec<Choice>)> {
        let c = self.combat.as_ref()?;
        let Step::ChooseStrike(i) = c.step else {
            return None;
        };
        let side = &c.sides[i];
        let d = side.as_ranged_due?;
        let hand = self.virtual_hand(side.seat);
        let options: Vec<Choice> = self
            .play_options(side.seat, &c.windows(), None)
            .into_iter()
            .filter(|o| crate::plays::strike_as_ranged(&hand, o, side.minion, d))
            .collect();
        (!options.is_empty()).then_some((side.seat, options))
    }

    /// Winged Second: its side's strike chosen in the normal pair, the
    /// second chooses its own, its `Side` standing in for the side's
    /// (`CombatCtx::second_swap`); chosen, the side's own put back and the
    /// second's kept (`Side::second_strike`). Whether its choice is now
    /// due.
    fn second_turn(&mut self, i: usize) -> bool {
        let st = &self.state;
        let c = self.combat.as_mut().expect("combat context");
        if let Some((j, held, range)) = c.second_swap.take() {
            let second = std::mem::replace(&mut c.sides[j], *held);
            c.range = range;
            c.sides[j].second_strike = Some(Box::new(second));
            return false;
        }
        if c.pair != 0 || c.sides[i].second_strike.is_some() {
            return false;
        }
        let Some(w) = c.sides[i].second.filter(|&w| st.minions[w.index()].ready()) else {
            return false;
        };
        let seat = c.sides[i].seat;
        // Primal Instincts: the combatant's own choice ends here.
        let snap = StrikeSnap::of(c, i);
        if let Some(u) = c.strike_undo[i].as_mut() {
            u.post.get_or_insert(snap);
        }
        let held = std::mem::replace(&mut c.sides[i], Side::new(w, seat));
        let range = std::mem::replace(&mut c.range, Range::Close);
        c.second_swap = Some((i, Box::new(held), range));
        c.fresh_window(Step::ChooseStrike(i));
        true
    }

    /// Winged Second's strike, its side standing in for its combatant's
    /// (`CombatCtx::second_swap`): "may make a hand or melee weapon strike
    /// (with or without a strike card)": no strike, a hand strike, a
    /// melee weapon's it bears, or a strike card making one of those; no
    /// aim after it.
    fn second_strike_request(&self, i: usize) -> Option<DecisionRequest> {
        let c = self.combat.as_ref().expect("combat context");
        let side = &c.sides[i];
        if side.chosen {
            return None;
        }
        let st = &self.state;
        let hand_or_melee =
            |k: &StrikeKind| matches!(k, StrikeKind::Hand { .. } | StrikeKind::Melee { .. });
        let fits = |mode: &cards::ModeDef, target: cards::Target| {
            mode.effects.iter().any(|e| match e {
                Effect::Strike(k) => hand_or_melee(k) && target == cards::Target::None,
                Effect::WeaponStrikePlus(_) => {
                    matches!(target, cards::Target::Card(w) if st.melee_weapon(w))
                }
                _ => false,
            })
        };
        let mut options = vec![Choice::Pass, Choice::HandStrike];
        options.extend(
            self.play_options(side.seat, &c.windows(), None)
                .into_iter()
                .chain(self.ability_options(side.seat, Window::CombatStrikeDeclaration))
                .filter(|o| match *o {
                    Choice::Play {
                        card, mode, target, ..
                    } => cards::lookup(self.playable_card(side.seat, card))
                        .is_some_and(|d| fits(&d.modes[mode as usize], target)),
                    Choice::UseAbility {
                        source: cards::AbilitySource::Card(w),
                        ability,
                        target,
                        ..
                    } => {
                        st.cards[w.index()].host == Some(side.minion)
                            && st.melee_weapon(w)
                            && fits(cards::AbilitySource::Card(w).mode(st, ability), target)
                    }
                    _ => false,
                }),
        );
        Some(DecisionRequest::new(
            side.seat,
            WindowLabel::CombatStrike,
            options,
        ))
    }

    /// The strike choice among `options` (none without one), with the
    /// any-impulse abilities and side `retainers`'s retainer targets.
    fn strike_request(
        &self,
        seat: SeatId,
        mut options: Vec<Choice>,
        retainers: Option<usize>,
    ) -> Option<DecisionRequest> {
        if options.is_empty() {
            return None;
        }
        // Dam the Heart's River [QUI]: a toll it cannot pay leaves it no
        // strike but a strike card costing it (LSJ 20090703, rules-qa D3).
        let c = self.combat.as_ref().expect("combat context");
        if let Some(i) = c.side_of(seat) {
            let s = &c.sides[i];
            let blood = self.state.minions[s.minion.index()].blood;
            let printed = self.printed_strike_toll(i);
            if s.strike_toll + printed > blood {
                options.retain(|o| matches!(o, Choice::Pass | Choice::Play { .. }));
                if !options.contains(&Choice::Pass) {
                    options.insert(0, Choice::Pass);
                }
            } else if s.toll_for(None) + printed > blood {
                // Imprison: a strike but "combat ends" it cannot pay.
                options.retain(|o| {
                    matches!(
                        o,
                        Choice::Pass | Choice::Play { .. } | Choice::StrikeCombatEnds
                    )
                });
                if !options.contains(&Choice::Pass) {
                    options.insert(0, Choice::Pass);
                }
            }
        }
        options.extend(self.any_impulse_options(seat));
        if let Some(i) = retainers {
            options = self.with_retainer_targets(i, options);
        }
        // Earthshock: not against a minion with flight, its retainers still
        // aimed at (LSJ 20060509): read after the aims are added.
        let c = self.combat.as_ref().expect("combat context");
        if let Some(i) = c.side_of(seat) {
            if self.state.discipline_level(c.sides[1 - i].minion, "flight") > 0 {
                options.retain(|o| !self.strike_barred_against_flight(seat, o));
            }
        }
        Some(DecisionRequest::new(
            seat,
            WindowLabel::CombatStrike,
            options,
        ))
    }

    /// Spiritual Guidance or Reality Mirror resolving: its player and the
    /// plays of an ash heap combat card they can make now (rules-qa 67.4).
    pub(crate) fn ash_play_due(&self) -> Option<(SeatId, Vec<Choice>)> {
        let c = self.combat.as_ref()?;
        let seat = c.sides.iter().map(|s| s.seat).find(|s| {
            let seat = &self.state.seats[s.index()];
            seat.ash_combat_play || seat.mirror_play.0.is_some()
        })?;
        let hand = self.virtual_hand(seat);
        let options = self.ash_plays_fit(seat, &hand, self.play_options(seat, &c.windows(), None));
        (!options.is_empty()).then_some((seat, options))
    }

    /// Side `i` not hobbled (Target Leg), or holding a maneuver (or press)
    /// banked from a card requiring what it is left.
    fn hobble_spares(&self, c: &CombatCtx, i: usize, maneuver: bool) -> bool {
        self.state
            .hobbled(c.sides[i].minion)
            .is_none_or(|only| c.spared_bank(i, maneuver, only).is_some())
    }

    /// Hanna Redmonds' first-round maneuver or press, its "older vampire"
    /// read live (the counter only spends it).
    fn round_maneuver_or_press(&self, c: &CombatCtx, i: usize) -> u8 {
        let live = self.state.printed_mod(
            c.sides[i].minion,
            crate::cards::Stat::FirstRoundManeuverOrPress,
            crate::state::PrintedCtx {
                opponent: Some(c.sides[1 - i].minion),
                ..Default::default()
            },
        );
        c.sides[i].round_maneuver_or_press.min(live.max(0) as u8)
    }

    pub(crate) fn combat_request(&self) -> Option<DecisionRequest> {
        let c = self.combat.as_ref().expect("combat context");
        // Spiritual Guidance's play from the ash heap: its resolution, the
        // impulse not going around (owner, 2026-10-12: rules-qa 67.4).
        if let Some((seat, options)) = self
            .ash_play_due()
            .or_else(|| self.library_play_due())
            .or_else(|| self.as_ranged_play_due())
        {
            return Some(DecisionRequest::new(seat, c.label(), options));
        }
        if c.marking {
            return self.marking_request(c);
        }
        match c.step {
            Step::ChooseStrike(i) if c.second_swap.is_some() => self.second_strike_request(i),
            Step::ChooseStrike(i) => {
                let side = &c.sides[i];
                // The strike chosen: an aim on top of it, or pass (owner,
                // 2026-10-11: rules-qa 62.1).
                if side.chosen {
                    if side.strike.is_none() || side.aim > 0 || side.aim_declined || side.aim_played
                    {
                        return None;
                    }
                    let aims = self.aim_options(side.seat, &c.windows());
                    if aims.is_empty() {
                        return None;
                    }
                    let mut options = vec![Choice::Pass];
                    options.extend(aims);
                    return Some(DecisionRequest::new(
                        side.seat,
                        WindowLabel::CombatStrike,
                        options,
                    ));
                }
                // A committed strike: that card's strike only — none at all
                // if an effect now bars it (spec §4.3.1); AK-47's additional
                // strike only with the gun, or none.
                let committed = if c.pair == 0 {
                    side.committed
                } else {
                    side.additional_with
                };
                // Sword of Troile: at close range, each strike with it if it
                // can strike.
                let forced = committed
                    .is_none()
                    .then(|| {
                        (c.range == Range::Close)
                            .then(|| {
                                self.state
                                    .borne(side.minion)
                                    .find(|l| l.modifier == cards::Modifier::CloseStrikesWithThis)
                                    .map(|l| l.source)
                            })
                            .flatten()
                    })
                    .flatten();
                let (c_pair, committed_ability) = (c.pair, side.committed_ability);
                if let Some(w) = committed.or(forced) {
                    // Or that weapon's strike made through a card or an
                    // ability using it (Strike with Conviction at +1, as
                    // Target Vitals aims it: rules-qa 87.42).
                    let st = &self.state;
                    let through = |mode: &cards::ModeDef, t: cards::Target| {
                        t == cards::Target::Card(w)
                            && mode
                                .effects
                                .iter()
                                .any(|e| matches!(e, Effect::WeaponStrikePlus(_)))
                    };
                    let hand = &st.seats[side.seat.index()].hand;
                    let mut options: Vec<Choice> = self
                        .play_options(side.seat, &c.windows(), None)
                        .into_iter()
                        .chain(self.ability_options(side.seat, Window::CombatStrikeDeclaration))
                        .filter(|o| match *o {
                            Choice::UseAbility {
                                source: cards::AbilitySource::Card(c),
                                ability,
                                ..
                            } if c == w => {
                                c_pair > 0 || committed_ability.is_none_or(|a| a == ability)
                            }
                            Choice::UseAbility {
                                source,
                                ability,
                                target,
                                ..
                            } => through(source.mode(st, ability), target),
                            // Rapid Thought [CEL]: the committed side still
                            // chooses (advanced rules §4.3.1).
                            Choice::Play {
                                card, mode, target, ..
                            } => hand
                                .get(card as usize)
                                .and_then(|&h| cards::lookup(h))
                                .is_some_and(|d| {
                                    let m = &d.modes[mode as usize];
                                    through(m, target)
                                        || m.effects.contains(&Effect::OpponentChoosesStrikeFirst)
                                }),
                            _ => false,
                        })
                        .collect();
                    // Dam the Heart's River [QUI] after the commitment, and
                    // Lucian after a range set: it may still choose not to
                    // strike (LSJ 20071017).
                    if c.pair > 0
                        || side.tolled()
                        || side.committed_range_set && self.printed_strike_toll(i) > 0
                    {
                        options.insert(0, Choice::Pass);
                    }
                    if committed.is_some() || !options.is_empty() {
                        return self.strike_request(side.seat, options, Some(i));
                    }
                }
                // An additional strike only usable to burn a weapon
                // (Voracious Vermin [ANI]): none if no weapon is left.
                if c.pair > 0 && side.additional_only == Some(StrikeKind::BurnWeapon) {
                    let opposing = c.sides[1 - i].minion;
                    let mut options = Vec::new();
                    if !c.hand_only(i) {
                        options.extend(
                            self.state
                                .equipment_on(opposing)
                                .into_iter()
                                .filter(|&w| cards::is_weapon(self.state.cards[w.index()].card))
                                .map(|w| Choice::BurnWeaponStrike { weapon: w.0 }),
                        );
                    }
                    return self.strike_request(side.seat, options, None);
                }
                // The initial strike a card committed at the maneuver (Slam
                // [POT]), an additional strike only usable as one strike
                // (Wind Dance [THA]'s dodge): that strike, if it can be used.
                let only = if c.pair == 0 {
                    side.committed_card
                } else {
                    side.additional_only
                };
                if let Some(k) = only {
                    let evade = !self
                        .state
                        .strikes_only_dodge_or_ends(c.sides[i].minion, c.sides[1 - i].minion)
                        || matches!(k, StrikeKind::Dodge | StrikeKind::CombatEnds { .. });
                    let usable = (!c.hand_only(i) || matches!(k, StrikeKind::Hand { .. })) && evade;
                    let mut options: Vec<Choice> = usable
                        .then_some(Choice::CommittedStrike)
                        .into_iter()
                        .collect();
                    // Rapid Thought [CEL]: the committed side still
                    // chooses (advanced rules §4.3.1).
                    if c.pair == 0 {
                        let hand = &self.state.seats[side.seat.index()].hand;
                        options.extend(
                            self.play_options(side.seat, &c.windows(), None)
                                .into_iter()
                                .filter(|o| match *o {
                                    Choice::Play { card, mode, .. } => hand
                                        .get(card as usize)
                                        .and_then(|&h| cards::lookup(h))
                                        .is_some_and(|d| {
                                            d.modes[mode as usize]
                                                .effects
                                                .contains(&Effect::OpponentChoosesStrikeFirst)
                                        }),
                                    _ => false,
                                }),
                        );
                    }
                    if side.tolled() || !evade {
                        options.push(Choice::Pass);
                    }
                    return self.strike_request(side.seat, options, None);
                }
                let only_evade = self
                    .state
                    .strikes_only_dodge_or_ends(c.sides[i].minion, c.sides[1 - i].minion);
                let mut options = vec![if only_evade {
                    Choice::Pass
                } else {
                    Choice::HandStrike
                }];
                // Dam the Heart's River [QUI], Imprison, Lucian: it may
                // choose not to strike — a strike committed aside (LSJ
                // 20090528-2-2).
                let declines = self
                    .state
                    .bears(side.minion, cards::Modifier::BearerMayDeclineStrike);
                if !only_evade && (side.tolled() || self.printed_strike_toll(i) > 0 || declines) {
                    options.push(Choice::Pass);
                }
                // A granted "strike: combat ends" this round, unless combat
                // ends strikes or strikes other than hand strikes are
                // barred (Dog Pack, a grapple).
                if (side.combat_ends_round == Some(c.round) || side.combat_ends_any.is_some())
                    && side.no_combat_ends_round != Some(c.round)
                    && !side.no_combat_ends_combat
                    && !c.hand_only(i)
                    && !self
                        .state
                        .combat_ends_barred(c.sides[i].minion, c.sides[1 - i].minion)
                {
                    options.push(Choice::StrikeCombatEnds);
                }
                // A strike granted for the round (Hunger of Marduk).
                if let Some(k) = side.round_strike {
                    let evades = matches!(k, StrikeKind::Dodge | StrikeKind::CombatEnds { .. });
                    if (!c.hand_only(i) || matches!(k, StrikeKind::Hand { .. }))
                        && (!only_evade || evades)
                    {
                        options.push(Choice::RoundStrike { at: None });
                    }
                }
                options.extend(self.play_options(side.seat, &c.windows(), None));
                // Strikes a card in play gives its bearer (Treasured
                // Samadji's dodge).
                options.extend(self.ability_options(side.seat, Window::CombatStrikeDeclaration));
                // Valerius Maior's additional strike: only a strike card his
                // requirements take, or none.
                if let Some(like) = side.additional_like.filter(|_| c.pair > 0) {
                    let hand = self.virtual_hand(side.seat);
                    options.retain(|o| match *o {
                        Choice::Play { card, mode, .. } => {
                            hand.get(card as usize).is_some_and(|&(lib, _)| {
                                let ctx = crate::state::PrintedCtx {
                                    card: Some((lib, mode)),
                                    ..Default::default()
                                };
                                self.state.printed_mod(side.minion, like, ctx) > 0
                            })
                        }
                        _ => false,
                    });
                    options.insert(0, Choice::Pass);
                }
                self.strike_request(side.seat, options, Some(i))
            }
            Step::Allocate { side, n, by, .. } => {
                let d = c.sides[side].pending;
                let lo = n.saturating_sub(d.normal);
                let hi = n.min(d.aggravated);
                Some(DecisionRequest::new(
                    by,
                    WindowLabel::CombatPreventionAllocation,
                    (lo..=hi).map(Choice::SetX).collect(),
                ))
            }
            Step::AllocateSource {
                lo_a,
                hi_a,
                lo_n,
                hi_n,
                by,
                ..
            } => Some(DecisionRequest::new(
                by,
                WindowLabel::CombatPreventionAllocation,
                (lo_a + lo_n..=hi_a + hi_n).map(Choice::SetX).collect(),
            )),
            Step::Prevent(i) => {
                let side = &c.sides[i];
                if !side.preventing
                    || (side.pending.total() == 0 && !c.retainer_damage_on(&self.state, i))
                {
                    return None;
                }
                let mut options = vec![Choice::Pass];
                // The round's allowance covers this minion only, not its
                // retainers.
                let free = c.preventable(i);
                let free_normal = side.pending.normal - side.hardened.min(side.pending.normal);
                // Death of the Drum: only an allowance a Fortitude or
                // Visceratika card granted; a Fortitude-proof strike: none a
                // Fortitude card granted (rules-qa 122.3).
                let general = side.prevention_only_by.is_none();
                if (side.usable_round_prevent().is_some() || general && side.combat_prevents > 0)
                    && free > 0
                    || general
                        && (side.round_normal_prevents > 0 && free_normal > 0
                            || side.round_strike_prevents > 0 && side.strike_pending() > 0
                            || side.retainer_prevents > 0
                                && side.from_retainers > 0
                                && side.pending.normal > side.strike_damage.normal)
                {
                    options.push(Choice::UsePrevent);
                }
                // A minion out of the combat prevents in the others' step
                // (Randall).
                options.extend(
                    self.impulse_options(side.seat, &c.windows())
                        .into_iter()
                        .filter(|o| !self.out_of_combat_ability(o)),
                );
                Some(DecisionRequest::new(
                    side.seat,
                    WindowLabel::CombatPrevention,
                    options,
                ))
            }
            Step::DamageLanding(i) => {
                let side = &c.sides[i];
                if side.landing_offered {
                    return None;
                }
                let w = Window::CombatDamageLanding;
                let mut options = vec![Choice::Pass];
                options.extend(self.play_options(side.seat, &[w], None));
                options.extend(self.ability_options(side.seat, w));
                Some(DecisionRequest::new(
                    side.seat,
                    WindowLabel::CombatPrevention,
                    options,
                ))
            }
            Step::GoingToTorpor(i) => {
                let side = &c.sides[i];
                if side.torpor_offered {
                    return None;
                }
                // What this moment offers only, as it opened (an
                // any-impulse ability had the prevention window).
                let w = Window::CombatGoingToTorpor;
                let mut options = vec![Choice::Pass];
                options.extend(self.play_options(side.seat, &[w], None));
                options.extend(self.ability_options(side.seat, w));
                Some(DecisionRequest::new(
                    side.seat,
                    WindowLabel::CombatPrevention,
                    options,
                ))
            }
            // Prevention by minions out of the combat, any Methuselah's.
            Step::OthersPrevent => {
                let seat = c.window.current()?;
                let mut options = vec![Choice::Pass];
                options.extend(
                    self.play_options(seat, &c.windows(), None)
                        .into_iter()
                        .filter(|o| match *o {
                            Choice::Play { actor, .. } => {
                                actor.is_some_and(|m| c.side_of_minion(m).is_none())
                            }
                            _ => true,
                        }),
                );
                for &w in &c.windows() {
                    options.extend(
                        self.ability_options(seat, w)
                            .into_iter()
                            .filter(|o| self.out_of_combat_ability(o)),
                    );
                }
                Some(DecisionRequest::new(
                    seat,
                    WindowLabel::CombatPrevention,
                    options,
                ))
            }
            // Only the cards timed by the announced strike (Rötschreck): no
            // impulse of its own for anything else.
            Step::BetweenStrikes => {
                let seat = c.window.current()?;
                let mut options = vec![Choice::Pass];
                options.extend(self.play_options(seat, &c.windows(), None));
                Some(DecisionRequest::new(seat, c.label(), options))
            }
            _ => {
                let seat = c.window.current()?;
                let mut options = vec![Choice::Pass];
                let mut mandatory = false;
                // A combatant's own options; any Methuselah's cards and
                // abilities after.
                match (c.step, c.side_of(seat)) {
                    (Step::DetermineRange, Some(i))
                        if (c.sides[i].maneuvers > 0
                            || c.sides[i].combat_maneuvers > 0
                            || c.sides[i].maneuver_or_press > 0
                            || self.round_maneuver_or_press(c, i) > 0
                            || round_maneuver(&self.state, c, i) > 0
                            || (c.sides[i].close_maneuvers > 0 && c.range == Range::Long)
                            || (c.sides[i].long_maneuvers > 0 && c.range == Range::Close)
                            || (c.sides[i].close_maneuver_blood > 0
                                && c.range == Range::Long
                                && self.state.minions[c.sides[i].minion.index()].blood
                                    >= c.sides[i].close_maneuver_blood)
                            || (c.sides[i].maneuver_blood > 0
                                && self.state.minions[c.sides[i].minion.index()].blood
                                    >= c.sides[i].maneuver_blood))
                            && c.last_maneuver != Some(i)
                            && c.may_maneuver(&self.state, i)
                            && self.hobble_spares(c, i, true) =>
                    {
                        options.push(Choice::UseManeuver);
                    }
                    // Show of Force: the strength, before range is
                    // determined in the first round.
                    // Monomancy: its target may end the combat then.
                    (Step::BeforeRange, Some(i))
                        if c.round == 1
                            && (c.sides[i].strength_option > 0
                                || c.sides[i].end_option.is_some()) =>
                    {
                        if c.sides[i].strength_option > 0 {
                            options.push(Choice::GainStrength);
                        }
                        if c.sides[i].end_option.is_some() {
                            options.push(Choice::EndCombat);
                        }
                    }
                    (Step::Press, Some(i))
                        if c.last_press != Some(i)
                            && c.may_press(i)
                            && self.hobble_spares(c, i, false)
                            && !c.end_press_barred(&self.state, i)
                            && (c.sides[i].presses > 0
                                || c.sides[i].combat_presses > 0
                                || c.sides[i].maneuver_or_press > 0
                                || self.round_maneuver_or_press(c, i) > 0
                                || ((c.sides[i].continue_presses > 0
                                    || c.sides[i].combat_continue_presses > 0
                                    || c.sides[i].mandatory_press > 0
                                    || c.first_round_press(i) > 0)
                                    && !c.press_continue)
                                || (c.sides[i].continue_press_blood > 0
                                    && !c.press_continue
                                    && self.state.minions[c.sides[i].minion.index()].blood
                                        >= c.sides[i].continue_press_blood)
                                || (c.sides[i].end_presses > 0 && c.press_continue)) =>
                    {
                        options.push(Choice::UsePress);
                        // Mandatory only while it can be used: to continue,
                        // with both combatants ready (rules-qa 14.1).
                        mandatory = (c.sides[i].mandatory_press > 0 || c.first_round_press(i) > 0)
                            && !c.press_continue
                            && c.both_ready(&self.state);
                    }
                    _ => {}
                }
                // Loving Agony [VAL]: until the combat ends, after the
                // end-of-round effects too (ANK 20180618).
                if let Some(i) = c.side_of(seat) {
                    let (m, n) = (c.sides[i].minion, c.sides[i].unlock_blood);
                    let v = &self.state.minions[m.index()];
                    if n > 0 && v.locked && v.ready() && v.blood >= n {
                        options.push(Choice::UnlockForBlood { minion: m });
                    }
                }
                options.extend(self.impulse_options(seat, &c.windows()));
                if mandatory {
                    // Used before its controller passes (spec §1.1.2): a
                    // press card played to continue first leaves it unused,
                    // and it waits for a later round (rules-qa 14.1).
                    options.retain(|o| *o != Choice::Pass);
                }
                Some(DecisionRequest::new(seat, c.label(), options))
            }
        }
    }

    pub(crate) fn combat_apply(&mut self, choice: &Choice) {
        self.flow = Flow::Combat;
        if let (
            Some((seat, _)),
            Choice::Play {
                card,
                mode,
                actor,
                target,
            },
        ) = (
            self.ash_play_due()
                .or_else(|| self.library_play_due())
                .or_else(|| self.as_ranged_play_due()),
            choice,
        ) {
            self.announce_play(seat, *card, *mode, *actor, *target, Flow::Combat);
            return;
        }
        let c = self.combat.as_mut().expect("combat context");
        if c.marking {
            let seat = c.window.current().expect("impulse holder");
            match *choice {
                Choice::Pass => c.window.pass(),
                Choice::Play {
                    card,
                    mode,
                    actor,
                    target,
                } => {
                    c.window.play();
                    self.announce_play(seat, card, mode, actor, target, Flow::Combat);
                }
                Choice::UseAbility {
                    source,
                    ability,
                    actor,
                    target,
                } => {
                    c.window.play();
                    self.use_ability(seat, source, ability, actor, target, Flow::Combat);
                }
                ref other => unreachable!("illegal choice {other:?} in Tracker's Mark's window"),
            }
            return;
        }
        // A maneuver's or a press's blood, paid after the borrow ends.
        let mut maneuver_paid = None;
        // Loving Agony [VAL]: the blood burned, the vampire unlocked.
        let mut unlocked_for = None;
        // A committed weapon strike, made after the borrow ends.
        let mut weapon_due = None;
        // Monomancy: the combat ended, the card put on its taker.
        let mut ended_taking: Option<Held> = None;
        // The seat playing a card through the as-played stack or using an
        // ability (announced or used after the borrow ends).
        let acting = match (c.step, choice) {
            (Step::ChooseStrike(i), Choice::StrikeCombatEnds) => {
                // Internal Recursion [pre]: the opposing minion read as the
                // strike is chosen.
                let o = c.sides[1 - i].minion;
                let unlock = c.sides[i].combat_ends_any == Some(true)
                    && (self.state.minions[o.index()].is_ally()
                        || self.state.younger_than(o, c.sides[i].minion));
                c.sides[i].set_strike(Some(StrikeKind::CombatEnds { unlock }));
                c.sides[i].chosen = true;
                c.sides[i].toll_due = true;
                None
            }
            (Step::ChooseStrike(i), Choice::HandStrike) => {
                c.sides[i].set_strike(Some(StrikeKind::Hand { bonus: 0 }));
                c.sides[i].chosen = true;
                c.sides[i].toll_due = true;
                None
            }
            // The round's committed initial strike (Slam), or the only
            // strike an additional one allows (Wind Dance [THA]).
            (Step::ChooseStrike(i), Choice::CommittedStrike) => {
                let k = if c.pair == 0 {
                    c.sides[i].committed_card.take()
                } else {
                    c.sides[i].additional_only.take()
                };
                // A committed weapon strike (Lam Into [for]): from that
                // weapon, still on this minion — gone, no strike.
                match c.sides[i].committed_weapon.take().filter(|_| c.pair == 0) {
                    Some((w, n)) => {
                        let m = c.sides[i].minion;
                        let card = &self.state.cards[w.index()];
                        if card.present() && card.host == Some(m) {
                            weapon_due = Some((m, w, n));
                        } else {
                            c.sides[i].set_strike(None);
                            c.sides[i].chosen = true;
                        }
                    }
                    None => {
                        c.sides[i].set_strike(k);
                        c.sides[i].chosen = true;
                        // An additional strike is granted, not a card's: it
                        // pays Dam's toll (LSJ 20090529).
                        c.sides[i].toll_due = c.pair > 0;
                    }
                }
                None
            }
            (Step::ChooseStrike(i), Choice::BurnWeaponStrike { weapon }) => {
                c.sides[i].set_strike(Some(StrikeKind::BurnWeapon));
                c.sides[i].strike_weapon = Some(CardId(*weapon));
                c.sides[i].additional_only = None;
                c.sides[i].chosen = true;
                c.sides[i].toll_due = true;
                None
            }
            (Step::ChooseStrike(i), Choice::RoundStrike { at }) => {
                let k = c.sides[i].round_strike;
                if std::mem::take(&mut c.sides[i].round_strike_once) {
                    c.sides[i].round_strike = None;
                }
                if c.sides[i].combat_strike.is_none() && k == c.sides[i].combat_strike_once {
                    c.sides[i].combat_strike_once = None;
                }
                c.sides[i].set_strike(k);
                c.sides[i].strike_at = *at;
                c.sides[i].chosen = true;
                c.sides[i].toll_due = true;
                None
            }
            // No aim on the chosen strike.
            (Step::ChooseStrike(i), Choice::Pass) if c.sides[i].chosen => {
                c.sides[i].aim_declined = true;
                None
            }
            // An optional additional strike declined.
            (Step::ChooseStrike(i), Choice::Pass) => {
                c.sides[i].set_strike(None);
                c.sides[i].additional_only = None;
                c.sides[i].additional_with = None;
                c.sides[i].additional_like = None;
                c.sides[i].chosen = true;
                None
            }
            (Step::ChooseStrike(i), Choice::Play { .. }) => Some(c.sides[i].seat),
            (Step::Prevent(i), Choice::Pass) => {
                c.sides[i].preventing = false;
                None
            }
            (Step::GoingToTorpor(i), Choice::Pass) => {
                c.sides[i].torpor_offered = true;
                None
            }
            (Step::DamageLanding(i), Choice::Pass) => {
                c.sides[i].landing_offered = true;
                None
            }
            (Step::DamageLanding(i), Choice::Play { .. }) => {
                c.sides[i].landing_offered = true;
                Some(c.sides[i].seat)
            }
            (Step::GoingToTorpor(i), Choice::Play { .. }) => {
                c.sides[i].torpor_offered = true;
                Some(c.sides[i].seat)
            }
            // The narrowest allowance first: a retainer's damage only (Eyes
            // of Blades [aus][cel]), non-aggravated only (Mythic Form).
            (Step::Prevent(i), Choice::UsePrevent)
                if c.sides[i].prevention_only_by.is_none()
                    && c.sides[i].retainer_prevents > 0
                    && c.sides[i].from_retainers > 0
                    && c.sides[i].pending.normal > c.sides[i].strike_damage.normal =>
            {
                let s = &mut c.sides[i];
                s.retainer_prevents -= 1;
                s.from_retainers -= 1;
                s.pending.normal -= 1;
                s.pending.gun = s.pending.gun.min(s.pending.normal);
                None
            }
            (Step::Prevent(i), Choice::UsePrevent)
                if c.sides[i].prevention_only_by.is_none()
                    && c.sides[i].round_normal_prevents > 0
                    && c.sides[i].pending.normal > c.sides[i].hardened =>
            {
                c.sides[i].round_normal_prevents -= 1;
                let shelved = c.shelve_hardened();
                let before = c.sides[i].pending;
                c.sides[i].pending.prevent(1, false);
                let by = c.sides[i].seat;
                c.settle_source(i, before, false, by, Some(i));
                c.unshelve_hardened(shelved);
                None
            }
            // Strike damage only (Armor of Caine's Fury [val]).
            (Step::Prevent(i), Choice::UsePrevent)
                if c.sides[i].prevention_only_by.is_none()
                    && c.sides[i].round_strike_prevents > 0
                    && c.sides[i].strike_pending() > 0 =>
            {
                c.sides[i].round_strike_prevents -= 1;
                let shelved = c.shelve_hardened();
                c.sides[i].prevent_strike(1, true);
                c.unshelve_hardened(shelved);
                None
            }
            (Step::Prevent(i), Choice::UsePrevent) => {
                let s = &mut c.sides[i];
                match s.usable_round_prevent() {
                    Some(k) => {
                        s.round_prevents -= 1;
                        if let Some(k) = k {
                            s.round_prevents_from.remove(k);
                        }
                    }
                    None => s.combat_prevents -= 1,
                }
                let shelved = c.shelve_hardened();
                c.prevent(i, 1);
                c.unshelve_hardened(shelved);
                None
            }
            (
                Step::Allocate {
                    side,
                    n,
                    by,
                    back,
                    with,
                },
                Choice::SetX(k),
            ) => {
                let before = c.sides[side].pending;
                let d = &mut c.sides[side].pending;
                d.aggravated -= k;
                d.normal -= n - k;
                d.gun = d.gun.min(d.normal);
                d.gun_aggravated = d.gun_aggravated.min(d.aggravated);
                c.step = match back {
                    Some(b) => Step::Prevent(b),
                    None => Step::OthersPrevent,
                };
                c.sides[side].preventing_with = with;
                c.settle_source(side, before, false, by, back);
                c.sides[side].preventing_with = None;
                None
            }
            (
                Step::AllocateSource {
                    side,
                    lo_a,
                    hi_a,
                    hi_n,
                    back,
                    with,
                    ..
                },
                Choice::SetX(k),
            ) => {
                let a = k.saturating_sub(hi_n).max(lo_a).min(hi_a);
                c.sides[side].preventing_with = with;
                c.sides[side].strike_prevented(a, k - a);
                c.sides[side].preventing_with = None;
                c.step = match back {
                    Some(b) => Step::Prevent(b),
                    None => Step::OthersPrevent,
                };
                None
            }
            (Step::Prevent(i), Choice::Play { .. }) => Some(c.sides[i].seat),
            // An ability is not a card play: no as-played window.
            (
                Step::Prevent(i)
                | Step::ChooseStrike(i)
                | Step::GoingToTorpor(i)
                | Step::DamageLanding(i),
                Choice::UseAbility { .. },
            ) => Some(c.sides[i].seat),
            (_, Choice::UseAbility { .. }) => {
                let seat = c.window.current().expect("impulse holder");
                c.window.play();
                Some(seat)
            }
            (_, Choice::Pass) => {
                c.window.pass();
                None
            }
            (Step::DetermineRange, Choice::UseManeuver) => {
                let i = c
                    .side_of(c.window.current().expect("impulse"))
                    .expect("side");
                // One only usable to close first, then this round's banked
                // maneuver, then the combat-long one.
                let only = self.state.hobbled(c.sides[i].minion);
                if let Some(only) = only {
                    let b = c.spared_bank(i, true, only).expect("offered hobbled");
                    c.sides[i].spend(b, Some(only));
                } else if c.range == Range::Long && c.sides[i].close_maneuvers > 0 {
                    c.sides[i].spend(Bank::CloseManeuvers, None);
                } else if c.range == Range::Close && c.sides[i].long_maneuvers > 0 {
                    c.sides[i].spend(Bank::LongManeuvers, None);
                } else if c.sides[i].maneuvers == 0
                    && c.sides[i].combat_maneuvers == 0
                    && c.range == Range::Long
                    && c.sides[i].close_maneuver_blood > 0
                {
                    // Dance with the Devil: the blood paid as it is used.
                    let n = std::mem::take(&mut c.sides[i].close_maneuver_blood);
                    maneuver_paid = Some((c.sides[i].minion, n));
                } else if c.sides[i].maneuvers > 0 {
                    c.sides[i].spend(Bank::Maneuvers, None);
                } else if c.sides[i].combat_maneuvers > 0 {
                    c.sides[i].spend(Bank::CombatManeuvers, None);
                } else if round_maneuver(&self.state, c, i) > 0 {
                    c.sides[i].round_maneuver -= 1;
                } else if c.sides[i].round_maneuver_or_press > 0 {
                    c.sides[i].round_maneuver_or_press -= 1;
                } else if c.sides[i].maneuver_or_press > 0 {
                    c.sides[i].spend(Bank::ManeuverOrPress, None);
                } else {
                    // Quick Meld [PRO]: its blood as it is used.
                    let n = std::mem::take(&mut c.sides[i].maneuver_blood);
                    maneuver_paid = Some((c.sides[i].minion, n));
                }
                c.window.play();
                c.maneuver(i);
                None
            }
            (Step::Press, Choice::UsePress) => {
                let i = c
                    .side_of(c.window.current().expect("impulse"))
                    .expect("side");
                // A press only usable to continue goes first when
                // continuing, the mandatory one before the optional.
                let only = self.state.hobbled(c.sides[i].minion);
                if let Some(only) = only {
                    let b = c.spared_bank(i, false, only).expect("offered hobbled");
                    c.sides[i].spend(b, Some(only));
                } else if !c.press_continue && c.first_round_press(i) > 0 {
                    c.sides[i].first_round_press -= 1;
                } else if !c.press_continue && c.sides[i].mandatory_press > 0 {
                    c.sides[i].mandatory_press -= 1;
                } else if !c.press_continue && c.sides[i].continue_presses > 0 {
                    c.sides[i].spend(Bank::ContinuePresses, None);
                } else if !c.press_continue && c.sides[i].combat_continue_presses > 0 {
                    c.sides[i].spend(Bank::CombatContinuePresses, None);
                } else if c.press_continue && c.sides[i].end_presses > 0 {
                    c.sides[i].spend(Bank::EndPresses, None);
                } else if c.sides[i].presses > 0 {
                    c.sides[i].spend(Bank::Presses, None);
                } else if c.sides[i].combat_presses > 0 {
                    c.sides[i].spend(Bank::CombatPresses, None);
                } else if c.sides[i].round_maneuver_or_press > 0 {
                    c.sides[i].round_maneuver_or_press -= 1;
                } else if c.sides[i].maneuver_or_press > 0 {
                    c.sides[i].spend(Bank::ManeuverOrPress, None);
                } else {
                    // Lead Fist [vis]: its blood as it is used.
                    let n = std::mem::take(&mut c.sides[i].continue_press_blood);
                    maneuver_paid = Some((c.sides[i].minion, n));
                }
                c.window.play();
                c.press(i);
                None
            }
            (_, Choice::UnlockForBlood { minion }) => {
                let i = c.side_of_minion(*minion).expect("a combatant");
                let n = std::mem::take(&mut c.sides[i].unlock_blood);
                c.window.play();
                unlocked_for = Some((*minion, n));
                None
            }
            (Step::BeforeRange, Choice::EndCombat) => {
                let i = c
                    .side_of(c.window.current().expect("impulse"))
                    .expect("side");
                ended_taking = c.sides[i].end_option.take();
                c.window.play();
                None
            }
            (Step::BeforeRange, Choice::GainStrength) => {
                let i = c
                    .side_of(c.window.current().expect("impulse"))
                    .expect("side");
                let n = std::mem::take(&mut c.sides[i].strength_option);
                c.sides[i].strength_mods += n;
                c.window.play();
                None
            }
            (_, Choice::Play { .. }) => {
                let seat = c.window.current().expect("impulse holder");
                c.window.play();
                Some(seat)
            }
            (step, other) => unreachable!("illegal combat choice {other:?} at {step:?}"),
        };
        if let Some((m, n)) = maneuver_paid {
            let paid = Cause::Cost(Source::Minion(m));
            self.caused(paid, |e| e.state.lose_blood(m, n));
        }
        self.offer_maneuver_cancel();
        if let Some((m, n)) = unlocked_for {
            self.caused(Cause::Effect(Source::Minion(m)), |e| {
                e.state.burn_blood(m, n)
            });
            self.unlock_minion(m);
        }
        if let Some((m, w, n)) = weapon_due {
            self.weapon_strike_plus(m, w, n, true);
        }
        // Put on as it ends combat (RTR 20020501: by Monomancy only).
        if let Some(h) = ended_taking {
            let placed = self.place_now(
                crate::state::CardInPlay::entering(h.card, *h.copy, h.seat, Some(h.minion), h.mode),
                ModeLayers::Push,
                true,
            );
            if let (Some(_), Some(a)) = (placed, self.action.as_mut()) {
                a.card_entered_play = true;
            }
            self.end_combat_now();
        }
        if let (
            Some(seat),
            Choice::Play {
                card,
                mode,
                actor,
                target,
            },
        ) = (acting, choice)
        {
            self.announce_play(seat, *card, *mode, *actor, *target, Flow::Combat);
        }
        if let (
            Some(seat),
            Choice::UseAbility {
                source,
                ability,
                actor,
                target,
            },
        ) = (acting, choice)
        {
            self.use_ability(seat, *source, *ability, *actor, *target, Flow::Combat);
        }
    }

    /// The press step opens: each Trap and Conquer the Beast burns a counter
    /// for its press — Trap's to continue, no combatant's, first (ANK
    /// 20200525-1); Conquer's its vampire's, mandatory at [ani].
    fn trap_presses(&mut self) {
        let both = self
            .combat
            .as_ref()
            .expect("combat")
            .both_ready(&self.state);
        let c = self.combat.as_mut().expect("combat");
        if std::mem::take(&mut c.round_press) && both && !c.press_continue {
            c.press_continue = true;
        }
        let traps = self.combat.as_ref().expect("combat").traps.clone();
        for (id, owner) in traps {
            let card = &mut self.state.cards[id.index()];
            if !card.present() || card.counters == 0 {
                continue;
            }
            card.counters -= 1;
            let c = self.combat.as_mut().expect("combat");
            match owner {
                None if both && !c.press_continue => c.press_continue = true,
                None => {}
                Some((i, false)) => c.sides[i].mandatory_press += 1,
                Some((i, true)) => c.sides[i].continue_presses += 1,
            }
        }
    }

    /// Backstep, Haymaker: their optional presses, settled by the round's
    /// strike damage as the press step opens (TOM 19960521: this round's).
    fn damage_presses(&mut self) {
        let c = self.combat.as_mut().expect("combat");
        for i in 0..2 {
            for p in std::mem::take(&mut c.sides[i].damage_presses) {
                let to = match p {
                    cards::DamagePress::OpposingIfHit => {
                        (c.sides[1 - i].inflicted_round > 0).then_some(1 - i)
                    }
                    cards::DamagePress::MoreDamage => {
                        let (a, b) = (c.sides[1].struck_round, c.sides[0].struck_round);
                        (a != b).then_some(if a > b { 0 } else { 1 })
                    }
                };
                if let Some(k) = to {
                    c.sides[k].presses += 1;
                }
            }
        }
    }

    /// A vampire's or a card's ability used on the combat with the others'
    /// prevention (`Actor::HostOutOfCombat`, `Actor::HostAnyCombat`).
    fn out_of_combat_ability(&self, o: &Choice) -> bool {
        use crate::cards::Actor;
        matches!(*o, Choice::UseAbility { source: s, ability, .. }
        if matches!(
            s.mode(&self.state, ability).actor,
            Actor::HostOutOfCombat | Actor::HostAnyCombat
        ))
    }

    /// Vampiric Disease: at close range, a vampire combatant with a disease
    /// counter gives one to the other vampire as strikes are about to be
    /// chosen — whatever strike follows (ANK 20210422; LSJ 20040830).
    fn disease_spreads(&mut self) {
        let c = self.combat.as_ref().expect("combat context");
        if c.range != Range::Close {
            return;
        }
        let pair = [c.sides[0].minion, c.sides[1].minion];
        let st = &mut self.state;
        if pair.iter().all(|&m| st.minions[m.index()].is_vampire())
            && pair.iter().any(|&m| st.minions[m.index()].disease)
        {
            for m in pair {
                st.minions[m.index()].disease = true;
            }
        }
    }

    /// The current step is done (window closed, strike chosen, prevention
    /// passed): move to the next one.
    pub(crate) fn combat_advance(&mut self) {
        self.flow = Flow::Combat;
        let c = self.combat.as_mut().expect("combat context");
        // Tracker's Mark's window closed: the step's own opens.
        if std::mem::take(&mut c.marking) {
            c.window = OrderedWindow::new(c.order());
            for s in &mut c.sides {
                s.just_lost = 0;
            }
            return;
        }
        let step = c.step;
        // Nar-Sheptha gone since: the usual order before the next step
        // (owner, 2026-10-29: "swap back at the burn").
        if matches!(
            step,
            Step::BeforeRange
                | Step::DetermineRange
                | Step::BeforeStrikes
                | Step::AdditionalStrikes
                | Step::Press
                | Step::EndOfRound
        ) {
            self.reorder_combat();
        }
        let c = self.combat.as_mut().expect("combat context");
        match step {
            Step::BeforeRange => {
                if self.offer_free_fight(false) {
                    return;
                }
                if self.stage_pre_range_damage() {
                    return;
                }
                if self.weather_damage() {
                    return;
                }
                let c = self.combat.as_mut().expect("combat context");
                if c.round_over {
                    c.fresh_window(Step::EndOfRound);
                } else if c.range_set {
                    self.disease_spreads();
                    let c = self.combat.as_mut().expect("combat context");
                    c.fresh_window(Step::BeforeStrikes);
                } else {
                    c.fresh_window(Step::DetermineRange);
                }
            }
            Step::DetermineRange => {
                self.disease_spreads();
                let c = self.combat.as_mut().expect("combat context");
                c.fresh_window(Step::BeforeStrikes);
            }
            Step::BeforeStrikes => c.begin_pair(&self.state),
            Step::ChooseStrike(i) if i == c.first_chooser() => {
                if self.second_turn(i) {
                    return;
                }
                let c = self.combat.as_mut().expect("combat context");
                c.fresh_window(Step::BetweenStrikes);
            }
            Step::BetweenStrikes => {
                let second = 1 - c.first_chooser();
                c.fresh_window(Step::ChooseStrike(second))
            }
            Step::ChooseStrike(i) => {
                if self.second_turn(i) || self.pay_strike_tolls() {
                    return;
                }
                let c = self.combat.as_mut().expect("combat context");
                c.fresh_window(Step::BeforeResolution);
            }
            Step::BeforeResolution => {
                if self.ask_drain_order() || self.ask_retainer_weapon_burn() {
                    return;
                }
                self.resolve_strikes_noted();
                // Duma Rafiki: the weapon burned with the strikes resolved.
                if let Some(c) = self.combat.as_mut() {
                    let burns: Vec<CardId> = c.retainer_picks.iter().filter_map(|p| p.1).collect();
                    for w in burns {
                        if self.state.cards[w.index()].present() {
                            self.burn_card_in_play(w);
                        }
                    }
                }
                if let Some(c) = self.combat.as_mut() {
                    c.drain_first = None;
                }
                // Stunt Cycle: the prevention its strike carries, used up
                // in this resolution (RTR 20041202, ANK 20200318).
                let c = self.combat.as_mut().expect("combat context");
                for s in &mut c.sides {
                    let n = std::mem::take(&mut s.strike_shield);
                    if n > 0 {
                        s.prevent_strike(n, true);
                    }
                }
                self.after_prevention_or_next();
            }
            Step::Prevent(i) => {
                c.sides[i].preventing = false;
                self.after_prevention_or_next();
            }
            Step::Allocate { .. } | Step::AllocateSource { .. } => {
                unreachable!("allocation always offers a choice")
            }
            Step::OthersPrevent => self.after_prevention_or_next(),
            Step::GoingToTorpor(i) => {
                c.sides[i].torpor_offered = true;
                self.after_prevention_or_next();
            }
            Step::DamageLanding(i) => {
                c.sides[i].landing_offered = true;
                self.after_prevention_or_next();
            }
            Step::AdditionalStrikes => {
                if c.sides
                    .iter()
                    .any(|s| s.additional > 0 && !s.no_additional(&self.state))
                {
                    c.begin_pair(&self.state);
                } else {
                    // Drawing Out the Beast [ANI]: its damage as the press
                    // step begins (environmental, RTR 19970630; none in a
                    // round the combat ended early, LSJ 20010312), as
                    // Expiate's burn.
                    self.expiate_burns();
                    self.press_step_burns();
                    if self.press_step_damage() {
                        return;
                    }
                    let c = self.combat.as_mut().expect("combat context");
                    if c.round_over {
                        c.fresh_window(Step::EndOfRound);
                    } else {
                        c.fresh_window(Step::Press);
                        self.trap_presses();
                        self.damage_presses();
                        self.press_step_draws();
                    }
                }
            }
            // The end of round follows the press step whether a press
            // continues the combat or not (rules-qa 61.1).
            Step::Press => c.fresh_window(Step::EndOfRound),
            // No new round once a combatant left the ready region (Disarm
            // after Telepathic Tracking): the combat ends.
            Step::EndOfRound => {
                // Baal's Bloody Talons: burned as the round ends, unless
                // out of play by then (LSJ 20100211-2).
                for w in std::mem::take(&mut c.burn_at_round_end) {
                    if self.state.cards[w.index()].present() {
                        self.burn_card_in_play(w);
                    }
                }
                let c = self.combat.as_mut().expect("combat context");
                // Chave de Braço: as the round ends, its damage counted.
                let close = c.range == Range::Close;
                let puts: Vec<(Held, MinionId)> = (0..2)
                    .filter_map(|i| {
                        let h = c.sides[i].round_end_put.take()?;
                        (close && c.inflicted_more(i)).then_some((h, c.sides[1 - i].minion))
                    })
                    .collect();
                for (h, on) in puts {
                    if self.may_put_held(Held { minion: on, ..h }) {
                        self.place_held(h, on);
                    }
                }
                let c = self.combat.as_mut().expect("combat context");
                // Masochism [FOR]: after the presses, a round ended early
                // too (RTR 20030519), its host present still.
                let damaged: Vec<MinionId> = c
                    .sides
                    .iter()
                    .filter(|s| s.damaged_round)
                    .map(|s| s.minion)
                    .collect();
                for m in damaged {
                    let ids: Vec<CardId> = self
                        .state
                        .in_play_layers()
                        .filter(|l| {
                            l.modifier == cards::Modifier::CounterAtRoundEndIfDamaged
                                && self.state.cards[l.source.index()].host == Some(m)
                        })
                        .map(|l| l.source)
                        .collect();
                    for id in ids {
                        self.state.cards[id.index()].counters += 1;
                    }
                }
                self.state.trim_damage_counters();
                let c = self.combat.as_mut().expect("combat context");
                // Ossian: a life for each blood the opposing vampire lost to
                // damage this round.
                let mut gains = Vec::new();
                for i in 0..2 {
                    let foe = c.sides[1 - i].minion;
                    let n = c.sides[1 - i].lost_to_damage;
                    let m = c.sides[i].minion;
                    if n > 0
                        && self.state.minions[foe.index()].is_vampire()
                        && self.state.minions[m.index()].present()
                        && self
                            .state
                            .borne(m)
                            .any(|l| l.modifier == cards::Modifier::LifePerFoeBloodLost)
                    {
                        gains.push((m, n));
                    }
                }
                for (m, n) in gains {
                    let own = Cause::Effect(Source::Minion(m));
                    self.caused(own, |e| e.state.gain_blood(m, n));
                }
                let c = self.combat.as_mut().expect("combat context");
                if c.sides.iter().any(|s| s.persisting) {
                    c.quiet_rounds = if c.card_played_round {
                        0
                    } else {
                        c.quiet_rounds + 1
                    };
                }
                if (c.continued || c.press_continue)
                    && c.both_ready(&self.state)
                    && c.quiet_limit.is_none_or(|k| c.quiet_rounds < k)
                {
                    self.new_round();
                } else {
                    self.end_combat();
                }
            }
        }
    }

    /// The pre-range damage the combatants inflicted (Outside the Hourglass
    /// [TEM]), all of it prevented and mended together as the before-range
    /// effects are done (ANK 20170930): staged for prevention. True when
    /// staged.
    fn stage_pre_range_damage(&mut self) -> bool {
        let c = self.combat.as_mut().expect("combat context");
        // A torpor postponed past a new combat lands as it begins (LSJ
        // 20030214): its window opens with the pre-range damage.
        if c.sides.iter().all(|s| {
            s.pre_range == 0
                && s.pre_range_unpreventable == 0
                && s.pre_range_environmental == 0
                && !s.sent_to_torpor
        }) {
            return false;
        }
        let mut backfired = Vec::new();
        for i in 0..2 {
            let n = std::mem::take(&mut c.sides[i].pre_range);
            // The range set long before it (Neutral Guard, Sniper Rifle),
            // or long by default (Fear of the Void Below [dai]): the
            // Flamethrower too (LSJ 20100709).
            if n > 0 && (c.range_set || c.long_by_default) && c.range == Range::Long {
                backfired.extend(backfire(&self.state, c, i));
            }
            let (to, from) = (c.sides[i].minion, c.sides[1 - i].minion);
            let n = n.saturating_sub(self.state.damage_reduction(to, from));
            if n > 0 {
                c.sides[i].pending.normal += n;
            }
            c.sides[i].pending.normal += std::mem::take(&mut c.sides[i].pre_range_environmental);
            // A backfire too, its hit ignored or not (LSJ 20040802).
            c.sides[i].preventing |= c.sides[i].pending.total() > 0;
        }
        c.others_prevented = false;
        c.pre_range_damage = true;
        // Weather Control's damage this round joins it (rules-qa 78.32).
        let n = weather_amount(c);
        if n > 0 && c.weather_round != c.round {
            c.weather_round = c.round;
            c.weather_staged = n;
        }
        // Dawn Operation, Domain of Evernight [tem]: aggravated (ANK
        // 20220114).
        self.aggravate_vampires();
        for w in backfired {
            self.burn_card_in_play(w);
        }
        self.after_prevention_or_next();
        true
    }

    /// After strike resolution: the acting side prevents first, then the
    /// opponent; then all damage applies at once (spec §4.5.4).
    fn after_prevention_or_next(&mut self) {
        {
            let c = self.combat.as_mut().expect("combat context");
            for i in 0..2 {
                if c.sides[i].preventing
                    && (c.sides[i].pending.total() > 0 || c.retainer_damage_on(&self.state, i))
                {
                    c.step = Step::Prevent(i);
                    return;
                }
            }
            // Then the others' prevention, all Methuselahs in turn from the
            // acting one (Martyr's Resilience).
            let pending = c.sides.iter().any(|s| s.pending.total() > 0)
                || c.retainer_pending.iter().any(|&(_, n)| n > 0);
            if pending && !c.others_prevented {
                c.others_prevented = true;
                c.step = Step::OthersPrevent;
                c.window = OrderedWindow::new(c.ring.clone());
                return;
            }
        }
        if self.stage_reflection() || self.open_damage_landing() {
            return;
        }
        let c = self.combat.as_mut().expect("combat context");
        let staged = std::mem::take(&mut c.weather_staged);
        if c.pre_range_damage && c.sides.iter().any(|s| s.pre_range_unpreventable > 0) {
            for s in &mut c.sides {
                let n = std::mem::take(&mut s.pre_range_unpreventable);
                s.pending
                    .add(n, std::mem::take(&mut s.pre_range_aggravated));
            }
            self.aggravate_vampires();
        }
        if staged > 0 {
            self.weather_hits(staged);
        }
        if self.marble_clamp() {
            return;
        }
        // Decapitate [POT]: the damage as it stands sends a vampire to
        // torpor; its opponent's player may replace that (RTR 20010711:
        // sequenced after the preventions).
        for i in 0..2 {
            let c = self.combat.as_ref().expect("combat context");
            // Either player, the acting one first (advanced rules 5.3.1).
            // Lorenzo Detuono: an ally burned, a vampire burned, too.
            // Ashes to Ashes [for]: its own vampire being burned.
            if c.sides[i].torpor_offered
                || !(going_to_torpor(&self.state, c, 1 - i)
                    || going_to_torpor(&self.state, c, i)
                    || going_down(&self.state, c, 1 - i)
                    || going_down(&self.state, c, i))
            {
                continue;
            }
            let seat = c.sides[i].seat;
            // Opened for what this moment offers only: an any-impulse
            // ability had the prevention window just closed (a recorded
            // game read through one, data/records).
            let w = [Window::CombatGoingToTorpor];
            if self.play_options(seat, &w, None).is_empty()
                && self.ability_options(seat, w[0]).is_empty()
            {
                continue;
            }
            self.combat.as_mut().expect("combat context").step = Step::GoingToTorpor(i);
            return;
        }
        if self.apply_damage() {
            return;
        }
        let c = self.combat.as_mut().expect("combat context");
        // Potio Martyrium's damage: its prevention, then applied; Byzar's
        // torpor after Amaranth: its going-to-torpor step.
        if std::mem::take(&mut c.martyrdom) || std::mem::take(&mut c.back_to_torpor) {
            self.after_prevention_or_next();
            return;
        }
        // Crawling Chamber [VIS]'s damage applied: the press step.
        if std::mem::take(&mut c.press_step_prevention) {
            if c.round_over {
                c.fresh_window(Step::EndOfRound);
            } else {
                c.fresh_window(Step::Press);
                self.trap_presses();
                self.damage_presses();
                self.press_step_draws();
            }
            return;
        }
        // Damage dealt at the end of the round (Pulled Fangs): back to it.
        if std::mem::take(&mut c.end_of_round_damage) {
            c.fresh_window(Step::EndOfRound);
            return;
        }
        // Pre-range damage mended: the before-range step closes on.
        if std::mem::take(&mut c.pre_range_damage) {
            c.step = Step::BeforeRange;
            self.combat_advance();
            return;
        }
        // Anesthetic Touch: its strike resolved, the combat ends; a strike
        // its first strike held back never resolves.
        let held = c.held_strike.as_ref().map(|&(j, _)| j);
        if (0..2).any(|i| c.sides[i].ends_combat_after && held != Some(i)) {
            c.round_over = true;
            c.held_strike = None;
            let enders = (0..2).filter(|&i| c.sides[i].ends_combat_after && held != Some(i));
            let enders: Vec<MinionId> = enders.map(|i| c.sides[i].minion).collect();
            if let Some(a) = self.action.as_mut() {
                a.ended_combat_early.extend(enders);
            }
        }
        // The strike a first strike held back: resolved now, if its minion
        // is still ready and the round goes on.
        if let Some((j, held)) = c.held_strike.take() {
            // Pounce with first strike: none once barred (LSJ 20011214).
            if !c.round_over
                && self.state.minions[c.sides[j].minion.index()].ready()
                && c.sides[j].no_strike_round != Some(c.round)
            {
                let s = &mut c.sides[j];
                s.strike = held.strike;
                s.unpreventable_strike = held.unpreventable_strike;
                s.bars_strikes_on_hit = held.bars_strikes_on_hit;
                s.dodged_rider = held.dodged_rider;
                s.strike_source = held.strike_source;
                s.strike_at = held.strike_at;
                s.strike_at_second = held.strike_at_second;
                s.strike_weapon = held.strike_weapon;
                s.fortitude_proof = held.fortitude_proof;
                s.equipment_proof = held.equipment_proof;
                s.nullifies_weapons = held.nullifies_weapons;
                s.undodgeable_strike = held.undodgeable_strike;
                s.aggravated_strike = held.aggravated_strike;
                s.self_strike_damage = held.self_strike_damage;
                s.plus_vs_ally = held.plus_vs_ally;
                s.strike_extra_normal = held.strike_extra_normal;
                c.others_prevented = false;
                c.held_pass = true;
                self.resolve_strikes_noted();
                self.combat.as_mut().expect("combat context").held_pass = false;
                self.after_prevention_or_next();
                return;
            }
        }
        // The held strike never resolved: its pair's note as it stands.
        if let Some(n) = self.held_note.take() {
            self.note(n);
        }
        // "Gets an additional strike (limited) each round" (Renegade Garou,
        // Lorrie Dunsirn): after the normal pair, mandatory (PIB 20121028,
        // LSJ 20051016), the limited slot taken.
        let each_round: Vec<usize> = {
            let c = self.combat.as_ref().expect("combat context");
            (0..2)
                .filter(|&i| {
                    c.pair == 0
                        && !c.round_over
                        && !c.sides[i].limited_used
                        && (c.sides[i].strikes_each_round > 0
                            || self
                                .state
                                .borne(c.sides[i].minion)
                                .any(|l| l.modifier == cards::Modifier::AdditionalStrikeEachRound)
                            || self.state.printed_mod(
                                c.sides[i].minion,
                                cards::Stat::AdditionalStrikeEachRound,
                                Default::default(),
                            ) > 0)
                })
                .collect()
        };
        // "Once each combat … an additional strike (limited)" (Black Spiral
        // Buddy): the same place, mandatory, the first round it can be taken.
        let once_each_combat: Vec<usize> = {
            let c = self.combat.as_ref().expect("combat context");
            (0..2)
                .filter(|&i| {
                    c.pair == 0
                        && !c.round_over
                        && !c.sides[i].limited_used
                        && !each_round.contains(&i)
                        && !c.sides[i].once_strike_taken
                        && self
                            .state
                            .borne(c.sides[i].minion)
                            .any(|l| l.modifier == cards::Modifier::AdditionalStrikeOnceEachCombat)
                })
                .collect()
        };
        let c = self.combat.as_mut().expect("combat context");
        for i in each_round {
            c.sides[i].additional += c.sides[i].strikes_each_round.max(1);
            c.sides[i].limited_used = true;
        }
        // Battle Frenzy: the same place, mandatory, the limit left alone.
        for s in &mut c.sides {
            if c.pair == 0 && !c.round_over {
                s.additional += s.free_strikes_each_round;
            }
        }
        for i in once_each_combat {
            c.sides[i].additional += 1;
            c.sides[i].limited_used = true;
            c.sides[i].once_strike_taken = true;
        }
        // Fractura [str]: its X hand strikes again, the round's limited
        // slot taken (rules-qa 68.4).
        for s in &mut c.sides {
            let x = s.hand_strikes_each_round;
            if c.pair == 0 && !c.round_over && !s.limited_used && x > 0 {
                s.additional += x;
                s.hand_only_strikes += x;
                s.limited_used = true;
            }
        }
        self.reorder_combat();
        let c = self.combat.as_mut().expect("combat context");
        // After every pair, the normal one and each additional one, a new
        // chance to gain additional strikes (rules-qa 48.2); the window
        // closes into the next additional pair, if any, else the press.
        if c.round_over {
            c.fresh_window(Step::EndOfRound);
        } else {
            c.fresh_window(Step::AdditionalStrikes);
        }
    }

    /// Blood of Acid: once the strikes' preventions are done, the damage they
    /// successfully inflict on its vampire (after immunities, rules-qa
    /// 116.138) staged on the opposing minion with its own prevention, the
    /// strikes' damage set aside meanwhile; the second time through, all
    /// of it back to land at once (ANK 20170427, LSJ 20040805): true while
    /// that prevention runs.
    fn stage_reflection(&mut self) -> bool {
        let c = self.combat.as_mut().expect("combat context");
        if let Some((sides, retainers)) = c.damage_shelf.take() {
            for (s, (pending, strike, unpreventable, aggravated)) in c.sides.iter_mut().zip(sides) {
                s.pending.normal += pending.normal;
                s.pending.aggravated += pending.aggravated;
                s.pending.gun += pending.gun;
                s.pending.gun_aggravated += pending.gun_aggravated;
                s.strike_damage = strike;
                s.unpreventable += unpreventable;
                s.unpreventable_aggravated += aggravated;
            }
            c.retainer_pending.extend(retainers);
            return false;
        }
        if !std::mem::take(&mut c.reflect_due)
            || c.sides.iter().all(|s| s.reflects_landed.is_none())
        {
            return false;
        }
        self.clamp_immunities();
        let c = self.combat.as_mut().expect("combat context");
        let landed: [Option<(u8, bool)>; 2] = std::array::from_fn(|j| {
            let s = &c.sides[j];
            let n = s.pending.total().min(s.strike_damage.total())
                + s.unpreventable
                + s.unpreventable_aggravated;
            s.reflects_landed.filter(|_| n > 0).map(|agg| (n, agg))
        });
        if landed.iter().all(Option::is_none) {
            return false;
        }
        c.shelve_damage();
        for (j, hit) in landed.into_iter().enumerate() {
            if let Some((n, aggravated)) = hit {
                let o = &mut c.sides[1 - j];
                o.pending.add(n, aggravated);
                o.preventing = true;
            }
        }
        c.others_prevented = false;
        self.after_prevention_or_next();
        true
    }

    /// Twisting the Knife's moment: a side whose hand or melee weapon strike
    /// just resolved, the preventions done, its damage (immunities applied,
    /// rules-qa 116.138) about to land: opened only with a card or ability
    /// there. True when it opens.
    fn open_damage_landing(&mut self) -> bool {
        let mut clamped = false;
        for i in 0..2 {
            let c = self.combat.as_ref().expect("combat context");
            let s = &c.sides[i];
            if s.landing_offered || !(s.hand_struck || s.melee_struck) {
                continue;
            }
            let seat = s.seat;
            let w = [Window::CombatDamageLanding];
            if !clamped {
                self.clamp_immunities();
                clamped = true;
            }
            if self.play_options(seat, &w, None).is_empty()
                && self.ability_options(seat, w[0]).is_empty()
            {
                continue;
            }
            self.combat.as_mut().expect("combat context").step = Step::DamageLanding(i);
            return true;
        }
        false
    }

    /// Damage `n` from side `i`'s minion, not its strike's, on the opposing
    /// minion after the preventions: the damage pending set aside meanwhile,
    /// that point prevented on its own (LSJ 20070930), all of it landing
    /// together; reduced by the target's own text (Nephandus: LSJ
    /// 20020108), aggravated by the striker's (`inflicts_aggravated_on`).
    pub(crate) fn inflict_after_prevention(&mut self, i: usize, n: u8) {
        let c = self.combat.as_ref().expect("combat context");
        let (from, to) = (c.sides[i].minion, c.sides[1 - i].minion);
        let n = n.saturating_sub(self.state.damage_reduction(to, from));
        let aggravated = self.state.inflicts_aggravated_on(from, to, true);
        if n == 0 {
            return;
        }
        let c = self.combat.as_mut().expect("combat context");
        if c.damage_shelf.is_none() {
            c.shelve_damage();
        }
        let o = &mut c.sides[1 - i];
        o.pending.add(n, aggravated);
        o.preventing = true;
        c.others_prevented = false;
    }

    /// Flesh of Marble: past a round's first damage, the rest is prevented
    /// (aggravated too at [PRO]), after other prevention; the superior's one
    /// point let through is its controller's pick (LSJ 20021001): true
    /// while that is asked.
    fn marble_clamp(&mut self) -> bool {
        let c = self.combat.as_mut().expect("combat context");
        for i in 0..2 {
            let Some(aggravated_too) = c.sides[i].marble else {
                continue;
            };
            let by = c.sides[i].seat;
            let s = &mut c.sides[i];
            let d = s.pending;
            if d.total() == 0 {
                continue;
            }
            if s.damaged_round {
                s.pending.normal = 0;
                s.pending.gun = 0;
                if aggravated_too {
                    s.pending.aggravated = 0;
                }
                if c.settle_source(i, d, false, by, Some(i)) {
                    return true;
                }
                continue;
            }
            if d.total() <= 1 {
                continue;
            }
            if !aggravated_too {
                // Aggravated damage all lands; one normal point only if
                // no aggravated one does.
                s.pending.normal = if d.aggravated > 0 { 0 } else { 1 };
                s.pending.gun = s.pending.gun.min(s.pending.normal);
                if c.settle_source(i, d, false, by, Some(i)) {
                    return true;
                }
            } else if d.normal > 0 && d.aggravated > 0 {
                c.step = Step::Allocate {
                    side: i,
                    n: d.total() - 1,
                    by: c.sides[i].seat,
                    back: Some(i),
                    with: c.sides[i].preventing_with,
                };
                return true;
            } else {
                s.pending.prevent(d.total() - 1, true);
                if c.settle_source(i, d, false, by, Some(i)) {
                    return true;
                }
            }
        }
        false
    }

    /// Dawn Operation: the damage on the vampires in this combat is
    /// aggravated, whatever its source.
    fn aggravate_vampires(&mut self) {
        let c = self.combat.as_mut().expect("combat context");
        if !c.all_aggravated {
            return;
        }
        for s in &mut c.sides {
            if !self.state.minions[s.minion.index()].is_vampire() {
                continue;
            }
            for d in [&mut s.pending, &mut s.strike_damage] {
                // Psychic Assault's damage stays normal.
                let keep = s.keep_normal.min(d.normal);
                d.aggravated += d.normal - keep;
                d.normal = keep;
                d.gun = 0;
            }
        }
    }

    /// Superior Mettle [FOR]: in a later round's prevention step, the
    /// opposing initial strike's damage pending, its vampire is offered the
    /// burn (`Interrupt::MayPreventForBlood`), once a round.
    pub(crate) fn settle_burn_to_prevent(&mut self) {
        let Some(c) = self.combat.as_mut() else {
            return;
        };
        let Step::Prevent(i) = c.step else {
            return;
        };
        let s = &c.sides[i];
        // Stunt Cycle: "if the opposing minion has Celerity [cel], he or she
        // can burn 1 blood to prevent all damage from this strike".
        if let Some((n, card)) = s.celerity_burn_prevent {
            let m = s.minion;
            if s.preventing
                && s.strike_damage.total().min(s.pending.total()) > 0
                && self.state.has_discipline(m, "cel")
                && !self.state.minions[m.index()].is_ally()
                && self.state.minions[m.index()].blood >= n
            {
                let seat = s.seat;
                c.sides[i].celerity_burn_prevent = None;
                self.caused(Cause::Cost(card), |e| {
                    e.interrupts
                        .push(crate::draws::Interrupt::MayPreventForBlood { seat, minion: m, n })
                });
                return;
            }
        }
        let s = &c.sides[i];
        let Some((from, n, card)) = s.burn_to_prevent else {
            return;
        };
        let m = s.minion;
        if c.round <= from
            || c.pair != 0
            || !s.preventing
            || s.burn_to_prevent_asked == Some(c.round)
            || s.strike_damage.total().min(s.pending.total()) == 0
            || self.state.minions[m.index()].blood < n
        {
            return;
        }
        let seat = s.seat;
        c.sides[i].burn_to_prevent_asked = Some(c.round);
        self.caused(Cause::Cost(card), |e| {
            e.interrupts
                .push(crate::draws::Interrupt::MayPreventForBlood { seat, minion: m, n })
        });
    }

    /// Anathema: a combatant carrying one whose blood went from some to 0
    /// in this combat is burned, the opposing Methuselah gaining its
    /// capacity in pool (RTR 19980623; LSJ 20021120, 20021117).
    pub(crate) fn settle_anathema(&mut self) {
        let Some(c) = self.combat.as_ref() else {
            return;
        };
        let st = &self.state;
        let mut fired = None;
        for i in 0..2 {
            let m = c.sides[i].minion;
            let v = &st.minions[m.index()];
            if fired.is_none()
                && c.anathema_seen[i] > 0
                && v.blood == 0
                && v.present()
                && v.is_vampire()
            {
                fired = st
                    .hosted(m)
                    .find(|l| l.modifier == cards::Modifier::Anathema)
                    .map(|l| (i, l.source));
            }
        }
        let seen = std::array::from_fn(|i| st.minions[c.sides[i].minion.index()].blood);
        let c = self.combat.as_mut().expect("combat context");
        c.anathema_seen = seen;
        let Some((i, anathema)) = fired else {
            return;
        };
        let (m, opp) = (c.sides[i].minion, c.sides[1 - i].minion);
        let gainer = self.state.minions[opp.index()].owner;
        let cap = self.state.capacity_of(m).unwrap_or(0);
        self.burn_minion(m);
        if !self.state.seats[gainer.index()].ousted {
            let gain = Cause::Effect(Source::Card(anathema));
            self.caused(gain, |e| e.state.gain_pool(gainer, cap as i32));
        }
        if let Some(c) = self.combat.as_mut() {
            if !c.both_ready(&self.state) {
                c.round_over = true;
            }
        }
    }

    /// Fast Hands, Durga Syn: the equipment moves to the striker, if it can
    /// hold it (a steal, not an equip: no requirement or cost).
    fn steal_equipment(&mut self, w: CardId, to: MinionId) {
        let card = self.state.cards[w.index()].card;
        if self.state.minions[to.index()].present() && self.state.can_hold(to, card, &[]) {
            self.state.take_card(w, to);
            if let Some(c) = self.combat.as_mut() {
                c.stolen_this_round.push(w);
            }
        }
    }

    /// Expiate: the second of two rounds in a row at close range, the
    /// imbued still ready with 5 convictions burns them, itself and the
    /// opposing monster.
    fn expiate_burns(&mut self) {
        let c = self.combat.as_ref().expect("combat context");
        if !(c.prev_close && c.range == Range::Close) {
            return;
        }
        for i in 0..2 {
            let c = self.combat.as_ref().expect("combat context");
            let (m, foe) = (c.sides[i].minion, c.sides[1 - i].minion);
            // No opposing monster (a mortal): the "otherwise" conviction.
            if c.sides[i].expiate == 0
                || c.sides[i].expiated
                || !self.state.minions[m.index()].ready()
                || !self.state.is_monster(foe)
                || self.state.convictions(m).len() < 5
            {
                continue;
            }
            self.combat.as_mut().expect("combat context").sides[i].expiated = true;
            let held = self.state.convictions(m);
            for card in held.into_iter().take(5) {
                self.burn_card_in_play(card);
            }
            self.lost_together(|e| {
                e.burn_minion(m);
                if e.state.minions[foe.index()].ready() {
                    e.burn_minion(foe);
                }
            });
        }
    }

    /// Improvised Tactics [aus]: a card drawn as the press step begins,
    /// then down to hand size (`Interrupt::PursuitDiscard`).
    fn press_step_draws(&mut self) {
        let c = self.combat.as_ref().expect("combat context");
        let sides: Vec<(MinionId, SeatId)> = c.sides.iter().map(|s| (s.minion, s.seat)).collect();
        for (m, seat) in sides {
            let n = self
                .state
                .borne(m)
                .filter(|l| l.modifier == cards::Modifier::DrawEachPressStep)
                .count();
            for _ in 0..n {
                let st = &mut self.state.seats[seat.index()];
                if let Some((card, copy)) = st.library.take_top() {
                    st.hand.put(card, copy);
                }
                let excess = self.state.seats[seat.index()]
                    .hand
                    .len()
                    .saturating_sub(self.state.hand_size(seat));
                if excess > 0 {
                    self.interrupts
                        .push(crate::draws::Interrupt::PursuitDiscard {
                            seat,
                            left: excess as u8,
                        });
                }
            }
        }
    }

    /// Battle Frenzy: its Osebo burns its blood as the press step begins,
    /// what there is; none in a round the combat ended early, its press
    /// step never reached (LSJ 20010312).
    fn press_step_burns(&mut self) {
        let c = self.combat.as_ref().expect("combat context");
        let burns: Vec<(MinionId, u8)> = c
            .sides
            .iter()
            .filter(|s| s.press_blood > 0)
            .map(|s| (s.minion, s.press_blood))
            .collect();
        for (m, n) in burns {
            if self.state.minions[m.index()].ready() {
                self.state.burn_blood(m, n);
            }
        }
    }

    /// Drawing Out the Beast [ANI]: 1 unpreventable environmental damage
    /// on each vampire it was played against, as the press step begins;
    /// Crawling Chamber [VIS]'s, preventable, sent to prevention first. True
    /// when the flow moved on (an oust, or that prevention).
    fn press_step_damage(&mut self) -> bool {
        let c = self.combat.as_mut().expect("combat context");
        if c.sides
            .iter()
            .all(|s| s.press_damage == 0 && s.press_damage_round == 0 && s.press_env == 0)
        {
            return false;
        }
        // Dam the Heart's River: environmental damage too (PIB 20150520,
        // ANK 20181128).
        for s in &mut c.sides {
            let n = s.press_damage + s.press_damage_round;
            if n > 0 {
                s.unpreventable += n + s.more_damage_taken;
            }
        }
        // Crawling Chamber [VIS]: preventable, the press step opening once
        // it is applied.
        let mut prevent = false;
        for i in 0..2 {
            let n = c.sides[1 - i].press_env;
            if n > 0 {
                c.sides[i].pending.add(n, false);
                c.sides[i].preventing = true;
                prevent = true;
            }
        }
        if prevent {
            c.others_prevented = false;
            c.press_step_prevention = true;
            self.after_prevention_or_next();
            return true;
        }
        self.apply_damage()
    }

    /// Weather Control's damage, as the before-range step ends (ANK
    /// 20170930): unpreventable, environmental, on each combatant and its
    /// retainers, even if the combat is ending (LSJ 19971110, ANK
    /// 20190725). True when the flow moved on.
    pub(crate) fn weather_damage(&mut self) -> bool {
        let c = self.combat.as_mut().expect("combat context");
        let n = weather_amount(c);
        if n == 0 || c.weather_round == c.round {
            return false;
        }
        c.weather_round = c.round;
        self.weather_hits(n);
        self.apply_damage()
    }

    /// Weather Control's `n` on each combatant and its retainers.
    fn weather_hits(&mut self, n: u8) {
        let c = self.combat.as_mut().expect("combat context");
        let minions = [c.sides[0].minion, c.sides[1].minion];
        for s in &mut c.sides {
            s.pending.add(n, false);
        }
        self.aggravate_vampires();
        self.damage_retainers_on(&minions, n);
    }

    /// Duma Rafiki at close range, the normal pair: its controller chooses
    /// a weapon of the opposing minion's to burn, or the damage (with no
    /// weapon there, the damage).
    fn ask_retainer_weapon_burn(&mut self) -> bool {
        let c = self.combat.as_ref().expect("combat context");
        if c.pair != 0 || c.held_pass || c.range != Range::Close {
            return false;
        }
        let st = &self.state;
        for i in 0..2 {
            let (m, o) = (c.sides[i].minion, c.sides[1 - i].minion);
            for l in st.hosted(m) {
                if matches!(
                    l.modifier,
                    cards::Modifier::RetainerBurnsWeaponOrDamagesClose(_)
                ) && !c.retainer_picks.iter().any(|p| p.0 == l.source)
                    && !self.weapons_on(o).is_empty()
                {
                    let seat = st.card_controller(l.source);
                    let retainer = l.source;
                    self.interrupts
                        .push(crate::draws::Interrupt::RetainerBurnsWeaponOrDamage {
                            seat,
                            retainer,
                            minion: o,
                        });
                    return true;
                }
            }
        }
        false
    }

    /// Darkness Within beside a steal strike that can land: the acting
    /// Methuselah orders the drain against the steals (LSJ 20020301,
    /// `Interrupt::DrainBeforeSteals`); true while that order is asked.
    fn ask_drain_order(&mut self) -> bool {
        let c = self.combat.as_ref().expect("combat context");
        if c.drain_first.is_some() || c.pair != 0 || c.held_pass {
            return false;
        }
        let steals = (0..2).any(|i| match c.sides[i].strike {
            Some(StrikeKind::StealBlood { ranged, .. }) => {
                (ranged || c.range == Range::Close)
                    && !c.sides[i].aimed_aside()
                    && c.sides[1 - i].strike != Some(StrikeKind::Dodge)
                    && !c.sides[1 - i].also_dodges
            }
            _ => false,
        });
        let Some(&(card, _)) = c.live_drains(&self.state).first() else {
            return false;
        };
        if !steals {
            return false;
        }
        let seat = c.sides[0].seat;
        self.interrupts
            .push(crate::draws::Interrupt::DrainBeforeSteals { seat, card });
        true
    }

    /// The pair of strikes resolved, noted for a narrator when notes are on
    /// (`CombatNote::Strikes`); then the random discards they made due (Fear
    /// of the Void Below).
    fn resolve_strikes_noted(&mut self) {
        let before = self.notes.as_ref().map(|_| {
            let c = self.combat.as_ref().expect("combat context");
            let pending = c.sides.each_ref().map(|s| s.pending.total());
            let unpreventable = c
                .sides
                .each_ref()
                .map(|s| s.unpreventable + s.unpreventable_aggravated);
            // Told before the strikes resolve: resolving clears their
            // sources and riders.
            let told: [Option<StrikeHit>; 2] = std::array::from_fn(|i| {
                let s = &c.sides[i];
                s.strike
                    .filter(|_| !s.aimed_aside())
                    .and_then(|k| c.strike_told(&self.state, self.action.as_ref(), i, k))
            });
            (
                c.sides.each_ref().map(|s| s.strike),
                told,
                pending,
                unpreventable,
            )
        });
        // The pair's note goes before the damage it tells.
        self.checkpoint();
        let at = self.note_at();
        let strikes = Cause::Effect(Source::Rule(Rule::Strikes));
        self.caused(strikes, Self::resolve_strikes);
        self.combat.as_mut().expect("combat context").reflect_due = true;
        self.apply_landed();
        let due = self
            .combat
            .as_mut()
            .map_or(Vec::new(), |c| std::mem::take(&mut c.discards_due));
        for (seat, n) in due {
            let k = (n as usize).min(self.state.seats[seat.index()].hand.len());
            self.discard_at_random(seat, k);
            self.replace(seat, k, None);
        }
        // Still in combat (an oust may have ended it).
        let (Some((strikes, told, pending, unpreventable)), Some(c)) =
            (before, self.combat.as_ref())
        else {
            return;
        };
        // Side i inflicts what side 1 - i now has pending, but its own
        // damage as it strikes, and its strike's unpreventable damage (kept
        // out of `pending`).
        let inflicted_unpreventable = [1, 0].map(|j: usize| {
            (c.sides[j].unpreventable + c.sides[j].unpreventable_aggravated)
                .saturating_sub(unpreventable[j])
        });
        let damage = [1, 0].map(|j: usize| {
            c.sides[j]
                .pending
                .total()
                .saturating_sub(pending[j] + c.sides[j].self_damage)
                + inflicted_unpreventable[1 - j]
        });
        let strike_damage = [1, 0]
            .map(|j: usize| c.sides[j].strike_damage.total() + inflicted_unpreventable[1 - j]);
        let n = CombatNote::Strikes {
            minions: c.sides.each_ref().map(|s| s.minion),
            round: c.round,
            pair: c.pair,
            range: c.range,
            strikes,
            told,
            damage,
            strike_damage,
        };
        let holding = c.held_strike.is_some() && !c.held_pass;
        match (self.held_note.take(), n) {
            // A strike held back by a first strike: the pair's note waits.
            (None, n) if holding => {
                self.held_note = Some(n);
                self.held_at = at;
            }
            // The held strike resolved: each side's strike as it resolved,
            // its damage over both passes (the first pass's retainers and
            // environment, the held pass's strike).
            (
                Some(CombatNote::Strikes {
                    strikes: s0,
                    told: t0,
                    damage: d0,
                    strike_damage: sd0,
                    ..
                }),
                CombatNote::Strikes {
                    minions,
                    round,
                    pair,
                    range,
                    strikes,
                    told,
                    damage,
                    strike_damage,
                },
            ) => {
                let now: [bool; 2] = std::array::from_fn(|i| strikes[i].is_some());
                let pick = |i: usize| if now[i] { 1 } else { 0 };
                // Before the first pass's damage too.
                let drained = self.notes_drained;
                let at = self.held_at.take().filter(|&(_, d)| d == drained).or(at);
                self.insert_note(
                    at,
                    CombatNote::Strikes {
                        minions,
                        round,
                        pair,
                        range,
                        strikes: std::array::from_fn(|i| [s0[i], strikes[i]][pick(i)]),
                        told: std::array::from_fn(|i| [t0[i], told[i]][pick(i)]),
                        damage: std::array::from_fn(|i| d0[i] + damage[i]),
                        strike_damage: std::array::from_fn(|i| sd0[i] + strike_damage[i]),
                    },
                );
            }
            (_, n) => self.insert_note(at, n),
        }
    }

    /// `Hook::CombatOpponentEvades` riders on the cards `m` bears, once a
    /// turn each (Creep Show).
    fn combat_opponent_evaded(&mut self, m: MinionId) {
        let on = |x: &crate::state::CardInPlay| x.bearer() == Some(m);
        let turn = self.state.turn;
        for (id, r) in self.fired_riders(
            cards::Hook::CombatOpponentEvades,
            &crate::plays::HookAt::on(&on),
        ) {
            if self.state.cards[id.index()].spent_turn == turn {
                continue;
            }
            self.state.cards[id.index()].spent_turn = turn;
            for &e in r.effects {
                match e {
                    Effect::AddHostBlood(n) => self.caused(Cause::Effect(Source::Card(id)), |e| {
                        e.state.gain_blood(m, n)
                    }),
                    other => unreachable!("not an evaded rider: {other:?}"),
                }
            }
        }
    }

    /// Strike resolution (rulebook "Resolve Strike"; spec §4.3.3, §4.7):
    /// a combat ends strike resolves first and alone; otherwise strikes
    /// resolve simultaneously, a dodge voiding the opposing strike, stolen
    /// blood moving before damage is mended.
    fn resolve_strikes(&mut self) {
        let st = &self.state;
        let c = self.combat.as_mut().expect("combat context");
        let strikes = [c.sides[0].strike, c.sides[1].strike];
        // A dodge, or a strike that is also one (Stutter-Step [CEL]).
        let evades: [bool; 2] = std::array::from_fn(|i| {
            strikes[i] == Some(StrikeKind::Dodge) || strikes[i].is_some() && c.sides[i].also_dodges
        });
        for (side, strike) in c.sides.iter_mut().zip(strikes) {
            // Blood of the Cobra: "this strike is not a hand strike".
            side.hand_struck = matches!(strike, Some(StrikeKind::Hand { .. })) && !side.as_ranged;
            // Bundi's hand strike is a melee weapon strike too (LSJ
            // 20090114), a printed "melee weapon"'s fixed damage (Gas-Powered
            // Chainsaw).
            let close_damage = matches!(strike, Some(StrikeKind::Damage { ranged: false, .. }));
            side.melee_struck = matches!(strike, Some(StrikeKind::Melee { .. }))
                || (side.hand_struck || close_damage)
                    && side.strike_source.is_some_and(|w| st.melee_weapon(w));
            side.hand_landed = false;
        }
        // Drink the Blood of Ahriman, Abyssal Hunter: inflicted, even if
        // prevented; any ranged strike with aggravated damage (Smite, a
        // clan's, Dragon's Breath Rounds'; PIB 20110818: at close range too).
        let action = self.action.as_ref();
        let scorched: Vec<CardId> = (0..2)
            .filter(|&i| {
                (strikes[i].is_some_and(|k| k.ranged()) || c.sides[i].as_ranged)
                    && c.aggravated_strike_on(st, action, 1 - i)
                    && !evades[1 - i]
            })
            .flat_map(|i| {
                self.state
                    .borne(c.sides[1 - i].minion)
                    .filter(|l| l.modifier == cards::Modifier::BurnedByRangedAggravated)
                    .map(|l| l.source)
            })
            .collect();
        for id in scorched {
            self.burn_card_in_play(id);
        }
        let c = self.combat.as_mut().expect("combat context");
        // Necrosis [THN], Dagon's Call: at close range, not dodged (LSJ
        // 20010612); lost if the combat ends first (no press step, LSJ
        // 20010312).
        for i in 0..2 {
            if let Some((n, each_round, vampire_only)) = c.sides[i].press_damage_rider.take() {
                let o = &self.state.minions[c.sides[1 - i].minion.index()];
                if c.range == Range::Close && !evades[1 - i] && (o.is_vampire() || !vampire_only) {
                    if each_round {
                        c.sides[1 - i].press_damage += n;
                    } else {
                        c.sides[1 - i].press_damage_round += n;
                    }
                }
            }
        }
        // A combat ends strike against a minion whose retainer bars it has
        // no effect (Dog Pack put on it after the strike was chosen, ANK
        // 20190412).
        let immune: [bool; 2] = std::array::from_fn(|i| {
            c.sides[i]
                .strike_source
                .is_some_and(|w| c.immune_to(1 - i, self.state.cards[w.index()].card))
        });
        // Eyes of Blades [AUS][CEL], Gemini's Mirror [OBF] on a tails: a
        // combat ends strike at the vampire has no effect on it, the combat
        // going on (rules-qa 113.120's reading).
        let mut void_ends = [false; 2];
        for i in 0..2 {
            if !matches!(strikes[i], Some(StrikeKind::CombatEnds { .. })) {
                continue;
            }
            let j = 1 - i;
            if c.sides[j].untouchable_round {
                void_ends[i] = true;
            } else if c.sides[j].mirror {
                if self.rng.below(2) == 0 {
                    void_ends[i] = true;
                } else {
                    c.sides[j].mirror = false;
                }
            }
        }
        let barred: [bool; 2] = std::array::from_fn(|i| {
            self.state
                .combat_ends_barred(c.sides[i].minion, c.sides[1 - i].minion)
                || c.sides[i].no_combat_ends_round == Some(c.round)
                || c.sides[i].no_combat_ends_combat
                || immune[i]
                || void_ends[i]
        });
        // A Flash Grenade with no effect on the opposing vampire still
        // stuns its bearer at close range and burns (owner, 2026-11-10).
        for i in (0..2).filter(|&i| immune[i]) {
            let Some(w) = c.sides[i].strike_source else {
                continue;
            };
            if !matches!(strikes[i], Some(StrikeKind::CombatEnds { .. })) {
                continue;
            }
            let m = c.sides[i].minion;
            if source_rider(&self.state, Some(w), Effect::StunsAfterCombat)
                && c.range == Range::Close
                && !c.immune_to(i, self.state.cards[w.index()].card)
                && self.state.minions[m.index()].is_vampire()
            {
                let v = &mut self.state.minions[m.index()];
                v.locked = true;
                v.skip_unlock = true;
            }
            if source_rider(&self.state, Some(w), Effect::BurnAfterStrike) {
                c.burn_at_end.push(w);
            }
        }
        // Creep Show: the bearer's opponent dodged, or ended the combat as
        // a strike.
        let evaded: Vec<MinionId> = (0..2)
            .filter(|&i| {
                evades[i] || !barred[i] && matches!(strikes[i], Some(StrikeKind::CombatEnds { .. }))
            })
            .map(|i| c.sides[1 - i].minion)
            .collect();
        for m in evaded {
            self.combat_opponent_evaded(m);
        }
        let c = self.combat.as_mut().expect("combat context");
        let ends: Vec<usize> = (0..2)
            .filter(|&i| !barred[i] && matches!(strikes[i], Some(StrikeKind::CombatEnds { .. })))
            .collect();
        if !ends.is_empty() {
            let mut unlocks = Vec::new();
            for i in ends {
                let Some(StrikeKind::CombatEnds { unlock }) = strikes[i] else {
                    unreachable!()
                };
                let m = c.sides[i].minion;
                if let Some(a) = self.action.as_mut() {
                    a.ended_combat_early.push(m);
                }
                // Flash Grenade: after combat, the opposing vampire not
                // dodging, and its vampire bearer at close range, lock and
                // skip their next unlock (LSJ 20040601: again if unlocked
                // meanwhile; none if the combat goes on).
                if source_rider(
                    &self.state,
                    c.sides[i].strike_source,
                    Effect::StunsAfterCombat,
                ) {
                    let o = c.sides[1 - i].minion;
                    if !evades[1 - i] && self.state.minions[o.index()].is_vampire() {
                        c.after_combat_stun.push(o);
                    }
                    let own =
                        self.state.cards[c.sides[i].strike_source.expect("a weapon").index()].card;
                    if c.range == Range::Close
                        && self.state.minions[m.index()].is_vampire()
                        && !c.immune_to(i, own)
                    {
                        c.after_combat_stun.push(m);
                    }
                }
                // "Burn after use" with a combat ends strike (Flash
                // Grenade), against another combat ends too (LSJ
                // 20001127-2).
                if let Some(w) = c.sides[i]
                    .strike_source
                    .filter(|&w| source_rider(&self.state, Some(w), Effect::BurnAfterStrike))
                {
                    c.burn_at_end.push(w);
                }
                if unlock && !self.action.as_ref().is_some_and(|a| a.no_unlock) {
                    // "Unlock this vampire before combat ends": resolves with
                    // the strike, so it survives a continued combat (spec
                    // §4.9.2).
                    unlocks.push(m);
                }
                // Meld with the Land [vic]: likewise (RTR 20020501, LSJ
                // 20030717), a dodging opponent not (LSJ 19980526).
                if std::mem::take(&mut c.sides[i].unlock_opponent_rider)
                    && !evades[1 - i]
                    && !self.action.as_ref().is_some_and(|a| a.no_unlock)
                {
                    unlocks.push(c.sides[1 - i].minion);
                }
                // Catatonic Fear [PRE]: at close range, not dodged (LSJ
                // 19980526).
                if let Some(n) = c.sides[i].after_damage_rider.take() {
                    if (c.range == Range::Close || c.sides[i].after_damage_any) && !evades[1 - i] {
                        // A strike's damage after combat: reduced too (LSJ
                        // 20080630), and raised by Dam the Heart's River and
                        // Target Vitals' aim (ANK 20170111, PIB 20130319).
                        let target = c.sides[1 - i].minion;
                        let from = c.sides[i].minion;
                        let n = (n + c.sides[1 - i].more_damage_taken + c.sides[i].aim)
                            .saturating_sub(self.state.damage_reduction(target, from));
                        c.after_combat_damage.push((target, n, from));
                    }
                }
                // Kiss of Cathari [OBF]/[PRE] likewise (LSJ 20070124).
                if std::mem::take(&mut c.sides[i].after_stun_rider)
                    && c.range == Range::Close
                    && !evades[1 - i]
                {
                    c.after_combat_stun.push(c.sides[1 - i].minion);
                }
                if let Some((h, blood, lock, close_only, only_one)) =
                    c.sides[i].after_put_rider.take()
                {
                    if (c.range == Range::Close || !close_only) && !evades[1 - i] {
                        c.after_combat_put
                            .push((h, c.sides[1 - i].minion, blood, lock, only_one));
                    }
                }
                // Oubliette [OBT]: even at long range, not dodged (LSJ
                // 19980526).
                if let Some(n) = c.sides[i].after_burn_rider.take() {
                    if !evades[1 - i] {
                        let from = c.sides[i].minion;
                        c.after_combat_burn.push((c.sides[1 - i].minion, n, from));
                    }
                }
                if let Some((n, by)) = c.sides[i].after_gain_rider.take() {
                    if !evades[1 - i] {
                        c.after_combat_blood.push((c.sides[1 - i].minion, n, by));
                    }
                }
                // Blissful Agony [VAL]: undodged (LSJ 20051020); a second
                // one lost (PIB 20120225).
                if let Some(t) = c.sides[i].redirect_rider.take() {
                    if !evades[1 - i] && (c.redirect.is_none() || c.redirect_first == Some(i)) {
                        c.redirect = Some((t, i));
                    }
                }
                if std::mem::take(&mut c.sides[i].continue_free)
                    && self
                        .action
                        .as_ref()
                        .is_some_and(|a| a.acting == c.sides[i].minion)
                {
                    self.action.as_mut().expect("action context").continue_free = true;
                }
                if let Some((blood, stealth)) = c.sides[i].continue_rider.take() {
                    // Form of Mist [PRO]: only the acting minion "was
                    // blocked".
                    if self
                        .action
                        .as_ref()
                        .is_some_and(|a| a.acting == c.sides[i].minion)
                    {
                        let a = self.action.as_mut().expect("action context");
                        a.continuation = Some((blood, stealth));
                    }
                }
            }
            c.round_over = true;
            for s in &mut c.sides {
                s.set_strike(None);
                s.strike_at = None;
            }
            for m in unlocks {
                self.unlock_minion(m);
            }
            // Combat ended before the other strike resolved: a card to be
            // put in play as it lands stays in the ash heap.
            self.discard_held(false);
            return;
        }
        // Ghoul Retainer using a weapon whose strike ends combat (Flash
        // Grenade): the combat ends before damage, its riders as its
        // strike's, the employer its bearer (LSJ 20080210; environmental
        // damage group: RTR 19941109).
        let ends: Vec<(usize, CardId)> = if c.pair == 0 && !c.held_pass {
            (0..2)
                .filter(|&i| !barred[i])
                .flat_map(|i| {
                    retainer_uses_now(&self.state, c, i)
                        .into_iter()
                        .filter(|&(_, w, _)| {
                            weapon_strike_kind(&self.state, w)
                                .is_some_and(|k| matches!(k, StrikeKind::CombatEnds { .. }))
                        })
                        .map(move |(_, w, _)| (i, w))
                })
                .collect()
        } else {
            Vec::new()
        };
        if !ends.is_empty() {
            for (i, w) in ends {
                let (m, o) = (c.sides[i].minion, c.sides[1 - i].minion);
                if source_rider(&self.state, Some(w), Effect::StunsAfterCombat) {
                    if self.state.minions[o.index()].is_vampire() {
                        c.after_combat_stun.push(o);
                    }
                    if c.range == Range::Close && self.state.minions[m.index()].is_vampire() {
                        c.after_combat_stun.push(m);
                    }
                }
                if source_rider(&self.state, Some(w), Effect::BurnAfterStrike) {
                    c.burn_at_end.push(w);
                }
            }
            c.round_over = true;
            for s in &mut c.sides {
                s.set_strike(None);
                s.strike_at = None;
            }
            self.discard_held(false);
            return;
        }
        // First strike (rulebook "First Strike"), a dodge still protecting;
        // the pool's only one (Donnybrook [obf]) burns equipment, so a
        // weapon burned loses its strike, below.
        let mut strikes = strikes;
        let first: Vec<usize> = (0..2)
            .filter(|&i| c.sides[i].first_strike && strikes[i].is_some())
            .collect();
        let equipment_first = |k: Option<StrikeKind>| {
            matches!(
                k,
                Some(
                    StrikeKind::BurnEquipment { .. }
                        | StrikeKind::RangedBurnEquipment
                        | StrikeKind::StealEquipment
                )
            )
        };
        if let [i] = first[..]
            .iter()
            .copied()
            .filter(|&i| equipment_first(strikes[i]))
            .collect::<Vec<_>>()[..]
        {
            let ranged = strikes[i] == Some(StrikeKind::RangedBurnEquipment);
            let steal = strikes[i] == Some(StrikeKind::StealEquipment);
            let j = 1 - i;
            let dodged = evades[j]
                && !self
                    .state
                    .undodgeable(c.sides[i].minion, c.sides[i].strike_source)
                && !c.sides[i].undodgeable_strike
                && !c.sides[i].undodgeable_round;
            let burned = c.sides[i].strike_weapon.filter(|w| {
                let wc = &self.state.cards[w.index()];
                // A dodge spares no retainer (rulebook "Dodge"; rules-qa
                // 113.86); Eyes of Blades [AUS][CEL] its cards too.
                (!dodged || self.state.is_retainer(*w))
                    && !c.sides[j].untouchable_round
                    && (ranged || c.range == Range::Close)
                    && wc.present()
                    && wc.host == Some(c.sides[j].minion)
            });
            strikes[i] = None;
            if let Some(w) = burned {
                let striker = self.combat.as_ref().expect("combat context").sides[i].minion;
                if steal {
                    self.steal_equipment(w, striker);
                } else {
                    let equipment = LIBRARY[self.state.cards[w.index()].card as usize]
                        .types
                        .contains(&crate::library::CardType::Equipment);
                    self.burn_card_in_play(w);
                    // Aye: the striker burned an equipment (rules-qa 109.6).
                    if equipment {
                        self.burn_one_burning(striker);
                    }
                }
            }
        }
        let c = self.combat.as_mut().expect("combat context");
        // Darkness Within: (its card, the minion drained) this round, at
        // either range, dodge or not (LSJ 20051123); before the steals if
        // the acting Methuselah ordered it so (LSJ 20020301).
        let mut drained: Vec<(CardId, MinionId)> = if c.pair == 0 && !c.held_pass {
            c.live_drains(&self.state)
        } else {
            Vec::new()
        };
        if c.drain_first == Some(true) {
            for (card, foe) in std::mem::take(&mut drained) {
                drain_one(&mut self.state, card, foe);
            }
        }
        // A strike from a card no longer on the striker has no effect (spec
        // §4.10.4); a card on nobody strikes for whoever uses it (Watchtower:
        // The Wolves Feed).
        let st = &self.state;
        let mut strikes: [Option<StrikeKind>; 2] = std::array::from_fn(|i| {
            let s = &c.sides[i];
            match s.strike_source {
                Some(w)
                    if !(st.cards[w.index()].present()
                        && st.cards[w.index()].bearer().is_none_or(|b| b == s.minion)) =>
                {
                    None
                }
                _ => strikes[i],
            }
        });
        // A vampire striking "with first strike" (Elimelech, Wise Frog's
        // read with the opponent): the opposing non-dodge strike waits for
        // its damage (`held_strike`, rulebook "First Strike").
        let printed_first: [bool; 2] = std::array::from_fn(|i| {
            let ctx = crate::state::PrintedCtx {
                opponent: Some(c.sides[1 - i].minion),
                ..Default::default()
            };
            // Ruth McGinley's, striking with a gun.
            let gun = c.sides[i]
                .strike_source
                .is_some_and(|w| cards::is_gun(st.cards[w.index()].card));
            st.printed_mod(c.sides[i].minion, cards::Stat::FirstStrike, ctx) > 0
                || st.bearer_always(c.sides[i].minion, cards::Stat::FirstStrike) > 0
                || c.sides[i].first_strike_round
                || c.sides[i].hand_melee_first_round
                    && (c.sides[i].hand_struck || c.sides[i].melee_struck)
                || c.pair == 0 && c.sides[i].initial_first_strike
                || gun && st.printed_mod(c.sides[i].minion, cards::Stat::GunFirstStrike, ctx) > 0
        });
        // A card's first strike on another strike (Anesthetic Touch [OBE])
        // holds the opposing strike back alike.
        let first: [bool; 2] = std::array::from_fn(|i| {
            printed_first[i] || (c.sides[i].first_strike && !equipment_first(strikes[i]))
        });
        for i in 0..2 {
            let j = 1 - i;
            if first[i]
                && !first[j]
                && !c.sides[j].first_strike
                && strikes[i].is_some()
                && !evades[i]
                && strikes[j].is_some()
                && !evades[j]
            {
                c.held_strike = Some((j, c.sides[j].clone()));
                strikes[j] = None;
            }
        }
        let strength: [u8; 2] =
            std::array::from_fn(|i| c.strike_strength(st, self.action.as_ref(), i));
        let close = c.range == Range::Close;
        // Ranged strikes aimed at a retainer: (retainer, amount, steal,
        // striking side), applied once the strikes are read.
        let mut retainer_hits: Vec<(CardId, u8, bool, usize)> = Vec::new();
        // Strikes aimed at the opposing Winged Second: (second, amount,
        // aggravated, steal, striking side).
        let mut second_hits: Vec<(MinionId, u8, bool, bool, usize)> = Vec::new();
        // Ghoul Retainer's weapon uses: the weapons burned after use and the
        // counters their damage burns.
        let mut retainer_spent = RetainerSpent::default();
        // Retainer damage, in the normal strike pair only (not repeated by
        // additional strikes, RTR 19941109), dodge or not (rulebook
        // "Environmental damage").
        if c.pair == 0 && !c.held_pass {
            for i in 0..2 {
                let mut n = st.retainer_damage(c.sides[i].minion);
                // At close range only (Dread Mastiff).
                if c.range == Range::Close {
                    let (m, o) = (c.sides[i].minion, c.sides[1 - i].minion);
                    n += st
                        .hosted(m)
                        .map(|l| st.retainer_damage_close(l, m, o))
                        .sum::<u8>();
                    // Duma Rafiki: its damage unless it burns a weapon.
                    n += st
                        .hosted(m)
                        .map(|l| match l.modifier {
                            cards::Modifier::RetainerBurnsWeaponOrDamagesClose(k)
                                if !c
                                    .retainer_picks
                                    .iter()
                                    .any(|p| p.0 == l.source && p.1.is_some()) =>
                            {
                                k
                            }
                            _ => 0,
                        })
                        .sum::<u8>();
                }
                // Ghoul Retainer: its weapon use instead of its damage.
                let uses = retainer_uses_now(st, c, i);
                if c.range == Range::Close {
                    let (m, o) = (c.sides[i].minion, c.sides[1 - i].minion);
                    for l in st
                        .hosted(m)
                        .filter(|l| uses.iter().any(|u| u.0 == l.source))
                    {
                        n = n.saturating_sub(st.retainer_damage_close(l, m, o));
                    }
                }
                // Carolina Vález: immune to retainers' damage; Eyes of Blades
                // [AUS][CEL]: none has an effect.
                let target = c.sides[1 - i].minion;
                let immune =
                    st.printed_mod(target, cards::Stat::NoRetainerDamage, Default::default()) > 0
                        || c.sides[1 - i].untouchable_round;
                if immune {
                    n = 0;
                }
                for (_, w, strength) in uses {
                    let weapon_immune = immune
                        || st.weapon_damage_immune(target, Some(st.cards[w.index()].card))
                        || c.sides[1 - i].weapon_proof;
                    retainer_weapon_use(st, c, i, w, strength, weapon_immune, &mut retainer_spent);
                }
                // Inflict: each damaging retainer takes its damage too.
                if n > 0 && c.sides[1 - i].reflects {
                    let striker = c.sides[i].minion;
                    for l in st.in_play_layers() {
                        let k = match l.modifier {
                            cards::Modifier::RetainerDamage(k) => k,
                            cards::Modifier::RetainerDamageClose { .. }
                                if c.range == Range::Close =>
                            {
                                st.retainer_damage_close(l, striker, c.sides[1 - i].minion)
                            }
                            _ => continue,
                        };
                        if k > 0 && st.cards[l.source.index()].host == Some(striker) {
                            retainer_hits.push((l.source, k, false, i));
                        }
                    }
                }
                // Dam the Heart's River: a retainer's damage too; Walks-With-
                // Might's less.
                if n > 0 {
                    n += c.sides[1 - i].more_damage_taken;
                    n = n.saturating_sub(st.damage_less_each(c.sides[1 - i].minion));
                }
                c.sides[1 - i].pending.add(n, false);
                c.sides[1 - i].from_retainers += n;
                // Winged Second: the strike it chose beside its side's,
                // as if at close range, read with its own side standing
                // in; a dodge avoiding it, prevented as a strike from the
                // opposing minion. Its weapon gone, no effect.
                if let Some(mut second) = c.sides[i].second_strike.take() {
                    let w = second.minion;
                    let armed = second.strike_source.is_none_or(|x| {
                        st.cards[x.index()].present() && st.cards[x.index()].host == Some(w)
                    });
                    let dodged = evades[1 - i]
                        && !st.undodgeable(w, second.strike_source)
                        && !second.undodgeable_strike
                        && !second.undodgeable_round
                        || c.sides[1 - i].untouchable_round;
                    let k = second
                        .strike
                        .filter(|k| matches!(k, StrikeKind::Hand { .. } | StrikeKind::Melee { .. }))
                        .filter(|_| armed && !dodged && st.minions[w.index()].ready());
                    if let Some(k) = k {
                        std::mem::swap(&mut c.sides[i], &mut second);
                        let range = std::mem::replace(&mut c.range, Range::Close);
                        let strength = c.strike_strength(st, self.action.as_ref(), i);
                        let hit = c.strike_hit(st, self.action.as_ref(), i, k, strength);
                        c.range = range;
                        std::mem::swap(&mut c.sides[i], &mut second);
                        if let Some(h) = hit {
                            c.sides[1 - i].strike_hit(h.n, h.aggravated, false);
                        }
                    }
                    c.sides[i].second_strike = Some(second);
                }
                // Environmental damage (Carrion Crows): dodge or not.
                let mut n = c.sides[i].environmental;
                if c.range == Range::Close {
                    n += c.sides[i].environmental_close;
                }
                if let Some((k, r)) = c.sides[i].environmental_round {
                    if r == c.round {
                        n += k;
                    }
                }
                n += c.sides[i]
                    .environmental_while
                    .iter()
                    .filter(|&&(card, _)| st.cards[card.index()].present())
                    .map(|&(_, k)| k)
                    .sum::<u8>();
                if let Some((k, r)) = c.sides[i].resolution_damage {
                    if r == c.round {
                        c.sides[1 - i].unpreventable += k + c.sides[1 - i].more_damage_taken;
                    }
                }
                // Blissful Agony [val]: environmental, through a dodge (RTR
                // 19970630, RTR 19941109).
                let k = c.sides[i].resolution_damage_close;
                if k > 0 && c.range == Range::Close {
                    c.sides[1 - i].unpreventable += k + c.sides[1 - i].more_damage_taken;
                }
                // Dam the Heart's River: environmental damage too (ANK
                // 20181128); Walks-With-Might's less.
                if n > 0 {
                    n += c.sides[1 - i].more_damage_taken;
                    n = n.saturating_sub(st.damage_less_each(c.sides[1 - i].minion));
                }
                c.sides[1 - i].pending.add(n, false);
                // Fear of the Void Below [DAI]: dodge or not.
                let k = c.sides[i].discards_each_round;
                if k > 0 {
                    c.discards_due.push((c.sides[1 - i].seat, k));
                }
            }
        }
        for s in &mut c.sides {
            s.self_damage = 0;
        }
        // Breath of the Dragon at close range, Burst of Sunlight at any: the
        // striker takes its environmental aggravated damage, dodged or not
        // (LSJ 19970801, ANK 20221212).
        for (i, strike) in strikes.iter().enumerate() {
            let Some((n, close_only, aggravated)) = c.sides[i].self_strike_damage.take() else {
                continue;
            };
            if strike.is_some() && n > 0 && (!close_only || c.range == Range::Close) {
                c.sides[i].pending.add(n, aggravated);
                c.sides[i].self_damage += n;
            }
        }
        // Zip Gun, Bomb: its bearer takes environmental damage as it
        // strikes with it, once each combat; a weapon gone before its strike
        // resolves deals none (LSJ 19970801, LSJ 20100310).
        for (i, strike) in strikes.iter().enumerate() {
            if let Some(w) = c.sides[i].strike_source.filter(|_| strike.is_some()) {
                let n = cards::lookup(st.cards[w.index()].card).and_then(|d| {
                    d.abilities
                        .iter()
                        .flat_map(|m| m.effects)
                        .find_map(|e| match e {
                            Effect::BearerDamageOncePerCombat(n) => Some(*n),
                            _ => None,
                        })
                });
                if let Some(n) =
                    n.filter(|_| st.cards[w.index()].present() && !c.bearer_damaged.contains(&w))
                {
                    c.sides[i].pending.add(n, false);
                    c.sides[i].self_damage += n;
                    c.bearer_damaged.push(w);
                }
            }
        }
        // This pair's damage from the opposing strikes, apart.
        for s in &mut c.sides {
            s.strike_damage = Damage::default();
        }
        c.abilities_used_exchange.clear();
        c.played_exchange.clear();
        // A dodge has no effect on a strike that cannot be dodged
        // (Aggressive Corpse, Dust Up [ani]; LSJ 20030902-2).
        let dodged: [bool; 2] = std::array::from_fn(|i| {
            evades[1 - i]
                && !st.undodgeable(c.sides[i].minion, c.sides[i].strike_source)
                && !c.sides[i].undodgeable_strike
                && !c.sides[i].undodgeable_round
        });
        // A strike at the vampire with no effect on it: Eyes of Blades
        // [AUS][CEL] (its cards too), Gemini's Mirror [OBF] on a tails, a
        // coin each strike, heads ending it (its cards not: LSJ 20031118).
        // Not a dodge: an undodgeable strike too.
        let mut void = [false; 2];
        for i in 0..2 {
            let j = 1 - i;
            let Some(k) = strikes[i] else { continue };
            if matches!(k, StrikeKind::Dodge | StrikeKind::CombatEnds { .. })
                || c.sides[i].aimed_aside()
            {
                continue;
            }
            let on_cards = matches!(
                k,
                StrikeKind::BurnEquipment { .. }
                    | StrikeKind::RangedBurnEquipment
                    | StrikeKind::StealEquipment
                    | StrikeKind::BurnWeapon
            );
            if c.sides[j].untouchable_round {
                void[i] = true;
            } else if c.sides[j].mirror && !on_cards {
                if self.rng.below(2) == 0 {
                    void[i] = true;
                } else {
                    c.sides[j].mirror = false;
                }
            }
        }
        // Does the strike land — in range, not dodged, not aimed at a
        // retainer?
        let lands: [bool; 2] = std::array::from_fn(|i| {
            !c.sides[i].aimed_aside()
                && !dodged[i]
                && !void[i]
                && match strikes[i] {
                    Some(StrikeKind::Hand { .. } | StrikeKind::Melee { .. }) => {
                        close || c.sides[i].as_ranged
                    }
                    Some(
                        StrikeKind::Damage { ranged, .. }
                        | StrikeKind::StealBlood { ranged, .. }
                        | StrikeKind::CardEffect { ranged },
                    ) => ranged || close || c.sides[i].as_ranged,
                    // A strike works at close range unless it says ranged
                    // (owner, 2026-09-26: rules-qa 21.1).
                    Some(
                        StrikeKind::TorporOrBurn
                        | StrikeKind::Torpor { .. }
                        | StrikeKind::Corrupt
                        | StrikeKind::StealOpponent { .. },
                    ) => close,
                    Some(
                        StrikeKind::BurnWeapon
                        | StrikeKind::RangedBurnEquipment
                        | StrikeKind::RangedStrength { .. }
                        | StrikeKind::BurnLife { .. }
                        | StrikeKind::Area { .. }
                        | StrikeKind::CapacityGap { .. }
                        | StrikeKind::ChosenWeaponDamage { .. },
                    ) => true,
                    Some(StrikeKind::ChosenWeaponPoolCost) => close || c.sides[i].as_ranged,
                    Some(StrikeKind::BurnEquipment { .. } | StrikeKind::StealEquipment) => close,
                    Some(StrikeKind::Dodge | StrikeKind::CombatEnds { .. }) | None => false,
                }
        });
        let mut taken_cards: Vec<(CardId, MinionId)> = Vec::new();
        for (i, &landed) in lands.iter().enumerate() {
            let (m, foe) = (c.sides[i].minion, c.sides[1 - i].minion);
            if let Some(n) = c.sides[i].liquefy_rider.take().filter(|_| landed) {
                if st.minions[foe.index()].is_ally() {
                    c.sides[1 - i].sent_to_torpor = true;
                } else if st.younger_by(foe, m, st.minions[m.index()].owner) {
                    c.landed.push(Landed::Liquefy(foe, n));
                }
            }
            // Burned after use, dodged too; a no-op on an ally.
            if let Some(n) = c.sides[i].distill_rider.take() {
                if let Some(w) = c.sides[i].strike_source {
                    let on = landed && st.minions[foe.index()].is_vampire();
                    c.landed.push(Landed::Distill(on.then_some((foe, n)), w));
                }
            }
            if std::mem::take(&mut c.sides[i].diablerie_rider)
                && landed
                && st.younger_by(foe, m, st.minions[m.index()].owner)
            {
                c.diablerie = Some((m, foe));
                c.round_over = true;
            }
            if std::mem::take(&mut c.sides[i].stuns_on_hit) && landed {
                c.landed.push(Landed::Stun(foe));
            }
            // Escaped Mental Patient: a dodged or voided strike resolved
            // too, without effect on the opposing minion (rules-qa 122.62).
            if std::mem::take(&mut c.sides[i].burn_self_rider)
                && strikes[i].is_some()
                && !c.burn_self_at_end.contains(&m)
            {
                c.burn_self_at_end.push(m);
            }
            // Absorb the Mind [MYT]: still on the opposing minion, its
            // Discipline still not superior on the striker (LSJ
            // 20011205-2).
            if let Some(w) = c.sides[i].steal_card_on_hit.take().filter(|_| landed) {
                let wc = &st.cards[w.index()];
                if wc.present()
                    && wc.host == Some(foe)
                    && st
                        .card_discipline(w)
                        .is_some_and(|d| st.discipline_level(m, d) < 2)
                {
                    taken_cards.push((w, m));
                }
            }
            // Pounce: landing, no more strike this round; dodged, the
            // striker's environmental damage and the opposing press (LSJ
            // 19970801, TOM 19960521).
            if std::mem::take(&mut c.sides[i].bars_strikes_on_hit) && landed {
                c.sides[1 - i].no_strike_round = Some(c.round);
            }
            let n = std::mem::take(&mut c.sides[i].dodged_rider);
            if n > 0 && dodged[i] && strikes[i].is_some() {
                c.sides[i].pending.add(n, false);
                c.sides[i].self_damage += n;
                c.sides[1 - i].presses += 1;
            }
            // Autonomic Mastery [DOM]: "unless it is dodged".
            if dodged[i] && c.sides[i].ends_unless_dodged {
                c.sides[i].ends_combat_after = false;
            }
            if std::mem::take(&mut c.sides[i].burns_ally_on_hit)
                && landed
                && st.minions[c.sides[1 - i].minion.index()].is_ally()
            {
                c.sides[1 - i].sent_to_torpor = true;
            }
        }
        // Smite: its strike resolving, dodged or not, burns the electronic
        // equipment on both combatants, every Smite's flag cleared.
        let smites = [0, 1].map(|i| std::mem::take(&mut c.sides[i].burns_electronic));
        let electronic: Vec<MinionId> = if (0..2).any(|i| smites[i] && strikes[i].is_some()) {
            vec![c.sides[0].minion, c.sides[1].minion]
        } else {
            Vec::new()
        };
        // A card the strike puts on the opposing minion, as it lands (else
        // it stays in the ash heap).
        let mut placed: Vec<(Held, MinionId)> = Vec::new();
        for (i, &landed) in lands.iter().enumerate() {
            if let Some(h) = c.sides[i].held.take() {
                let foe = c.sides[1 - i].minion;
                // "A minion can have only one" (Scorpion's Touch): still
                // played, not put on (rules-qa 99.2).
                let one = std::mem::take(&mut c.sides[i].held_only_one);
                if landed && !(one && st.holds_its_name(foe, h.card)) {
                    placed.push((h, foe));
                }
            }
            // Dodged or voided, the strike resolved: placed (rules-qa
            // 76.10, 122.62).
            if let Some(h) = c.sides[i].held_self.take() {
                placed.push((h, c.sides[i].minion));
            }
        }
        // A weapon put on the opposing vampire as its strike lands, becoming
        // another card (Enhanced Coagulant); dodged, it stays (ANK
        // 20220923).
        let mut becoming: Vec<(CardId, MinionId)> = Vec::new();
        for (i, &landed) in lands.iter().enumerate() {
            let opp = c.sides[1 - i].minion;
            if let Some(w) = c.sides[i].strike_source {
                // A weapon inflicting no damage (Blood Rage) still moves.
                if landed
                    && st.minions[opp.index()].is_vampire()
                    && source_rider(st, Some(w), Effect::BecomesOnOpponent)
                {
                    becoming.push((w, opp));
                }
            }
        }
        // Strike riders fire as the strike lands (LSJ 20040928) and reach
        // the weapon strikes resolving with it (ANK 20170519): Blood Rage,
        // Soul Burn.
        for (i, &landed) in lands.iter().enumerate() {
            let j = 1 - i;
            let s = &c.sides[i];
            if !(s.fortitude_proof || s.nullifies_weapons || s.equipment_proof) {
                continue;
            }
            if landed {
                let (fp, nw, ep) = (s.fortitude_proof, s.nullifies_weapons, s.equipment_proof);
                // "The opposing vampire's" weapons: not an ally's.
                let vampire = !st.minions[c.sides[j].minion.index()].is_ally();
                c.sides[j].no_fortitude_prevention |= fp;
                c.sides[j].no_equipment_prevention |= ep;
                c.sides[j].weapons_harmless |= nw && vampire;
            }
        }
        // Death of the Drum: landed, this round's prevention barred but by
        // cards requiring its Disciplines (LSJ 20050628).
        for (i, &landed) in lands.iter().enumerate() {
            if let Some(only) = c.sides[i].preventable_only_by.filter(|_| landed) {
                c.sides[1 - i].prevention_only_by = Some(only);
            }
        }
        // Weapon strikes that inflict no damage this round; Darkling
        // Trickery [MYT]'s, that strike.
        let harmless: [bool; 2] = std::array::from_fn(|i| {
            (c.sides[i].weapons_harmless || c.sides[i].strike_harmless)
                && c.sides[i]
                    .strike_source
                    .is_some_and(|w| cards::is_weapon(st.cards[w.index()].card))
        });
        // Weapon strikes the opposing minion is immune to: inflicted, never
        // successfully, none lands on it (rules-qa 116.138), any damage the
        // strike adds included (Mictlantecuhtli; TOM 19960225); its retainers
        // still hit.
        let weapon_proof: [bool; 2] = std::array::from_fn(|i| {
            c.sides[i]
                .strike_source
                .map(|w| st.cards[w.index()].card)
                .filter(|&w| cards::is_weapon(w))
                .is_some_and(|w| st.weapon_damage_immune(c.sides[1 - i].minion, Some(w)))
        });
        let mut steals = [0u8; 2];
        let mut life_burns: Vec<(MinionId, u8)> = Vec::new();
        // Contagion [DAI]: the striking sides whose corruption lands.
        let mut corrupts: Vec<usize> = Vec::new();
        // Coma [DEM]: the vampires that do not unlock as normal next.
        let mut comatose: Vec<MinionId> = Vec::new();
        let mut burn_weapons: Vec<CardId> = Vec::new();
        // Strikers whose strike burned an equipment (Aye, rules-qa 109.6).
        let mut equipment_burners: Vec<MinionId> = Vec::new();
        // Fast Hands: (weapon, striker) to move as the strikes land.
        let mut stolen_equipment: Vec<(CardId, MinionId)> = Vec::new();
        // Dagger: (struck side, weapon) watched for prevention.
        let mut dagger_watch: Vec<(usize, CardId)> = Vec::new();
        // Weapons losing counters per damage inflicted (Weighted Walking
        // Stick): the card and the points.
        let mut counter_hits: Vec<(CardId, u8)> = Vec::new();
        let struck_before = [c.sides[0].struck_round, c.sides[1].struck_round];
        let ammo = c.ammo.clone();
        for i in 0..2 {
            let j = 1 - i;
            let Some(k) = strikes[i] else {
                continue;
            };
            // Putrefaction [THN]: each strike it makes, dodged or not.
            let rot: u8 = st
                .borne(c.sides[i].minion)
                .map(|l| match l.modifier {
                    cards::Modifier::HostDamagedWhenStriking(n) => n,
                    _ => 0,
                })
                .sum();
            c.sides[i].unpreventable += rot;
            // "Burn after use" (Waxen Poetica, Molotov Cocktail): its strike
            // resolved, dodged too (owner: rules-qa 84.2); one combat ended
            // before never got here.
            if let Some(w) = c.sides[i]
                .strike_source
                .filter(|&w| source_rider(st, Some(w), Effect::BurnAfterStrike))
            {
                burn_weapons.push(w);
            }
            // Dragon's Breath Rounds: the gun burned after its strike
            // resolution, dodged too; not if combat ended first (LSJ
            // 19981006, LSJ 20001127-2).
            let breath = |w: CardId| {
                ammo.iter().find_map(|&(g, a)| match a {
                    cards::Ammo::AggravatedDamage { n } if g == w => Some(n),
                    _ => None,
                })
            };
            if let Some(w) = c.sides[i].strike_source.filter(|&w| breath(w).is_some()) {
                burn_weapons.push(w);
            }
            // Dagger: its resolved strike, dodged too.
            if let Some(w) = c.sides[i].strike_source {
                if strike_rider(st, w, k, Effect::BurnIfDamagePrevented) {
                    dagger_watch.push((j, w));
                }
                if let Some(d) = all_prevented_rider(st, w) {
                    c.sides[j].all_prevented_watch = Some((w, d));
                    c.sides[j].strike_prevented_by = (0, 0);
                }
                if strike_rider(st, w, k, Effect::OutOfPlayUntilActionEnd) {
                    c.sides[i].out_after = Some(w);
                }
            }
            if let Some(w) = c.sides[i]
                .strike_source
                .filter(|w| cards::is_weapon(st.cards[w.index()].card))
            {
                c.sides[i].used_weapons.push(w);
            }
            // "After the bearer strikes with this gun" (AK-47; Caseless
            // Rounds on it): struck, dodged or not; one limited
            // additional-strike source a round.
            if let Some(w) = c.sides[i].strike_source {
                if (source_rider(st, Some(w), Effect::AdditionalStrikeWithSource)
                    || c.ammo.contains(&(w, cards::Ammo::CaselessRounds)))
                    && !c.sides[i].limited_used
                {
                    c.sides[i].additional += 1;
                    c.sides[i].limited_used = true;
                    c.sides[i].additional_with = Some(w);
                }
            }
            // Valerius Maior: after a strike card his requirements take,
            // dodged or not, the same limit.
            let like = cards::Stat::StrikeGrantsLikeStrike;
            if c.sides[i].strike_play.is_some()
                && !c.sides[i].limited_used
                && st.printed_in_play(like)
                && st.printed_mod(
                    c.sides[i].minion,
                    like,
                    crate::state::PrintedCtx {
                        card: c.sides[i].strike_play,
                        ..Default::default()
                    },
                ) > 0
            {
                c.sides[i].additional += 1;
                c.sides[i].limited_used = true;
                c.sides[i].additional_like = Some(like);
            }
            let dodged = dodged[i] || void[i];
            // Blood of the Cobra: a fixed-damage strike reaches at long range,
            // a hand or melee weapon's damage at close only (RTR 20010711).
            let close_i = close
                || c.sides[i].as_ranged
                    && matches!(k, StrikeKind::Damage { .. })
                    && !c.sides[i].strike_source.is_some_and(|w| st.melee_weapon(w));
            // Mayaparisatya [chi]: the opposing weapons inflict no damage
            // on it, none inflicted (not an immunity).
            let harmless_i = harmless[i]
                || c.sides[j].weapon_proof
                    && c.sides[i]
                        .strike_source
                        .is_some_and(|w| cards::is_weapon(st.cards[w.index()].card));
            // Strike at the True Flesh: the normal damage this weapon's
            // strike adds, preventable only by equipment or strikes.
            let hardened = c.sides[i].strike_source.is_some_and(|w| {
                c.sides[i]
                    .weapon_round
                    .iter()
                    .any(|&(x, .., h)| x == w && h)
            });
            let normal_before = c.sides[j].pending.normal;
            // Aimed at a retainer: a dodge does not protect it (rulebook
            // "Dodge"); gone or moved by now, the strike has no effect.
            if let Some(r) = c.sides[i].strike_at {
                let rc = &st.cards[r.index()];
                // Shell Break: no non-aggravated damage inflicted on it.
                let spared = |aggravated: bool| !aggravated && st.retainer_immune_non_aggravated(r);
                if rc.present() && rc.host == Some(c.sides[j].minion) {
                    match k {
                        StrikeKind::Damage { .. } if harmless[i] => {}
                        StrikeKind::Damage { aggravated, .. } if spared(aggravated) => {}
                        StrikeKind::Damage { n, ranged, .. } => {
                            let more =
                                ranged_bonus(st, c, i, ranged, cards::Stat::RangedStrikeDamage);
                            // Coagulate Blood: the opposing minion an ally,
                            // its retainer aimed at (advanced rules §4.2.3).
                            let ally = if n > 0 && st.minions[c.sides[j].minion.index()].is_ally() {
                                c.sides[i].plus_vs_ally as i32
                            } else {
                                0
                            };
                            retainer_hits.push((
                                r,
                                (n as i32 + more + ally).max(0) as u8,
                                false,
                                i,
                            ));
                        }
                        StrikeKind::StealBlood { n, ranged } => {
                            let more =
                                ranged_bonus(st, c, i, ranged, cards::Stat::RangedStrikeSteal);
                            retainer_hits.push((r, (n as i32 + more).max(0) as u8, true, i));
                        }
                        StrikeKind::RangedStrength { .. } if !harmless[i] => {
                            if let Some(h) = c
                                .strike_hit(st, self.action.as_ref(), i, k, strength[i])
                                .filter(|h| !spared(h.aggravated))
                            {
                                retainer_hits.push((r, h.n, false, i));
                            }
                        }
                        // Target Retainer: a hand or melee weapon strike at
                        // close range.
                        StrikeKind::Hand { .. } | StrikeKind::Melee { .. }
                            if close && !harmless[i] =>
                        {
                            if let Some(h) = c
                                .strike_hit(st, self.action.as_ref(), i, k, strength[i])
                                .filter(|h| !spared(h.aggravated))
                            {
                                retainer_hits.push((r, h.n, false, i));
                            }
                        }
                        _ => {}
                    }
                }
                continue;
            }
            // Aimed at the opposing Winged Second, as at a retainer: a dodge
            // does not protect it; gone or in torpor by now, no effect.
            if c.sides[i].strike_at_second {
                let second = c.sides[j].second.filter(|&w| st.minions[w.index()].ready());
                if let Some(w) = second {
                    match k {
                        StrikeKind::Damage {
                            n,
                            ranged,
                            aggravated,
                        } if !harmless[i] => {
                            let more =
                                ranged_bonus(st, c, i, ranged, cards::Stat::RangedStrikeDamage);
                            let n = (n as i32 + more).max(0) as u8;
                            second_hits.push((w, n, aggravated, false, i));
                        }
                        StrikeKind::StealBlood { n, ranged } => {
                            let more =
                                ranged_bonus(st, c, i, ranged, cards::Stat::RangedStrikeSteal);
                            let n = (n as i32 + more).max(0) as u8;
                            second_hits.push((w, n, false, true, i));
                        }
                        StrikeKind::RangedStrength { .. } if !harmless[i] => {
                            if let Some(h) =
                                c.strike_hit(st, self.action.as_ref(), i, k, strength[i])
                            {
                                second_hits.push((w, h.n, h.aggravated, false, i));
                            }
                        }
                        StrikeKind::Hand { .. } | StrikeKind::Melee { .. }
                            if close && !harmless[i] =>
                        {
                            if let Some(h) =
                                c.strike_hit(st, self.action.as_ref(), i, k, strength[i])
                            {
                                second_hits.push((w, h.n, h.aggravated, false, i));
                            }
                        }
                        _ => {}
                    }
                }
                continue;
            }
            // A strike the opposing minion is immune to, not dodged: none
            // lands, but it is inflicted (rules-qa 116.138).
            let ignored = if strike_reaches(k, close_i, harmless_i) && !dodged {
                c.immune_hit(st, self.action.as_ref(), i, k, strength[i])
            } else {
                0
            };
            if ignored > 0 {
                c.sides[j].immune_hit(ignored);
                if let Some(w) = c.sides[i].strike_source.filter(|&w| {
                    matches!(k, StrikeKind::Melee { .. })
                        && source_rider(st, Some(w), Effect::CountersPerDamage)
                }) {
                    counter_hits.push((w, ignored));
                }
            }
            match k {
                StrikeKind::Hand { .. } => {
                    if strike_reaches(k, close_i, harmless_i) && !dodged && !weapon_proof[i] {
                        let h = c.strike_hit(st, self.action.as_ref(), i, k, strength[i]);
                        let h = h.expect("a damage strike");
                        c.sides[j].strike_hit(h.n, h.aggravated, false);
                        c.sides[j].guard_hit(h.n);
                        // Inflict: the amount on the striker too, normal
                        // (owner, rules-qa 102.15), prevented or not, an
                        // immunity's too (116.44); King of the Mountain
                        // [FOR] this round, each copy.
                        let times = c.sides[j].reflects as u8 + c.sides[j].reflects_hand_round;
                        for _ in 0..times {
                            c.sides[i].pending.add(h.n + ignored, false);
                        }
                    }
                    // Forearm Block: this hand strike's damage, prevented as
                    // it resolves (RTR 20041202), the shield spent.
                    if strike_reaches(k, close_i, harmless_i) && !dodged {
                        let n = std::mem::take(&mut c.sides[j].hand_shield);
                        if n > 0 {
                            c.sides[j].prevent_strike(n, true);
                        }
                    }
                }
                StrikeKind::Melee { .. } => {
                    if strike_reaches(k, close_i, harmless_i) && !dodged && !weapon_proof[i] {
                        let h = c.strike_hit(st, self.action.as_ref(), i, k, strength[i]);
                        let StrikeHit { n, aggravated, .. } = h.expect("a damage strike");
                        c.sides[j].strike_hit(n, aggravated, false);
                        c.sides[j].guard_hit(n);
                        if !aggravated
                            && cleaves(self.action.as_ref(), c.sides[i].strike_source) > 0
                        {
                            c.sides[j].cleaved_hit += n;
                        }
                        // Meat Hook: once each combat, a hit at close range
                        // not dodged.
                        if let Some(w) = c.sides[i].strike_source.filter(|w| {
                            !c.hit_presses_had.contains(w)
                                && st.layers.iter().any(|l| {
                                    l.source == *w
                                        && l.modifier == cards::Modifier::ContinuePressOnHitOnce
                                })
                        }) {
                            c.hit_presses_had.push(w);
                            c.sides[i].continue_presses += 1;
                        }
                        let mend_cost = c.sides[i].strike_source.and_then(|w| {
                            st.layers.iter().find_map(|l| match l.modifier {
                                cards::Modifier::MendingCost(k) if l.source == w => Some(k),
                                _ => None,
                            })
                        });
                        if let Some(k) = mend_cost {
                            if aggravated {
                                c.sides[j].costly_aggravated += n;
                            } else {
                                c.sides[j].costly_hit += n;
                            }
                            c.sides[j].mend_cost = k;
                        }
                        // Inflict: the amount on the striker too, normal
                        // (owner, rules-qa 102.15), prevented or not.
                        if c.sides[j].reflects {
                            c.sides[i].pending.add(n, false);
                        }
                        // Inflicted, prevented or not (LSJ 20100519).
                        if let Some(w) = c.sides[i].strike_source {
                            if source_rider(st, Some(w), Effect::CountersPerDamage) {
                                counter_hits.push((w, n));
                            }
                        }
                    }
                }
                StrikeKind::Damage { .. }
                | StrikeKind::CapacityGap { .. }
                | StrikeKind::ChosenWeaponDamage { .. }
                | StrikeKind::ChosenWeaponPoolCost => {
                    let reaches = strike_reaches(k, close_i, harmless_i) && !weapon_proof[i];
                    // Hálito Negro: its retainers' damage through a dodge
                    // (rulebook "Dodge"; rules-qa 113.86).
                    let r = c.sides[i].retainer_strike_damage;
                    let r_aggravated = c.sides[i].retainer_strike_aggravated;
                    // Body of Sun: the striker's own retainers whatever the
                    // opposing minion does (a dodge protects only its side).
                    let own = c.sides[i].retainer_strike_own;
                    if reaches && r > 0 {
                        for (ri, rc) in st.cards.iter().enumerate() {
                            let id = CardId(ri as u32);
                            let opposing = rc.host == Some(c.sides[j].minion) && !void[i];
                            // Charnas the Imp on the striker: spared (LSJ
                            // 19971201's example; RTR 19941109).
                            let mine = own
                                && rc.host == Some(c.sides[i].minion)
                                && !st.immune_to_employer(id, c.sides[i].minion);
                            if rc.present()
                                && (opposing || mine)
                                && st.is_retainer(id)
                                && (r_aggravated || !st.retainer_immune_non_aggravated(id))
                            {
                                retainer_hits.push((id, r, false, i));
                            }
                        }
                    }
                    if reaches && !dodged {
                        let h = c.strike_hit(st, self.action.as_ref(), i, k, strength[i]);
                        let StrikeHit { n, aggravated, .. } = h.expect("a damage strike");
                        let gun = c.sides[i]
                            .strike_source
                            .is_some_and(|w| cards::is_gun(st.cards[w.index()].card));
                        let black_hand = c.sides[i].unpreventable_if_black_hand
                            && st.is_black_hand(c.sides[i].minion);
                        if black_hand
                            || c.sides[i].unpreventable_strike
                            || source_rider(
                                st,
                                c.sides[i].strike_source,
                                Effect::UnpreventableStrike,
                            )
                        {
                            // Dam the Heart's River: a damaging strike's
                            // too (RTR 19960221).
                            let n = if n > 0 {
                                n + c.sides[j].more_damage_taken
                            } else {
                                0
                            };
                            if aggravated {
                                c.sides[j].unpreventable_aggravated += n;
                                c.sides[j].struck_round_aggravated =
                                    c.sides[j].struck_round_aggravated.saturating_add(n);
                            } else {
                                c.sides[j].unpreventable += n;
                            }
                            c.sides[j].struck_round = c.sides[j].struck_round.saturating_add(n);
                        } else {
                            if c.sides[i].never_aggravated {
                                c.sides[j].keep_normal += n;
                            }
                            c.sides[j].strike_hit(n, aggravated, gun);
                            // Eruption of Vitae [QUI]: one strike, Dam the
                            // Heart's River's +1 once.
                            let x = c.sides[i].strike_extra_normal;
                            if x > 0 && n > 0 {
                                let dam = std::mem::take(&mut c.sides[j].more_damage_taken);
                                c.sides[j].strike_hit(x, false, false);
                                c.sides[j].more_damage_taken = dam;
                            }
                        }
                        // Dragon's Breath Rounds: +n aggravated beside the
                        // gun's own, none on a strike dealing none (LSJ
                        // 20030419-2, RTR 19960221).
                        if let Some(k) = c.sides[i].strike_source.and_then(breath).filter(|_| n > 0)
                        {
                            c.sides[j].strike_hit(k, true, true);
                        }
                    }
                }
                // Eye of Unforgiving Heaven: the opposing minion unless
                // dodged, its demon retainers regardless (a dodge spares
                // the dodger only; owner, 2026-11-10); the striking vampire
                // and its own demon retainers regardless, its part in its
                // own pending; the striker's bonuses on each (rules-qa
                // 113.87).
                StrikeKind::Area { n, self_normal } => {
                    let n = c.area_damage(st, i, n);
                    let demons = |h: MinionId| {
                        st.cards
                            .iter()
                            .enumerate()
                            .filter(move |(ri, rc)| {
                                rc.present()
                                    && rc.host == Some(h)
                                    && st.card_in_play_matches(
                                        CardId(*ri as u32),
                                        cards::CardFilter::Labeled(
                                            crate::library::CardType::Retainer,
                                            Label::Demon,
                                        ),
                                    )
                            })
                            .map(|(ri, _)| CardId(ri as u32))
                            .collect::<Vec<_>>()
                    };
                    if !dodged {
                        let h = c.strike_hit(st, self.action.as_ref(), i, k, strength[i]);
                        let hit = h.expect("a damage strike");
                        if hit.n > 0 {
                            c.sides[j].strike_hit(hit.n, hit.aggravated, false);
                        }
                    }
                    for r in demons(c.sides[j].minion) {
                        retainer_hits.push((r, n, false, i));
                    }
                    let me = c.sides[i].minion;
                    if st.minions[me.index()].is_vampire() {
                        c.sides[i].pending.add(n, !self_normal);
                        c.sides[i].self_damage += n;
                    }
                    for r in demons(me) {
                        retainer_hits.push((r, n, false, i));
                    }
                }
                // Earthshock: strength damage at any range.
                StrikeKind::RangedStrength { .. } => {
                    if strike_reaches(k, close_i, harmless_i) && !dodged && !weapon_proof[i] {
                        let h = c.strike_hit(st, self.action.as_ref(), i, k, strength[i]);
                        let StrikeHit { n, aggravated, .. } = h.expect("a damage strike");
                        c.sides[j].strike_hit(n, aggravated, false);
                    }
                }
                // Argent Baton: life burned, not damage.
                StrikeKind::BurnLife { n } => {
                    if !dodged {
                        life_burns.push((c.sides[j].minion, n));
                    }
                }
                StrikeKind::StealBlood { n, ranged } => {
                    if (ranged || close) && !dodged {
                        let ctx = crate::state::PrintedCtx {
                            opponent: Some(c.sides[j].minion),
                            card: c.sides[i].strike_play,
                            ..Default::default()
                        };
                        let more = ranged_bonus(st, c, i, ranged, cards::Stat::RangedStrikeSteal)
                            + st.printed_mod(c.sides[i].minion, cards::Stat::StrikeSteal, ctx);
                        let n = (n as i32 + more).max(0) as u8;
                        steals[i] = n.min(self.state.minions[c.sides[j].minion.index()].blood);
                        // Tunnel Runner: a vampire stealing its life takes
                        // as much environmental damage, with the strikes.
                        let (taker, from) = (c.sides[i].minion, c.sides[j].minion);
                        if st.minions[taker.index()].is_vampire()
                            && st.minions[from.index()].is_ally()
                            && st.bears(from, cards::Modifier::StealersTakeDamage)
                        {
                            c.sides[i].pending.add(steals[i], false);
                        }
                    }
                }
                StrikeKind::TorporOrBurn => {
                    if close && !dodged {
                        c.sides[j].sent_to_torpor = true;
                    }
                }
                StrikeKind::Corrupt => {
                    if close && !dodged {
                        corrupts.push(i);
                    }
                }
                // Taken as the round's damage is done (`apply_damage`).
                StrikeKind::StealOpponent { at_most } => {
                    if close && !dodged {
                        c.sides[i].steals_opponent = Some(at_most);
                    }
                }
                // Coma: a vampire only, wounded as it is sent.
                StrikeKind::Torpor { skip_unlock } => {
                    if close && !dodged && st.minions[c.sides[j].minion.index()].is_vampire() {
                        c.sides[j].sent_to_torpor = true;
                        let w = c.sides[i].strike_source;
                        if source_rider(st, w, Effect::TransfersToTorporedOpponent) {
                            c.sides[i].transfer_on_torpor = w;
                        }
                        if skip_unlock {
                            comatose.push(c.sides[j].minion);
                        }
                    }
                }
                StrikeKind::BurnWeapon
                | StrikeKind::BurnEquipment { .. }
                | StrikeKind::RangedBurnEquipment => {
                    let reaches = !matches!(k, StrikeKind::BurnEquipment { .. }) || close;
                    // Fractured Armament [POT]: its damage beside.
                    if let StrikeKind::BurnEquipment { damage } = k {
                        if damage > 0 && !dodged && close {
                            if let Some(h) =
                                c.strike_hit(st, self.action.as_ref(), i, k, strength[i])
                            {
                                c.sides[j].strike_hit(h.n, h.aggravated, false);
                            }
                        }
                    }
                    if reaches {
                        if let Some(w) = c.sides[i].strike_weapon {
                            let wc = &st.cards[w.index()];
                            // A dodge spares no retainer (rulebook "Dodge";
                            // rules-qa 113.86).
                            let through = !dodged || !void[i] && st.is_retainer(w);
                            if through && wc.present() && wc.host == Some(c.sides[j].minion) {
                                burn_weapons.push(w);
                                // Aye counts equipment, not a retainer.
                                if LIBRARY[wc.card as usize]
                                    .types
                                    .contains(&crate::library::CardType::Equipment)
                                {
                                    equipment_burners.push(c.sides[i].minion);
                                }
                            }
                        }
                    }
                }
                StrikeKind::StealEquipment => {
                    if !dodged && close {
                        if let Some(w) = c.sides[i].strike_weapon {
                            let wc = &st.cards[w.index()];
                            if wc.present() && wc.host == Some(c.sides[j].minion) {
                                stolen_equipment.push((w, c.sides[i].minion));
                            }
                        }
                    }
                }
                StrikeKind::Dodge
                | StrikeKind::CombatEnds { .. }
                | StrikeKind::CardEffect { .. } => {}
            }
            if hardened {
                let added = c.sides[j].pending.normal.saturating_sub(normal_before);
                c.sides[j].hardened += added;
            }
        }
        // Blood Agony [qui]: spent by a hand or melee weapon strike, dodged
        // or not.
        for side in &mut c.sides {
            if side.hand_struck || side.melee_struck {
                side.aggravate_next_hm = false;
            }
        }
        // Contagion: the counter lands with the strike; the steal, if
        // reached, is the striker's Methuselah's choice after it resolves
        // (`Interrupt::StealForCorruption`, ending the combat).
        let corrupted: Vec<(SeatId, MinionId)> = corrupts
            .into_iter()
            .map(|i| {
                (
                    self.state.minions[c.sides[i].minion.index()].owner,
                    c.sides[1 - i].minion,
                )
            })
            .collect();
        for m in comatose {
            self.state.minions[m.index()].skip_unlock = true;
        }
        for (seat, t) in corrupted {
            self.corrupt_may_steal(seat, t);
        }
        let c = self.combat.as_mut().expect("combat context");
        // Simultaneous steals: amounts from the pre-strike state, capacity
        // applied after both moves (Theft of Vitae rulings).
        for (i, &n) in steals.iter().enumerate() {
            self.state.lose_blood(c.sides[1 - i].minion, n);
        }
        for (i, &n) in steals.iter().enumerate() {
            self.state.gain_blood(c.sides[i].minion, n);
            self.state
                .note_taken(c.sides[i].minion, c.sides[1 - i].minion, n);
        }
        // Darkness Within not ordered first: after the steals, before
        // damage is mended (LSJ 20051123); an ally's last life taken burns
        // it with the damage.
        for (card, foe) in drained {
            drain_one(&mut self.state, card, foe);
        }
        // Argent Baton: life burned as a steal is, an ally at 0 burned with
        // the damage's casualties.
        for (m, n) in life_burns {
            self.state.burn_blood(m, n);
        }
        // On the opposing Winged Second, out of the combat: blood (an
        // ally's life) stolen moves at once, damage resolves as damage out
        // of combat once the strikes are read.
        let mut second_damage = Vec::new();
        for (w, n, aggravated, steal, i) in second_hits {
            if !steal {
                second_damage.push((w, Some((n, aggravated))));
                continue;
            }
            let taken = n.min(self.state.minions[w.index()].blood);
            self.state.lose_blood(w, taken);
            self.state.gain_blood(c.sides[i].minion, taken);
            if self.state.minions[w.index()].is_ally() && self.state.minions[w.index()].blood == 0 {
                second_damage.push((w, None));
            }
        }
        // Damage to a retainer waits for prevention (Martyr's Resilience);
        // life stolen from it moves at once, becoming blood.
        let mut lifeless = Vec::new();
        for (r, n, steal, i) in retainer_hits {
            if !steal {
                c.retainer_pending.push((r, n));
                continue;
            }
            let card = &mut self.state.cards[r.index()];
            let taken = n.min(card.counters);
            card.counters -= taken;
            self.state.gain_blood(c.sides[i].minion, taken);
            if self.state.cards[r.index()].counters == 0 {
                lifeless.push(r);
            }
        }
        // An aimed strike dealing damage (Target Vitals): +n of its kind,
        // preventable with the rest (RTR 19970630; rules-qa 55.1
        // superseded); on one dealing none, no effect (RTR 19960221).
        for i in 0..2 {
            // Quick Jab: the excess over its cap ignored, the aim's too.
            let landed = c.sides[i].strike_damage.total();
            let aim = c.sides[1 - i].strike_cap.map_or(c.sides[1 - i].aim, |cap| {
                c.sides[1 - i].aim.min(cap.saturating_sub(landed))
            });
            if aim > 0 && c.sides[i].strike_damage.total() > 0 {
                let aggravated = c.sides[i].strike_damage.aggravated > 0;
                if aggravated {
                    c.sides[i].struck_round_aggravated =
                        c.sides[i].struck_round_aggravated.saturating_add(aim);
                }
                c.sides[i].pending.add(aim, aggravated);
                c.sides[i].strike_damage.add(aim, aggravated);
                c.sides[i].struck_round = c.sides[i].struck_round.saturating_add(aim);
            }
        }
        // Improvised Flamethrower: a bearer struck at long range, the
        // damage prevented, ignored or not (LSJ 20040802).
        let mut backfired = Vec::new();
        if c.range == Range::Long {
            for (i, before) in struck_before.into_iter().enumerate() {
                if c.sides[i].struck_round > before {
                    backfired.extend(backfire(&self.state, c, i));
                }
            }
        }
        for (j, w) in dagger_watch {
            let dealt = c.sides[j].strike_damage.total();
            c.sides[j].prevented_watch = Some((w, dealt));
        }
        // Wooden Stake: what each strike inflicted, not dodged (a dodge
        // adds nothing), prevented or immune to it counting, as Haymaker's
        // "inflicts" (owner, 2026-11-12; rules-qa 116.74).
        let inflicted: [u8; 2] = std::array::from_fn(|i| {
            c.sides[1 - i]
                .struck_round
                .saturating_sub(struck_before[1 - i])
        });
        for (s, inflicted) in c.sides.iter_mut().zip(inflicted) {
            s.resolved_with = s.strike_source;
            s.resolved_inflicted = inflicted;
            s.set_strike(None);
            s.strike_at = None;
            s.preventing = s.pending.total() > 0;
        }
        for i in 0..2 {
            let on_retainer = c.retainer_damage_on(&self.state, i);
            c.sides[i].preventing |= on_retainer;
        }
        self.aggravate_vampires();
        for r in lifeless {
            self.burn_card_in_play(r);
        }
        for w in burn_weapons
            .into_iter()
            .chain(backfired)
            .chain(std::mem::take(&mut retainer_spent.burned))
        {
            self.burn_card_in_play(w);
        }
        for m in equipment_burners {
            if self.state.minions[m.index()].in_play {
                self.burn_one_burning(m);
            }
        }
        for (w, to) in stolen_equipment.into_iter().chain(taken_cards) {
            self.steal_equipment(w, to);
        }
        for (w, n) in counter_hits.into_iter().chain(retainer_spent.counters) {
            let card = &mut self.state.cards[w.index()];
            card.counters = card.counters.saturating_sub(n);
            if card.counters == 0 && card.in_play {
                self.burn_card_in_play(w);
            }
        }
        for (h, on) in placed {
            self.place_held(h, on);
        }
        let burned: Vec<CardId> = (0..self.state.cards.len())
            .map(|k| CardId(k as u32))
            .filter(|&id| {
                let card = &self.state.cards[id.index()];
                card.present()
                    && card.host.is_some_and(|h| electronic.contains(&h))
                    && LIBRARY[card.card as usize]
                        .labels
                        .contains(&crate::library::Label::Electronic)
            })
            .collect();
        for id in burned {
            self.burn_card_in_play(id);
        }
        for (w, on) in becoming {
            self.become_on(w, on);
        }
        // An ally's last life stolen: burned.
        for (w, hit) in second_damage {
            if !self.state.minions[w.index()].in_play {
                continue;
            }
            match hit {
                Some((n, aggravated)) => self.damage_out_of_combat(w, n, aggravated),
                None => self.burn_minion(w),
            }
        }
    }

    /// Card `w` moves onto vampire `on` and becomes its windowless mode:
    /// that mode's layers replace its own (Enhanced Coagulant).
    pub(crate) fn become_on(&mut self, w: CardId, on: MinionId) {
        let c = &self.state.cards[w.index()];
        if !c.present() || !self.state.minions[on.index()].in_play {
            return;
        }
        let def = cards::lookup(c.card).expect("definition");
        let Some(mi) = def.modes.iter().position(|m| m.windows.is_empty()) else {
            return;
        };
        self.state.layers.retain(|l| l.source != w);
        self.state.set_host(w, on);
        self.state.cards[w.index()].mode = mi as u8;
        self.push_mode_layers(w);
    }

    /// `h` may go on its minion: still there, with no card of its name.
    pub(crate) fn may_put_held(&self, h: Held) -> bool {
        self.state.minions[h.minion.index()].present()
            && !self.state.holds_its_name(h.minion, h.card)
    }

    /// The card goes on minion `on`, if still in play, out of the ash heap
    /// (rules-qa 47.1); gone from there, an effect-only stand-in.
    pub(crate) fn place_held(&mut self, h: Held, on: MinionId) {
        self.place_held_at(h, on, None);
    }

    /// As `place_held`, on the card `on_card` in play on `on` (Forger's
    /// Hammer on its weapon).
    pub(crate) fn place_held_at(&mut self, h: Held, on: MinionId, on_card: Option<CardId>) {
        if !self.state.minions[on.index()].in_play {
            return;
        }
        // The card itself, out of the ash heap (by its copy, else a copy
        // of it); none there, its effect alone (rules-qa 21.1).
        let ash = &mut self.state.seats[h.seat.index()].ash;
        let k = (0..ash.len())
            .rev()
            .find(|&k| *h.copy != crate::copies::CopyId::NONE && ash.copy(k) == *h.copy)
            .or_else(|| ash.iter().rposition(|&c| c == h.card));
        let taken = k.map(|k| ash.take(k));
        let copy = taken.map_or(crate::copies::CopyId::NONE, |t| t.1);
        let id = self.enter_play(crate::state::CardInPlay {
            by: Some(h.minion),
            counters: h.counters,
            effect_only: taken.is_none(),
            on_card,
            ..crate::state::CardInPlay::entering(h.card, copy, h.seat, Some(on), h.mode)
        });
        self.push_mode_layers(id);
        // Molotov Cocktail: for this combat, not usable this round.
        let ends = cards::burns_at_combat_end(h.card, h.mode);
        if let Some(c) = self.combat.as_mut() {
            c.placed_this_round.push(id);
            if ends {
                c.burn_at_end.push(id);
            }
        }
    }

    /// Delayed placements that will not happen — a strike that did not
    /// resolve, after-combat effects of a combat that continued: the cards
    /// stay in the ash heap.
    fn discard_held(&mut self, after_combat: bool) {
        let c = self.combat.as_mut().expect("combat context");
        for s in &mut c.sides {
            s.held = None;
            s.held_self = None;
        }
        if after_combat {
            c.redirect = None;
            c.redirect_first = None;
            c.illusion = None;
            c.lose_after_combat_effects(false);
        }
    }

    /// Dagger, its damage prevented: burned; its ranged strike resolved: out
    /// of play until the action ends, or the combat without one. Poker, every
    /// point of its strike prevented by the watched sources: burned.
    fn dagger_after_prevention(&mut self) {
        let c = self.combat.as_mut().expect("combat context");
        let mut burned = Vec::new();
        let mut out = Vec::new();
        for s in &mut c.sides {
            if let Some((w, dealt)) = s.prevented_watch.take() {
                if s.strike_damage.total() < dealt {
                    burned.push(w);
                }
            }
            // Poker: every point prevented, by those cards only; immunity
            // prevents nothing (rules-qa 116.138).
            if let Some((w, _)) = s.all_prevented_watch.take() {
                let (by, other) = std::mem::take(&mut s.strike_prevented_by);
                if by > 0 && other == 0 && s.strike_damage.total() == 0 {
                    burned.push(w);
                }
            }
            out.extend(s.out_after.take());
        }
        for w in burned {
            if self.state.cards[w.index()].present() {
                self.burn_card_in_play(w);
            }
        }
        for w in out {
            if !self.state.cards[w.index()].present() {
                continue;
            }
            self.state.cards[w.index()].out_of_play = true;
            match self.action.as_mut() {
                Some(a) => a.return_at_end.push(w),
                None => self
                    .combat
                    .as_mut()
                    .expect("combat context")
                    .return_at_end
                    .push(w),
            }
        }
    }

    /// Damage applied at once to both sides after prevention (rulebook
    /// "Damage Resolution"). True when the flow moved on: a rider (Fame)
    /// ousted a Methuselah (`combat_ousts`).
    pub(crate) fn apply_damage(&mut self) -> bool {
        let strikes = Cause::Effect(Source::Rule(Rule::Strikes));
        let moved = self.caused(strikes, Self::apply_damage_now);
        // Free Fight: its combatant left the ready region here, the swap
        // offered now, the newcomer going on from this point (owner,
        // rules-qa 124.89).
        if !moved
            && self
                .combat
                .as_ref()
                .is_some_and(|c| c.step != Step::EndOfRound)
            && self.offer_free_fight(true)
        {
            self.combat.as_mut().expect("combat context").free_fight_mid = true;
        }
        moved
    }

    /// Free Fight's newcomer in: mid-round, the round goes on where it
    /// was; at the round's end, a new round only if a press continued
    /// the combat (owner, rules-qa 124.89).
    pub(crate) fn free_fight_swapped(&mut self, seat: SeatId, m: MinionId) {
        self.become_combatant(seat, m);
        let c = self.combat.as_mut().expect("combat context");
        if !std::mem::take(&mut c.free_fight_mid) {
            self.new_round();
            return;
        }
        if !c.both_ready(&self.state) || self.state.combat_burn_wait.0.is_some() {
            return;
        }
        c.round_over = false;
        // The ended round's end window opened already: back to its press
        // step.
        if c.step == Step::EndOfRound {
            c.fresh_window(Step::Press);
            self.trap_presses();
            self.damage_presses();
            self.press_step_draws();
        }
    }

    /// Free Fight's swap declined as its combatant left: mid-round the
    /// round ends as it would; at the round's end the combat ends.
    pub(crate) fn free_fight_declined(&mut self) {
        let c = self.combat.as_mut().expect("combat context");
        if !std::mem::take(&mut c.free_fight_mid) {
            self.end_combat();
        }
    }

    /// Immune to non-aggravated damage: none lands, none successfully
    /// inflicted (Tye Cooper; rules-qa 116.138), aggravated damage it treats
    /// as normal too (Ex Nihilo, LSJ 20040120; advanced rules §4.5.5).
    fn clamp_immunities(&mut self) {
        let action_long: Vec<MinionId> = self
            .action
            .as_ref()
            .map_or(Vec::new(), |a| a.aggravated_as_normal.clone());
        let c = self.combat.as_mut().expect("combat context");
        for s in &mut c.sides {
            // Ignore the Searing Flames [DAI]: every source, unpreventable
            // too (LSJ 20010627, LSJ 20090304-1).
            if s.immune_aggravated_round {
                s.pending.aggravated = 0;
                s.pending.gun_aggravated = 0;
                s.unpreventable_aggravated = 0;
                s.strike_damage.aggravated = 0;
                s.strike_damage.gun_aggravated = 0;
            }
            if self.state.immune_non_aggravated(s.minion) {
                s.pending.normal = s.cleaved_hit.min(s.pending.normal);
                s.pending.gun = 0;
                s.unpreventable = 0;
                s.strike_damage.normal = 0;
                s.strike_damage.gun = 0;
                if s.aggravated_as_normal
                    || action_long.contains(&s.minion)
                    || self.state.printed_mod(
                        s.minion,
                        cards::Stat::AggravatedAsNormal,
                        Default::default(),
                    ) > 0
                    || self
                        .state
                        .bearer_always(s.minion, cards::Stat::AggravatedAsNormal)
                        > 0
                    || self
                        .state
                        .bearer_always(s.minion, cards::Stat::AggravatedAsNormalInCombat)
                        > 0
                {
                    s.pending.aggravated = 0;
                    s.pending.gun_aggravated = 0;
                    s.unpreventable_aggravated = 0;
                    s.strike_damage.aggravated = 0;
                    s.strike_damage.gun_aggravated = 0;
                } else if s.aggravated_as_normal_points > 0 {
                    let k = s.aggravated_as_normal_points.min(s.pending.aggravated);
                    s.pending.aggravated -= k;
                    s.pending.gun_aggravated = s.pending.gun_aggravated.min(s.pending.aggravated);
                    s.strike_damage.aggravated =
                        s.strike_damage.aggravated.min(s.pending.aggravated);
                    s.strike_damage.gun_aggravated = s
                        .strike_damage
                        .gun_aggravated
                        .min(s.strike_damage.aggravated);
                }
            }
        }
    }

    fn apply_damage_now(&mut self) -> bool {
        self.dagger_after_prevention();
        let mut clots = Vec::new();
        let mut basilisk_burns: Vec<(MinionId, u8)> = Vec::new();
        let mut poxed = Vec::new();
        let mut corrupted = Vec::new();
        self.clamp_immunities();
        // Retainers burn life for the damage left on them (aggravated alike,
        // rulebook "Damage Resolution"); gone or moved by now, no effect.
        let c = self.combat.as_mut().expect("combat context");
        let hits = std::mem::take(&mut c.retainer_pending);
        let minions = [c.sides[0].minion, c.sides[1].minion];
        for (r, n) in hits {
            let card = &self.state.cards[r.index()];
            if n == 0 || !card.present() || !card.host.is_some_and(|h| minions.contains(&h)) {
                continue;
            }
            self.retainer_loses_life(r, n);
        }
        let c = self.combat.as_mut().expect("combat context");
        // An aimed strike that landed (Target Vitals): no press this round
        // (rules-qa 55.1).
        let mut hit_dues: Vec<(usize, HitDue)> = Vec::new();
        for i in 0..2 {
            let aim = std::mem::take(&mut c.sides[1 - i].aim);
            let no_press = std::mem::take(&mut c.sides[1 - i].aim_no_press);
            let landed = c.sides[i]
                .pending
                .total()
                .min(c.sides[i].strike_damage.total());
            if aim > 0 && no_press && landed > 0 {
                c.sides[i].no_press_round = true;
            }
            // Successfully inflicted (rules-qa 116.138): Target Hand, Head,
            // Leg's clauses, Cobra Fangs' riders.
            let hits = std::mem::take(&mut c.sides[1 - i].aim_hits);
            let ally_burn = std::mem::take(&mut c.sides[1 - i].burn_ally_later);
            let torpor = c.sides[1 - i].torpor_at_unlock.take();
            if landed == 0 {
                continue;
            }
            if let Some(w) = c.sides[1 - i]
                .resolved_with
                .filter(|&w| source_rider(&self.state, Some(w), Effect::CounterAtRoundEndIfHit))
            {
                if !c.round_end_counters.contains(&w) {
                    c.round_end_counters.push(w);
                }
            }
            for h in hits {
                hit_dues.push((i, HitDue::Aim(h)));
            }
            let struck = c.sides[i].minion;
            if ally_burn && self.state.minions[struck.index()].is_ally() {
                hit_dues.push((i, HitDue::BurnLater));
            }
            if let Some(h) = torpor.filter(|_| self.state.minions[struck.index()].is_vampire()) {
                hit_dues.push((i, HitDue::TorporAtUnlock(h)));
            }
        }
        for (i, due) in hit_dues {
            self.settle_hit_due(i, due);
        }
        let c = self.combat.as_mut().expect("combat context");
        let action_long = self
            .action
            .as_ref()
            .map_or(&[][..], |a| &a.aggravated_as_normal[..]);
        let results: Vec<Resolved> = c
            .sides
            .iter()
            .map(|s| {
                let m = &self.state.minions[s.minion.index()];
                let mut d = s.pending;
                d.normal += s.unpreventable;
                d.aggravated += s.unpreventable_aggravated;
                let mut d = s.landing(&self.state, d);
                // Aggravated as normal for the action (Aye's lock).
                if action_long.contains(&s.minion) {
                    d.normal += std::mem::take(&mut d.aggravated);
                }
                if m.is_ally() {
                    resolve_life_damage(m.blood, d)
                } else {
                    // Persisting, still wounded (Undead Persistence).
                    let wounded = m.in_torpor || s.persisting;
                    let heal = self.state.heal_per_blood(s.minion);
                    resolve_damage_costly(m.blood, d, wounded, s.costly_hit, s.mend_cost, heal)
                }
            })
            .collect();
        // Damage landing this round (Flesh of Marble), and the part from the
        // opposing strikes (Disarm: environmental damage does not count,
        // LSJ 20010812; prevention taking the other damage first).
        for i in 0..2 {
            let d = c.sides[i].pending.total() + std::mem::take(&mut c.sides[i].healed);
            debug_assert!(
                c.sides[i].strike_damage.total() <= d,
                "strike damage over pending"
            );
            let unpreventable = std::mem::take(&mut c.sides[i].unpreventable)
                + std::mem::take(&mut c.sides[i].unpreventable_aggravated);
            let from_strikes = d.min(c.sides[i].strike_damage.total()) + unpreventable;
            let d = d + unpreventable;
            c.sides[i].damaged_round |= d > 0;
            self.state.damage_counters(c.sides[i].minion, d);
            // Sympathetic Agony: from this moment of the round.
            if let Some(additional) = c.sides[i].agony.filter(|_| d > 0) {
                c.sides[1 - i].no_press_round = true;
                c.sides[1 - i].no_additional_round |= additional;
            }
            c.sides[i].damage_round = c.sides[i].damage_round.saturating_add(d);
            c.sides[i].combat_damage = c.sides[i].combat_damage.saturating_add(d);
            // Kraken's Kiss: the damage taken since its play; an ally sent
            // so burns (LSJ 20060409).
            if let Some((n, since)) = c.sides[i].torpor_at {
                if c.sides[i].combat_damage - since >= n {
                    c.sides[i].sent_to_torpor = true;
                }
            }
            c.sides[i].strike_damage = Damage::default();
            c.sides[1 - i].inflicted_round += from_strikes;
            c.sides[1 - i].inflicted_combat =
                c.sides[1 - i].inflicted_combat.saturating_add(from_strikes);
            // Wooden Stake: its damage summed over the combat, a retainer's
            // use of it included (LSJ 20080210).
            let s = &mut c.sides[1 - i];
            let dealt: Vec<(CardId, u8)> = s
                .resolved_with
                .map(|w| (w, s.resolved_inflicted))
                .into_iter()
                .chain(std::mem::take(&mut s.retainer_with))
                .collect();
            let victim = c.sides[i].minion;
            for (w, inflicted, n) in dealt.into_iter().filter_map(|(w, k)| {
                cards::lookup(self.state.cards[w.index()].card).and_then(|d| {
                    d.abilities
                        .iter()
                        .flat_map(|m| m.effects)
                        .find_map(|e| match e {
                            Effect::TorporAtWeaponDamage(n) => Some((w, k, *n)),
                            _ => None,
                        })
                })
            }) {
                if inflicted == 0 || !self.state.minions[victim.index()].is_vampire() {
                    continue;
                }
                let total = match c
                    .weapon_damage
                    .iter_mut()
                    .find(|(x, v, _)| *x == w && *v == victim)
                {
                    Some((.., t)) => {
                        *t = t.saturating_add(inflicted);
                        *t
                    }
                    None => {
                        c.weapon_damage.push((w, victim, inflicted));
                        inflicted
                    }
                };
                if total >= n {
                    c.sides[i].sent_to_torpor = true;
                    c.sides[1 - i].transfer_on_torpor = Some(w);
                }
            }
            let striker = c.sides[1 - i].minion;
            let key = crate::state::once_corrupt_key(striker);
            if from_strikes > 0
                && !c.abilities_used.contains(&key)
                && self.state.printed_mod(
                    striker,
                    cards::Stat::CorruptOnDamageOncePerCombat,
                    crate::state::PrintedCtx::default(),
                ) > 0
            {
                c.abilities_used.push(key);
                corrupted.push((c.sides[1 - i].seat, c.sides[i].minion));
            }
            c.sides[1 - i].hand_landed |= from_strikes > 0 && c.sides[1 - i].hand_struck;
            // Basilisk's Touch: successfully inflicted by a hand strike
            // this round (rules-qa 116.138).
            if let Some((r, n)) = c.sides[1 - i].hand_hit_down {
                if r == c.round && from_strikes > 0 && c.sides[1 - i].hand_struck {
                    c.sides[i].sent_to_torpor = true;
                    if n > 0 && self.state.minions[c.sides[i].minion.index()].is_vampire() {
                        basilisk_burns.push((c.sides[i].minion, n));
                    }
                }
            }
            if from_strikes > 0 && c.sides[1 - i].hand_struck {
                let striker = &mut c.sides[1 - i];
                // Each time, additional strikes included (PIB 20141210).
                if striker.hand_landed_last_round
                    && self.state.printed_mod(
                        striker.minion,
                        cards::Stat::PoxOnConsecutiveHandDamage,
                        crate::state::PrintedCtx::default(),
                    ) > 0
                {
                    poxed.push(c.sides[i].minion);
                }
                c.sides[1 - i].hand_landed_round = true;
            }
            // Violet Tremain: one hand strike's damage successfully
            // inflicted (rules-qa 116.138), a Bundi's too (LSJ 20090902).
            if c.sides[1 - i].hand_struck
                && self
                    .state
                    .printed_in_play(cards::Stat::HandStrikeShrinksCapacity)
            {
                let (striker, victim) = (c.sides[1 - i].minion, c.sides[i].minion);
                let n = self.state.printed_mod(
                    striker,
                    cards::Stat::HandStrikeShrinksCapacity,
                    crate::state::PrintedCtx::default(),
                );
                if n > 0
                    && from_strikes as i32 >= n
                    && self.state.minions[victim.index()].is_vampire()
                    && !c.shrink_at_end.iter().any(|&(v, _)| v == victim)
                {
                    c.shrink_at_end.push((victim, striker));
                }
            }
            if from_strikes > 0 && (c.sides[1 - i].hand_struck || c.sides[1 - i].melee_struck) {
                clots.push((
                    c.sides[1 - i].seat,
                    c.sides[1 - i].minion,
                    c.sides[i].minion,
                ));
            }
        }
        let mut wounded = Vec::new();
        let mut burned = Vec::new();
        let mut lifeless = Vec::new();
        let mut aye = Vec::new();
        let mut diablerized = Vec::new();
        let mut taken = Vec::new();
        // "Burned (without going into torpor) if he takes more than n damage
        // during a single combat" (Franciscus).
        let over = c.sides.each_ref().map(|s| {
            let cap = self.state.printed_mod(
                s.minion,
                cards::Stat::BurnedOverCombatDamage,
                crate::state::PrintedCtx::default(),
            );
            cap > 0 && s.combat_damage as i32 > cap
        });
        // Potio Martyrium: its Gargoyle downed burns instead, its damage
        // dealt below.
        let martyrs = c.sides.each_ref().map(|s| {
            self.state.hosted(s.minion).find_map(|l| match l.modifier {
                cards::Modifier::HostMartyrdom(n) => Some(n),
                _ => None,
            })
        });
        let mut martyrdom: Vec<(usize, u8)> = Vec::new();
        for (i, ((s, r), over)) in c.sides.iter_mut().zip(results).zip(over).enumerate() {
            self.state.lose_blood(s.minion, r.blood_burned);
            let m = &self.state.minions[s.minion.index()];
            s.lost_to_damage += r.blood_burned;
            s.combat_lost += r.blood_burned;
            if r.blood_burned > 0 {
                s.just_lost = 2;
            }
            s.pending = Damage::default();
            s.keep_normal = 0;
            s.cleaved_hit = 0;
            s.hardened = 0;
            s.from_retainers = 0;
            // Sent to torpor by the strike (Touch of Oblivion [OBL]): a
            // vampire wounded, an ally burned.
            let sent = std::mem::take(&mut s.sent_to_torpor);
            // Decapitate [POT]: burned instead of going to torpor.
            let instead = std::mem::take(&mut s.burn_instead_of_torpor);
            // Amaranth: diablerized instead, now (rules-qa 113.10).
            let eaten = std::mem::take(&mut s.diablerized_instead_of_torpor);
            // Lorenzo Detuono: taken instead, whatever it kept.
            let taker = s.taken_instead.take();
            s.torpor_offered = false;
            s.landing_offered = false;
            // Ashes to Ashes [for]: for the rest of the combat, a vampire
            // burned goes to torpor instead.
            let instead_torpor = s.torpor_instead_of_burn && !m.is_ally();
            if let Some((to, life)) = taker.filter(|_| over || r.burned || r.wounded || sent) {
                if m.is_ally() && m.blood == 0 {
                    self.state.minions[s.minion.index()].raise_blood(life);
                }
                taken.push((s.minion, to));
            } else if instead_torpor && (over || instead || r.burned || r.wounded || sent) {
                if !s.persisting {
                    wounded.push(s.minion);
                }
            } else if eaten && (r.wounded || sent) && !m.is_ally() {
                diablerized.push(s.minion);
            } else if let Some(n) =
                martyrs[i].filter(|_| over || r.burned || ((r.wounded || sent) && !s.persisting))
            {
                burned.push(s.minion);
                martyrdom.push((1 - i, n));
            } else if over || (instead && (r.wounded || sent)) {
                burned.push(s.minion);
            } else if m.is_imbued() && (r.burned || sent) {
                lifeless.push(s.minion);
            } else if r.burned || (sent && m.is_ally()) {
                burned.push(s.minion);
            } else if (r.wounded || sent) && !s.persisting {
                wounded.push(s.minion);
            }
        }
        // Basilisk's Touch [MYT]: its blood burned, the damage mended.
        for (m, n) in basilisk_burns {
            self.state.burn_blood(m, n);
        }
        let diablerized: Vec<(MinionId, MinionId)> = diablerized
            .into_iter()
            .filter_map(|v| c.side_of_minion(v).map(|i| (c.sides[1 - i].minion, v)))
            .collect();
        // Who burned whom (Predator's Transformation [ABO]), its title
        // read before it burns (Monty Coven).
        for i in 0..2 {
            let opp = c.sides[1 - i].minion;
            if burned.contains(&opp) {
                let owner = self.state.minions[opp.index()].owner;
                c.burned_minions.push((c.sides[i].minion, owner));
                if self.state.minions[opp.index()].is_vampire() {
                    let title = self.state.title_of(opp);
                    c.burned_titles.push((c.sides[i].minion, title));
                    if self.state.bears_contract(opp) {
                        c.burned_contracted.push(c.sides[i].minion);
                    }
                }
                // Aye: one per minion its strikes burned (rules-qa 109.6).
                aye.push(c.sides[i].minion);
            }
        }
        // Eye of Unforgiving Heaven: its striker burned by this resolution.
        let eye: Vec<_> = c
            .sides
            .iter_mut()
            .filter_map(|s| Some((s.seat, s.pool_if_burned.take()?, s.minion)))
            .filter(|(_, _, m)| burned.contains(m))
            .collect();
        for (seat, (n, by), _) in eye {
            self.caused(Cause::Effect(by), |e| e.state.gain_pool(seat, n as i32));
        }
        let c = self.combat.as_mut().expect("combat context");
        // A vampire burned by the strike of the opposing weapon (Sword of the
        // Archangel's unlock).
        for i in 0..2 {
            let opp = c.sides[1 - i].minion;
            if let Some(w) = c.sides[i].resolved_with.take() {
                if burned.contains(&opp) && self.state.minions[opp.index()].is_vampire() {
                    c.burned_by.push(w);
                }
            }
        }
        for m in poxed {
            let v = &mut self.state.minions[m.index()];
            v.pox = v.pox.saturating_add(1);
        }
        for (seat, m) in corrupted {
            self.state.minions[m.index()].add_corruption(seat, 1);
        }
        // Burns and torpors land at once, their riders with them (rules-qa
        // 6.4): a Methuselah may be ousted here.
        for (seat, striker, to) in clots {
            if self.state.sect_of(striker) == Some(crate::crypt::Sect::Anarch) {
                let sources: Vec<CardId> = self
                    .state
                    .cards
                    .iter()
                    .enumerate()
                    .filter_map(|(i, card)| {
                        let id = CardId(i as u32);
                        (card.present()
                            && card.counters > 0
                            && self.state.card_controller(id) == seat
                            && self.state.layers.iter().any(|l| {
                                l.source == id && l.modifier == cards::Modifier::MovesClotsOnHit
                            }))
                        .then_some(id)
                    })
                    .collect();
                for card in sources {
                    self.interrupts
                        .push(crate::draws::Interrupt::MoveClot { seat, card, to });
                }
            }
        }
        // Liquefy [VIC]: its strike's diablerie, made with the damage that
        // lands beside it, if both are still there (rules-qa 113.155).
        let liquefy = self.combat.as_mut().and_then(|c| c.diablerie.take());
        let st = &self.state;
        let liquefy = liquefy.filter(|(d, _)| st.minions[d.index()].ready());
        // An ally a Methuselah may save (Left for Dead) waits, still in play.
        let burned = self.defer_combat_burns(burned);
        self.lost_together(|e| {
            for &m in &burned {
                let by = e.combat.as_ref().and_then(|c| c.opponent_of(m));
                if let Some(by) = by {
                    e.burned_by(by, m);
                }
                e.burn_minion(m);
            }
            for m in aye {
                if e.state.minions[m.index()].in_play {
                    e.burn_one_burning(m);
                }
            }
            e.incapacitate(&lifeless);
            if !wounded.is_empty() {
                e.minions_to_torpor(&wounded);
            }
        });
        // The weapon follows the vampire its strike sent to torpor, one
        // whose torpor waits for the combat's end (Undying Tenacity) too.
        let c = self.combat.as_mut().expect("combat context");
        let transfers: Vec<(CardId, MinionId, bool)> = (0..2)
            .filter_map(|i| {
                let w = c.sides[i].transfer_on_torpor.take()?;
                Some((w, c.sides[1 - i].minion, c.sides[1 - i].persisting))
            })
            .collect();
        for (w, victim, persisting) in transfers {
            let v = &self.state.minions[victim.index()];
            if v.present() && (v.in_torpor || persisting) {
                self.state.minions[victim.index()].no_unlock_in_torpor = crate::state::Sparse(1);
                // Burned on a vampire unable to hold it (LSJ 19980831).
                let card = self.state.cards[w.index()].card;
                if self.state.cards[w.index()].present() {
                    if self.state.can_hold(victim, card, &[]) {
                        self.move_card_onto(w, victim);
                    } else {
                        self.burn_card_in_play(w);
                    }
                }
            }
        }
        let st = &self.state;
        let liquefy = liquefy
            .filter(|(d, v)| st.minions[d.index()].present() && st.minions[v.index()].present());
        // A diablerie's own oust (Sandra White's pool burn) is read by
        // `oust_now`'s game over, `after_deferred_oust`,
        // `settle_acting_ousted` or `resume_hunted_combat`.
        let diableries = liquefy
            .map(|(d, v)| (d, v, false))
            .into_iter()
            .chain(diablerized.into_iter().map(|(d, v)| (d, v, true)));
        for (diablerist, v, amaranth) in diableries {
            let then = crate::control::BurnThen::CombatDiablerie {
                diablerist,
                amaranth,
            };
            if !self.ask_burn(v, then) {
                self.combat_diablerie(diablerist, v, amaranth);
            }
        }
        // Range does not matter (ANK 20181024); the opposing minion and its
        // retainers may prevent it with combat cards (LSJ 20100205).
        let c = self.combat.as_mut().expect("combat context");
        for (j, n) in martyrdom {
            let o = c.sides[j].minion;
            if !self.state.minions[o.index()].present() {
                continue;
            }
            c.sides[j].pending.aggravated += n;
            c.sides[j].preventing = true;
            c.others_prevented = false;
            c.martyrdom = true;
            for (ri, card) in self.state.cards.iter().enumerate() {
                if card.present()
                    && card.host == Some(o)
                    && self.state.is_retainer(CardId(ri as u32))
                {
                    c.retainer_pending.push((CardId(ri as u32), n));
                }
            }
        }
        // Pentweret: the strike's condition read again as it lands (D13).
        for i in 0..2 {
            if let Some(n) = c.sides[i].steals_opponent.take() {
                let (o, seat) = (c.sides[1 - i].minion, c.sides[i].seat);
                if self.state.capacity_or_cost_by(o, seat).unwrap_or(0) <= n {
                    taken.push((o, seat));
                }
            }
        }
        if !c.both_ready(&self.state) || self.state.combat_burn_wait.0.is_some() {
            c.round_over = true;
        }
        if (!wounded.is_empty() || !burned.is_empty() || !lifeless.is_empty())
            && self.combat_ousts()
        {
            return true;
        }
        // Taken for good once the round's damage is done, ending the combat
        // (LSJ 20020618), unless a card stops it.
        let mut ended = false;
        for (m, to) in taken {
            if self.state.minions[m.index()].present() {
                self.take_control(m, to, crate::control::ControlTerm::ForGood);
                ended |= self.state.minions[m.index()].owner == to;
            }
        }
        ended
    }

    /// After a combat effect that may have ousted a Methuselah: true when
    /// the game ended, the turn passed, or the combat ended (DESIGN §10).
    pub(crate) fn combat_ousts(&mut self) -> bool {
        if self.state.living() <= 1 {
            // Its `Ends` note flushes the deciding pair's held one.
            self.cut_combat();
            self.place_action_card();
            self.drop_action();
            self.flow = Flow::GameOver;
            return true;
        }
        if self.state.seats[self.state.active.index()].ousted {
            self.next_turn();
            return true;
        }
        // Suspended for a blood hunt: read as it resumes.
        if self
            .action
            .as_ref()
            .is_some_and(|a| a.hunt_in_combat.is_some())
        {
            return false;
        }
        let c = self.combat.as_ref().expect("combat context");
        if c.sides
            .iter()
            .any(|s| self.state.seats[s.seat.index()].ousted)
        {
            // A combatant's Methuselah ousted: the combat ends at once, no
            // end-of-round window; the action goes on without them.
            let st = &self.state;
            let a = self.action.as_mut().expect("action context");
            a.order.retain(|s| !st.seats[s.index()].ousted);
            self.end_combat();
            return true;
        }
        false
    }

    /// The combat's acting side re-read (`GameState::combat_order`): with
    /// Nar-Sheptha gone, the acting minion is the usual one again at once,
    /// for the rest of the combat (ANK 20211022). Read where no step names
    /// a side: as such a step advances, after each pair of strikes, as a
    /// round begins.
    fn reorder_combat(&mut self) {
        let natural = self.combat.as_ref().expect("combat context").natural;
        let order = self.state.combat_order(natural[0], natural[1]);
        let c = self.combat.as_mut().expect("combat context");
        if c.sides[0].minion != order[0] {
            // Everything indexed by side follows it.
            c.sides.swap(0, 1);
            c.anathema_seen.swap(0, 1);
            let flip = |i: &mut usize| *i = 1 - *i;
            c.last_maneuver.iter_mut().for_each(flip);
            c.last_press.iter_mut().for_each(flip);
            c.press_toll.iter_mut().for_each(flip);
            if let Some((i, _)) = c.held_strike.as_mut() {
                flip(i);
            }
            if let Some((_, i, _, _)) = c.coordinate.as_mut() {
                flip(i);
            }
            for (_, t) in &mut c.traps {
                if let Some((i, _)) = t.as_mut() {
                    flip(i);
                }
            }
            let first = c.sides[0].seat;
            if let Some(k) = c.ring.iter().position(|&s| s == first) {
                c.ring.rotate_left(k);
            }
            self.state.combatants = Some(order);
        }
    }

    pub(crate) fn new_round(&mut self) {
        self.round_end_counters();
        // The combat continues: after-combat effects are lost (RTR
        // 20020501).
        self.discard_held(true);
        for m in &mut self.state.minions {
            m.timed.retain(|&(_, until, _)| until != Expiry::Round);
        }
        self.reorder_combat();
        // Frenzy: its round's equipment bar lifted.
        let c = self.combat.as_ref().expect("combat context");
        let lifted: Vec<MinionId> = c
            .sides
            .iter()
            .filter(|s| s.no_equipment_round && !s.no_equipment && !s.frenzy_no_equipment)
            .map(|s| s.minion)
            .collect();
        self.state.equipment_barred.retain(|m| !lifted.contains(m));
        let c = self.combat.as_mut().expect("combat context");
        c.round_press = false;
        c.prev_close = c.range == Range::Close;
        c.round += 1;
        c.pair = 0;
        c.placed_this_round.clear();
        c.stolen_this_round.clear();
        // Rötschreck's torpor is lost as the combat continues (RTR
        // 20020501): the card stays, and so does its unlock ban.
        c.rotschreck = None;
        // Relentless Pursuit [POT]: another round started.
        for s in &mut c.sides {
            let n = std::mem::take(&mut s.hand_size_next_round);
            if n > 0 {
                self.state.seats[s.seat.index()].timed.add(
                    TimedStat::HandSize,
                    Expiry::Combat,
                    n as i8,
                );
            }
        }
        for s in &mut c.sides {
            s.new_round();
        }
        // Petaniqua: each round after the first, her opponent's damage
        // before range, staged with the round's others (ANK 20170930).
        let env = [0, 1].map(|i| {
            self.state
                .printed_mod(
                    c.sides[i].minion,
                    crate::cards::Stat::EnvironmentalBeforeRangeAfterFirstRound,
                    crate::state::PrintedCtx::default(),
                )
                .max(0) as u8
        });
        for i in 0..2 {
            c.sides[1 - i].pre_range_environmental += env[i];
        }
        c.retainer_picks.clear();
        // The next round's range, its first setter's (PIB 20120214).
        let next = c.next_round_range.take();
        let set = c.each_round_range.or(c.default_range).or(next);
        let default = if c.long_by_default {
            Range::Long
        } else {
            Range::Close
        };
        c.range = set.unwrap_or(default);
        c.range_set = set.is_some();
        c.range_by_default = false;
        c.only_hand_strikes = std::mem::take(&mut c.next_round_hand_only);
        c.last_maneuver = None;
        c.last_press = None;
        c.press_continue = false;
        c.round_over = false;
        c.continued = false;
        c.free_fight_ending = false;
        c.played_last_round = std::mem::take(&mut c.played_round);
        c.card_played_round = false;
        c.abilities_used_round.clear();
        // After-combat riders are lost when the combat continues (spec
        // §4.9.2).
        if let Some(a) = self.action.as_mut() {
            a.drop_continuations();
        }
        c.fresh_window(Step::BeforeRange);
    }

    /// "End a combat" outside strike resolution (Saulot's Guiding Wisdom):
    /// no strike resolves nor prevention, the end-of-round window still
    /// opens (advanced rules §4.7.2, §4.9).
    pub(crate) fn end_combat_now(&mut self) {
        let before_range = self
            .combat
            .as_ref()
            .is_some_and(|c| c.step == Step::BeforeRange);
        let pre_range = before_range
            && self.combat.as_ref().is_some_and(|c| {
                c.sides
                    .iter()
                    .any(|s| s.pre_range > 0 || s.pre_range_environmental > 0)
            });
        // Ended before range is determined: Weather Control's damage still
        // lands (LSJ 19971110, ANK 20190725), and the combatants' (Outside
        // the Hourglass; ANK 20180104), the weather then with the
        // before-range step's close.
        if before_range && !pre_range && self.weather_damage() {
            return;
        }
        self.discard_held(false);
        let c = self.combat.as_mut().expect("combat context");
        c.round_over = true;
        c.press_continue = false;
        for s in &mut c.sides {
            s.set_strike(None);
            s.committed = None;
            s.committed_ability = None;
            s.committed_range_set = false;
            s.additional = 0;
        }
        if pre_range && self.stage_pre_range_damage() {
            return;
        }
        let c = self.combat.as_mut().expect("combat context");
        c.fresh_window(Step::EndOfRound);
    }

    /// The weapons in play on `m` (Target Hand's "a weapon he or she has").
    pub(crate) fn weapons_on(&self, m: MinionId) -> Vec<CardId> {
        (0..self.state.cards.len())
            .map(|k| CardId(k as u32))
            .filter(|&id| {
                let c = &self.state.cards[id.index()];
                c.present() && c.host == Some(m) && cards::is_weapon(c.card)
            })
            .collect()
    }

    /// What the opposing strike owes as its damage is successfully
    /// inflicted on side `i`'s minion (`HitDue`).
    fn settle_hit_due(&mut self, i: usize, due: HitDue) {
        let c = self.combat.as_mut().expect("combat context");
        let (struck, seat) = (c.sides[i].minion, c.sides[1 - i].seat);
        // "This action": the combat's without one.
        let until = if self.action.is_some() {
            Expiry::Action
        } else {
            Expiry::Combat
        };
        let owner = self.state.minions[struck.index()].owner;
        match due {
            // LSJ 20011214-5: nor a card providing one.
            HitDue::Aim(cards::AimHit::NoAdditionalNorPress) => {
                c.sides[i].no_press_round = true;
                c.sides[i].no_additional_round = true;
            }
            // An earlier setter keeps it (PIB 20120214).
            HitDue::Aim(cards::AimHit::MaySetNextRange) => {
                if c.next_range_open() {
                    self.interrupts
                        .push(crate::draws::Interrupt::MaySetNextRange { seat, may: true });
                }
            }
            HitDue::Aim(cards::AimHit::StrengthThisAction(n)) => {
                self.state.minions[struck.index()].timed.push((
                    cards::Lasting::Strength(n),
                    until,
                    owner,
                ));
            }
            HitDue::Aim(cards::AimHit::MayBurnWeapon) => {
                if !self.weapons_on(struck).is_empty() {
                    self.interrupts
                        .push(crate::draws::Interrupt::MayBurnWeapon {
                            seat,
                            minion: struck,
                        });
                }
            }
            HitDue::Aim(cards::AimHit::ManeuversPressesOnlyRequiring(tags)) => {
                self.state.minions[struck.index()].timed.push((
                    cards::Lasting::Hobbled(tags),
                    until,
                    owner,
                ));
            }
            HitDue::Aim(cards::AimHit::VampireSkipsNextUnlock) => {
                if self.state.minions[struck.index()].is_vampire() {
                    self.state.minions[struck.index()].skip_unlock = true;
                }
            }
            HitDue::BurnLater => match self.action.as_mut() {
                Some(a) => a.burn_minions_at_end.push(struck),
                None => c.burn_allies_at_end.push(struck),
            },
            // The card itself stays in the ash heap: its effect alone on
            // the vampire.
            HitDue::TorporAtUnlock(h) => {
                self.enter_play(crate::state::CardInPlay {
                    by: Some(h.minion),
                    effect_only: true,
                    ..crate::state::CardInPlay::entering(
                        h.card,
                        crate::copies::CopyId::NONE,
                        h.seat,
                        Some(struck),
                        h.mode,
                    )
                });
            }
        }
    }

    /// What strikes landed that burns blood or cards, after they resolved.
    fn apply_landed(&mut self) {
        let Some(c) = self.combat.as_mut() else {
            return;
        };
        let mut end = false;
        for l in std::mem::take(&mut c.landed) {
            match l {
                Landed::Stun(v) => {
                    let x = &mut self.state.minions[v.index()];
                    x.locked = true;
                    x.skip_unlock = true;
                }
                Landed::Liquefy(v, n) => {
                    self.state.burn_blood(v, n);
                    end |= self.state.minions[v.index()].blood == 0;
                }
                Landed::Distill(v, weapon) => {
                    let card = self.state.cards[weapon.index()].card;
                    self.burn_card_in_play(weapon);
                    let Some((v, n)) = v else { continue };
                    self.state.burn_blood(v, n);
                    let owner = self.state.minions[v.index()].owner;
                    let mut stand_in = crate::state::CardInPlay::entering(
                        card,
                        crate::copies::CopyId::NONE,
                        owner,
                        Some(v),
                        1,
                    );
                    stand_in.effect_only = true;
                    self.place_now(stand_in, crate::plays::ModeLayers::Push, false);
                }
            }
        }
        if end {
            self.end_combat_now();
        }
    }

    /// Haven Hunting: both combatants ready, an Anarch among them, no
    /// combat queued (RTR 20020501): the end waits for its controller.
    fn offer_new_combat(&mut self) -> bool {
        let Some(c) = self.combat.as_ref() else {
            return false;
        };
        let st = &self.state;
        if c.psyche
            || c.coordinate.is_some()
            || c.redirect.is_some()
            || c.illusion.is_some()
            || !c.both_ready(st)
        {
            return false;
        }
        let hook = crate::cards::Hook::OwnAnarchCombatEnded;
        let offer = (0..2).filter(|&i| !c.again_asked[i]).find_map(|i| {
            let s = &c.sides[i];
            (st.sect_of(s.minion) == Some(crate::crypt::Sect::Anarch))
                .then(|| self.fired_riders(hook, &crate::plays::HookAt::of(s.seat)))
                .and_then(|r| r.into_iter().next())
                .map(|(card, _)| (i, s.seat, card))
        });
        let Some((i, seat, card)) = offer else {
            return false;
        };
        self.combat.as_mut().expect("combat context").again_asked[i] = true;
        self.interrupts
            .push(crate::draws::Interrupt::MayNewCombat { seat, card });
        true
    }

    /// Free Fight's swap offered: before range once a round, or as its
    /// player's combatant left the ready region (`ending`) while the other
    /// is still ready, at the round's end only if a press continued the
    /// combat. True when asked.
    fn offer_free_fight(&mut self, ending: bool) -> bool {
        let Some(c) = self.combat.as_ref() else {
            return false;
        };
        if ending && (c.free_fight_ending || c.psyche) {
            return false;
        }
        let st = &self.state;
        let due = c.free_fight.iter().position(|(seat, _, asked)| {
            let Some(i) = c.side_of(*seat) else {
                return false;
            };
            let gone = !st.minions[c.sides[i].minion.index()].ready();
            let other_ready = st.minions[c.sides[1 - i].minion.index()].ready();
            // Owner, rules-qa 124.89.
            let goes_on = c.step != Step::EndOfRound || c.continued || c.press_continue;
            !st.seats[seat.index()].ousted
                && if ending {
                    gone && other_ready && goes_on
                } else {
                    *asked != c.round && !c.round_over
                }
                && self
                    .free_fighters(*seat)
                    .iter()
                    .any(|&m| m != c.sides[i].minion && st.minions[m.index()].ready())
        });
        let Some(k) = due else {
            return false;
        };
        let c = self.combat.as_mut().expect("combat context");
        let seat = c.free_fight[k].0;
        if ending {
            c.free_fight_ending = true;
        } else {
            c.free_fight[k].2 = c.round;
        }
        self.interrupts.push(crate::draws::Interrupt::MinionOf {
            seat,
            of: seat,
            purpose: crate::draws::MinionPurpose::BecomeCombatant { ending },
        });
        true
    }

    /// The Blood Brothers `seat`'s Free Fight locked, its combatant aside.
    pub(crate) fn free_fighters(&self, seat: SeatId) -> Vec<MinionId> {
        let Some(c) = self.combat.as_ref() else {
            return Vec::new();
        };
        let now = c.side_of(seat).map(|i| c.sides[i].minion);
        c.free_fight
            .iter()
            .filter(|(s, ..)| *s == seat)
            .flat_map(|(_, ms, _)| ms.iter().copied())
            .filter(|&m| Some(m) != now)
            .collect()
    }

    /// `m` becomes `seat`'s combatant, the combat going on: a fresh side
    /// with its own per-combat bonuses (`swap_combatant`), the old
    /// combatant's combat effects its own (rules-qa Batch 124).
    pub(crate) fn become_combatant(&mut self, seat: SeatId, m: MinionId) {
        let Some(i) = self.combat.as_ref().expect("combat context").side_of(seat) else {
            return;
        };
        self.swap_combatant(i, m);
        let c = self.combat.as_mut().expect("combat context");
        // Free Fight [SAN]: its own press, this round (TOM 19960521).
        let round = c.round;
        if let Some(k) = c
            .free_fight_presses
            .iter()
            .position(|&(b, r)| b == m && r == round)
        {
            c.free_fight_presses.remove(k);
            c.sides[i].bank(Bank::Presses, &[]);
        }
    }

    /// A vampire may enter combat with the opposing minion as this combat
    /// of its controller's clanmate ends (Marie-Pierre; ANK 20180928-2: after
    /// "would end" effects, before after-combat ones): the end waits for
    /// the answer.
    fn offer_join_combat(&mut self) -> bool {
        let Some(c) = self.combat.as_ref().filter(|c| {
            !c.join_asked
                && !c.psyche
                && c.coordinate.is_none()
                && c.redirect.is_none()
                && c.illusion.is_none()
        }) else {
            return false;
        };
        let st = &self.state;
        let mut offer = None;
        for i in 0..2 {
            let (seat, fought) = (c.sides[i].seat, c.sides[i].minion);
            let opposing = c.sides[1 - i].minion;
            if st.seats[seat.index()].ousted
                || st.seats[c.sides[1 - i].seat.index()].ousted
                || !st.minions[opposing.index()].ready()
            {
                continue;
            }
            for m in st.minions_of(seat) {
                let v = &st.minions[m.index()];
                if m == fought || !v.ready() || v.locked {
                    continue;
                }
                let joins = self
                    .printed_riders(m, crate::cards::Hook::OwnClanCombatEnded, None)
                    .iter()
                    .flat_map(|r| r.effects)
                    .any(|e| {
                        matches!(*e, Effect::MayJoinCombat(clan)
                        if st.minions[fought.index()].clan() == Some(clan))
                    });
                if joins && offer.is_none() {
                    offer = Some((seat, m, i));
                }
            }
        }
        self.combat.as_mut().expect("combat context").join_asked = true;
        let Some((seat, minion, side)) = offer else {
            return false;
        };
        self.interrupts
            .push(crate::draws::Interrupt::MayJoinCombat {
                seat,
                minion,
                side: side as u8,
            });
        true
    }

    /// Combat over: back to the action's after-combat window (a combat
    /// begun at resolution then to after resolution, rules-qa 17.3).
    pub(crate) fn end_combat(&mut self) {
        // A diablerie made in the combat, the combat ended before its steps
        // (an oust settled first): they come first.
        if let Some((d, v)) = self.combat.as_mut().and_then(|c| c.diablerized.take()) {
            if self.suspend_for_hunt(d, v, true) {
                return;
            }
        }
        // Minor Boon: played after the combat ends (RTR 19950509-2), before
        // anything it ends with.
        if self.torpor_holds_combat_end() {
            return;
        }
        if self.offer_free_fight(true) || self.offer_new_combat() || self.offer_join_combat() {
            return;
        }
        // "After combat with Amelia, the opposing minion burns 1 blood or
        // life."
        if let Some(c) = self.combat.as_ref() {
            let pairs = [
                (c.sides[0].minion, c.sides[1].minion),
                (c.sides[1].minion, c.sides[0].minion),
            ];
            for (m, o) in pairs {
                let n = self.state.printed_mod(
                    m,
                    cards::Stat::AfterCombatOpponentBurns,
                    crate::state::PrintedCtx::default(),
                );
                // Jason: the vampire blocking him.
                let jason = self.action.as_ref().is_some_and(|a| {
                    a.acting == m
                        && a.blocker == Some(o)
                        && self.state.minions[o.index()].is_vampire()
                });
                let n = n + if jason {
                    self.state.printed_mod(
                        m,
                        cards::Stat::BlockerBurnsAfterBlockedCombat,
                        crate::state::PrintedCtx::default(),
                    )
                } else {
                    0
                };
                let printed = Cause::Effect(crate::notes::Source::Minion(m));
                if n > 0
                    && self.state.minions[o.index()].present()
                    && self.caused(printed, |e| e.state.burn_blood_or_life(o, n as u8))
                {
                    self.lifeless(o);
                }
            }
            // Caiaphas Smith: "Any vampire blocking Caiaphas is burned
            // after the combat", torpid too.
            let burned: Vec<(MinionId, CardId)> = pairs
                .iter()
                .filter_map(|&(m, o)| {
                    let st = &self.state;
                    let blocked = self
                        .action
                        .as_ref()
                        .is_some_and(|a| a.acting == m && a.blocker == Some(o));
                    let by = st
                        .borne(m)
                        .find(|l| l.modifier == cards::Modifier::BlockingVampireBurnedAfterCombat)?
                        .source;
                    (blocked && st.minions[o.index()].is_vampire() && st.minions[o.index()].in_play)
                        .then_some((o, by))
                })
                .collect();
            for (o, by) in burned {
                let cause = Cause::Effect(crate::notes::Source::Card(by));
                self.caused(cause, |e| e.burn_minion(o));
            }
        }
        // Escaped Mental Patient: burned in the combat, by its opponent
        // (advanced rules §5.4.1: FBI Special Affairs Division counts it,
        // LSJ 20100527), past any save ending the combat (LSJ 20070507).
        let at_end = self
            .combat
            .as_mut()
            .map_or(Vec::new(), |c| std::mem::take(&mut c.burn_self_at_end));
        for m in at_end {
            if !self.state.minions[m.index()].in_play {
                continue;
            }
            let c = self.combat.as_mut().expect("combat context");
            if let Some(by) = c.opponent_of(m) {
                let owner = self.state.minions[m.index()].owner;
                c.burned_minions.push((by, owner));
                self.burned_by(by, m);
            }
            self.burn_minion(m);
        }
        let stand_ins = self
            .combat
            .as_mut()
            .map_or(Vec::new(), |c| std::mem::take(&mut c.stand_ins));
        for id in stand_ins {
            self.burn_card_in_play(id);
        }
        self.burn_poisoned();
        self.close_combat();
    }

    /// A diablerie made in the combat (Amaranth's, Liquefy [VIC]'s), its
    /// own steps done: the cards played on it and its blood hunt follow at
    /// once, the combat suspended (owner, 2026-11-11: rules-qa 113.10),
    /// `ending` it once over. Whether it was (none once the diablerist left
    /// play).
    pub(crate) fn suspend_for_hunt(&mut self, d: MinionId, v: MinionId, ending: bool) -> bool {
        if !self.state.minions[d.index()].in_play {
            return false;
        }
        let a = self.action.as_mut().expect("action context");
        a.hunt_in_combat = Some((a.state, ending));
        self.after_diablerie(d, v);
        true
    }

    /// Before any decision: a diablerie made in the combat, what it asked
    /// settled, the combat at rest between its steps.
    pub(crate) fn settle_combat_diablerie(&mut self) {
        let settled =
            self.interrupts.is_empty() && self.ousting.is_none() && !self.answer_pending();
        if !settled || !matches!(self.flow, Flow::Combat) {
            return;
        }
        if let Some((d, v)) = self.combat.as_mut().and_then(|c| c.diablerized.take()) {
            self.suspend_for_hunt(d, v, false);
        }
    }

    /// The suspended combat's blood hunt over, or none called: back into
    /// the combat where it was, a combatant's Methuselah ousted meanwhile
    /// ending it. Whether one was suspended.
    pub(crate) fn resume_hunted_combat(&mut self) -> bool {
        let Some((state, ending)) = self.action.as_mut().and_then(|a| a.hunt_in_combat.take())
        else {
            return false;
        };
        self.action.as_mut().expect("the action").state = state;
        self.flow = Flow::Combat;
        let held = self
            .combat
            .as_mut()
            .map_or(Vec::new(), |c| std::mem::take(&mut c.after_hunt_damage));
        for (m, n, aggravated, by) in held {
            if self.state.minions[m.index()].present() {
                let by = crate::notes::Cause::Effect(crate::notes::Source::Minion(by));
                self.caused(by, |e| e.damage_out_of_combat(m, n, aggravated));
            }
        }
        if !self.combat_ousts() && ending {
            self.end_combat();
        }
        true
    }

    /// A combat cut short with its action (its Methuselah ousted), ended as
    /// told.
    pub(crate) fn cut_combat(&mut self) {
        if let Some(c) = self.combat.take() {
            self.note(CombatNote::Ends {
                minions: c.sides.each_ref().map(|s| s.minion),
            });
            for id in c.stand_ins {
                self.burn_card_in_play(id);
            }
            self.persisted_to_torpor(c.sides.each_ref().map(|s| s.minion));
        }
        self.state.leave_combat();
    }

    /// Undead Persistence: to torpor now that the combat ended, a new
    /// combat past (LSJ 20030214).
    pub(crate) fn persisted_to_torpor(&mut self, combatants: [MinionId; 2]) {
        for m in combatants {
            let v = &mut self.state.minions[m.index()];
            if std::mem::take(&mut v.torpor_after_combat) && v.ready() {
                self.minions_to_torpor(&[m]);
            }
        }
    }

    /// The Crimson Sentinel: the round over, a counter on each weapon whose
    /// strike landed in it, still in play.
    fn round_end_counters(&mut self) {
        let due = self
            .combat
            .as_mut()
            .map_or(Vec::new(), |c| std::mem::take(&mut c.round_end_counters));
        for w in due {
            if self.state.cards[w.index()].present() {
                self.state.cards[w.index()].counters += 1;
            }
        }
    }

    fn close_combat(&mut self) {
        self.round_end_counters();
        let mut ended = self.combat.take();
        for s in ended.iter().flat_map(|c| c.sides.iter()) {
            self.state.minions[s.minion.index()].as_vampire_spent = false;
        }
        if let (Some(c), Some(a)) = (&ended, self.action.as_mut()) {
            a.combat_rounds = a.combat_rounds.saturating_add(c.round);
            a.combat_played = c.played_cards.clone();
            a.action_combat_played
                .extend(c.played_cards.iter().copied());
        }
        // Yawp Court reads the acting vampire as the combat ends, before a
        // Rötschreck's torpor (LSJ 20080821).
        let acting_ready = self
            .action
            .as_ref()
            .is_some_and(|a| self.state.minions[a.acting.index()].ready());
        if let Some(c) = &ended {
            self.note(CombatNote::Ends {
                minions: c.sides.each_ref().map(|s| s.minion),
            });
            // Expiate unspent: a conviction a copy as the combat ends.
            for s in c.sides.iter().filter(|s| s.expiate > 0 && !s.expiated) {
                let held = self.state.convictions(s.minion).len();
                let n = (s.expiate as usize).min(held) as u8;
                if n > 0 && self.state.minions[s.minion.index()].present() {
                    self.interrupts
                        .push(crate::draws::Interrupt::BurnConvictions {
                            seat: s.seat,
                            minion: s.minion,
                            n,
                        });
                }
            }
        }
        // "Do not replace until after combat" (Lam Into): before a new
        // combat Psyche! queued too (LSJ 20001122).
        self.release_held(Release::AfterCombat);
        // Mind of a Killer: burned after a combat involving its host.
        for s in ended.iter().flat_map(|c| c.sides.iter()) {
            let m = s.minion;
            let on = |c: &crate::state::CardInPlay| c.host == Some(m);
            for (id, r) in
                self.fired_riders(cards::Hook::HostCombatEnded, &crate::plays::HookAt::on(&on))
            {
                for &e in r.effects {
                    self.apply_rider_effect(id, e, cards::Hook::HostCombatEnded);
                }
            }
        }
        // Horrid Reality: its weapon wherever it is, still in play (LSJ
        // 20001019), before the illusion leaves (LSJ 20040211), a new combat
        // queued or not (LSJ 20020313).
        for (id, back) in ended.iter().flat_map(|c| c.end_fate.clone()) {
            if self.state.cards[id.index()].in_play {
                if back {
                    self.shuffle_into_library(id);
                } else {
                    self.burn_card_in_play(id);
                }
            }
        }
        // Illusions of the Kindred: its vampire removed from the game, a
        // burned one left in the ash heap (PIB 20110810).
        for m in ended.iter().flat_map(|c| c.remove_at_end.clone()) {
            if self.state.minions[m.index()].in_play {
                self.remove_from_game(m);
            }
        }
        // Violet Tremain: for good (never below 1, LSJ 20000825), in torpor
        // too, a Psyche! combat next or not (LSJ 20020915).
        for (m, by) in ended.iter().flat_map(|c| c.shrink_at_end.clone()) {
            if self.state.minions[m.index()].in_play {
                self.caused(Cause::Effect(Source::Minion(by)), |e| {
                    e.state.minions[m.index()].capacity_less += 1
                });
            }
        }
        // Darkness Within: half the blood, rounded up, to its vampire; the
        // card burned with the rest, a new combat next too.
        for (id, to) in ended.iter().flat_map(|c| c.drains.clone()) {
            let n = std::mem::take(&mut self.state.cards[id.index()].counters).div_ceil(2);
            if self.state.minions[to.index()].present() {
                self.caused(Cause::Effect(Source::Card(id)), |e| {
                    e.state.gain_blood(to, n)
                });
            }
            if self.state.cards[id.index()].present() {
                self.burn_card_in_play(id);
            }
        }
        // Psyche! [CEL]: the new combat, both minions ready; this one's
        // after-combat effects lost, continuations included (RTR 20020501),
        // not its unlocks (LSJ 19980109).
        // Its natural order: Nar-Sheptha's re-read in the new combat.
        if let Some(c) = ended.as_ref().filter(|c| c.psyche) {
            let [x, y] = c.natural;
            let ready = |m: MinionId| self.state.minions[m.index()].ready();
            if ready(x) && ready(y) {
                if let Some(a) = self.action.as_mut() {
                    a.drop_continuations();
                    a.last_combat = Some([x, y]);
                    a.last_combat_inflicted.clear();
                    a.fought([x, y]);
                }
                let (at_resolution, after_resolution, queued, yawp) =
                    (c.at_resolution, c.after_resolution, c.queued, c.yawp);
                self.state.leave_combat();
                let next = PsycheNext {
                    pair: [x, y],
                    at_resolution,
                    after_resolution,
                    queued,
                    yawp,
                };
                // A window before the new combat (rules-qa 88.10).
                if self.facing_acting(x, y) {
                    let a = self.action.as_mut().expect("action context");
                    a.psyche_next = Some((next, a.state));
                    a.state = ActionState::QueuedCombat;
                    a.fresh_window();
                    self.flow = Flow::Action;
                    return;
                }
                self.settle_hand_rises();
                self.begin_psyche_combat(next);
                return;
            }
        }
        // Coordinate Attacks, Follow the Alpha: the actor locks and enters
        // combat with the opposing minion, still ready, barred as the card
        // says in the first round.
        if let Some((c, (m, i, maneuver, bar))) =
            ended.as_ref().and_then(|c| c.coordinate.map(|k| (c, k)))
        {
            let opposing = c.sides[1 - i].minion;
            let ready = |m: MinionId| self.state.minions[m.index()].ready();
            if ready(m)
                && ready(opposing)
                && !self.state.minions[m.index()].locked
                && !self.state.sworn_apart(m, opposing)
                && !self.state.barred_from_new_combat(m)
                && !self.state.barred_from_new_combat(opposing)
            {
                let at_resolution = c.at_resolution;
                self.state.leave_combat();
                self.settle_hand_rises();
                self.state.minions[m.index()].locked = true;
                let (x, y) = if i == 0 { (m, opposing) } else { (opposing, m) };
                self.begin_combat(x, y, at_resolution);
                let n = self.combat.as_mut().expect("the new combat");
                n.held_at_block.clear();
                match bar {
                    crate::cards::FirstRoundBar::StrikeCards if !c.joined => {
                        n.sides[1 - i].no_strike_cards_round = Some(1)
                    }
                    crate::cards::FirstRoundBar::StrikeCards => {}
                    crate::cards::FirstRoundBar::Maneuvers => {
                        n.sides[1 - i].no_maneuver_round = Some(1)
                    }
                }
                if maneuver {
                    n.sides[i].maneuvers += 1;
                }
                return;
            }
        }
        // Illusions of the Kindred: the crypt's bottom card, its blood before
        // its entry effects (ANK 20240724), in combat with the opposing
        // minion still ready, its player's own vampire need not be (ANK
        // 20180104); an imbued enters incapacitated (LSJ 20060323), no
        // combat; with none, it leaves as the action ends (LSJ 19991110).
        if let Some((c, (seat, i, full))) = ended.as_ref().and_then(|c| c.illusion.map(|k| (c, k)))
        {
            let opposing = c.sides[1 - i].minion;
            let at_resolution = c.at_resolution;
            let crypt = &mut self.state.seats[seat.index()].crypt;
            let bottom = (!crypt.is_empty()).then(|| crypt.take(0));
            if let Some((card, copy)) = bottom {
                let printed = &crate::crypt::CRYPT[card as usize];
                let blood = match (printed.imbued, full) {
                    (true, _) => 0,
                    (false, true) => printed.capacity,
                    (false, false) => printed.capacity / 2,
                };
                let m = self.add_minion(seat, card, blood, false);
                let v = &mut self.state.minions[m.index()];
                v.copy = crate::copies::Untracked(copy);
                v.incapacitated |= printed.imbued;
                self.state.illusions.0.push(m);
                self.vampire_entered(seat, m, card, false);
                let ready = |m: MinionId| self.state.minions[m.index()].ready();
                if ready(m)
                    && ready(opposing)
                    && !self.state.sworn_apart(m, opposing)
                    && !self.state.barred_from_new_combat(opposing)
                {
                    self.state.leave_combat();
                    self.settle_hand_rises();
                    let (x, y) = if i == 0 { (m, opposing) } else { (opposing, m) };
                    self.begin_combat(x, y, at_resolution);
                    let n = self.combat.as_mut().expect("the new combat");
                    n.held_at_block.clear();
                    n.remove_at_end.push(m);
                    return;
                }
                self.action
                    .as_mut()
                    .expect("an action")
                    .remove_at_end
                    .push(m);
            }
        }
        // Blissful Agony [VAL]: the opposing vampire, still ready, enters
        // combat with the chosen minion, still ready, going first (LSJ
        // 20011214-3, LSJ 20100604-1).
        if let Some((c, (m, i))) = ended.as_ref().and_then(|c| c.redirect.map(|k| (c, k))) {
            let opposing = c.sides[1 - i].minion;
            let ready = |m: MinionId| self.state.minions[m.index()].ready();
            if ready(m)
                && ready(opposing)
                && !self.state.sworn_apart(m, opposing)
                && !self.state.barred_from_new_combat(m)
                && !self.state.barred_from_new_combat(opposing)
            {
                let at_resolution = c.at_resolution;
                self.state.leave_combat();
                self.settle_hand_rises();
                self.begin_combat(opposing, m, at_resolution);
                let n = self.combat.as_mut().expect("the new combat");
                n.held_at_block.clear();
                return;
            }
        }
        // The combat Hedonism queued begins as this one ends (`after_combat`).
        if let Some(c) = ended
            .as_mut()
            .filter(|c| !c.after_resolution && !c.queued && c.yawp.is_none())
        {
            if self.queued_combat_follows() {
                c.lose_after_combat_effects(true);
            }
        }
        // FBI Special Affairs Division: its unpreventable environmental
        // damage to the acting vampire after the combat; enough counters,
        // burned.
        let fbi = ended.as_ref().map_or(0, |c| c.fbi_damage);
        if fbi > 0 {
            let acting = ended
                .as_ref()
                .zip(self.action.as_ref())
                .map(|(c, a)| c.acting_in(a));
            if let Some(acting) = acting {
                if self.state.minions[acting.index()].present() {
                    let by = match ended.as_ref().and_then(|c| c.fbi_card) {
                        Some(f) => Source::Card(f),
                        None => Source::Rule(Rule::Strikes),
                    };
                    self.caused(Cause::Effect(by), |e| {
                        e.damage_out_of_combat(acting, fbi, false)
                    });
                }
            }
            if let Some((f, _, burn_at)) = self.state.ally_burned_in_combat() {
                if self.state.cards[f.index()].counters >= burn_at {
                    self.burn_card_in_play(f);
                }
            }
        }
        if let Some(c) = &ended {
            self.persisted_to_torpor(c.sides.each_ref().map(|s| s.minion));
        }
        // Rötschreck: locked and sent to torpor now that combat ended.
        if let Some(t) = ended.as_ref().and_then(|c| c.rotschreck) {
            if self.state.minions[t.index()].ready() {
                self.state.minions[t.index()].locked = true;
                self.minions_to_torpor(&[t]);
            }
        }
        // Who fought, for "after a combat involving this vampire ends"
        // (Monster).
        if let (Some(c), Some(a)) = (ended.as_ref(), self.action.as_mut()) {
            a.last_combat = Some(c.natural);
            a.last_combat_inflicted = c
                .sides
                .iter()
                .filter(|s| s.inflicted_combat > 0)
                .map(|s| s.minion)
                .collect();
            a.fought(c.natural);
            a.last_contracts = c.contracts.clone();
        }
        // Mummify: "goes into torpor; put this card on the vampire", in
        // that order; an ally so sent burns (LSJ 20100413).
        for m in ended.iter().flat_map(|c| c.torpor_after_combat.clone()) {
            if self.state.minions[m.index()].ready() {
                self.minions_to_torpor(&[m]);
            }
        }
        // "After combat ends, put this card on this vampire" (Pass Through
        // Shadow [OBL]).
        for h in ended.iter().flat_map(|c| c.after_combat.clone()) {
            self.place_held(h, h.minion);
        }
        // Catatonic Fear [PRE]: the vampire's damage, after combat, so no
        // combat card prevents it (LSJ 20010205; RTR 19970630).
        // Its striker's printed aggravation too, read as it lands: Samuel
        // Haight's Riposte on Selena (rules-qa 77.23, corrected).
        for (m, n, from) in ended.iter().flat_map(|c| c.after_combat_damage.clone()) {
            if self.state.minions[m.index()].present() {
                // Not "in combat" (advanced rules §4.4.3): printed text only.
                let aggravated = self.state.inflicts_aggravated_on(from, m, false);
                let strike = Cause::Effect(Source::Minion(from));
                self.caused(strike, |e| e.damage_out_of_combat(m, n, aggravated));
            }
        }
        // Mariel, Lady Thunder: the retainers the combatants have now; an
        // immunity still holds (advanced rules §4.5.5).
        for (m, n, from) in ended
            .iter()
            .flat_map(|c| c.after_combat_retainer_damage.clone())
        {
            let retainers: Vec<CardId> = (0..self.state.cards.len())
                .map(|i| CardId(i as u32))
                .filter(|&r| {
                    let c = &self.state.cards[r.index()];
                    c.present()
                        && c.host == Some(m)
                        && self.state.is_retainer(r)
                        && !self.state.retainer_immune_non_aggravated(r)
                })
                .collect();
            let by = Cause::Effect(Source::Minion(from));
            for r in retainers {
                self.caused(by, |e| e.retainer_loses_life(r, n));
            }
        }
        // Kiss of Cathari [OBF]/[PRE]: locked again if it unlocked during
        // the combat (LSJ 20040601), and it does not unlock next time.
        // Oubliette [OBT]: an ally with no life left is burned.
        for (m, n, from) in ended.iter().flat_map(|c| c.after_combat_burn.clone()) {
            if self.state.minions[m.index()].present() {
                let strike = Cause::Effect(Source::Minion(from));
                self.caused(strike, |e| e.state.burn_blood(m, n));
                let v = &self.state.minions[m.index()];
                if v.is_ally() && v.blood == 0 {
                    self.lifeless(m);
                }
            }
        }
        // Mercy for the Weak: torpid or not (RTR 19970630).
        for (m, n, by) in ended.iter().flat_map(|c| c.after_combat_blood.clone()) {
            if self.state.minions[m.index()].present() {
                self.caused(Cause::Effect(by), |e| e.state.gain_blood(m, n));
            }
        }
        // Save Face, Imposing Phantasm: a minion still ready, whoever
        // controls it now (ANK 20220525).
        for (m, n, lost, by) in ended.iter().flat_map(|c| c.after_combat_gain.clone()) {
            let gain = if lost {
                ended
                    .iter()
                    .flat_map(|c| c.sides.iter())
                    .find(|s| s.minion == m)
                    .map_or(0, |s| s.combat_lost.saturating_sub(n))
            } else {
                n
            };
            if gain > 0 && self.state.minions[m.index()].ready() {
                self.caused(Cause::Effect(by), |e| e.state.gain_blood(m, gain));
            }
        }
        // Legacy of Power: together, an ally untouched (RTR 19960112).
        if let Some(c) = ended.as_ref().filter(|c| c.torpor_after) {
            let st = &self.state;
            let sent: Vec<MinionId> = c
                .sides
                .iter()
                .map(|s| s.minion)
                .filter(|&m| st.minions[m.index()].ready() && st.minions[m.index()].is_vampire())
                .collect();
            if !sent.is_empty() {
                self.minions_to_torpor(&sent);
            }
        }
        // Serpent's Numbing Kiss [PRE][SER]: the blood burned is mandatory
        // (ANK 20180420-2); locked again if unlocked meanwhile (LSJ
        // 20040601).
        for (h, on, blood, lock, only_one) in ended.iter().flat_map(|c| c.after_combat_put.clone())
        {
            if blood > 0 && self.state.minions[h.minion.index()].present() {
                let by = Cause::Effect(Source::Minion(h.minion));
                self.caused(by, |e| e.state.burn_blood(h.minion, blood));
            }
            // "A minion can have only one" (Unholy Penance): still played,
            // not put on (rules-qa 99.2).
            if self.state.minions[on.index()].present()
                && !(only_one && self.state.holds_its_name(on, h.card))
            {
                self.place_held(h, on);
                if lock {
                    self.state.minions[on.index()].locked = true;
                }
            }
        }
        for m in ended.iter().flat_map(|c| c.after_combat_stun.clone()) {
            let v = &mut self.state.minions[m.index()];
            if v.present() {
                v.locked = true;
                v.skip_unlock = true;
            }
        }
        if ended.as_ref().is_some_and(|c| c.at_resolution) {
            self.action.as_mut().expect("action context").resolved = true;
        }
        // Morbidity: the blood back to the vampire it came from, the card
        // burned.
        for (id, from) in ended.iter().flat_map(|c| c.morbidity.clone()) {
            let n = std::mem::take(&mut self.state.cards[id.index()].counters);
            if self.state.minions[from.index()].present() {
                self.caused(Cause::Effect(Source::Card(id)), |e| {
                    e.state.gain_blood(from, n)
                });
            }
            if self.state.cards[id.index()].present() {
                self.burn_card_in_play(id);
            }
        }
        // Inner Essence: its discount for this combat only.
        for id in ended.iter().flat_map(|c| c.burn_at_end.clone()) {
            if self.state.cards[id.index()].present() {
                self.burn_card_in_play(id);
            }
        }
        for m in ended.iter().flat_map(|c| c.burn_allies_at_end.clone()) {
            if self.state.minions[m.index()].present() {
                self.burn_minion(m);
            }
        }
        for id in ended.iter().flat_map(|c| c.return_at_end.clone()) {
            self.return_out_of_play(id);
        }
        // Trap, Conquer the Beast: burned as the combat ends.
        for (id, _) in ended.iter().flat_map(|c| c.traps.clone()) {
            if self.state.cards[id.index()].present() {
                self.burn_card_in_play(id);
            }
        }
        // Rage of Apedemak's hand size ends with the combat: the excess
        // discarded at once. Infernal Pursuit's draws, Aura Reading's open
        // hand end too.
        for s in ended.iter().flat_map(|c| c.sides.iter().map(|s| s.seat)) {
            self.state.seats[s.index()].timed.expire(Expiry::Combat);
            self.state.seats[s.index()].combat_open_hand = false;
        }
        // Abuse of Power: one combatant ready, the other not — the
        // controller of the ready one's opponent burns pool, the acting
        // minion's own if it is the one down (owner, 2026-10-08: rules-qa
        // 54.7).
        if let Some(c) = &ended {
            if let Some((n, card)) = c.one_ready_burn {
                let ready = |m: MinionId| self.state.minions[m.index()].ready();
                let [a, b] = [c.sides[0].minion, c.sides[1].minion];
                if ready(a) != ready(b) {
                    let down = if ready(a) { b } else { a };
                    let mut loss = vec![0; self.state.seats.len()];
                    loss[self.state.minions[down.index()].owner.index()] = n as i32;
                    self.caused(Cause::Effect(card), |e| e.burn_pool_batch(&loss));
                }
            }
            if let Some((n, card)) = c.one_ready_gains {
                let ready = |m: MinionId| self.state.minions[m.index()].ready();
                let [a, b] = [c.sides[0].minion, c.sides[1].minion];
                if ready(a) != ready(b) {
                    let m = if ready(a) { a } else { b };
                    self.caused(Cause::Effect(card), |e| e.state.gain_blood(m, n));
                }
            }
            // Pillars Fall: "if the opposing vampire is not ready, you can
            // put this card on this acting vampire" — one per vampire; the
            // action card enters play rather than the ash heap.
            if let Some(h) = c.put_if_opposing_down {
                let opposing = c.sides.iter().map(|s| s.minion).find(|&m| m != h.minion);
                let placed = (opposing.is_some_and(|o| !self.state.minions[o.index()].ready())
                    && self.state.minions[h.minion.index()].ready())
                .then(|| {
                    self.place_now(
                        crate::state::CardInPlay {
                            by: Some(h.minion),
                            ..crate::state::CardInPlay::entering(
                                h.card,
                                *h.copy,
                                h.seat,
                                Some(h.minion),
                                h.mode,
                            )
                        },
                        ModeLayers::Push,
                        true,
                    )
                })
                .flatten();
                if let (Some(_), Some(a)) = (placed, self.action.as_mut()) {
                    a.card_entered_play = true;
                }
            }
        }
        self.state.leave_combat();
        // Games of Instinct: after the combat (LSJ 20100324).
        if let Some((c, by)) = ended
            .as_ref()
            .and_then(|c| c.lone_ready_gains_capacity.map(|by| (c, by)))
        {
            let [a, b] = [c.sides[0].minion, c.sides[1].minion];
            let ready = |m: MinionId| self.state.minions[m.index()].ready();
            let winner = match (ready(a), ready(b)) {
                (true, false) => Some((a, b)),
                (false, true) => Some((b, a)),
                _ => None,
            };
            if let Some((w, l)) = winner {
                if self.state.minions[l.index()].is_vampire() {
                    let n = self.state.capacity_of(l).unwrap_or(0);
                    self.caused(Cause::Effect(by), |e| e.state.gain_blood(w, n));
                }
            }
        }
        if let Some((m, clan, n)) = ended.as_ref().and_then(|c| c.won_uncontrolled_blood) {
            let c = ended.as_ref().expect("combat");
            let other = c.sides.iter().find(|s| s.minion != m).map(|s| s.minion);
            let v = &self.state.minions[m.index()];
            if v.ready() && other.is_some_and(|o| !self.state.minions[o.index()].ready()) {
                self.interrupts
                    .push(crate::draws::Interrupt::UncontrolledBlood {
                        seat: v.owner,
                        clan: Some(clan),
                        n,
                        may: false,
                        cause: Cause::Effect(Source::Minion(m)),
                        older_than: None,
                    });
            }
        }
        let yawp = ended.as_ref().and_then(|c| {
            let acting = self.action.as_ref().map(|a| a.acting);
            let torpored = acting.is_some_and(|m| c.torpored.contains(&m));
            c.yawp.map(|yawp| (yawp, acting_ready && !torpored))
        });
        self.after_combat_ends(
            ended.as_ref().is_some_and(|c| c.after_resolution),
            ended.as_ref().is_some_and(|c| c.queued),
            yawp,
        );
    }

    /// Where the action goes as its combats are over: back to its
    /// after-resolution window, its step after a queued combat, Yawp Court's
    /// end (its Sabbat vampire, the acting one still ready), or the
    /// after-combat window.
    fn after_combat_ends(
        &mut self,
        after_resolution: bool,
        queued: bool,
        yawp: Option<((MinionId, CardId), bool)>,
    ) {
        if after_resolution {
            self.back_to_after_resolution();
        } else if queued {
            self.resume_after_queued_combat();
        } else if let Some(((sabbat, court), ready)) = yawp {
            self.after_yawp_combat(sabbat, court, ready);
        } else {
            self.after_combat();
        }
    }

    /// Psyche!'s combat begins, the same two minions: no block began it, so
    /// block riders and "when blocking" equipment (Sniper Rifle) do not
    /// carry over (LSJ 20010813, LSJ 20010814). Either one no longer ready
    /// after Obedience's window, the action goes on as the first combat
    /// ended.
    pub(crate) fn begin_psyche_combat(&mut self, next: PsycheNext) {
        let [x, y] = next.pair;
        let ready = |m: MinionId| {
            self.state.minions[m.index()].ready() && !self.state.barred_from_new_combat(m)
        };
        if !(ready(x) && ready(y)) {
            let a = self.action.as_mut().expect("action context");
            a.resolved |= next.at_resolution;
            let ready = self.state.minions[a.acting.index()].ready();
            let yawp = next.yawp.map(|yawp| (yawp, ready));
            self.after_combat_ends(next.after_resolution, next.queued, yawp);
            return;
        }
        self.begin_combat(x, y, next.at_resolution);
        let n = self.combat.as_mut().expect("the new combat");
        n.held_at_block.clear();
        n.after_resolution = next.after_resolution;
        n.queued = next.queued;
        n.yawp = next.yawp;
    }

    /// Psyche!'s next combat is with the acting minion: reactions keyed to
    /// a minion "about to enter combat with" it may come first (Obedience,
    /// LSJ 19991025), the window elided when none can.
    fn facing_acting(&self, x: MinionId, y: MinionId) -> bool {
        self.action
            .as_ref()
            .is_some_and(|a| (x == a.acting) != (y == a.acting))
    }

    /// Dam the Heart's River [QUI]: each chosen strike not from a card
    /// costs its minion the toll now, an ally's last life burning it (LSJ
    /// 20090703). True when the combat ended.
    fn pay_strike_tolls(&mut self) -> bool {
        // Lucian's: none on a strike at a card on him (LSJ 20090528-2).
        let printed: Vec<u8> = (0..2).map(|i| self.printed_strike_toll(i)).collect();
        let c = self.combat.as_mut().expect("combat context");
        let mut due = Vec::new();
        for (i, s) in c.sides.iter_mut().enumerate() {
            let against = if s.aimed_aside() { 0 } else { printed[i] };
            let toll = s.toll_for(s.strike) + against;
            if std::mem::take(&mut s.toll_due) && s.strike.is_some() && toll > 0 {
                due.push((s.minion, toll));
            }
        }
        for (m, n) in due {
            let toll = Cause::Cost(Source::Minion(m));
            if self.caused(toll, |e| e.state.burn_blood_or_life(m, n)) {
                self.lifeless(m);
            }
        }
        self.combat.is_none()
    }

    /// "Strikes against Lucian cost an additional blood or life": the
    /// toll on side `i`'s strikes printed on the opposing minion, read live.
    pub(crate) fn printed_strike_toll(&self, i: usize) -> u8 {
        let c = self.combat.as_ref().expect("combat context");
        let ctx = crate::state::PrintedCtx {
            opponent: Some(c.sides[1 - i].minion),
            ..Default::default()
        };
        self.state
            .printed_mod(c.sides[i].minion, cards::Stat::StrikesAgainstToll, ctx)
            .max(0) as u8
    }

    /// A strike choice at the opposing minion itself (not aimed at a
    /// retainer) whose mode is not usable against flight (Earthshock).
    fn strike_barred_against_flight(&self, seat: SeatId, o: &Choice) -> bool {
        let mode = match *o {
            Choice::Play {
                card,
                mode,
                target: cards::Target::None | cards::Target::Minion(_),
                ..
            } => cards::lookup(self.playable_card(seat, card)).map(|d| &d.modes[mode as usize]),
            Choice::UseAbility {
                source,
                ability,
                target: cards::Target::None | cards::Target::Minion(_),
                ..
            } => Some(source.mode(&self.state, ability)),
            _ => None,
        };
        mode.is_some_and(|m| m.effects.contains(&Effect::NotAgainstFlight))
    }

    /// At long range, each ranged strike among `options` may instead be
    /// aimed at one of the opposing minion's retainers (rulebook "Retainers
    /// and Combat"), or at the opposing Winged Second ("as a retainer could
    /// be"): the same choice with that retainer, or that minion, as its
    /// target.
    fn with_retainer_targets(&self, i: usize, mut options: Vec<Choice>) -> Vec<Choice> {
        let c = self.combat.as_ref().expect("combat context");
        if c.range != Range::Long {
            return options;
        }
        let st = &self.state;
        let opposing = c.sides[1 - i].minion;
        let mut retainers: Vec<cards::Target> = (0..st.cards.len())
            .map(|k| CardId(k as u32))
            .filter(|r| {
                let card = &st.cards[r.index()];
                card.present() && card.host == Some(opposing) && st.is_retainer(*r)
            })
            .map(cards::Target::Card)
            .collect();
        retainers.extend(
            c.sides[1 - i]
                .second
                .filter(|&w| st.minions[w.index()].ready())
                .map(cards::Target::Minion),
        );
        if retainers.is_empty() {
            return options;
        }
        // Only usable against a vampire (Waxen Poetica): never a retainer.
        let ranged = |mode: &cards::ModeDef| {
            !mode.requires.contains(&cards::Requirement::OpponentVampire)
                && mode.effects.iter().any(|e| {
                    matches!(
                        e,
                        Effect::Strike(
                            StrikeKind::Damage { ranged: true, .. }
                                | StrikeKind::StealBlood { ranged: true, .. }
                                | StrikeKind::RangedStrength { .. }
                        )
                    )
                })
        };
        let seat = c.sides[i].seat;
        let mut aimed = Vec::new();
        for o in &options {
            let mode = match *o {
                Choice::Play { card, mode, .. } => {
                    let id = self.playable_card(seat, card);
                    cards::lookup(id).map(|d| &d.modes[mode as usize])
                }
                Choice::UseAbility {
                    source, ability, ..
                } => Some(source.mode(st, ability)),
                _ => None,
            };
            if !mode.is_some_and(ranged) {
                continue;
            }
            for &r in &retainers {
                aimed.push(match *o {
                    Choice::Play {
                        card, mode, actor, ..
                    } => Choice::Play {
                        card,
                        mode,
                        actor,
                        target: r,
                    },
                    Choice::UseAbility {
                        source,
                        ability,
                        actor,
                        ..
                    } => Choice::UseAbility {
                        source,
                        ability,
                        actor,
                        target: r,
                    },
                    _ => unreachable!(),
                });
            }
        }
        // The round's granted strike, if ranged.
        let round_ranged = matches!(
            c.sides[i].round_strike,
            Some(
                StrikeKind::Damage { ranged: true, .. }
                    | StrikeKind::StealBlood { ranged: true, .. }
            )
        );
        if round_ranged && options.contains(&Choice::RoundStrike { at: None }) {
            // A granted strike names a card only: no second.
            aimed.extend(retainers.iter().filter_map(|&r| match r {
                cards::Target::Card(r) => Some(Choice::RoundStrike { at: Some(r) }),
                _ => None,
            }));
        }
        options.extend(aimed);
        options
    }

    /// "A vampire burns 1 blood after using a press to continue combat with
    /// her" (Petra): the press just used, if its opponent prints a toll.
    pub(crate) fn pay_press_toll(&mut self) {
        let Some(c) = self.combat.as_mut() else {
            return;
        };
        let Some(i) = c.press_toll.take() else {
            return;
        };
        let (presser, foe) = (c.sides[i].minion, c.sides[1 - i].minion);
        if !self.state.minions[presser.index()].is_vampire() {
            return;
        }
        let ctx = crate::state::PrintedCtx {
            opponent: Some(presser),
            ..Default::default()
        };
        let n = self
            .state
            .printed_mod(foe, cards::Stat::ContinuePressToll, ctx)
            .max(0) as u8;
        if n > 0 {
            let printed = Cause::Effect(Source::Minion(foe));
            self.caused(printed, |e| e.state.burn_blood(presser, n));
        }
    }

    /// A diablerie in combat, its victim's controller asked: Amaranth's
    /// instead of torpor (rules-qa 113.10), a replaced one back to torpor;
    /// else Liquefy the Mortal Coil [VIC]'s.
    pub(crate) fn combat_diablerie(&mut self, d: MinionId, v: MinionId, amaranth: bool) {
        let rule = Cause::Effect(Source::Rule(Rule::Diablerie));
        if let Some(c) = self.combat.as_mut() {
            c.diablerizing = true;
        }
        let made = self.caused(rule, |e| e.diablerise_to(d, v, !amaranth));
        let Some(c) = self.combat.as_mut() else {
            return;
        };
        c.diablerizing = false;
        if made {
            c.diablerized = Some((d, v));
            c.round_over |= amaranth;
        } else if amaranth && self.state.minions[v.index()].ready() {
            if let Some(i) = c.side_of_minion(v) {
                c.sides[i].sent_to_torpor = true;
                c.back_to_torpor = true;
            }
        }
    }

    /// `m`, in the combat, cannot strike this round (Skin Trap [VIC]).
    pub(crate) fn bar_strike_this_round(&mut self, m: MinionId) {
        if let Some(c) = self.combat.as_mut() {
            if let Some(i) = c.side_of_minion(m) {
                c.sides[i].no_strike_round = Some(c.round);
            }
        }
    }

    /// Effects of a combat card resolved during the combat.
    pub(crate) fn apply_combat_effect(&mut self, effect: Effect, play: &PlayCtx) {
        self.apply_combat_effect_from(effect, play, played_tags(play));
    }

    /// `apply_combat_effect`, its source requiring `tags`: an ability's,
    /// the Disciplines its card in play was played with.
    pub(crate) fn apply_combat_effect_from(
        &mut self,
        effect: Effect,
        play: &PlayCtx,
        tags: &'static [&'static str],
    ) {
        // Strike at the True Flesh: a prevention neither an equipment's nor
        // a strike's leaves the hardened damage.
        let equipment = play.card != u16::MAX
            && LIBRARY[play.card as usize]
                .types
                .contains(&crate::library::CardType::Equipment);
        let shelved = match self.combat.as_mut() {
            Some(c) if effect.prevents() && !equipment => c.shelve_hardened(),
            _ => [0; 2],
        };
        // Poker: a prevention by a source requiring the watched Discipline
        // (rules-qa 38.4: the mode played).
        if let Some(c) = self.combat.as_mut().filter(|_| effect.prevents()) {
            for s in &mut c.sides {
                s.preventing_with = s
                    .all_prevented_watch
                    .and_then(|(_, d)| tags.iter().any(|t| t.eq_ignore_ascii_case(d)).then_some(d));
            }
        }
        self.apply_combat_effect_now(effect, play, tags);
        if let Some(c) = self.combat.as_mut() {
            c.unshelve_hardened(shelved);
            for s in &mut c.sides {
                s.preventing_with = None;
            }
        }
        self.offer_maneuver_cancel();
    }

    /// A maneuver the opposing side may cancel (Rigor Mortis [THN]): its
    /// player asked, the maneuvering minion offered.
    fn offer_maneuver_cancel(&mut self) {
        let Some(c) = self.combat.as_mut() else {
            return;
        };
        if !std::mem::take(&mut c.maneuver_cancel_due) {
            return;
        }
        let Some((i, ..)) = c.maneuver_undo else {
            return;
        };
        let (by, of, m) = (c.sides[1 - i].seat, c.sides[i].seat, c.sides[i].minion);
        self.interrupts.push(crate::draws::Interrupt::MinionOf {
            seat: by,
            of,
            purpose: crate::draws::MinionPurpose::CancelManeuver(m),
        });
    }

    fn apply_combat_effect_now(
        &mut self,
        effect: Effect,
        play: &PlayCtx,
        tags: &'static [&'static str],
    ) {
        // From a minion out of the combat (Alejandro Aguirre).
        if let Effect::DamageEachCombatantBeforeRange(n) = effect {
            let st = &self.state;
            let c = self.combat.as_mut().expect("combat context");
            for s in &mut c.sides {
                s.pre_range_unpreventable += n;
                // True Faith on Alejandro: his damage aggravated (ANK
                // 20210620).
                s.pre_range_aggravated |= play
                    .actor
                    .is_some_and(|a| st.inflicts_aggravated_on(a, s.minion, true));
            }
            return;
        }
        // Brother's Blood: by a minion out of the combat, on its player's
        // combatant; landed, not prevented (the donor's blood mending it).
        if let Effect::MendOwnCombatant { aggravated } = effect {
            let st = &self.state;
            let c = self.combat.as_mut().expect("combat context");
            let i = c.sides.iter().position(|s| s.seat == play.seat);
            if aggravated && !i.is_some_and(|i| destruction_pending(st, c, i)) {
                return;
            }
            if let Some(s) = c.sides.iter_mut().find(|s| s.seat == play.seat) {
                let p = &mut s.pending;
                if aggravated && p.aggravated > 0 {
                    p.aggravated -= 1;
                    p.gun_aggravated = p.gun_aggravated.min(p.aggravated);
                    s.healed += 1;
                } else if !aggravated && p.normal > 0 {
                    p.normal -= 1;
                    p.gun = p.gun.min(p.normal);
                    s.healed += 1;
                }
            }
            return;
        }
        // Masque of Judas [AUS][OBF], Lessons in the Steel [AUS][FOR]: the
        // opposing minion's controller's hand.
        if let Effect::OpposingControllerDiscardsAtRandomHeld(_)
        | Effect::OpposingControllerDiscardsChosen = effect
        {
            let c = self.combat.as_ref().expect("combat context");
            let actor = play.actor.expect("combat card actor");
            let i = c.side_of_minion(actor).expect("a combatant");
            let theirs = self.state.minions[c.sides[1 - i].minion.index()].owner;
            if let Effect::OpposingControllerDiscardsAtRandomHeld(n) = effect {
                let k = (n as usize).min(self.state.seats[theirs.index()].hand.len());
                self.discard_at_random(theirs, k);
                self.replace_or_hold(theirs, k, true);
            } else {
                self.interrupts
                    .push(crate::draws::Interrupt::DiscardFromHandOf {
                        seat: play.seat,
                        of: Some(theirs),
                        up_to: None,
                    });
            }
            return;
        }
        if let Effect::DamageOpposingOwnCombatantNow(n) = effect {
            let c = self.combat.as_ref().expect("combat context");
            let foes: Vec<MinionId> = (0..2)
                .filter(|&i| c.sides[i].seat == play.seat)
                .map(|i| c.sides[1 - i].minion)
                .collect();
            for m in foes {
                self.damage_out_of_combat(m, n, false);
            }
            return;
        }
        if let Effect::AggravatedAsNormal { lock: Some(h), .. } = effect {
            let actor = play.actor.expect("combat card actor");
            if self.state.holds_unlocked(actor, h) > 0 {
                self.lock_held(actor, h, 1, None);
                if let Some(a) = self.action.as_mut() {
                    a.aggravated_as_normal.push(actor);
                }
            }
        }
        // Armor of Vitality [FOR]: the opposing melee weapon whose strike
        // damage is pending on the actor, burned before the damage resolves.
        if effect == Effect::BurnOpposingMeleeWeaponIfItHit {
            let c = self.combat.as_ref().expect("combat context");
            let actor = play.actor.expect("combat card actor");
            let st = &self.state;
            let weapon = c.side_of_minion(actor).and_then(|i| {
                let o = &c.sides[1 - i];
                o.resolved_with.filter(|&w| {
                    let wc = &st.cards[w.index()];
                    o.melee_struck
                        && c.sides[i].strike_damage.total() > 0
                        && wc.present()
                        && wc.host == Some(o.minion)
                        && cards::melee_strike(wc.card).is_some()
                })
            });
            if let Some(w) = weapon {
                self.burn_card_in_play(w);
            }
            return;
        }
        // Horrid Reality: the first weapon from the top (TOM 19951212-1), the
        // library shuffled; its requirements unmet, burned (RTR 20010711);
        // free, contesting nothing.
        if let Effect::EquipFirstWeaponFound { shuffle_back } = effect {
            let actor = play.actor.expect("combat card actor");
            let seat = play.seat;
            let lib = &mut self.state.seats[seat.index()].library;
            let found = lib.iter().rposition(|&c| cards::is_weapon(c));
            let found = found.map(|k| lib.take(k));
            lib.shuffle(&mut self.rng);
            let Some((card, copy)) = found else {
                return;
            };
            if !self.equip_requirements_met_by(actor, card, true) {
                self.state.seats[seat.index()].to_ash(card, copy);
                return;
            }
            let p = PlayCtx {
                copy: crate::copies::Untracked(copy),
                ..PlayCtx::new(seat, card, 0, Some(actor), cards::Target::Minion(actor), 0)
            };
            self.uncontested_entry = true;
            let id = self.put_equipment(seat, actor, p);
            self.uncontested_entry = false;
            if let (Some(id), Some(c)) = (id, self.combat.as_mut()) {
                c.end_fate.push((id, shuffle_back));
            }
            return;
        }
        // Illusions of the Kindred: "Combat ends" (Outside the Hourglass's
        // pre-range damage still landing, ANK 20180104).
        if let Effect::IllusionaryCombat { full } = effect {
            let c = self.combat.as_mut().expect("combat context");
            let actor = play.actor.expect("combat card actor");
            let i = c.side_of_minion(actor).expect("a combatant");
            c.illusion = Some((play.seat, i, full));
            self.end_combat_now();
            return;
        }
        if let Effect::LockHeldToUnlock(h) = effect {
            let actor = play.actor.expect("combat card actor");
            if self.state.holds_unlocked(actor, h) > 0 {
                self.lock_held(actor, h, 1, None);
                self.effect_unlock(actor);
            }
            return;
        }
        let c = self.combat.as_mut().expect("combat context");
        let actor = play.actor.expect("combat card actor");
        // Effects of a minion out of the combat, on the target in it
        // (Martyr's Resilience).
        match effect {
            Effect::TargetStrikeDamagePlus(n) => {
                if let cards::Target::Minion(m) = play.target {
                    if let Some(t) = c.side_of_minion(m) {
                        c.sides[t].raise_strike(n);
                    }
                }
                return;
            }
            Effect::TargetCombatManeuver => {
                if let cards::Target::Minion(m) = play.target {
                    if let Some(t) = c.side_of_minion(m) {
                        c.sides[t].bank(Bank::CombatManeuvers, &[]);
                    }
                }
                return;
            }
            Effect::PreventNonAggravatedOnTarget(n) => {
                let back = match c.step {
                    Step::Prevent(k) => Some(k),
                    _ => None,
                };
                if let cards::Target::Minion(m) = play.target {
                    if let Some(t) = c.side_of_minion(m) {
                        let before = c.sides[t].pending;
                        c.sides[t].pending.prevent(n, false);
                        c.settle_source(t, before, false, play.seat, back);
                    }
                }
                return;
            }
            Effect::PreventOnTarget(_) | Effect::PreventOnTargetXPlus(_) => {
                let n = match effect {
                    Effect::PreventOnTarget(n) => n,
                    Effect::PreventOnTargetXPlus(k) => play.x + k,
                    _ => unreachable!(),
                };
                let back = match c.step {
                    Step::Prevent(k) => Some(k),
                    _ => None,
                };
                match play.target {
                    cards::Target::Minion(m) => {
                        if let Some(t) = c.side_of_minion(m) {
                            c.prevent_by(t, n, play.seat, back);
                        }
                    }
                    cards::Target::Card(r) => {
                        let mut left = n;
                        for e in c.retainer_pending.iter_mut().filter(|e| e.0 == r) {
                            let p = left.min(e.1);
                            e.1 -= p;
                            left -= p;
                        }
                    }
                    _ => {}
                }
                return;
            }
            // In the combat or not (an actor out of it).
            Effect::ActorBurnsBloodX => {
                self.state.burn_blood(actor, play.x);
                return;
            }
            // Save Face: by a vampire out of the combat, at a combatant.
            Effect::TargetMandatoryContinuePress => {
                let t = play.target.minion();
                if let Some(j) = c.side_of_minion(t) {
                    c.sides[j].mandatory_press += 1;
                }
                return;
            }
            Effect::TargetGainsAfterCombat(n) => {
                let by = play.source();
                c.after_combat_gain
                    .push((play.target.minion(), n, false, by));
                return;
            }
            // Each replaced at once (rules-digest §3.22, rules-qa 124.226).
            Effect::ActorDiscardsXAtRandom => {
                let k = (play.x as usize).min(self.state.seats[play.seat.index()].hand.len());
                self.discard_at_random(play.seat, k);
                self.replace(play.seat, k, None);
                return;
            }
            Effect::ActorBurnsBlood(n) => {
                self.state.burn_blood(actor, n);
                return;
            }
            _ => {}
        }
        // An actor out of the combat plays for its Methuselah's combatant
        // (`Actor::OwnOutOfCombat`).
        let i = c
            .side_of_minion(actor)
            .or_else(|| c.side_of(play.seat))
            .expect("actor in combat");
        match effect {
            Effect::JoinAsSecond => c.sides[i].second = Some(actor),
            // A strike card's; `resolve_ability` names a card in play as
            // the source afterward.
            Effect::Strike(k) => {
                let initial = c.pair == 0;
                // A strike card paid its toll in its cost; a weapon's or a
                // vampire's strike pays as the pair is chosen.
                let card = cards::lookup(play.card).is_some_and(|d| {
                    d.modes.get(play.mode as usize).is_some_and(|m| {
                        m.effects.contains(&Effect::Strike(k))
                            || m.effects.contains(&Effect::CommittedStrike(k))
                    })
                });
                let second = c.sides[1 - i].second;
                let s = &mut c.sides[i];
                s.set_strike(Some(k));
                s.as_ranged = s.as_ranged_due.take().is_some();
                s.strike_play = Some((play.card, play.mode));
                s.strike_copy = play.copy;
                s.toll_due = !card;
                s.burn_ally_later = false;
                s.torpor_at_unlock = None;
                // A card target: the retainer a ranged strike is aimed at,
                // or the equipment a burn-equipment strike names.
                match (k, play.target) {
                    (
                        StrikeKind::BurnEquipment { .. }
                        | StrikeKind::RangedBurnEquipment
                        | StrikeKind::StealEquipment
                        | StrikeKind::ChosenWeaponDamage { .. }
                        | StrikeKind::ChosenWeaponPoolCost,
                        cards::Target::Card(w),
                    ) => {
                        s.strike_at = None;
                        s.strike_weapon = Some(w);
                    }
                    (_, cards::Target::Card(r)) => s.strike_at = Some(r),
                    // Winged Second, aimed at "as a retainer could be".
                    (_, cards::Target::Minion(m)) if second == Some(m) => {
                        s.strike_at = None;
                        s.strike_at_second = true;
                    }
                    _ => s.strike_at = None,
                }
                s.chosen = true;
                if initial {
                    s.committed = None;
                    s.committed_ability = None;
                } else {
                    s.additional_with = None;
                    s.additional_like = None;
                }
            }
            Effect::FortitudeProofStrike => c.sides[i].fortitude_proof = true,
            Effect::EquipmentProofStrike => c.sides[i].equipment_proof = true,
            Effect::StrikePlusX => c.sides[i].raise_strike(play.x),
            // At the maneuver, a maneuver committing the strike (Slam
            // [POT], Aid from Bats); at strike declaration, the strike.
            Effect::CommittedStrike(k) if c.step == Step::DetermineRange => {
                c.maneuver(i);
                c.sides[i].committed_card = Some(k);
            }
            Effect::CommittedStrike(k) => {
                self.apply_combat_effect_now(Effect::Strike(k), play, tags)
            }
            Effect::AdditionalStrikeOnly { kind, limited } => {
                c.sides[i].additional += 1;
                c.sides[i].additional_only = Some(kind);
                c.sides[i].limited_used |= limited;
            }
            // No strike got, no limit used (owner, 2026-09-26: rules-qa
            // 29.8).
            Effect::AdditionalStrikesX { limited } => {
                c.sides[i].additional += play.x;
                c.sides[i].limited_used |= limited && play.x > 0;
            }
            // At the maneuver, a maneuver committing the weapon's strike
            // (Lam Into [for]); at strike declaration, the strike.
            Effect::CommittedWeaponStrikePlus(n) if c.step == Step::DetermineRange => {
                let w = play.target.card();
                let k = cards::weapon_damage_strike(self.state.cards[w.index()].card)
                    .expect("a weapon's strike")
                    .1;
                c.maneuver(i);
                c.sides[i].committed_card = Some(k);
                c.sides[i].committed_weapon = Some((w, n));
            }
            // The weapon's own strike and its riders, +n damage, from that
            // card (gone by resolution, no effect: spec §4.10.4).
            Effect::WeaponStrikePlus(n) | Effect::CommittedWeaponStrikePlus(n) => {
                self.weapon_strike_plus(actor, play.target.card(), n, true);
            }
            // Orgy of Blood: the burned ally's recruit cost, to each
            // vampire of the player's in play (in torpor too).
            Effect::OrgyOfBlood => {
                let o = c.sides[1 - i].minion;
                let x = if self.state.minions[o.index()].kind.ally_card().is_some() {
                    self.state.ally_cost(o)
                } else {
                    0
                };
                let mine: Vec<MinionId> = self
                    .state
                    .minions_of(play.seat)
                    .filter(|&m| self.state.minions[m.index()].is_vampire())
                    .collect();
                for m in mine {
                    self.state.gain_blood(m, x);
                }
            }
            // Drawing Out the Beast: a frenzy card on the opposing vampire,
            // unless immune (Tranquility Shield).
            Effect::DrawOutBeast { damage } => {
                let o = &mut c.sides[1 - i];
                if !o.frenzy_immune {
                    o.frenzy_strength += 1;
                    o.no_long_maneuver = true;
                    o.no_end_press = true;
                    o.bar_equipment(&mut self.state, true);
                    o.press_damage += u8::from(damage);
                }
            }
            // A frenzy card on the opposing minion, unless immune (Tranquility
            // Shield).
            Effect::OpposingRestraint { equipment } => {
                let o = &mut c.sides[1 - i];
                if !o.frenzy_immune {
                    o.no_close_maneuver = true;
                    o.no_continue_press = true;
                    if equipment {
                        o.bar_equipment(&mut self.state, true);
                    }
                }
            }
            Effect::OpposingCombatCardsCost(n) => {
                let vampire = !self.state.minions[c.sides[1 - i].minion.index()].is_ally();
                let o = &mut c.sides[1 - i];
                if vampire && !o.frenzy_immune {
                    o.combat_card_surcharge += n;
                }
            }
            Effect::FrenzyShield => {
                let s = &mut c.sides[i];
                s.frenzy_immune = true;
                // Dam the Heart's River's frenzy lifted.
                s.strike_card_toll = s.strike_card_toll.saturating_sub(s.strike_toll);
                s.strike_toll = 0;
                s.more_damage_taken = 0;
                s.no_close_maneuver = false;
                s.no_continue_press = false;
                s.frenzy_no_equipment = false;
                if !s.no_equipment {
                    let m = s.minion;
                    self.state.equipment_barred.retain(|&b| b != m);
                }
                let s = &mut c.sides[i];
                s.combat_card_surcharge = 0;
                s.no_long_maneuver = false;
                s.no_end_press = false;
                s.frenzy_strength = 0;
                s.press_damage = 0;
                s.free_strikes_each_round = 0;
                s.press_blood = 0;
            }
            Effect::FleshOfMarble { aggravated } => {
                let s = &mut c.sides[i];
                s.marble = Some(aggravated || s.marble == Some(true));
            }
            Effect::WeatherDamage { escalate } => c.weather.push((c.round, escalate)),
            Effect::PreRangeDamage(n) => c.sides[1 - i].pre_range += n,
            Effect::ShieldFromOpposingStrike(n) => c.sides[i].strike_shield += n,
            Effect::OpposingCelerityMayBurnToPrevent(n) => {
                c.sides[1 - i].celerity_burn_prevent = Some((
                    n,
                    Source::Played {
                        card: play.card,
                        copy: *play.copy,
                    },
                ))
            }
            // Pulled Fangs: not strike damage, offered to prevention before
            // it lands, the end of the round then resumed (rules-qa 74.1);
            // on a vampire sent to torpor this round too (74.13); one
            // burned is no target (`Requirement::OpponentPresent`).
            Effect::DamageOpponentNow(n) => {
                let (from, to) = (c.sides[i].minion, c.sides[1 - i].minion);
                let n = n.saturating_sub(self.state.damage_reduction(to, from));
                if n > 0 {
                    let o = &mut c.sides[1 - i];
                    o.pending.normal += n;
                    o.preventing = true;
                    c.others_prevented = false;
                    c.end_of_round_damage = true;
                    c.step = Step::Prevent(1 - i);
                }
            }
            // At once, where it lands: the flow may move on (an oust).
            Effect::OpponentToTorporOrBurned => {
                let o = &mut c.sides[1 - i];
                if self.state.minions[o.minion.index()].ready() {
                    o.sent_to_torpor = true;
                    if self.apply_damage() {
                        self.ousted_during_play = true;
                    }
                }
            }
            Effect::UndodgeableStrike => c.sides[i].undodgeable_strike = true,
            Effect::RetainerDamageWithStrike { n, aggravated, own } => {
                c.sides[i].retainer_strike_damage = n;
                c.sides[i].retainer_strike_aggravated = aggravated;
                c.sides[i].retainer_strike_own = own;
            }
            Effect::UndodgeableThisRound => c.sides[i].undodgeable_round = true,
            Effect::AggravatedStrike => c.sides[i].aggravated_strike = true,
            Effect::BurnElectronicOnCombatants => c.sides[i].burns_electronic = true,
            Effect::Expiate => c.sides[i].expiate += 1,
            Effect::NeverAggravatedStrike => c.sides[i].never_aggravated = true,
            Effect::UnpreventableIfBlackHand => c.sides[i].unpreventable_if_black_hand = true,
            Effect::FirstStrike => c.sides[i].first_strike = true,
            Effect::FirstStrikeThisRound => c.sides[i].first_strike_round = true,
            Effect::LoadGun(ammo) => {
                if let Some(w) = c.sides[i].strike_source {
                    c.ammo.push((w, ammo));
                }
            }
            Effect::BurnOpponentInsteadOfTorpor => c.sides[1 - i].burn_instead_of_torpor = true,
            Effect::DiablerizeOpponentInsteadOfTorpor => {
                c.sides[1 - i].diablerized_instead_of_torpor = true;
            }
            Effect::TakeOpponentInsteadOfGoingDown { ally_life } => {
                c.sides[1 - i].taken_instead = Some((c.sides[i].seat, ally_life));
            }
            Effect::TorporAfterCombat { quiet_rounds } => {
                c.sides[i].persisting = true;
                if let Some(k) = quiet_rounds {
                    c.quiet_rounds = 0;
                    c.quiet_limit = Some(k);
                }
                self.state.minions[c.sides[i].minion.index()].torpor_after_combat = true;
            }
            // At once: the flow may move on (an oust).
            Effect::OpposingControllerBurnsPool(n) => {
                let seat = self.state.minions[c.sides[1 - i].minion.index()].owner;
                let mut loss = vec![0; self.state.seats.len()];
                loss[seat.index()] = n as i32;
                self.burn_pool_batch(&loss);
                if self.combat_ousts() {
                    self.ousted_during_play = true;
                }
            }
            Effect::PutOnOpponentOnHit { counters, only_one } => {
                c.sides[i].held = Some(Held::from_play(play, actor, counters));
                c.sides[i].held_only_one = only_one;
            }
            Effect::PutOnSelfAsStrikeResolves => {
                c.sides[i].held_self = Some(Held::from_play(play, actor, 0));
            }
            Effect::BurnOpposingAllyOnHit => c.sides[i].burns_ally_on_hit = true,
            Effect::StunOpponentOnHit => c.sides[i].stuns_on_hit = true,
            Effect::PutOnActorAfterCombat => c.after_combat.push(Held::from_play(play, actor, 0)),
            Effect::ActorToTorporAfterCombat => c.torpor_after_combat.push(actor),
            Effect::AimExtraDamage { n, no_press } => {
                c.sides[i].aim = n;
                c.sides[i].aim_no_press = no_press;
            }
            // The retainer named as the aim was played (Target Retainer).
            // The opposing Winged Second, as a retainer could be.
            Effect::AimAtTargetRetainer => match play.target {
                cards::Target::Card(r) => c.sides[i].strike_at = Some(r),
                cards::Target::Minion(m) if c.sides[1 - i].second == Some(m) => {
                    c.sides[i].strike_at_second = true;
                }
                _ => {}
            },
            Effect::RoundPressByDamage(p) => c.sides[i].damage_presses.push(p),
            Effect::CommitInitialStrike(k) => c.sides[i].committed_card = Some(k),
            Effect::OpposingInitialFirstStrike => c.sides[1 - i].initial_first_strike = true,
            Effect::InitialFirstStrikeThisRound => c.sides[i].initial_first_strike = true,
            Effect::OpposingStrengthMinusThisRound(n) => c.sides[1 - i].strength_minus_round += n,
            Effect::UnlockOpponentWithCombatEnds => c.sides[i].unlock_opponent_rider = true,
            // Skin Trap [VIC]: "allies cannot burn blood".
            Effect::OpposingBurnsOrNoStrikeThisRound(n) => {
                let o = c.sides[1 - i].minion;
                let v = &self.state.minions[o.index()];
                if v.is_vampire() && v.blood >= n {
                    self.interrupts
                        .push(crate::draws::Interrupt::BloodOrNoStrike {
                            seat: c.sides[1 - i].seat,
                            minion: o,
                            n,
                        });
                } else {
                    c.sides[1 - i].no_strike_round = Some(c.round);
                }
            }
            // A second copy keeps the first's count, which reaches n first.
            Effect::TorporAtCombatDamage(n) => {
                let s = &mut c.sides[i];
                s.torpor_at.get_or_insert((n, s.combat_damage));
            }
            Effect::HandSizeIfNewRound(n) => c.sides[i].hand_size_next_round += n,
            Effect::StrikeAlsoDodges => c.sides[i].also_dodges = true,
            Effect::NoAdditionalStrikesThisRound { opposing } => {
                c.sides[if opposing { 1 - i } else { i }].no_additional_round = true;
            }
            Effect::StrengthThisRound(n) => c.sides[i].strength_round += n,
            Effect::InitialStrikeStrengthThisRound(n) => c.sides[i].initial_strength_round += n,
            Effect::MayCancelOpposingManeuverEachRound => c.sides[i].cancels_maneuvers += 1,
            Effect::CombatEndsAfterStrike { unless_dodged } => {
                c.sides[i].ends_combat_after = true;
                c.sides[i].ends_unless_dodged = unless_dodged;
            }
            Effect::StrikeDamageZero => c.sides[i].strike_zero = true,
            Effect::StealTargetCardOnHit => {
                // The card is the one taken, not a retainer aimed at.
                c.sides[i].strike_at = None;
                c.sides[i].steal_card_on_hit = Some(play.target.card());
            }
            // Evil Eye [mal]: the canceled strike card's minion strikes not
            // this exchange.
            Effect::OpposingGetsNoStrike => {
                let o = &mut c.sides[1 - i];
                o.set_strike(None);
                o.chosen = true;
            }
            // No strike got, no limit used (rules-qa 29.8).
            Effect::AdditionalHandStrikesEachRoundX => {
                let s = &mut c.sides[i];
                s.additional += play.x;
                s.hand_only_strikes += play.x;
                s.hand_strikes_each_round += play.x;
                s.limited_used |= play.x > 0;
            }
            Effect::ResolutionDamageEachRoundIfClose(n) => c.sides[i].resolution_damage_close += n,
            Effect::OpponentEntersCombatWithTarget => {
                c.sides[i].redirect_rider = Some(play.target.minion());
                // Played by both: the acting Methuselah picks which
                // resolves first, the other lost (PIB 20120225, LSJ
                // 20011215).
                if c.sides[1 - i].redirect_rider.is_some() {
                    self.interrupts
                        .push(crate::draws::Interrupt::RedirectFirst {
                            seat: c.sides[0].seat,
                            strikers: [c.sides[0].minion, c.sides[1].minion],
                        });
                }
            }
            Effect::PoolIfStrikerBurned(n) => {
                let by = play.source();
                c.sides[i].pool_if_burned = Some((n, by));
            }
            Effect::StrengthThisRoundVotes => {
                c.sides[i].strength_round += self.state.votes_held(actor);
            }
            Effect::PreventThisRound(n) => {
                let s = &mut c.sides[i];
                s.round_prevents += n;
                if !tags.is_empty() {
                    s.round_prevents_from.extend((0..n).map(|_| tags));
                }
            }
            Effect::FreeFight => {
                let mut members = vec![actor];
                members.extend(play.picks.iter().flatten().copied());
                for &m in &members {
                    self.state.minions[m.index()].locked = true;
                }
                // [SAN]: "each of these Blood Brothers gets an optional
                // press", the actor's banked by the mode.
                let presses = cards::lookup(play.card).is_some_and(|d| {
                    d.modes[play.mode as usize]
                        .effects
                        .contains(&Effect::PressThisRound)
                });
                if presses {
                    let round = c.round;
                    c.free_fight_presses
                        .extend(members.iter().skip(1).map(|&m| (m, round)));
                }
                c.free_fight.push((play.seat, members, 0));
            }
            Effect::PreventStrikeEachRound(n) => {
                c.sides[i].strike_prevent_each_round += n;
                c.sides[i].round_strike_prevents += n;
            }
            Effect::PreventableOnlyByStrike(only) => c.sides[i].preventable_only_by = Some(only),
            // Fractura's hand-only slot, this round only.
            Effect::AdditionalHandStrikes { n, limited } => {
                let s = &mut c.sides[i];
                s.additional += n;
                s.hand_only_strikes += n;
                s.limited_used |= limited;
            }
            // Ashes to Ashes [for]: a diablerie it averts is unsuccessful,
            // another Amaranth may follow (LSJ 19970224, LSJ 20011214-4).
            Effect::TorporInsteadOfBurn => {
                let m = c.sides[i].minion;
                let s = &mut c.sides[i];
                s.torpor_instead_of_burn = true;
                s.burn_instead_of_torpor = false;
                let mut foiled = std::mem::take(&mut s.diablerized_instead_of_torpor);
                if c.diablerie.is_some_and(|(_, v)| v == m) {
                    c.diablerie = None;
                    foiled = true;
                }
                if foiled {
                    c.sides[1 - i].torpor_offered = false;
                }
            }
            Effect::ActorToTorpor => {
                if self.state.minions[actor.index()].ready() {
                    c.sides[i].sent_to_torpor = true;
                }
            }
            Effect::HandHitsSendDownThisRound { burn_blood } => {
                let s = &mut c.sides[i];
                let n = s
                    .hand_hit_down
                    .filter(|&(r, _)| r == c.round)
                    .map_or(0, |(_, n)| n);
                s.hand_hit_down = Some((c.round, n.max(burn_blood)));
            }
            Effect::PressStepDamageEachRound(n) => c.sides[i].press_env += n,
            Effect::OpposingWeaponStrikeHarmless => c.sides[1 - i].strike_harmless = true,
            // Burned, not discarded; replaced after combat (the card's
            // "do not replace these cards until after combat").
            Effect::BurnChosenFromHandX => {
                if play.x > 0 {
                    self.interrupts
                        .push(crate::draws::Interrupt::DiscardChosen {
                            seat: play.seat,
                            left: play.x,
                            done: 0,
                            of: None,
                            optional: false,
                            hold: true,
                        });
                }
            }
            Effect::StrengthThisCombatPerX(n) => {
                c.sides[i].strength_mods += n.saturating_mul(play.x)
            }
            Effect::PreventEachRound(n) => {
                let s = &mut c.sides[i];
                s.prevent_each_round += n;
                s.round_prevents += n;
                if !tags.is_empty() {
                    s.round_prevents_from.extend((0..n).map(|_| tags));
                    s.each_round_from.extend((0..n).map(|_| tags));
                }
            }
            Effect::PressThisRound => c.sides[i].bank(Bank::Presses, tags),
            Effect::PreventOpposingStrikesThisRound | Effect::PreventStrikeDamage => {
                let s = &mut c.sides[i];
                s.prevent_strike(u8::MAX, true);
                // Rolling with the Punches: the rest of the round's strikes
                // too; Touch of Valeren: that strike only.
                s.strikes_prevented |= effect == Effect::PreventOpposingStrikesThisRound;
            }
            Effect::PreventStrike { n, aggravated } => c.sides[i].prevent_strike(n, aggravated),
            Effect::GuardNextHandOrMeleeStrike(n) => {
                c.sides[i].guard = c.sides[i].guard.saturating_add(n);
            }
            Effect::NullifyOpposingWeapons => c.sides[i].nullifies_weapons = true,
            Effect::OpposingNoDodgeThisRound => c.sides[1 - i].no_dodge_round = Some(c.round),
            Effect::MayBurnToPreventInitialStrikes(n) => {
                c.sides[i].burn_to_prevent = Some((
                    c.round,
                    n,
                    Source::Played {
                        card: play.card,
                        copy: *play.copy,
                    },
                ))
            }
            Effect::OpposingNoCombatEndsThisRound => {
                c.sides[1 - i].no_combat_ends_round = Some(c.round)
            }
            Effect::EnvironmentalDamage { n, close: false } => c.sides[i].environmental += n,
            Effect::EnvironmentalDamage { n, close: true } => c.sides[i].environmental_close += n,
            Effect::EnvironmentalDamageWhileTarget(n) => {
                if let crate::cards::Target::Card(card) = play.target {
                    c.sides[i].environmental_while.push((card, n));
                }
            }
            Effect::RoundStrike(k) => c.sides[i].round_strike = Some(k),
            Effect::StrikeOnceEachRound(k) => {
                let s = &mut c.sides[i];
                s.combat_strike = Some(k);
                s.round_strike = Some(k);
                s.round_strike_once = true;
            }
            Effect::PreventNonAggravatedEachRound(n) => {
                let s = &mut c.sides[i];
                s.normal_prevent_each_round += n;
                s.round_normal_prevents += n;
            }
            Effect::SetRange(r) => {
                if !c.range_set {
                    c.range = r;
                    c.range_set = true;
                }
            }
            // Immunity: the damage is gone, not prevented.
            Effect::ImmuneStrikeNonAggravated => {
                let s = &mut c.sides[i];
                let n = s.strike_damage.normal.min(s.pending.normal);
                s.pending.normal -= n;
                s.pending.gun = s.pending.gun.min(s.pending.normal);
                s.strike_damage.normal = 0;
                s.strike_damage.gun = 0;
            }
            Effect::ImmuneEffectNonAggravated => {
                let s = &mut c.sides[i];
                s.pending.normal = s.strike_damage.normal.min(s.pending.normal);
                s.pending.gun = s.pending.gun.min(s.pending.normal);
            }
            Effect::Maneuver => {
                if c.step == Step::DetermineRange {
                    c.maneuver(i);
                }
            }
            Effect::Press => {
                if c.step == Step::Press {
                    c.press(i);
                }
            }
            Effect::OptionalPress => {
                // "Press, or prevent with 1 optional press": in the press
                // step the card is the press itself.
                if c.step != Step::Press {
                    c.sides[i].bank(Bank::Presses, tags);
                }
            }
            Effect::NextRoundManeuver => c.sides[i].next_round_maneuvers += 1,
            Effect::OptionalManeuver => c.sides[i].bank(Bank::Maneuvers, tags),
            Effect::OptionalCloseManeuver => c.sides[i].bank(Bank::CloseManeuvers, tags),
            Effect::CloseManeuverForBlood(n) => c.sides[i].close_maneuver_blood = n,
            Effect::ManeuverForBlood(n) => c.sides[i].maneuver_blood = n,
            Effect::HandStrikeDamageThisCombat(n) => c.sides[i].hand_damage_bonus += n,
            Effect::AggravatedAsNormal { .. } => c.sides[i].aggravated_as_normal = true,
            Effect::AggravatedPointsAsNormal(n) => c.sides[i].aggravated_as_normal_points += n,
            Effect::NoFrenzyCancelNorEndPress => {
                c.sides[i].no_frenzy_cancel = true;
                c.sides[i].no_end_press = true;
            }
            Effect::HandStrikeBonusPerHeld(h) => {
                c.sides[i].hand_damage_round += self.state.holds_count(actor, h);
            }
            Effect::ExtraDrawPerReplacementThisCombat => {
                let seat = c.sides[i].seat;
                self.state.seats[seat.index()]
                    .timed
                    .add(TimedStat::ExtraDraws, Expiry::Combat, 1);
            }
            Effect::AdditionalStrikesEachRound(n) => c.sides[i].strikes_each_round += n,
            Effect::StrikeSelfDamage {
                n,
                close_only,
                aggravated,
            } => {
                c.sides[i].self_strike_damage = Some((n, close_only, aggravated));
            }
            Effect::ContinuePressThisRound => c.sides[i].bank(Bank::ContinuePresses, tags),
            Effect::EndPressThisRound => c.sides[i].bank(Bank::EndPresses, tags),
            Effect::OpposingNoManeuverThisRound => c.sides[1 - i].no_maneuver_round = Some(c.round),
            Effect::OpposingImprisoned => c.sides[1 - i].imprisoned += 1,
            Effect::ReflectsDamageThisCombat => c.sides[i].reflects = true,
            Effect::OpposingNoInitialStrikeThisRound => {
                c.sides[1 - i].no_initial_strike_round = Some(c.round)
            }
            Effect::OpposingNoStrikeCardsThisCombat => c.sides[1 - i].no_strike_cards_combat = true,
            // Two plays add up (no limit printed), Call the Wild Hunt's
            // too.
            Effect::EnvironmentalDamageThisRound(n) => {
                add_this_round(&mut c.sides[i].environmental_round, n, c.round)
            }
            Effect::PreventHalfStrike => {
                let d = c.sides[i].strike_damage;
                let n = (d.normal + d.aggravated).div_ceil(2);
                c.sides[i].prevent_strike(n, true);
            }
            Effect::HalveOpposingStrikesThisCombat => c.sides[i].halve_strikes = true,
            Effect::CombatManeuver => c.sides[i].bank(Bank::CombatManeuvers, tags),
            Effect::FrenzyImmuneThisCombat => c.sides[i].frenzy_immune = true,
            // Frenzy on the opposing minion (ANK 20220409): not on one
            // immune.
            Effect::OpposingTakesMoreThisCombat(n) if !c.sides[1 - i].frenzy_immune => {
                c.sides[1 - i].more_damage_taken += n
            }
            Effect::OpposingStrikeTollThisCombat(n) if !c.sides[1 - i].frenzy_immune => {
                c.sides[1 - i].strike_toll += n;
                c.sides[1 - i].strike_card_toll += n;
            }
            Effect::OpposingTakesMoreThisCombat(_) | Effect::OpposingStrikeTollThisCombat(_) => {}
            Effect::ResolutionDamageThisRound(n) => {
                add_this_round(&mut c.sides[i].resolution_damage, n, c.round)
            }
            Effect::EnvironmentalDamageThisRoundX => {
                add_this_round(&mut c.sides[i].environmental_round, play.x, c.round)
            }
            Effect::DiscardChosenX(of) => {
                if play.x > 0 {
                    self.interrupts
                        .push(crate::draws::Interrupt::DiscardChosen {
                            seat: play.seat,
                            left: play.x,
                            done: 0,
                            of: Some(of),
                            optional: false,
                            hold: false,
                        });
                }
            }
            Effect::DisciplineStrikeDamageThisCombat { discipline, n } => {
                c.sides[i].discipline_strike_bonus.push((discipline, n))
            }
            Effect::OpposingBurnsBlood(n) => {
                let o = c.sides[1 - i].minion;
                self.state.burn_blood(o, n);
            }
            Effect::OpposingHandStrikerBurns { n, cap } => {
                let o = c.sides[1 - i].minion;
                let small = self
                    .state
                    .capacity_by(o, c.sides[i].seat)
                    .is_some_and(|k| k <= cap);
                if c.sides[1 - i].hand_struck && small {
                    self.state.burn_blood(o, n);
                }
            }
            Effect::HandSizeThisCombat(n) => {
                let seat = c.sides[i].seat;
                self.state.seats[seat.index()].timed.add(
                    TimedStat::HandSize,
                    Expiry::Combat,
                    n as i8,
                );
            }
            // Played at once if one can be (`ash_play_due`).
            Effect::PlayCombatFromAsh => {
                self.state.seats[play.seat.index()].ash_combat_play = true;
                if self.ash_play_due().is_none() {
                    self.state.seats[play.seat.index()].ash_combat_play = false;
                }
            }
            // The heap read as it resolves (D13).
            Effect::PlayCombatFromOpposingAsh => {
                let o = self.state.minions[c.sides[1 - i].minion.index()].owner;
                self.state.seats[play.seat.index()].mirror_play.0 = Some(o);
                if self.ash_play_due().is_none() {
                    self.state.seats[play.seat.index()].mirror_play.0 = None;
                }
            }
            Effect::OpponentOpenHandThisCombat => {
                let seat = c.sides[1 - i].seat;
                self.state.seats[seat.index()].combat_open_hand = true;
            }
            Effect::AdditionalStrikeWithStrength { strength, limited } => {
                c.sides[i].additional += 1;
                c.sides[i].additional_strength += strength;
                if limited {
                    c.sides[i].limited_used = true;
                }
            }
            Effect::AdditionalStrikes { n, limited } => {
                c.sides[i].additional += n;
                if limited {
                    c.sides[i].limited_used = true;
                }
            }
            Effect::AdditionalStrikeWithUsedWeapon => {
                let w = c.sides[i].used_weapon(&self.state);
                c.sides[i].additional += 1;
                c.sides[i].limited_used = true;
                c.sides[i].additional_with = w;
            }
            Effect::SetStrength(n) => c.sides[i].strength_set = Some(n),
            Effect::StrengthThisCombat(n) => c.sides[i].strength_mods += n,
            // Primal Instincts [AUS]: the strike card's whole effect undone,
            // the card spent (RTR 20040501, LSJ 19980319); chosen again.
            Effect::RechooseOwnStrike => {
                if let Some(u) = c.strike_undo[i].take() {
                    let (pre, post) = (&u.pre, u.post.unwrap_or_else(|| StrikeSnap::of(c, i)));
                    revert_side(&mut c.sides[i], &pre.side, &post.side);
                    revert_side(&mut c.sides[1 - i], &pre.opposing, &post.opposing);
                    drain_span(&mut c.after_combat, pre.after_combat, post.after_combat);
                    let (a, b) = (pre.torpor_after_combat, post.torpor_after_combat);
                    drain_span(&mut c.torpor_after_combat, a, b);
                    if c.next_round_range == post.next_round_range {
                        c.next_round_range = pre.next_round_range;
                    }
                    if c.next_round_hand_only == post.next_round_hand_only {
                        c.next_round_hand_only = pre.next_round_hand_only;
                    }
                    c.sides[i].chosen = false;
                    c.fresh_window(Step::ChooseStrike(i));
                }
            }
            Effect::InflictExtraDamage(n) => self.inflict_after_prevention(i, n),
            Effect::ReflectsLandedStrikeDamageThisRound { aggravated } => {
                c.sides[i].reflects_landed = Some(aggravated);
            }
            Effect::StrengthGrowingThisCombat(n) => {
                c.sides[i].strength_mods += n;
                c.sides[i].strength_growth += n;
            }
            Effect::NoEquipmentThisCombat => c.sides[i].bar_equipment(&mut self.state, false),
            Effect::OpposingStrengthMinus(n) => c.sides[1 - i].strength_minus += n,
            Effect::OpposingBarredDisciplines(ds) => {
                c.sides[1 - i].barred_disciplines.extend_from_slice(ds)
            }
            Effect::OpposingWerewolfStrengthMinus(n) => {
                let o = c.sides[1 - i].minion;
                if self.state.ally_of(o, &[crate::library::Label::Werewolf]) {
                    c.sides[1 - i].strength_minus += n;
                }
            }
            Effect::OpposingNoAdditionalStrikes => c.sides[1 - i].no_additional_strikes = true,
            Effect::AggravatedHands => c.sides[i].aggravated_hands = true,
            Effect::AggravatedHandsThisCombat => {
                c.sides[i].aggravated_hands = true;
                c.sides[i].aggravated_hands_combat = true;
            }
            Effect::Prevent(n) => c.prevent(i, n),
            Effect::PreventXPlus(k) => c.prevent(i, play.x + k),
            Effect::PreventNonAggravated(n) => {
                let before = c.sides[i].pending;
                c.sides[i].pending.prevent(n, false);
                let by = c.sides[i].seat;
                c.settle_source(i, before, false, by, Some(i));
            }
            Effect::AggravatedToNormal(n) => {
                let d = &mut c.sides[i].pending;
                let k = n.min(d.aggravated);
                let gun = k.saturating_sub(d.aggravated - d.gun_aggravated);
                d.aggravated -= k;
                d.normal += k;
                d.gun_aggravated -= gun;
                d.gun += gun;
                // The strike's share follows what is left of it.
                let (left, left_gun) = (d.aggravated, d.gun_aggravated);
                let sd = &mut c.sides[i].strike_damage;
                let moved = sd.aggravated.saturating_sub(left);
                let moved_gun = sd.gun_aggravated.saturating_sub(left_gun);
                sd.aggravated -= moved;
                sd.normal += moved;
                sd.gun_aggravated -= moved_gun;
                sd.gun += moved_gun;
            }
            Effect::PreventAggravated(n) => {
                let before = c.sides[i].pending;
                c.sides[i].pending.prevent_aggravated(n);
                let by = c.sides[i].seat;
                c.settle_source(i, before, false, by, Some(i));
            }
            Effect::PreventNonGun(n) => {
                let d = c.sides[i].pending;
                if d.normal > d.gun
                    && d.aggravated > d.gun_aggravated
                    && n < d.total() - d.gun - d.gun_aggravated
                {
                    c.step = Step::Allocate {
                        side: i,
                        n,
                        by: c.sides[i].seat,
                        back: Some(i),
                        with: c.sides[i].preventing_with,
                    };
                } else {
                    let before = c.sides[i].pending;
                    c.sides[i].pending.prevent_non_gun(n);
                    let by = c.sides[i].seat;
                    c.settle_source(i, before, true, by, Some(i));
                }
            }
            Effect::OnlyHandStrikes => c.only_hand_strikes = true,
            Effect::NextRoundClose => {
                c.next_round_range.get_or_insert(Range::Close);
            }
            Effect::NextRoundOnlyHandStrikes => c.next_round_hand_only = true,
            // A default, not a set range: determine range still opens and
            // a maneuver moves it (LSJ 20100709).
            Effect::LongRangeDefaultThisCombat => {
                c.long_by_default = true;
                if !c.range_set {
                    c.range = Range::Long;
                }
            }
            Effect::EndPressEachRoundThisCombat => {
                c.sides[i].bank(Bank::EndPresses, tags);
                c.sides[i].end_press_each_round.push(tags);
            }
            Effect::OpposingDiscardsAtRandomEachRound(n) => c.sides[i].discards_each_round += n,
            Effect::OpposingBarredLabelThisCombat(l) => c.sides[1 - i].barred_labels.push(l),
            Effect::StrikeAggravatedAsNormal => c.sides[i].strike_aggravated_as_normal = true,
            Effect::PreventStrikeAggravated => {
                let s = &mut c.sides[i];
                let n = s.strike_damage.aggravated.min(s.pending.aggravated);
                s.prevent_strike(n, true);
            }
            Effect::ImmuneAggravatedThisRound => c.sides[i].immune_aggravated_round = true,
            Effect::HandMeleeFirstStrikeThisRound => c.sides[i].hand_melee_first_round = true,
            Effect::ReflectsHandDamageThisRound => c.sides[i].reflects_hand_round += 1,
            // Tortured Confession: no other going-to-torpor card after it
            // (LSJ 20010524); the torpor lands (LSJ 20030710).
            Effect::CombatEndsAsDamageLands => {
                for s in &mut c.sides {
                    s.torpor_offered = true;
                }
                c.sides[i].ends_combat_after = true;
            }
            Effect::OpposingRegainsLostAfterCombat => {
                let o = &c.sides[1 - i];
                let by = play.source();
                c.after_combat_gain
                    .push((o.minion, o.combat_lost, true, by));
            }
            Effect::OpposingCardsCostThisRound { strike_cards } => {
                if self.state.minions[c.sides[1 - i].minion.index()].is_vampire() {
                    let w = &mut c.sides[1 - i].wave;
                    *w = Some(w.unwrap_or(false) || strike_cards);
                }
            }
            Effect::OpponentChoosesStrikeFirst => {
                c.strike_order_swapped = true;
                c.fresh_window(Step::ChooseStrike(1 - i));
            }
            Effect::NewRound => c.continued = true,
            Effect::QueueCombatWithOpponent => {
                c.psyche = true;
                c.end_fixed = true;
            }
            // Coordinate Attacks: the actor out of the combat takes its
            // Methuselah's combatant's place as the combat ends.
            Effect::CoordinateAttack { maneuver, bar } => {
                c.coordinate = Some((actor, i, maneuver, bar));
                c.end_fixed = true;
            }
            Effect::CombatantVampiresToTorporAfterCombat => c.torpor_after = true,
            Effect::GainBloodLostByOpponent => {
                let gained = c.sides[1 - i].lost_to_damage;
                let from = c.sides[1 - i].minion;
                self.state.gain_blood(actor, gained);
                self.state.note_taken(actor, from, gained);
            }
            Effect::ContinueFreeAfterCombat(not) => {
                if !self.action.as_ref().is_some_and(|a| not.contains(&a.kind)) {
                    c.sides[i].continue_free = true;
                }
            }
            Effect::BurnAfterCombat(n) => c.sides[i].after_burn_rider = Some(n),
            Effect::OpposingGainsBloodAfterCombat(n) => {
                let by = play.source();
                c.sides[i].after_gain_rider = Some((n, by));
            }
            Effect::BurnSelfAtCombatEndIfResolved => c.sides[i].burn_self_rider = true,
            Effect::ContinueAfterCombat { blood, stealth } => {
                c.sides[i].continue_rider = Some((blood, stealth));
            }
            Effect::DamageAfterCombatIfClose(n) => c.sides[i].after_damage_rider = Some(n),
            Effect::PressDamageIfClose {
                n,
                each_round,
                vampire_only,
            } => c.sides[i].press_damage_rider = Some((n, each_round, vampire_only)),
            Effect::StrikePlusVsAlly(n) => c.sides[i].plus_vs_ally = n,
            Effect::AggravatedNextHandOrMeleeStrike => c.sides[i].aggravate_next_hm = true,
            Effect::AggravatedMeleeThisCombat => c.sides[i].aggravated_melee_combat = true,
            Effect::StrikePlusNormalX => c.sides[i].strike_extra_normal = play.x,
            Effect::PlayStrikeFromHandAsRanged(d) => c.sides[i].as_ranged_due = Some(d),
            Effect::LiquefyOnHit(n) => c.sides[i].liquefy_rider = Some(n),
            Effect::DistillOnHit(n) => c.sides[i].distill_rider = Some(n),
            Effect::DiablerizeOnHit => c.sides[i].diablerie_rider = true,
            Effect::StrikeDiablerizesNextRound => {
                c.sides[i].no_strike_round = Some(c.round);
                c.sides[i].diablerie_round = Some(c.round + 1);
                let mut stand_in = crate::state::CardInPlay::entering(
                    play.card,
                    crate::copies::CopyId::NONE,
                    play.seat,
                    Some(actor),
                    play.mode,
                );
                stand_in.effect_only = true;
                if let Some(id) = self.place_now(stand_in, crate::plays::ModeLayers::Push, false) {
                    self.combat
                        .as_mut()
                        .expect("combat context")
                        .stand_ins
                        .push(id);
                }
            }
            // After strike resolution, its prevention as any damage's.
            Effect::GrappleDamage(n) => {
                c.sides[i].hand_landed = false;
                c.sides[1 - i].no_press_round = true;
                let aggravated = self.state.inflicts_aggravated_on(
                    c.sides[i].minion,
                    c.sides[1 - i].minion,
                    true,
                );
                c.sides[1 - i].pending.add(n, aggravated);
                c.sides[1 - i].preventing = true;
                self.after_prevention_or_next();
            }
            Effect::DamageAfterCombat(n) => {
                c.sides[i].after_damage_rider = Some(n);
                c.sides[i].after_damage_any = true;
            }
            Effect::StunAfterCombatIfClose => c.sides[i].after_stun_rider = true,
            Effect::PutOnOpponentAfterCombat {
                blood,
                lock,
                close_only,
                only_one,
            } => {
                c.sides[i].after_put_rider = Some((
                    Held::from_play(play, actor, 0),
                    blood,
                    lock,
                    close_only,
                    only_one,
                ));
            }
            Effect::UnpreventableStrikeDamage => c.sides[i].unpreventable_strike = true,
            Effect::ContinuePressForBloodThisRound(n) => c.sides[i].continue_press_blood = n,
            Effect::UnlockForBloodThisCombat(n) => c.sides[i].unlock_blood = n,
            Effect::OpposingRetainersLoseTextThisCombat => {
                let o = c.sides[1 - i].minion;
                if !self.state.retainers_silenced.0.contains(&o) {
                    self.state.retainers_silenced.0.push(o);
                }
            }
            Effect::OpposingNoCloseNorContinue => c.sides[1 - i].restrained = true,
            Effect::AggravatedAsNormalThisCombat => {
                c.sides[i].aggravated_as_normal = true;
                c.sides[i].aggravated_as_normal_combat = true;
            }
            Effect::NamedCardNoEffect { name, combat } => {
                let round = (!combat).then_some(c.round);
                c.sides[i].immune_to.push((name, round));
            }
            Effect::OpposingNoStrikeRestOfRound => c.sides[i].bars_strikes_on_hit = true,
            Effect::IfDodgedSelfDamageAndOpposingPress(n) => c.sides[i].dodged_rider = n,
            Effect::WeaponDamageThisCombat { n, aggravated } => {
                if let cards::Target::Card(w) = play.target {
                    c.sides[i].weapon_bonus.push((w, n, aggravated));
                }
            }
            Effect::StrikingWeaponThisRound {
                n,
                aggravated,
                hardened,
                burn,
            } => {
                if let Some(w) = c.sides[i].strike_source {
                    c.sides[i].weapon_round.push((w, n, aggravated, hardened));
                    if burn && !c.burn_at_round_end.contains(&w) {
                        c.burn_at_round_end.push(w);
                    }
                }
            }
            Effect::BurnOpposingAllyLaterIfHit => c.sides[i].burn_ally_later = true,
            Effect::OpposingVampireTorporAtUnlockIfHit => {
                c.sides[i].torpor_at_unlock = Some(Held::from_play(play, actor, 0));
            }
            Effect::ActorNoStrikeThisRound => c.sides[i].no_strike_round = Some(c.round),
            Effect::StrikesNoEffect { coin: true } => c.sides[i].mirror = true,
            Effect::StrikesNoEffect { coin: false } => c.sides[i].untouchable_round = true,
            Effect::PreventRetainerDamageThisRound(n) => c.sides[i].retainer_prevents += n,
            Effect::ShieldFromNextHandStrike(n) => c.sides[i].hand_shield += n,
            Effect::FirstStrikeNextRound => c.sides[i].first_strike_next_round = true,
            Effect::AimOnHit(h) => c.sides[i].aim_hits.push(h),
            // An earlier setter keeps it (PIB 20120214).
            Effect::SetNextRoundRange => {
                if c.next_range_open() {
                    self.interrupts
                        .push(crate::draws::Interrupt::MaySetNextRange {
                            seat: play.seat,
                            may: false,
                        });
                }
            }
            Effect::AimStrikePlus(n) => c.sides[i].raise_strike(n),
            Effect::OpposingWeaponsHarmlessThisCombat => c.sides[i].weapon_proof = true,
            Effect::StrikeDamageAtMost(n) => c.sides[i].strike_cap = Some(n),
            // The player's counters, no steal offered (ANK 20200925).
            Effect::CorruptOpposing { more_if } => {
                let s = &c.sides[i];
                let more = more_if
                    .is_some_and(|(d, a)| s.struck_round >= d || s.struck_round_aggravated >= a);
                let o = c.sides[1 - i].minion;
                if self.state.minions[o.index()].present() {
                    self.state.minions[o.index()].add_corruption(play.seat, 1 + u8::from(more));
                }
            }
            Effect::AgonyThisCombat { additional } => {
                let s = &mut c.sides[i];
                s.agony = Some(additional || s.agony == Some(true));
            }
            Effect::PutOnOpponentAtRoundEndIfMore => {
                c.sides[i].round_end_put = Some(Held::from_play(play, actor, 0));
            }
            // Hunting the Quarry [cel]/[tha]: on the opposing minion as the
            // combat ends, its player keeping control.
            Effect::PutOnOpposingKeepControl => {
                let opposing = c.sides[1 - i].minion;
                c.after_combat.push(Held::from_play(play, opposing, 0));
                c.end_fixed = true;
            }
            other => unreachable!("not a combat effect: {other:?}"),
        }
    }
}

impl CombatCtx {
    /// Start a strike pair: the normal pair (both choose) or an additional
    /// one (only minions with additional strikes choose; the range is the
    /// round's).
    fn begin_pair(&mut self, st: &GameState) {
        if self.step != Step::BeforeStrikes {
            self.pair += 1;
        }
        // A side with no strike this pair has none to cancel.
        self.strike_undo = [None, None];
        self.others_prevented = false;
        self.strike_order_swapped = false;
        // "Cannot strike" this round: no strike is chosen, in any pair
        // (additional strikes are still gained, uselessly: LSJ 19970814-2).
        let barred = self.no_strikes_round == Some(self.round);
        let round = self.round;
        let normal = self.pair == 0;
        // True Faith: an infernal minion cannot strike against its bearer.
        let faith = [0, 1]
            .map(|i| st.cannot_strike_against(self.sides[i].minion, self.sides[1 - i].minion));
        for (s, faith) in self.sides.iter_mut().zip(faith) {
            if normal {
                s.second_strike = None;
            }
            s.set_strike(None);
            s.hand_only_pair = false;
            s.strike_aggravated_as_normal = false;
            s.pair_strength = 0;
            let initial = self.pair == 0 && s.no_initial_strike_round == Some(round);
            if barred
                || faith
                || initial
                || s.frozen_round == Some(round)
                || s.no_strike_round == Some(round)
            {
                // The pair's additional strike is spent, unused.
                if self.pair > 0 {
                    s.additional = s.additional.saturating_sub(1);
                    s.hand_only_strikes = s.hand_only_strikes.saturating_sub(1);
                    s.additional_strength = 0;
                }
                s.chosen = true;
            } else if self.pair == 0 {
                s.chosen = false;
            } else if s.additional > 0 && !s.no_additional(st) {
                s.additional -= 1;
                s.pair_strength = std::mem::take(&mut s.additional_strength);
                s.chosen = false;
                s.hand_only_pair = s.hand_only_strikes > 0;
                s.hand_only_strikes = s.hand_only_strikes.saturating_sub(1);
            } else {
                s.chosen = true;
            }
        }
        self.fresh_window(Step::ChooseStrike(0));
    }

    /// Strike at the True Flesh: each side's hardened normal damage set
    /// aside from a prevention that cannot take it (`unshelve_hardened`
    /// puts it back); what is left of it, a gun's points kept apart.
    pub(crate) fn shelve_hardened(&mut self) -> [u8; 2] {
        let mut out = [0; 2];
        for (s, o) in self.sides.iter_mut().zip(&mut out) {
            let free = s.pending.normal.saturating_sub(s.pending.gun);
            s.hardened = s.hardened.min(free);
            *o = s.hardened;
            s.pending.normal -= *o;
        }
        out
    }

    pub(crate) fn unshelve_hardened(&mut self, shelved: [u8; 2]) {
        for (s, n) in self.sides.iter_mut().zip(shelved) {
            s.pending.normal += n;
        }
    }

    /// Side `i`'s pending damage any prevention may take (Strike at the
    /// True Flesh: not its hardened part).
    pub(crate) fn preventable(&self, i: usize) -> u8 {
        let s = &self.sides[i];
        s.pending.total() - s.hardened.min(s.pending.normal)
    }

    /// A prevention of `n` (aggravated allowed) on side `i`: a partial
    /// cover of mixed damage is the preventer's allocation (rules-qa 4.2).
    fn prevent(&mut self, i: usize, n: u8) {
        let (by, back) = (self.sides[i].seat, Some(i));
        self.prevent_by(i, n, by, back);
    }

    /// As `prevent`, by `by`'s card, the step going `back` afterward.
    fn prevent_by(&mut self, i: usize, n: u8, by: SeatId, back: Option<usize>) {
        let d = self.sides[i].pending;
        if d.normal > 0 && d.aggravated > 0 && n < d.total() {
            self.step = Step::Allocate {
                side: i,
                n,
                by,
                back,
                with: self.sides[i].preventing_with,
            };
        } else {
            let before = self.sides[i].pending;
            self.sides[i].pending.prevent(n, true);
            self.settle_source(i, before, false, by, back);
        }
    }

    /// After a prevention on side `i` (from `before`): which points were
    /// strike damage — settled at once when only one split fits, else the
    /// preventer's pick (`Step::AllocateSource`; rules-qa 29.3). With
    /// `non_gun`, no gun point was prevented. True when the pick is asked.
    fn settle_source(
        &mut self,
        i: usize,
        before: Damage,
        non_gun: bool,
        by: SeatId,
        back: Option<usize>,
    ) -> bool {
        let now = self.sides[i].pending;
        let sd = self.sides[i].strike_damage;
        let (pa, pn) = (
            before.aggravated - now.aggravated,
            before.normal - now.normal,
        );
        let sa = sd.aggravated.min(before.aggravated);
        let sn = sd.normal.min(before.normal);
        let (oa, on) = (before.aggravated - sa, before.normal - sn);
        // Strike points that may have been covered: no gun point for a
        // prevention of other than gun damage.
        let sn_open = if non_gun { sn - sd.gun.min(sn) } else { sn };
        let sa_open = if non_gun {
            sa - sd.gun_aggravated.min(sa)
        } else {
            sa
        };
        let (lo_a, hi_a) = (pa.saturating_sub(oa), pa.min(sa_open));
        let (lo_n, hi_n) = (pn.saturating_sub(on), pn.min(sn_open));
        if lo_a == hi_a && lo_n == hi_n {
            self.sides[i].strike_prevented(lo_a, lo_n);
            return false;
        }
        self.step = Step::AllocateSource {
            side: i,
            lo_a,
            hi_a,
            lo_n,
            hi_n,
            by,
            back,
            with: self.sides[i].preventing_with,
        };
        true
    }

    fn maneuver(&mut self, i: usize) {
        self.maneuver_undo = Some((i, self.last_maneuver, self.sides[i].presses));
        let o = &self.sides[1 - i];
        let used = if o.maneuver_cancel_round == Some(self.round) {
            o.maneuver_cancels_used
        } else {
            0
        };
        self.maneuver_cancel_due = o.cancels_maneuvers > used;
        self.range = match self.range {
            Range::Close => Range::Long,
            Range::Long => Range::Close,
        };
        self.last_maneuver = Some(i);
    }

    /// The last maneuver canceled: the range and the maneuvering turn as
    /// before it, a press its play banked gone (ANK 20230114); a strike it
    /// committed stays (LSJ 20050228-3, ANK 20230111).
    pub(crate) fn cancel_maneuver(&mut self) {
        let Some((i, last, presses)) = self.maneuver_undo.take() else {
            return;
        };
        self.range = match self.range {
            Range::Close => Range::Long,
            Range::Long => Range::Close,
        };
        self.last_maneuver = last;
        while self.sides[i].presses > presses {
            self.sides[i].spend(Bank::Presses, None);
        }
        let o = &mut self.sides[1 - i];
        if o.maneuver_cancel_round != Some(self.round) {
            o.maneuver_cancel_round = Some(self.round);
            o.maneuver_cancels_used = 0;
        }
        o.maneuver_cancels_used += 1;
    }

    /// A press: to continue if none stands, else to end the opponent's.
    fn press(&mut self, i: usize) {
        self.press_continue = !self.press_continue;
        self.last_press = Some(i);
        // A press to continue: Petra's toll, paid as the engine settles it.
        if self.press_continue {
            self.press_toll = Some(i);
        }
    }
}

/// Weather Control's damage this round: 1 a copy, growing each round after
/// it for [THA].
fn weather_amount(c: &CombatCtx) -> u8 {
    c.weather
        .iter()
        .map(|&(from, escalate)| 1 + if escalate { c.round - from } else { 0 })
        .sum()
}

/// `n` more for `round`, an earlier round's amount dropped.
pub(crate) fn add_this_round(slot: &mut Option<(u8, u8)>, n: u8, round: u8) {
    let k = slot.filter(|&(_, r)| r == round).map_or(0, |(k, _)| k);
    *slot = Some((k + n, round));
}

/// Improvised Flamethrower: each copy on side `i`'s minion burns, its
/// bearer taking n aggravated damage, its own (a second copy its own too,
/// ANK 20230316).
fn backfire(st: &GameState, c: &mut CombatCtx, i: usize) -> Vec<CardId> {
    let mut out = Vec::new();
    for l in st.borne(c.sides[i].minion) {
        if let cards::Modifier::BackfiresAtLong(n) = l.modifier {
            c.sides[i].pending.add(n, true);
            c.sides[i].self_damage += n;
            out.push(l.source);
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn d(normal: u8, aggravated: u8) -> Damage {
        Damage {
            normal,
            aggravated,
            ..Default::default()
        }
    }

    #[test]
    fn nassir_one_aggravated_wounds_without_burning_blood() {
        // Rulebook: "Nassir is ready and has 1 blood when he receives 1
        // point of aggravated damage. He cannot mend this damage, so he is
        // wounded and goes to torpor with 1 blood."
        let r = resolve_damage(1, d(0, 1), false);
        assert_eq!(
            r,
            Resolved {
                blood_burned: 0,
                wounded: true,
                burned: false
            }
        );
    }

    #[test]
    fn tamoszius_three_aggravated_on_two_blood() {
        // "Tamoszius is ready and has 2 blood when he receives 3 points of
        // aggravated damage. […] wounded by 1 point, and so he must burn 2
        // blood to prevent destruction from the other 2 points, leaving him
        // empty and in torpor."
        let r = resolve_damage(2, d(0, 3), false);
        assert_eq!(
            r,
            Resolved {
                blood_burned: 2,
                wounded: true,
                burned: false
            }
        );
    }

    #[test]
    fn ryan_normal_first_then_aggravated_burns() {
        // "Ryan is ready and has 1 blood when he receives 2 normal damage and
        // 1 aggravated damage. He burns 1 blood to mend the first point […]
        // becomes wounded. The aggravated damage burns him."
        let r = resolve_damage(1, d(2, 1), false);
        assert!(r.burned);
        assert_eq!(r.blood_burned, 1);
    }

    #[test]
    fn a_vampire_in_torpor_mends_normal_and_burns_to_aggravated() {
        // Rulebook "Wounded": "one that is in torpor"; unmended normal damage
        // leaves him as he is, each aggravated point burns 1 blood or him.
        let r = resolve_damage(1, d(2, 0), true);
        assert_eq!(
            r,
            Resolved {
                blood_burned: 1,
                wounded: false,
                burned: false
            }
        );
        let r = resolve_damage(1, d(0, 2), true);
        assert!(r.burned && !r.wounded);
        assert_eq!(r.blood_burned, 1);
    }

    #[test]
    fn mended_damage_leaves_the_vampire_ready() {
        let r = resolve_damage(3, d(2, 0), false);
        assert_eq!(
            r,
            Resolved {
                blood_burned: 2,
                wounded: false,
                burned: false
            }
        );
    }

    #[test]
    fn partial_prevention_of_mixed_damage_is_the_preventers_allocation() {
        // rules-qa 4.2: 2 normal + 1 aggravated pending, prevent 2 — the
        // preventer may cover 0 or 1 aggravated point (going to torpor with
        // blood intact is a legitimate choice).
        let mut e = Engine::bare(2);
        let a = e.add_minion(SeatId(0), 0, 3, false);
        let x = e.add_minion(SeatId(1), 1, 3, false);
        e.start_combat(a, x);
        let c = e.combat.as_mut().unwrap();
        c.sides[1].pending = d(2, 1);
        c.sides[1].preventing = true;
        c.step = Step::Prevent(1);
        e.apply_combat_effect(
            Effect::Prevent(2),
            &PlayCtx::new(SeatId(1), 0, 0, Some(x), cards::Target::None, 0),
        );
        let req = e.combat_request().unwrap();
        assert_eq!(req.window, WindowLabel::CombatPreventionAllocation);
        assert_eq!(req.options, vec![Choice::SetX(0), Choice::SetX(1)]);
        e.combat_apply(&Choice::SetX(0));
        assert_eq!(e.combat.as_ref().unwrap().sides[1].pending, d(0, 1));
        assert_eq!(e.combat.as_ref().unwrap().step, Step::Prevent(1));
    }

    #[test]
    fn prevention_takes_aggravated_first_when_allowed() {
        let mut p = d(2, 1);
        assert_eq!(p.prevent(2, true), 2);
        assert_eq!(p, d(1, 0));
        let mut q = d(2, 1);
        assert_eq!(q.prevent(4, false), 2);
        assert_eq!(q, d(0, 1));
    }
}
