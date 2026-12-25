//! Chores: options a player may forget but never should (owner,
//! 2026-10-08: "some things are only 'options' in the sense a human is
//! allowed to forget them, but it's never good to do so"). When one is
//! offered, a network seat does not decline it: passing is masked, the
//! network still choosing among the rest (which chore first, which
//! vampire). Agent behaviour like the default politics (`zvtes_env::politics`),
//! not an engine mask (rules-qa 17.4 untouched): every option stays legal.
//!
//! - The Edge's pool in the unlock phase ("you may gain 1 pool"; declining
//!   it to keep a Parity Shift playable is the super-rare exception the
//!   owner accepted).
//! - A hunting ground's blood to a ready vampire with room for it (free:
//!   no lock, no cost).
//! - The optional effects the rulings call never worse to use, as the
//!   scripted bots take them: Fever Pitch put on its vampire (rules-qa
//!   53.5), Cursed Abattoir's counter (55.6). Forward Momentum's counter
//!   is no option (the engine adds it; only its order with the unlock is
//!   chosen).
//!
//! - Never moving a nightmare counter onto one's own minion when another option
//!   (an opponent minion or `Pass`) is offered (`crate::own_nightmare`; owner,
//!   2026-10-10: "never a good move", moved from nudges into chores during
//!   `d22` nudge retirement).
//!
//! Self-play (`examples/census.rs`, `p7-politics@1800`, 32 games): the
//! network took the Edge's pool 97% of the time, but declined the hunting
//! grounds 26–33%. Reads only public state.

use std::sync::OnceLock;

use zvtes::cards::{self, AbilitySource, Effect, ModeDef, Requirement, StrikeKind, Target};
use zvtes::decision::{Choice, DecisionRequest, WindowLabel};
use zvtes::draws::Interrupt;
use zvtes::game::Engine;
use zvtes::library::LIBRARY;
use zvtes_env::habits;

/// `o` is a chore for `req`'s seat.
pub fn is_chore(e: &Engine, req: &DecisionRequest, o: &Choice) -> bool {
    let st = &e.state;
    if req.window == WindowLabel::ResolutionChoice
        && matches!(
            e.interrupt(),
            Some(
                Interrupt::MayPutOn { .. }
                    | Interrupt::MayAddCounter { .. }
                    | Interrupt::MayStoreAim { .. }
            )
        )
    {
        return *o != Choice::Pass;
    }
    match *o {
        Choice::BurnEdge => true,
        Choice::UseAbility {
            source: source @ AbilitySource::Card(_),
            ability,
            target: Target::Minion(m),
            ..
        } => {
            let room = st
                .capacity_of(m)
                .is_some_and(|c| st.minions[m.index()].blood < c);
            room && source
                .mode(st, ability)
                .effects
                .iter()
                .any(|e| matches!(e, Effect::HuntingGroundBlood(_)))
        }
        _ => false,
    }
}

fn is_disc_tag(t: &str) -> bool {
    t.len() == 3 && t.bytes().all(|b| b.is_ascii_alphabetic())
}

fn is_inf_sup_tags(inf: &[&str], sup: &[&str]) -> bool {
    if inf.is_empty() || inf.len() != sup.len() {
        return false;
    }
    let mut upgraded = false;
    for (&a, &b) in inf.iter().zip(sup) {
        if a == b {
            continue;
        }
        if is_disc_tag(a)
            && is_disc_tag(b)
            && a.bytes().all(|c| c.is_ascii_lowercase())
            && b.bytes().all(|c| c.is_ascii_uppercase())
            && a.eq_ignore_ascii_case(b)
        {
            upgraded = true;
        } else {
            return false;
        }
    }
    upgraded
}

fn strike_strictly_stronger(a: StrikeKind, b: StrikeKind) -> bool {
    use StrikeKind as S;
    match (a, b) {
        (S::Hand { bonus: x }, S::Hand { bonus: y }) => y > x,
        (
            S::Melee {
                bonus: x,
                aggravated: ax,
            },
            S::Melee {
                bonus: y,
                aggravated: ay,
            },
        ) => y >= x && (!ax || ay) && (y > x || ay != ax),
        (
            S::Damage {
                n: x,
                ranged: rx,
                aggravated: ax,
            },
            S::Damage {
                n: y,
                ranged: ry,
                aggravated: ay,
            },
        ) => y >= x && rx == ry && (!ax || ay) && (y > x || ay != ax),
        (S::StealBlood { n: x, ranged: rx }, S::StealBlood { n: y, ranged: ry }) => {
            y > x && rx == ry
        }
        (S::CombatEnds { unlock: false }, S::CombatEnds { unlock: true })
        | (S::Torpor { skip_unlock: false }, S::Torpor { skip_unlock: true }) => true,
        _ => false,
    }
}

