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
pub use ctx::{CombatCtx, CombatOrigin, CombatOutcome, Landed, ShelfReason, ShelvedDamage, Step};
pub use side::{
    Bank, CombatNote, Damage, Held, PendingDamage, Range, ResolvedStrikes, Side, StrikeHit,
    StrikeState, StrikeUndo,
};

pub(super) fn cleaves(action: Option<&crate::actions::ActionCtx>, source: Option<CardId>) -> u8 {
    action.map_or(0, |a| {
        a.cleaved.iter().filter(|&&w| Some(w) == source).count() as u8
    })
}

/// Whether strike `k` reaches the opposing minion, dodges and immunities
/// aside; read by both the immune share (rules-qa 116.138) and resolution.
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

/// Side `i`'s first-round maneuver left, capped by the live opposing
/// requirement (D13, LSJ 20030214-2).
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

/// Printed bonus damage on a damaging strike; a melee weapon's hand strike
/// counts as a weapon strike (LSJ 20071020).
pub(super) fn strike_plus(st: &GameState, s: &Side, ctx: crate::state::PrintedCtx) -> u8 {
    let ctx = crate::state::PrintedCtx {
        card: s.strike_play,
        ..ctx
    };
    let weapon = s
        .strike_source
        .is_some_and(|w| cards::is_weapon(st.cards[w.index()].card));
    // Controller-scoped weapon strike bonuses stack per copy (LSJ 20020904).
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

/// Side `i`'s printed bonus to a ranged strike, applying at either range.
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

pub(super) fn drain_one(st: &mut GameState, card: CardId, foe: MinionId) {
    if st.minions[foe.index()].blood > 0 {
        st.lose_blood(foe, 1);
        st.cards[card.index()].counters += 1;
    }
}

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

pub(super) fn weapon_strike_kind(st: &crate::state::GameState, w: CardId) -> Option<StrikeKind> {
    cards::lookup(st.cards[w.index()].card)?
        .abilities
        .iter()
        .filter(|m| m.windows.contains(&cards::Window::CombatStrikeDeclaration))
        .flat_map(|m| m.effects)
        .find_map(|e| e.strike_kind())
}

#[derive(Default)]
pub(super) struct RetainerSpent {
    pub(super) burned: Vec<CardId>,
    counters: Vec<(CardId, u8)>,
}

/// Retainer weapon use: deals environmental damage at `strength` (bypassing
/// dodge, carrying weapon riders; LSJ 20080210, ANK 20171003, TOM 19951114).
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
                    x.strike_kind()
                        .is_some_and(|s| std::mem::discriminant(&s) == std::mem::discriminant(&k))
                })
        })
    })
}

pub(super) fn weather_amount(c: &CombatCtx) -> u8 {
    c.weather
        .iter()
        .map(|&(from, escalate)| 1 + if escalate { c.round - from } else { 0 })
        .sum()
}

pub(crate) fn add_this_round(slot: &mut Option<(u8, u8)>, n: u8, round: u8) {
    let k = slot.filter(|&(_, r)| r == round).map_or(0, |(k, _)| k);
    *slot = Some((k + n, round));
}

