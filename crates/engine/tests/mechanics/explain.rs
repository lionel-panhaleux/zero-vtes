//! Boundary tests for read-only clarity diagnostics (`explain.rs`):
//! unplayable hand reasons, live stat breakdown sums, and public active effects.

use zvtes::copies::CopyId;
use zvtes::decision::{Choice, WindowLabel};
use zvtes::explain::{ActiveEffectTag, ActiveScope, ExpectedTiming, StatTermKind, UnplayableKind};
use zvtes::game::{Engine, Step};
use zvtes::ids::SeatId;
use zvtes::state::{find_card, find_library, CardInPlay, Expiry, TimedStat};

#[test]
fn unplayable_explains_wrong_window_discipline_and_deferred_oust() {
    let mut e = Engine::bare(3);
    let _v = e.add_minion(SeatId(0), find_card("Marchesa Liliana"), 6, false);
    let freak = find_library("Freak Drive");
    let villein = find_library("Villein");
    let enchant = find_library("Enchant Kindred");
    e.state.seats[0].hand.put(freak, CopyId::NONE);
    e.state.seats[0].hand.put(villein, CopyId::NONE);
    e.state.seats[0].hand.put(enchant, CopyId::NONE);

    let req = match e.run() {
        Step::Decision(r) => r,
        Step::Over(_) => panic!("expected minion phase decision"),
    };
    assert_eq!(req.window, WindowLabel::MinionPhase);
    assert!(!req.options.iter().any(|o| matches!(o, Choice::Play { .. })));

    let d_freak = e.explain_unplayable_card(&req, freak);
    assert_eq!(d_freak.reason, UnplayableKind::WrongWindow);
    assert_eq!(d_freak.expected, Some(ExpectedTiming::AfterResolution));

    let d_villein = e.explain_unplayable_card(&req, villein);
    assert_eq!(d_villein.reason, UnplayableKind::WrongWindow);
    assert_eq!(d_villein.expected, Some(ExpectedTiming::MasterPhase));

    let d_enchant = e.explain_unplayable_card(&req, enchant);
    assert_eq!(d_enchant.reason, UnplayableKind::MissingDiscipline);
    assert!(d_enchant
        .detail
        .as_deref()
        .is_some_and(|s| s.eq_ignore_ascii_case("pre")));

    // During a deferred oust (pool < 0), 0-cost cards must not report InsufficientPool.
    e.state.seats[0].pool = -1;
    let govern = find_library("Govern the Unaligned");
    let d_govern = e.explain_unplayable_card(&req, govern);
    assert_ne!(d_govern.reason, UnplayableKind::InsufficientPool);
}

#[test]
fn bleed_stealth_and_intercept_breakdowns_sum_to_live_values() {
    let mut e = Engine::bare(3);
    let m = e.add_minion(SeatId(0), find_card("Marchesa Liliana"), 6, false);
    let b = e.add_minion(SeatId(1), find_card("Donny Kowalczyk"), 4, false);
    let shroud = find_library("Shroud of Decay");
    let senses = find_library("Enhanced Senses");
    e.state.seats[0].hand.put(shroud, CopyId::NONE);
    e.state.seats[1].hand.put(senses, CopyId::NONE);
    let req = match e.run() {
        Step::Decision(r) => r,
        Step::Over(_) => panic!("decision"),
    };
    let play_idx = req
        .options
        .iter()
        .position(|o| matches!(*o, Choice::Play { actor: Some(a), .. } if a == m))
        .expect("Shroud of Decay offered");
    e.choose(play_idx);
    let _ = e.run();
    let a = e.action().expect("active bleed action");

    let bleed_terms = e.bleed_breakdown();
    let bleed_sum: i32 = bleed_terms.iter().map(|t| t.n).sum();
    assert_eq!(bleed_sum, i32::from(a.bleed_amount(&e.state)));
    assert!(bleed_terms
        .iter()
        .any(|t| t.kind == StatTermKind::Base && t.n == 1));
    assert!(bleed_terms
        .iter()
        .any(|t| t.kind == StatTermKind::Card && t.card == Some(shroud)));

    let stealth_terms = e.stealth_breakdown();
    let stealth_sum: i32 = stealth_terms.iter().map(|t| t.n).sum();
    assert_eq!(stealth_sum, a.stealth(&e.state));

    let int_terms = e.intercept_breakdown(b);
    let int_sum: i32 = int_terms.iter().map(|t| t.n).sum();
    assert_eq!(int_sum, a.intercept_of(&e.state, b));
}

#[test]
fn active_effects_reports_table_seat_and_minion_modifiers() {
    let mut e = Engine::bare(3);
    let m = e.add_minion(SeatId(0), find_card("Marchesa Liliana"), 6, false);
    e.state.turn_reversed = zvtes::state::Sparse(1);
    e.state.seats[0]
        .timed
        .add(TimedStat::HandSize, Expiry::EndOfTurn, 1);
    e.state.clan_block_bans.0.push((m, "Toreador"));
    let event_card = find_library("Blood Trade");
    e.state.cards.push(CardInPlay::entering(
        event_card,
        CopyId::NONE,
        SeatId(0),
        None,
        0,
    ));

    let effects = e.active_effects();
    assert!(effects
        .iter()
        .any(|ef| ef.kind == ActiveEffectTag::TurnsReversed && ef.scope == ActiveScope::Table));
    assert!(effects.iter().any(|ef| {
        ef.kind == ActiveEffectTag::LastingEffect
            && ef.scope == ActiveScope::Table
            && ef.card == Some(event_card)
            && ef.seat.is_none()
    }));
    assert!(effects.iter().any(|ef| {
        ef.kind == ActiveEffectTag::TimedModifier
            && ef.scope == ActiveScope::Seat
            && ef.seat == Some(SeatId(0))
            && ef.n == Some(1)
            && ef.detail.as_deref() == Some("hand_size")
    }));
    assert!(effects.iter().any(|ef| {
        ef.kind == ActiveEffectTag::ClanBlockBan
            && ef.scope == ActiveScope::Minion
            && ef.minion == Some(m)
            && ef.detail.as_deref() == Some("Toreador")
    }));
}