/// Strictly stronger same-variant non-bleed effect (excludes `BleedMod` so
/// inferior bleeds stay open to dodge Archon Investigation).
fn effect_strictly_stronger(inf: &Effect, sup: &Effect) -> bool {
    use Effect as E;
    match (inf, sup) {
        (E::AddStealth(a), E::AddStealth(b))
        | (E::AddIntercept(a), E::AddIntercept(b))
        | (E::ReduceBleed(a), E::ReduceBleed(b))
        | (E::Prevent(a), E::Prevent(b))
        | (E::PreventNonAggravated(a), E::PreventNonAggravated(b))
        | (E::PreventThisRound(a), E::PreventThisRound(b))
        | (E::PreventEachRound(a), E::PreventEachRound(b))
        | (E::PreventNonAggravatedEachRound(a), E::PreventNonAggravatedEachRound(b))
        | (E::PreventOnTarget(a), E::PreventOnTarget(b))
        | (E::AddVotes(a), E::AddVotes(b))
        | (E::StrengthThisRound(a), E::StrengthThisRound(b))
        | (E::StrengthThisCombat(a), E::StrengthThisCombat(b))
        | (E::StrengthThisAction(a), E::StrengthThisAction(b))
        | (E::GainPool(a), E::GainPool(b))
        | (E::MayGainPool(a), E::MayGainPool(b)) => b > a,
        (E::ReduceBleed(_), E::ReduceBleedToZero) => true,
        (E::PreventNonAggravated(a), E::Prevent(b))
        | (E::PreventNonAggravatedOnTarget(a), E::PreventOnTarget(b)) => b >= a,
        (E::AddVotesXLinear { mul: ma, plus: pa }, E::AddVotesXLinear { mul: mb, plus: pb }) => {
            mb >= ma && pb >= pa && (mb > ma || pb > pa)
        }
        (
            E::AdditionalStrikes {
                n: a, limited: la, ..
            },
            E::AdditionalStrikes {
                n: b, limited: lb, ..
            },
        ) => b > a && la == lb,
        (E::Strike(k1), E::Strike(k2))
        | (E::CommittedStrike(k1), E::CommittedStrike(k2))
        | (E::RoundStrike(k1), E::RoundStrike(k2)) => strike_strictly_stronger(*k1, *k2),
        _ => false,
    }
}

/// Strictly free, optional or purely beneficial rider (excludes paid unlocks,
/// bleed bumps, and mandatory presses/maneuvers).
fn effect_is_free_bonus(e: &Effect) -> bool {
    use Effect as E;
    matches!(
        e,
        E::AddStealth(_)
            | E::AddIntercept(_)
            | E::AddVotes(_)
            | E::GainPool(_)
            | E::MayGainPool(_)
            | E::Wake
            | E::UnlockActor
            | E::OptionalPress
            | E::PressThisRound
            | E::ContinuePressThisRound
            | E::EndPressThisRound
            | E::OptionalManeuver
            | E::OptionalCloseManeuver
            | E::StrengthThisRound(_)
            | E::StrengthThisCombat(_)
            | E::StrengthThisAction(_)
            | E::Prevent(_)
            | E::PreventNonAggravated(_)
            | E::PreventThisRound(_)
            | E::PreventEachRound(_)
            | E::PreventNonAggravatedEachRound(_)
            | E::AdditionalStrikes { .. }
            | E::OpposingNoAdditionalStrikes
            | E::OpposingNoManeuverThisRound
            | E::OpposingStrengthMinus(_)
            | E::ReduceBleed(_)
    )
}

fn mode_strictly_dominates(inf: &ModeDef, sup: &ModeDef) -> bool {
    if inf.terms != sup.terms
        || inf.limit != sup.limit
        || (inf.waives_needed && !sup.waives_needed)
        || inf.effects.is_empty()
        || sup.effects.len() < inf.effects.len()
    {
        return false;
    }
    let mut upgraded = false;
    let mut used = vec![false; sup.effects.len()];
    for e_inf in inf.effects {
        if let Some(j) = sup
            .effects
            .iter()
            .enumerate()
            .position(|(j, e_sup)| !used[j] && e_sup == e_inf)
        {
            used[j] = true;
            continue;
        }
        let Some(j) = sup
            .effects
            .iter()
            .enumerate()
            .position(|(j, e_sup)| !used[j] && effect_strictly_stronger(e_inf, e_sup))
        else {
            return false;
        };
        used[j] = true;
        upgraded = true;
    }
    let mut extra_bonus = false;
    for (j, e_sup) in sup.effects.iter().enumerate() {
        if used[j] {
            continue;
        }
        if !effect_is_free_bonus(e_sup) {
            return false;
        }
        extra_bonus = true;
    }
    upgraded || extra_bonus
}

