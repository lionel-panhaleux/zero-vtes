//! Combat (rulebook "Combat"; spec §4): side state (`side`), combat context
//! and damage math (`ctx`), step flow (`flow`), strike resolution and damage
//! (`strikes`), round transitions and close (`close`), and combat effects
//! (`effects`).

use crate::cards::{self, Effect, StrikeKind};
use crate::ids::MinionId;
use crate::state::{CardId, GameState};

mod close;
mod ctx;
mod effects;
mod flow;
mod side;
mod strikes;

pub(crate) use ctx::{
    destruction_pending, going_down, going_to_torpor, played_tags, requires_any,
    resolve_damage_healing, resolve_life_damage,
};
pub use ctx::{CombatCtx, CombatOutcome, DamageShelf, Landed, Step};
pub use side::{Bank, CombatNote, Damage, Held, Range, Side, StrikeHit, StrikeUndo};

/// The copies of Cleave on the strike's weapon this action.
pub(super) fn cleaves(action: Option<&crate::actions::ActionCtx>, source: Option<CardId>) -> u8 {
    action.map_or(0, |a| {
        a.cleaved.iter().filter(|&&w| Some(w) == source).count() as u8
    })
}

/// Whether a damaging strike of kind `k` reaches the opposing minion, dodges
/// and immunities aside: a hand strike at close range, a melee or damage
/// strike at its range unless made harmless, Earthshock at any range,
/// Fractured Armament's damage at close range. The immune share (rules-qa
/// 116.138) and the strike's own arm both read it.
pub(super) fn strike_reaches(k: StrikeKind, close: bool, harmless: bool) -> bool {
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
pub(super) fn round_maneuver(st: &GameState, c: &CombatCtx, i: usize) -> u8 {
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
pub(super) fn strike_plus(st: &GameState, s: &Side, ctx: crate::state::PrintedCtx) -> u8 {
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
pub(super) fn ranged_bonus(
    st: &GameState,
    c: &CombatCtx,
    i: usize,
    ranged: bool,
    stat: cards::Stat,
) -> i32 {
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
pub(super) fn drain_one(st: &mut GameState, card: CardId, foe: MinionId) {
    if st.minions[foe.index()].blood > 0 {
        st.lose_blood(foe, 1);
        st.cards[card.index()].counters += 1;
    }
}

/// Does the weapon a strike came from carry rider `e` on its strike?
/// The weapons side `i`'s retainers use this round, still in play on its
/// minion: (retainer, weapon, strength) (Ghoul Retainer).
pub(super) fn retainer_uses_now(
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
pub(super) fn weapon_strike_kind(st: &crate::state::GameState, w: CardId) -> Option<StrikeKind> {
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
pub(super) struct RetainerSpent {
    pub(super) burned: Vec<CardId>,
    counters: Vec<(CardId, u8)>,
}

/// Side `i`'s retainer uses weapon `w` in the normal strike resolution: no
/// strike, its damage the retainer's environmental damage (dodge or not;
/// `immune`: Carolina Vález, Mictlantecuhtli, none lands), at `strength`,
/// the weapon's riders as its strike's, its bearer the employer (Ghoul
/// Retainer; LSJ 20080210, ANK 20171003, TOM 19951114).
pub(super) fn retainer_weapon_use(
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
pub(super) fn all_prevented_rider(st: &crate::state::GameState, w: CardId) -> Option<&'static str> {
    cards::lookup(st.cards[w.index()].card)?
        .abilities
        .iter()
        .flat_map(|m| m.effects.iter())
        .find_map(|e| match e {
            Effect::BurnIfAllPreventedByCardsRequiring(d) => Some(*d),
            _ => None,
        })
}

pub(super) fn source_rider(
    st: &crate::state::GameState,
    source: Option<CardId>,
    e: Effect,
) -> bool {
    source.is_some_and(|w| {
        cards::lookup(st.cards[w.index()].card)
            .is_some_and(|d| d.abilities.iter().any(|m| m.effects.contains(&e)))
    })
}

/// Does the weapon's ability striking `k` carry rider `e` (Dagger: its
/// ranged strike's only)?
pub(super) fn strike_rider(
    st: &crate::state::GameState,
    w: CardId,
    k: StrikeKind,
    e: Effect,
) -> bool {
    cards::lookup(st.cards[w.index()].card).is_some_and(|d| {
        d.abilities.iter().any(|m| {
            m.effects.contains(&e)
                && m.effects.iter().any(|x| {
                    matches!(x, Effect::Strike(s) if std::mem::discriminant(s) == std::mem::discriminant(&k))
                })
        })
    })
}

/// Weather Control's damage this round: 1 a copy, growing each round after
/// it for [THA].
pub(super) fn weather_amount(c: &CombatCtx) -> u8 {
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
pub(super) fn backfire(st: &GameState, c: &mut CombatCtx, i: usize) -> Vec<CardId> {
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
    use super::ctx::{resolve_damage, Resolved};
    use super::*;
    use crate::cards::PlayCtx;
    use crate::decision::{Choice, WindowLabel};
    use crate::game::Engine;
    use crate::ids::SeatId;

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