/// Trigger `BackfiresAtLong` copies on side `i`; each copy deals its own
/// bearer damage (ANK 20230316).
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
        // spec §4.5.2: 2 normal + 1 aggravated pending, prevent 2 — the
        // preventer may cover 0 or 1 aggravated point (going to torpor with
        // blood intact is a legitimate choice).
        let mut e = Engine::bare(2);
        let a = e.add_minion(SeatId(0), 0, 3, false);
        let x = e.add_minion(SeatId(1), 1, 3, false);
        e.start_combat(a, x);
        let c = e.combat.as_mut().unwrap();
        c.sides[1].pending.damage = d(2, 1);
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
        assert_eq!(e.combat.as_ref().unwrap().sides[1].pending.damage, d(0, 1));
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

    #[test]
    fn committed_strike_matches_strike_kind_and_respects_no_equipment() {
        const STEAL: StrikeKind = StrikeKind::StealEquipment;
        assert_eq!(Effect::Strike(STEAL).strike_kind(), Some(STEAL));
        assert_eq!(Effect::CommittedStrike(STEAL).strike_kind(), Some(STEAL));
        assert!(Effect::CommittedStrike(STEAL).takes_card());
        assert_eq!(Effect::Maneuver.strike_kind(), None);

        let mut e = Engine::bare(2);
        let a = e.add_minion(SeatId(0), 0, 4, false);
        let x = e.add_minion(SeatId(1), 1, 4, false);
        e.start_combat(a, x);
        let c = e.combat.as_mut().unwrap();
        c.step = Step::ChooseStrike(0);
        let steal_card = crate::library::LIBRARY
            .iter()
            .position(|c| c.name == "Fast Hands")
            .unwrap() as u16;
        let mode = cards::ModeDef {
            windows: &[cards::Window::CombatStrikeDeclaration],
            actor: cards::Actor::Combatant,
            requires: &[],
            target: None,
            effects: &[Effect::CommittedStrike(STEAL)],
            limit: None,
            terms: None,
            waives_needed: false,
        };
        assert!(e
            .play_extra_actor_gates(
                None,
                e.combat.as_ref(),
                SeatId(0),
                steal_card,
                None,
                0,
                &mode,
                Some(a),
                None
            )
            .is_ok());
        let ban = CardId(e.state.cards.len() as u32);
        e.state.cards.push(crate::state::CardInPlay::new(
            steal_card,
            SeatId(0),
            Some(a),
            0,
        ));
        e.state.layers.push(cards::Layer {
            source: ban,
            scope: cards::Scope::InPlay,
            modifier: cards::Modifier::NoEquipmentHeld,
        });
        assert_eq!(
            e.play_extra_actor_gates(
                None,
                e.combat.as_ref(),
                SeatId(0),
                steal_card,
                None,
                0,
                &mode,
                Some(a),
                None,
            ),
            Err(crate::plays::GateReject::Barred(None)),
        );
    }

    #[test]
    fn shelve_damage_shelves_keep_normal_across_nested_prevention() {
        let mut e = Engine::bare(2);
        let a = e.add_minion(SeatId(0), 0, 4, false);
        let x = e.add_minion(SeatId(1), 1, 4, false);
        e.start_combat(a, x);
        let c = e.combat.as_mut().unwrap();
        c.all_aggravated = true;
        // Base strike had 2 keep_normal with 1 prevented before shelving.
        c.sides[1].pending.damage = d(1, 0);
        c.sides[1].pending.strike = d(1, 0);
        c.sides[1].pending.keep_normal = 2;
        c.sides[1].pending.from_retainers = 1;

        e.inflict_after_prevention(0, 1);
        let c = e.combat.as_ref().unwrap();
        let shelf = c.damage_shelf.as_ref().expect("shelved damage");
        assert_eq!(shelf.reason, ShelfReason::AfterPrevention);
        assert_eq!(shelf.sides[1].keep_normal, 2);
        assert_eq!(shelf.sides[1].from_retainers, 1);
        assert_eq!(c.sides[1].pending.keep_normal, 0);
        assert_eq!(c.sides[1].pending.from_retainers, 0);

        let c = e.combat.as_mut().unwrap();
        assert!(c.unshelve_damage());
        assert_eq!(c.sides[1].pending.keep_normal, 1);
        assert_eq!(c.sides[1].pending.from_retainers, 1);
        assert_eq!(c.sides[1].pending.damage.normal, 2);
    }

    #[test]
    fn resolved_strikes_tracks_first_strike_and_clears_without_notes() {
        let mut e = Engine::bare(2);
        assert!(e.notes.is_none());
        let a = e.add_minion(SeatId(0), 0, 5, false);
        let x = e.add_minion(SeatId(1), 1, 5, false);
        e.start_combat(a, x);
        {
            let c = e.combat.as_mut().unwrap();
            c.sides[0].set_strike(Some(StrikeKind::Hand { bonus: 1 }));
            c.sides[0].first_strike = true;
            c.sides[0].chosen = true;
            c.sides[1].set_strike(Some(StrikeKind::Hand { bonus: 0 }));
            c.sides[1].chosen = true;
        }
        e.resolve_strikes_noted();
        let c = e.combat.as_ref().unwrap();
        assert!(c.held_strike.is_some());
        let first = c.resolved_strikes.expect("first-strike resolved summary");
        assert_eq!(first.strike_damage, [2, 0]);
        assert_eq!(
            first.strikes,
            [
                Some(StrikeKind::Hand { bonus: 1 }),
                Some(StrikeKind::Hand { bonus: 0 })
            ]
        );
        // Resolve the held strike pass and confirm damage merges cleanly.
        {
            let c = e.combat.as_mut().unwrap();
            let (j, held) = c.held_strike.take().expect("held strike");
            c.sides[j].strike_state = held;
            c.sides[1].pending = PendingDamage::default();
            c.held_pass = true;
        }
        e.resolve_strikes_noted();
        let c = e.combat.as_mut().unwrap();
        let merged = c.resolved_strikes.expect("merged resolved summary");
        assert_eq!(merged.strike_damage, [2, 1]);
        assert_eq!(
            merged.strikes,
            [
                Some(StrikeKind::Hand { bonus: 1 }),
                Some(StrikeKind::Hand { bonus: 0 })
            ]
        );
        // Starting the next pair clears `resolved_strikes`.
        c.begin_pair(&e.state);
        assert!(c.resolved_strikes.is_none());
    }

    #[test]
    fn secrecy_accessors_printed_stats_and_exhaustive_classifiers() {
        use crate::actions::ActionCtx;
        use crate::cards::{AshPick, Bearer, Layer, Modifier, Scope, Stat, Terms};
        use crate::library::{Body, LIBRARY};
        use crate::state::{CardId, CardInPlay, MinionKind};

        // 1. `ActionCtx::public_card` hides pending named card behind `lobby`.
        let mut a = ActionCtx::default();
        let lobby = PlayCtx::new(SeatId(0), 10, 0, None, cards::Target::None, 0);
        let named = PlayCtx::new(SeatId(0), 20, 0, None, cards::Target::None, 0);
        a.lobby = Some(lobby);
        a.card = Some(named);
        assert_eq!(a.public_card(), Some(lobby));
        a.named_played = true;
        assert_eq!(a.public_card(), Some(named));
        a.lobby = None;
        a.named_played = false;
        assert_eq!(a.public_card(), Some(named));

        // 2. `PlayCtx::visible_named` reveals to owner or open-hand viewer.
        let mut e = Engine::bare(2);
        let mut p = PlayCtx::new(SeatId(0), 10, 0, None, cards::Target::None, 0);
        p.named = Some((42, 0));
        assert_eq!(p.visible_named(&e.state, SeatId(0)), Some((42, 0)));
        assert_eq!(p.visible_named(&e.state, SeatId(1)), None);
        e.state.peeks.push((SeatId(1), SeatId(0)));
        assert_eq!(p.visible_named(&e.state, SeatId(1)), Some((42, 0)));

        // 3. `GameState::printed_stats` covers GreatBeast, Token, Vampire.
        let vamp = e.add_minion(SeatId(0), 0, 4, false);
        assert_eq!(e.state.printed_stats(vamp), (1, 1));
        e.state.minions[vamp.index()].kind = MinionKind::GreatBeast {
            card: 0,
            id: CardId(0),
        };
        assert_eq!(e.state.printed_stats(vamp), (4, 3));
        e.state.minions[vamp.index()].kind = MinionKind::Token {
            card: 0,
            source: CardId(0),
            body: Body {
                life: 2,
                strength: 3,
                bleed: 2,
            },
        };
        assert_eq!(e.state.printed_stats(vamp), (3, 2));

        // 4. `Modifier::is_bearer_benefit` and `equipment_layer_suppressed`.
        let pos_stat = Modifier::Bearer {
            stat: Stat::Intercept,
            n: 1,
            during: &[],
            who: Bearer::Any,
        };
        let neg_stat = Modifier::Bearer {
            stat: Stat::Intercept,
            n: -1,
            during: &[],
            who: Bearer::Any,
        };
        assert!(pos_stat.is_bearer_benefit());
        assert!(!neg_stat.is_bearer_benefit());
        assert!(Modifier::ContinuePressOnHitOnce.is_bearer_benefit());
        assert!(Modifier::CloseStrikesWithThis.is_bearer_benefit());
        assert!(Modifier::ByInterceptVsBearer(-1).is_bearer_benefit());
        assert!(!Modifier::ByInterceptVsBearer(1).is_bearer_benefit());
        assert!(Modifier::YoungerInterceptAgainstBearer {
            n: -1,
            who: Bearer::Any
        }
        .is_bearer_benefit());
        assert!(!Modifier::YoungerInterceptAgainstBearer {
            n: 1,
            who: Bearer::Any
        }
        .is_bearer_benefit());
        assert!(!Modifier::HostDisciplineCardsCost(1).is_bearer_benefit());
        assert!(!Modifier::HostBarredFromNewCombat.is_bearer_benefit());
        assert!(Modifier::SectInterceptWhileHostBleeds {
            sect: crate::crypt::Sect::Camarilla,
            n: -1,
        }
        .is_bearer_benefit());
        assert!(!Modifier::SectInterceptWhileHostBleeds {
            sect: crate::crypt::Sect::Camarilla,
            n: 1,
        }
        .is_bearer_benefit());
        assert!(Modifier::VampiresInterceptVsBearer {
            n: -1,
            who: Bearer::Any,
        }
        .is_bearer_benefit());
        assert!(!Modifier::VampiresInterceptVsBearer {
            n: 1,
            who: Bearer::Any,
        }
        .is_bearer_benefit());
        assert!(!Modifier::LocksEnteringFromNeighbours.is_bearer_benefit());
        assert!(!Modifier::HandSize(1).is_bearer_benefit());
        assert!(!Modifier::MendingCost(2).is_bearer_benefit());

        let m = e.add_minion(SeatId(0), 0, 4, false);
        let equip_card = (0..LIBRARY.len() as u16)
            .find(|&c| cards::is_equipment_in_play(c))
            .unwrap();
        let cid = CardId(e.state.cards.len() as u32);
        e.state
            .cards
            .push(CardInPlay::new(equip_card, SeatId(0), Some(m), 0));
        e.state.equipment_barred.push(m);
        let benefit = Layer {
            scope: Scope::InPlay,
            modifier: pos_stat,
            source: cid,
        };
        let drawback = Layer {
            scope: Scope::InPlay,
            modifier: neg_stat,
            source: cid,
        };
        let surcharge = Layer {
            scope: Scope::InPlay,
            modifier: Modifier::HostDisciplineCardsCost(1),
            source: cid,
        };
        assert!(!e.state.layer_active(&benefit));
        assert!(e.state.layer_active(&drawback));
        assert!(e.state.layer_active(&surcharge));

        // 5. `Terms::uses_x` and `Terms::ash_is_crypt`.
        assert!(Terms::XBlood.uses_x());
        assert!(Terms::AnyAshUniqueVampireWithBlood.uses_x());
        assert!(Terms::LifeFromTarget.uses_x());
        assert!(!Terms::OwnAshVampire.uses_x());
        assert!(!Terms::PreyAshCard.uses_x());
        assert!(Terms::OwnAshVampire.ash_is_crypt(false));
        assert!(Terms::NameInPlayOrAsh.ash_is_crypt(false));
        assert!(!Terms::AnyAshPick(AshPick::Mortal).ash_is_crypt(false));
        assert!(Terms::AnyAshPick(AshPick::Mortal).ash_is_crypt(true));
        assert!(!Terms::PreyAshCard.ash_is_crypt(false));
        assert!(Terms::PreyAshCard.ash_is_crypt(true));
        assert!(!Terms::AnyAshAlly.ash_is_crypt(true));
    }
}