/// Per-card `(inf_mode, sup_mode)` pairs where `sup_mode` strictly dominates
/// `inf_mode` at the same cost, derived purely from `LIBRARY` + `CardDef` AST.
fn dominated_mode_table() -> &'static [Vec<(u8, u8)>] {
    static TABLE: OnceLock<Vec<Vec<(u8, u8)>>> = OnceLock::new();
    TABLE.get_or_init(|| {
        let mut out = vec![Vec::new(); LIBRARY.len()];
        for (cid, card) in LIBRARY.iter().enumerate() {
            let Some(def) = cards::lookup(cid as u16) else {
                continue;
            };
            let has_mode_dep = def.riders.iter().any(|r| {
                r.requires
                    .iter()
                    .any(|q| matches!(q, Requirement::CardMode(_)))
            }) || def.abilities.iter().any(|a| {
                a.requires
                    .iter()
                    .any(|q| matches!(q, Requirement::CardMode(_)))
            });
            if has_mode_dep {
                continue;
            }
            for mi in 0..def.modes.len() {
                for ms in 0..def.modes.len() {
                    if mi == ms {
                        continue;
                    }
                    let lmi = cards::library_mode(cid as u16, mi);
                    let lms = cards::library_mode(cid as u16, ms);
                    let (Some(ti), Some(ts)) = (card.modes.get(lmi), card.modes.get(lms)) else {
                        continue;
                    };
                    if is_inf_sup_tags(ti.tags, ts.tags)
                        && mode_strictly_dominates(&def.modes[mi], &def.modes[ms])
                    {
                        out[cid].push((mi as u8, ms as u8));
                    }
                }
            }
        }
        out
    })
}

/// True when `o` is a same-cost inferior `Choice::Play` co-offered beside a
/// strictly dominating superior mode for the same `(card, actor, target)`.
pub fn is_dominated_play(e: &Engine, req: &DecisionRequest, o: &Choice) -> bool {
    let Choice::Play {
        card,
        mode,
        actor,
        target,
    } = *o
    else {
        return false;
    };
    let cid = e.playable_card(req.seat, card) as usize;
    let pairs = &dominated_mode_table()[cid];
    if pairs.is_empty() {
        return false;
    }
    pairs.iter().any(|&(inf, sup)| {
        inf == mode
            && req.options.iter().any(|other| {
                *other
                    == Choice::Play {
                        card,
                        mode: sup,
                        actor,
                        target,
                    }
            })
    })
}

/// The options left once chores are not declined and strictly-dominated plays
/// (`own_nightmare`, same-cost inferior modes, futile 0-blood torpor rescues)
/// are withheld whenever another option is offered (`None`: no opinion).
pub fn mask(e: &Engine, req: &DecisionRequest) -> Option<Vec<bool>> {
    let has_chore = req.options.iter().any(|o| is_chore(e, req, o));
    let drop_opt = |o: &Choice| {
        (has_chore && *o == Choice::Pass)
            || crate::own_nightmare(e, req.seat, o) == Some(true)
            || is_dominated_play(e, req, o)
            || habits::is_futile_torpor_rescue(e, req.seat, o)
    };
    if !req.options.iter().any(drop_opt) {
        return None;
    }
    let mask: Vec<bool> = req.options.iter().map(|o| !drop_opt(o)).collect();
    (mask.iter().any(|&b| b) && mask.iter().any(|&b| !b)).then_some(mask)
}

#[cfg(test)]
mod tests {
    use super::*;
    use zvtes::agent::{Agent, RandomLegal};
    use zvtes::decks::Deck;
    use zvtes::game::Step;

    /// On random games: a mask withholds only `Pass` for chores and
    /// strictly-dominated plays (`own_nightmare`, dominated modes, futile
    /// torpor rescues); both chores are met; it reads the legal view.
    #[test]
    fn chores_withhold_only_passing() {
        let (mut edge, mut ground) = (0, 0);
        for seed in 0..60u64 {
            let decks: Vec<Deck> = (0..4)
                .map(|s| Deck::precon(((seed * 3 + s * 5) % 14) as usize))
                .collect();
            let mut e = Engine::with_decks(seed, &decks);
            e.time_limit = 60;
            let mut agents: Vec<RandomLegal> =
                (0..4).map(|s| RandomLegal::new(seed * 10 + s)).collect();
            while let Step::Decision(req) = e.run() {
                if let Some(m) = mask(&e, &req) {
                    let has_chore = req.options.iter().any(|o| is_chore(&e, &req, o));
                    for (o, &kept) in req.options.iter().zip(&m) {
                        let drop_own = crate::own_nightmare(&e, req.seat, o) == Some(true);
                        let drop_dom = is_dominated_play(&e, &req, o);
                        let drop_pf = habits::is_futile_torpor_rescue(&e, req.seat, o);
                        let want = !(has_chore && *o == Choice::Pass)
                            && !drop_own
                            && !drop_dom
                            && !drop_pf;
                        assert_eq!(kept, want);
                    }
                    edge += req.options.contains(&Choice::BurnEdge) as u32;
                    ground += req
                        .options
                        .iter()
                        .any(|o| is_chore(&e, &req, o) && *o != Choice::BurnEdge)
                        as u32;
                    let mut view = e.clone();
                    view.state = e.state.legal_view(req.seat);
                    assert_eq!(mask(&view, &req), Some(m));
                }
                let i = agents[req.seat.index()].decide(&e, &req);
                e.choose(i);
            }
        }
        assert!(
            edge > 0 && ground > 0,
            "edge {edge}, hunting grounds {ground}"
        );
    }

    #[test]
    fn chores_withhold_own_nightmare_when_opponent_offered() {
        use zvtes::copies::CopyId;
        use zvtes::ids::SeatId;
        use zvtes::state::{find_card, find_library, CardId, CardInPlay};

        let mut e = Engine::bare(2);
        let m0 = e.add_minion(SeatId(0), find_card("Arika"), 5, false);
        let m1 = e.add_minion(SeatId(1), find_card("Anneke"), 5, false);
        let mut card = CardInPlay::entering(
            find_library("Week of Nightmares"),
            CopyId::NONE,
            SeatId(0),
            None,
            0,
        );
        card.counters = 1;
        let won = CardId(e.state.cards.len() as u32);
        e.state.cards.push(card);
        let opts = vec![
            Choice::UseAbility {
                source: AbilitySource::Card(won),
                ability: 1,
                actor: None,
                target: Target::Minion(m0),
            },
            Choice::UseAbility {
                source: AbilitySource::Card(won),
                ability: 1,
                actor: None,
                target: Target::Minion(m1),
            },
            Choice::Pass,
        ];
        let req = DecisionRequest {
            seat: SeatId(0),
            window: WindowLabel::MinionPhase,
            options: opts,
        };
        assert_eq!(mask(&e, &req), Some(vec![false, true, true]));
        let own_or_pass = DecisionRequest {
            seat: SeatId(0),
            window: WindowLabel::MinionPhase,
            options: vec![req.options[0], Choice::Pass],
        };
        assert_eq!(mask(&e, &own_or_pass), Some(vec![false, true]));
        let own_only = DecisionRequest {
            seat: SeatId(0),
            window: WindowLabel::MinionPhase,
            options: vec![req.options[0]],
        };
        assert_eq!(mask(&e, &own_only), None);
    }

    #[test]
    fn chores_withhold_strictly_dominated_inferior_plays_and_keep_exclusions() {
        use zvtes::ids::SeatId;
        use zvtes::state::{find_card, find_library};

        let mut e = Engine::bare(2);
        let m = e.add_minion(SeatId(0), find_card("Arika"), 6, false);

        // Strictly-dominated non-bleed same-cost upgrades withheld together.
        for name in [
            "Lost in Crowds",
            "Bewitching Oration",
            "Hidden Strength",
            "Hunger of Marduk",
            "Enhanced Senses",
            "Aid from Bats",
        ] {
            e.state.seats[0].hand = vec![find_library(name)].into();
            let req = DecisionRequest {
                seat: SeatId(0),
                window: WindowLabel::ActionBlock,
                options: vec![
                    Choice::Play {
                        card: 0,
                        mode: 0,
                        actor: Some(m),
                        target: Target::None,
                    },
                    Choice::Play {
                        card: 0,
                        mode: 1,
                        actor: Some(m),
                        target: Target::None,
                    },
                    Choice::Pass,
                ],
            };
            assert_eq!(mask(&e, &req), Some(vec![false, true, true]), "{name}");
            // Inferior offered alone (no superior co-offered) stays open.
            let inf_only = DecisionRequest {
                options: vec![req.options[0], Choice::Pass],
                ..req.clone()
            };
            assert_eq!(mask(&e, &inf_only), None, "{name} inf-only");
            // legal_view parity.
            let mut view = e.clone();
            view.state = e.state.legal_view(SeatId(0));
            assert_eq!(
                mask(&view, &req),
                Some(vec![false, true, true]),
                "{name} view"
            );
        }

        // Exclusions: BleedMod (Archon), paid-cost riders, distinct modes.
        for (name, m0, m1) in [
            ("Conditioning", 0u8, 1u8),
            ("Gifts From Hereafter", 0, 1),
            ("Revelation of the Serpent", 0, 2),
            ("Govern the Unaligned", 0, 1),
        ] {
            e.state.seats[0].hand = vec![find_library(name)].into();
            let req = DecisionRequest {
                seat: SeatId(0),
                window: WindowLabel::ActionBlock,
                options: vec![
                    Choice::Play {
                        card: 0,
                        mode: m0,
                        actor: Some(m),
                        target: Target::None,
                    },
                    Choice::Play {
                        card: 0,
                        mode: m1,
                        actor: Some(m),
                        target: Target::None,
                    },
                    Choice::Pass,
                ],
            };
            assert_eq!(mask(&e, &req), None, "excluded {name}");
        }
    }

    #[test]
    fn chores_withhold_futile_zero_blood_hunts_to_torpor_rescue_with_exclusions() {
        use zvtes::cards::{Layer, Modifier, Scope};
        use zvtes::copies::CopyId;
        use zvtes::decision::ActionKind;
        use zvtes::ids::SeatId;
        use zvtes::state::{find_card, find_library, CardId, CardInPlay};

        let mut e = Engine::bare(2);
        let rescuer = e.add_minion(SeatId(0), find_card("Arika"), 6, false);
        let victim = e.add_minion(SeatId(0), find_card("Anson"), 0, true);
        let pf = CardId(e.state.cards.len() as u32);
        e.state.cards.push(CardInPlay::entering(
            find_library("Pulled Fangs"),
            CopyId::NONE,
            SeatId(1),
            Some(victim),
            0,
        ));
        e.state.layers.push(Layer {
            scope: Scope::InPlay,
            modifier: Modifier::HostHuntsToTorpor { lock: false },
            source: pf,
        });
        let rescue_opt = Choice::TakeAction {
            minion: rescuer,
            action: ActionKind::Rescue,
            target: Some(victim),
        };
        let req = DecisionRequest {
            seat: SeatId(0),
            window: WindowLabel::MinionPhase,
            options: vec![rescue_opt, Choice::Pass],
        };
        assert_eq!(mask(&e, &req), Some(vec![false, true]));
        let mut view = e.clone();
        view.state = e.state.legal_view(SeatId(0));
        assert_eq!(mask(&view, &req), Some(vec![false, true]));

        // Sole option never masked out.
        let sole = DecisionRequest {
            options: vec![rescue_opt],
            ..req.clone()
        };
        assert_eq!(mask(&e, &sole), None);

        // Locked victim stays open (leave_torpor preserves lock).
        e.state.minions[victim.index()].locked = true;
        assert_eq!(mask(&e, &req), None);
        e.state.minions[victim.index()].locked = false;

        // >= 1 blood stays open.
        e.state.minions[victim.index()].blood = 1;
        assert_eq!(mask(&e, &req), None);
        e.state.minions[victim.index()].blood = 0;

        // Out-of-turn stays open.
        e.state.active = SeatId(1);
        assert_eq!(mask(&e, &req), None);
        e.state.active = SeatId(0);

        // Saulot's Healing Touch gain-1 rescue stays open.
        let sht = CardId(e.state.cards.len() as u32);
        e.state.cards.push(CardInPlay::entering(
            find_library("Saulot's Healing Touch"),
            CopyId::NONE,
            SeatId(0),
            Some(rescuer),
            0,
        ));
        e.state.layers.push(Layer {
            scope: Scope::InPlay,
            modifier: Modifier::RescueDiscount {
                not_clan: Some("Tremere"),
                n: 2,
                gain: 1,
            },
            source: sht,
        });
        assert_eq!(mask(&e, &req), None);
    }
}
